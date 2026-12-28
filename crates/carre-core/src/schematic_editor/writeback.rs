//! 图纸 → 现有器件 / 显式逻辑导线的差异预览与回写计划。
//!
//! 所有计算都是纯函数：命令层把现有器件与逻辑导线传进来，拿回计划后再在事务中落盘。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::model::{SchematicBindings, SchematicNode, SchematicPage};
use super::nets::{derive_nets, endpoint_key, validate_page, DerivedNet};
use crate::harness::{
    self, Device, DeviceFunctional, FunctionalPort, LogicalWire, RelayLink, SwitchPosition,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WritebackDeviceChange {
    pub node_id: String,
    #[serde(rename = "ref")]
    pub reference: String,
    pub name: String,
    /// `create` / `update` / `unchanged`
    pub action: String,
    pub device_id: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WritebackWireChange {
    pub key: String,
    pub code: String,
    /// `create` / `update` / `unchanged` / `delete`
    pub action: String,
    pub logical_wire_id: String,
    pub from_device: String,
    pub from_port: String,
    pub to_device: String,
    pub to_port: String,
    pub net: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WritebackPreview {
    pub devices: Vec<WritebackDeviceChange>,
    pub wires: Vec<WritebackWireChange>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct WritebackPlan {
    pub preview: WritebackPreview,
    pub devices: Vec<Device>,
    pub wires: Vec<LogicalWire>,
    pub bindings: SchematicBindings,
}

/// 计算回写计划；不修改任何现有数据。
pub fn plan_writeback(
    page: &SchematicPage,
    existing_devices: &[Device],
    existing_wires: &[LogicalWire],
) -> WritebackPlan {
    let report = validate_page(page);
    let mut preview = WritebackPreview {
        errors: report.errors,
        warnings: report.warnings,
        ..WritebackPreview::default()
    };
    let mut devices = existing_devices.to_vec();
    let mut bindings = page.bindings.clone();
    let device_map = plan_devices(page, &mut devices, &mut bindings, &mut preview);
    let wires = plan_wires(page, existing_wires, &mut bindings, &device_map, &mut preview);
    WritebackPlan {
        preview,
        devices,
        wires,
        bindings,
    }
}

fn plan_devices(
    page: &SchematicPage,
    devices: &mut Vec<Device>,
    bindings: &mut SchematicBindings,
    preview: &mut WritebackPreview,
) -> BTreeMap<String, String> {
    let mut node_to_device = BTreeMap::new();
    let mut used_ids: Vec<String> = devices.iter().map(|item| item.id.clone()).collect();
    let active_nodes: BTreeSet<&str> = page.nodes.iter().map(|node| node.id.as_str()).collect();
    for stale in bindings.nodes.keys().cloned().collect::<Vec<_>>() {
        if !active_nodes.contains(stale.as_str()) {
            preview.warnings.push(format!(
                "图纸已移除节点 {stale}：对应器件保留，未自动删除，只解除图纸绑定"
            ));
            bindings.nodes.remove(&stale);
        }
    }
    let mut bound_devices: BTreeMap<&str, &str> = BTreeMap::new();
    for (node_id, device_id) in &bindings.nodes {
        if device_id.is_empty() || !active_nodes.contains(node_id.as_str()) {
            continue;
        }
        if let Some(other) = bound_devices.insert(device_id.as_str(), node_id.as_str()) {
            preview.errors.push(format!(
                "多个图纸节点绑定了同一个器件 {device_id}（节点 {other} 与 {node_id}），请先解除重复绑定"
            ));
        }
    }
    bindings.pins.clear();
    for node in &page.nodes {
        if node.is_ground() {
            continue;
        }
        for pin in &node.pins {
            let port = node
                .pin_bindings
                .get(pin)
                .map(|value| value.trim())
                .unwrap_or("");
            if !port.is_empty() {
                bindings
                    .pins
                    .insert(format!("{}:{}", node.id, pin), port.to_string());
            }
        }
        match plan_one_device(node, devices, bindings, &mut used_ids, preview) {
            Some(device_id) => {
                node_to_device.insert(node.id.clone(), device_id);
            }
            None => continue,
        }
    }
    let mut seen_tags: BTreeMap<&str, &str> = BTreeMap::new();
    for device in devices.iter() {
        let tag = device.tag.trim();
        if tag.is_empty() {
            continue;
        }
        if let Some(other) = seen_tags.insert(tag, device.id.as_str()) {
            preview.errors.push(format!(
                "器件位号 {} 重复（器件 {} 与 {}），回写前请调整位号或解除绑定",
                tag, other, device.id
            ));
        }
    }
    node_to_device
}

fn plan_one_device(
    node: &SchematicNode,
    devices: &mut Vec<Device>,
    bindings: &mut SchematicBindings,
    used_ids: &mut Vec<String>,
    preview: &mut WritebackPreview,
) -> Option<String> {
    let bound_id = bindings.nodes.get(&node.id).cloned().unwrap_or_default();
    if !bound_id.is_empty() {
        let Some(index) = devices.iter().position(|item| item.id == bound_id) else {
            preview.errors.push(format!(
                "节点 {} 的绑定器件 {bound_id} 已不存在（绑定失效），请先解除绑定",
                node.label()
            ));
            return None;
        };
        let original = devices[index].clone();
        let mut planned = build_device(node, &bound_id);
        // 图纸只管电气定义，保留器件在其它模块维护的系统 / 位置 / 坐标信息。
        planned.system_tag = original.system_tag.clone();
        planned.location = original.location.clone();
        planned.coord = original.coord.clone();
        let action = if original == planned {
            "unchanged"
        } else {
            "update"
        };
        preview.devices.push(WritebackDeviceChange {
            node_id: node.id.clone(),
            reference: node.ref_name.clone(),
            name: node.name.clone(),
            action: action.to_string(),
            device_id: bound_id.clone(),
            detail: if action == "unchanged" {
                "与现有器件一致".to_string()
            } else {
                "更新已绑定器件".to_string()
            },
        });
        devices[index] = planned;
        return Some(bound_id);
    }
    if let Some(other) = devices.iter().find(|item| item.tag == node.ref_name) {
        preview.errors.push(format!(
            "位号 {} 已存在（器件 {}）；第一版不自动绑定 / 覆盖现有器件，请先改位号",
            node.ref_name, other.id
        ));
        return None;
    }
    let id = harness::next_id(used_ids.iter().map(String::as_str), "d-");
    used_ids.push(id.clone());
    let planned = build_device(node, &id);
    devices.push(planned);
    bindings.nodes.insert(node.id.clone(), id.clone());
    preview.devices.push(WritebackDeviceChange {
        node_id: node.id.clone(),
        reference: node.ref_name.clone(),
        name: node.name.clone(),
        action: "create".to_string(),
        device_id: id.clone(),
        detail: "新建器件并绑定图纸节点".to_string(),
    });
    Some(id)
}

fn build_device(node: &SchematicNode, id: &str) -> Device {
    Device {
        id: id.to_string(),
        tag: node.ref_name.clone(),
        name: node.name.clone(),
        category: category_of(node).to_string(),
        system_tag: String::new(),
        location: String::new(),
        coord: String::new(),
        functional: build_functional(node),
        symbol_id: node.symbol_id.clone(),
        remark: device_remark(node),
    }
}

fn device_remark(node: &SchematicNode) -> String {
    let mut parts = Vec::new();
    if !node.model.is_empty() {
        parts.push(format!("型号：{}", node.model));
    }
    if !node.remark.is_empty() {
        parts.push(node.remark.clone());
    }
    parts.join("；")
}

fn functional_kind_of(node: &SchematicNode) -> &'static str {
    let kind = node.kind.to_ascii_lowercase();
    match kind.as_str() {
        "battery" | "kl30" | "kl15" | "source" | "alternator" | "dcdc" => "source",
        "fuse" | "fuse-box" | "fuse-main" | "fuse-slow" | "fusible-link" | "breaker"
        | "ptc-fuse" | "thermal-fuse" => "fuse",
        "switch" | "switch-spdt" | "switch-nc" | "push" | "push-nc" | "ignition-switch"
        | "combination-switch" | "brake-switch" => "switch",
        "lamp" | "led" => "lamp",
        "motor" => "motor",
        "horn" => "horn",
        "relay" => "relay",
        "sensor" | "thermistor" => "sensor",
        "controller" | "ecu" | "module" => "module",
        "diode" | "tvs" => "diode",
        "solenoid" | "valve" => "valve",
        _ => "load",
    }
}

fn category_of(node: &SchematicNode) -> &'static str {
    match functional_kind_of(node) {
        "source" => "电源",
        "fuse" => "保护器件",
        "switch" | "relay" => "控制与开关",
        "lamp" | "motor" | "horn" | "valve" | "load" => "负载执行",
        "sensor" => "传感器",
        "module" => "控制单元",
        "diode" => "电子元件",
        _ => "负载",
    }
}

fn build_functional(node: &SchematicNode) -> DeviceFunctional {
    let kind = functional_kind_of(node).to_string();
    let mut ports: Vec<FunctionalPort> = node
        .pins
        .iter()
        .filter_map(|pin| {
            let id = node.pin_bindings.get(pin)?.trim();
            if id.is_empty() {
                return None;
            }
            Some(FunctionalPort {
                id: id.to_string(),
                name: port_name(&kind, id).to_string(),
                role: port_role(&kind, id).to_string(),
                slot: String::new(),
            })
        })
        .collect();
    ports.sort_by(|a, b| a.id.cmp(&b.id));
    ports.dedup_by(|a, b| a.id == b.id);
    let mut functional = DeviceFunctional {
        kind: kind.clone(),
        ports,
        ..DeviceFunctional::default()
    };
    if kind == "switch" {
        functional.positions = default_switch_positions(&functional);
    }
    if kind == "relay" {
        functional.links = default_relay_link(&functional);
    }
    functional.normalize();
    functional
}

fn default_switch_positions(functional: &DeviceFunctional) -> Vec<SwitchPosition> {
    let Some(first) = functional.ports.first() else {
        return Vec::new();
    };
    let Some(second) = functional.ports.get(1) else {
        return Vec::new();
    };
    vec![
        SwitchPosition {
            id: "off".to_string(),
            name: "断开".to_string(),
            closed: Vec::new(),
        },
        SwitchPosition {
            id: "on1".to_string(),
            name: "闭合".to_string(),
            closed: vec![[first.id.clone(), second.id.clone()]],
        },
    ]
}

fn default_relay_link(functional: &DeviceFunctional) -> Vec<RelayLink> {
    let has = |id: &str| functional.ports.iter().any(|port| port.id == id);
    if !(has("86") && has("85") && has("30") && has("87")) {
        return Vec::new();
    }
    vec![RelayLink {
        id: "K1".to_string(),
        coil_a: "86".to_string(),
        coil_b: "85".to_string(),
        common: "30".to_string(),
        no: "87".to_string(),
        nc: String::new(),
    }]
}

fn port_name(kind: &str, id: &str) -> &'static str {
    match (kind, id) {
        ("source", "B+") | ("source", "KL30") | ("source", "KL15") => "正极",
        ("source", "B-") | ("source", "GND") => "负极 / 搭铁",
        ("fuse", "IN") => "输入",
        ("fuse", "OUT") => "输出",
        ("relay", "86") => "线圈 +",
        ("relay", "85") => "线圈 −",
        ("relay", "30") => "公共端",
        ("relay", "87") => "常开",
        ("relay", "87a") => "常闭",
        ("lamp" | "motor" | "horn" | "valve", "+") => "正极",
        ("lamp" | "motor" | "horn" | "valve", "-") => "负极",
        ("module", "PWR") => "供电",
        ("module", "GND") => "搭铁",
        ("module", "IN1") => "输入 1",
        ("module", "OUT1") => "输出 1",
        ("sensor", "PWR") => "供电",
        ("sensor", "GND") => "搭铁",
        ("sensor", "SIG") => "信号",
        ("diode", "A") => "阳极 A",
        ("diode", "K") => "阴极 K",
        ("load", "PWR") => "供电输入",
        ("load", "GND") => "搭铁",
        _ => "端口",
    }
}

fn port_role(kind: &str, id: &str) -> &'static str {
    match (kind, id) {
        ("source", "B+") | ("source", "KL30") | ("source", "KL15") => "supply",
        ("source", "B-") | ("source", "GND") => "ground",
        ("fuse", "IN") => "in",
        ("fuse", "OUT") => "out",
        ("relay", "86") => "coil+",
        ("relay", "85") => "coil-",
        ("relay", "30") => "common",
        ("relay", "87") => "no",
        ("relay", "87a") => "nc",
        ("lamp" | "motor" | "horn" | "valve", "+") => "supply",
        ("lamp" | "motor" | "horn" | "valve", "-") => "ground",
        ("module", "PWR") | ("sensor", "PWR") | ("load", "PWR") => "supply",
        ("module", "GND") | ("sensor", "GND") | ("load", "GND") => "ground",
        ("module", "OUT1") => "out",
        ("sensor", "SIG") => "signal",
        ("diode", "A") => "anode",
        ("diode", "K") => "cathode",
        _ => "bidirectional",
    }
}

fn plan_wires(
    page: &SchematicPage,
    existing_wires: &[LogicalWire],
    bindings: &mut SchematicBindings,
    node_to_device: &BTreeMap<String, String>,
    preview: &mut WritebackPreview,
) -> Vec<LogicalWire> {
    let mut wires = existing_wires.to_vec();
    let mut next_ids: Vec<String> = wires.iter().map(|item| item.id.clone()).collect();
    let derived = derive_nets(page);
    let mut active_keys = BTreeSet::new();
    for net in &derived.nets {
        if net.kind == "ground" {
            if net.members.iter().any(|member| {
                page.nodes
                    .iter()
                    .any(|node| node.id == member.node_id && !node.is_ground())
            }) {
                preview.warnings.push(format!(
                    "网络 {} 连接到搭铁符号：保留图纸符号；需要物理搭铁点请在器件页新建「搭铁点」功能器件并绑定电源页接地点",
                    net.name
                ));
            }
            continue;
        }
        plan_net_wires(
            net,
            &mut wires,
            bindings,
            node_to_device,
            &mut next_ids,
            &mut active_keys,
            preview,
        );
    }
    remove_stale_bound_wires(bindings, &active_keys, &mut wires, preview);
    wires.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    wires
}

fn plan_net_wires(
    net: &DerivedNet,
    wires: &mut Vec<LogicalWire>,
    bindings: &mut SchematicBindings,
    node_to_device: &BTreeMap<String, String>,
    next_ids: &mut Vec<String>,
    active_keys: &mut BTreeSet<String>,
    preview: &mut WritebackPreview,
) {
    let mut ports: Vec<(String, String, String)> = net
        .members
        .iter()
        .filter_map(|member| {
            let device = node_to_device.get(&member.node_id)?.clone();
            if member.port_id.is_empty() {
                return None;
            }
            Some((
                endpoint_key(&member.node_id, &member.pin_id),
                device,
                member.port_id.clone(),
            ))
        })
        .collect();
    ports.sort();
    ports.dedup();
    if ports.len() < 2 {
        return;
    }
    let first = &ports[0];
    for other in ports.iter().skip(1) {
        let key = pair_key(&first.0, &other.0);
        active_keys.insert(key.clone());
        upsert_logical_wire(
            &key,
            first,
            other,
            &net.name,
            wires,
            bindings,
            next_ids,
            preview,
        );
    }
}

fn pair_key(a: &str, b: &str) -> String {
    if a <= b {
        format!("{a}|{b}")
    } else {
        format!("{b}|{a}")
    }
}

fn upsert_logical_wire(
    key: &str,
    first: &(String, String, String),
    other: &(String, String, String),
    net: &str,
    wires: &mut Vec<LogicalWire>,
    bindings: &mut SchematicBindings,
    next_ids: &mut Vec<String>,
    preview: &mut WritebackPreview,
) {
    let (from_device, from_port) = (&first.1, &first.2);
    let (to_device, to_port) = (&other.1, &other.2);
    let bound_id = bindings.wires.get(key).cloned().unwrap_or_default();
    if !bound_id.is_empty() {
        if let Some(wire) = wires.iter_mut().find(|item| item.id == bound_id) {
            let remark = format!("原理图网络 {net}");
            let same_endpoints = wire.from_device == *from_device
                && wire.from_port == *from_port
                && wire.to_device == *to_device
                && wire.to_port == *to_port;
            let same = same_endpoints && wire.remark == remark;
            let (action, detail) = if same {
                ("unchanged", "与现有逻辑导线一致")
            } else if same_endpoints {
                ("update", "更新已绑定逻辑导线的网络备注")
            } else {
                ("update", "更新已绑定逻辑导线")
            };
            let code = wire.label();
            if !same_endpoints {
                wire.from_device = from_device.clone();
                wire.from_port = from_port.clone();
                wire.to_device = to_device.clone();
                wire.to_port = to_port.clone();
            }
            wire.remark = remark;
            preview.wires.push(WritebackWireChange {
                key: key.to_string(),
                code,
                action: action.to_string(),
                logical_wire_id: wire.id.clone(),
                from_device: from_device.clone(),
                from_port: from_port.clone(),
                to_device: to_device.clone(),
                to_port: to_port.clone(),
                net: net.to_string(),
                detail: detail.to_string(),
            });
            return;
        }
    }
    let id = harness::next_logical_wire_id(next_ids.iter().map(String::as_str));
    next_ids.push(id.clone());
    bindings.wires.insert(key.to_string(), id.clone());
    let code = next_logical_code(wires);
    let wire = LogicalWire {
        id: id.clone(),
        code: code.clone(),
        from_device: from_device.clone(),
        from_port: from_port.clone(),
        to_device: to_device.clone(),
        to_port: to_port.clone(),
        remark: format!("原理图网络 {}", net),
    };
    wires.push(wire);
    preview.wires.push(WritebackWireChange {
        key: key.to_string(),
        code,
        action: "create".to_string(),
        logical_wire_id: id,
        from_device: from_device.clone(),
        from_port: from_port.clone(),
        to_device: to_device.clone(),
        to_port: to_port.clone(),
        net: net.to_string(),
        detail: "新建逻辑导线并绑定图纸网络".to_string(),
    });
}

fn next_logical_code(wires: &[LogicalWire]) -> String {
    let max = wires
        .iter()
        .filter_map(|wire| wire.code.strip_prefix('W')?.parse::<usize>().ok())
        .max()
        .unwrap_or(0);
    format!("W{:02}", max + 1)
}

fn remove_stale_bound_wires(
    bindings: &mut SchematicBindings,
    active_keys: &BTreeSet<String>,
    wires: &mut Vec<LogicalWire>,
    preview: &mut WritebackPreview,
) {
    let stale: Vec<String> = bindings
        .wires
        .keys()
        .filter(|key| !active_keys.contains(*key))
        .cloned()
        .collect();
    for key in stale {
        let Some(id) = bindings.wires.remove(&key) else {
            continue;
        };
        if let Some(index) = wires.iter().position(|wire| wire.id == id) {
            let wire = wires.remove(index);
            preview.wires.push(WritebackWireChange {
                key,
                code: wire.label(),
                action: "delete".to_string(),
                logical_wire_id: wire.id,
                from_device: wire.from_device,
                from_port: wire.from_port,
                to_device: wire.to_device,
                to_port: wire.to_port,
                net: String::new(),
                detail: "图纸网络已移除，删除对应逻辑导线".to_string(),
            });
        }
    }
}

