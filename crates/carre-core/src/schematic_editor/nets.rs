//! 原理图绘制模式的网络推导与基础校验。

use std::collections::{BTreeMap, BTreeSet};

use super::geometry::{find_node, point_on_polyline, wire_polyline};
use super::model::{SchematicNode, SchematicPage};

const JUNCTION_TOLERANCE: f64 = 0.8;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ValidationReport {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetMember {
    pub node_id: String,
    pub pin_id: String,
    pub port_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedNet {
    pub name: String,
    /// `power` / `ground` / `signal`
    pub kind: String,
    pub members: Vec<NetMember>,
    pub wire_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetDerivation {
    pub nets: Vec<DerivedNet>,
    pub warnings: Vec<String>,
}

struct UnionFind {
    parent: BTreeMap<String, String>,
}

impl UnionFind {
    fn new() -> Self {
        Self {
            parent: BTreeMap::new(),
        }
    }

    fn find(&mut self, key: &str) -> String {
        if !self.parent.contains_key(key) {
            self.parent.insert(key.to_string(), key.to_string());
            return key.to_string();
        }
        let parent = self.parent.get(key).cloned().unwrap_or_default();
        if parent == key {
            return parent;
        }
        let root = self.find(&parent);
        self.parent.insert(key.to_string(), root.clone());
        root
    }

    fn union(&mut self, a: &str, b: &str) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            let (keep, drop) = if ra <= rb { (ra, rb) } else { (rb, ra) };
            self.parent.insert(drop, keep);
        }
    }
}

pub fn endpoint_key(node_id: &str, pin_id: &str) -> String {
    format!("{node_id}:{pin_id}")
}

/// 校验图纸结构。返回的错误阻止回写，警告允许用户确认后继续。
pub fn validate_page(page: &SchematicPage) -> ValidationReport {
    let mut report = ValidationReport::default();
    check_nodes(page, &mut report);
    check_wires(page, &mut report);
    check_page_objects(page, &mut report);
    let derived = derive_nets(page);
    report.warnings.extend(derived.warnings);
    for net in &derived.nets {
        if net.kind == "ground" && is_power_net(net, page) {
            report.errors.push(format!(
                "网络 {} 把电源与搭铁直接短接了（回写前必须修正）",
                net.name
            ));
        }
    }
    report
}

fn check_nodes(page: &SchematicPage, report: &mut ValidationReport) {
    let mut ids = BTreeSet::new();
    let mut refs: BTreeMap<String, String> = BTreeMap::new();
    for node in &page.nodes {
        if node.id.is_empty() {
            report.errors.push("存在没有 id 的图纸节点".to_string());
            continue;
        }
        if !ids.insert(node.id.clone()) {
            report.errors.push(format!("图纸节点 id 重复：{}", node.id));
        }
        if node.pins.is_empty() {
            report.errors.push(format!("节点 {} 没有引脚定义", node.label()));
        }
        if node.is_ground() {
            continue;
        }
        if node.ref_name.is_empty() {
            report.errors.push(format!("节点 {} 缺少位号", node.id));
        } else if let Some(other) = refs.insert(node.ref_name.clone(), node.id.clone()) {
            if other != node.id {
                report.errors.push(format!(
                    "位号 {} 重复了（节点 {} 与 {}）",
                    node.ref_name, other, node.id
                ));
            }
        }
        check_node_pin_bindings(node, report);
    }
}

fn check_node_pin_bindings(node: &SchematicNode, report: &mut ValidationReport) {
    let mut pins = BTreeSet::new();
    for pin in &node.pins {
        if !pins.insert(pin.as_str()) {
            report.errors.push(format!("节点 {} 的引脚 {pin} 重复", node.label()));
        }
        let mapped = node.pin_bindings.get(pin).map(|v| v.trim()).unwrap_or("");
        if mapped.is_empty() {
            report
                .errors
                .push(format!("节点 {} 的引脚 {pin} 没有回写端口映射", node.label()));
        }
    }
    let mut ports = BTreeSet::new();
    for (pin, port) in &node.pin_bindings {
        if !node.pins.iter().any(|item| item == pin) {
            report
                .errors
                .push(format!("节点 {} 映射了不存在的引脚 {pin}", node.label()));
        }
        if !port.is_empty() && !ports.insert(port.as_str()) {
            report
                .errors
                .push(format!("节点 {} 的功能端口 {port} 被重复映射", node.label()));
        }
    }
}

fn check_wires(page: &SchematicPage, report: &mut ValidationReport) {
    let mut ids = BTreeSet::new();
    for wire in &page.wires {
        if wire.id.is_empty() {
            report.errors.push("存在没有 id 的导线".to_string());
            continue;
        }
        if !ids.insert(wire.id.clone()) {
            report.errors.push(format!("导线 id 重复：{}", wire.id));
        }
        if wire.from.node_id == wire.to.node_id && wire.from.pin_id == wire.to.pin_id {
            report.errors.push(format!("导线 {} 两端是同一个引脚", wire.id));
            continue;
        }
        for (side, end) in [("起点", &wire.from), ("终点", &wire.to)] {
            let Some(node) = find_node(&page.nodes, &end.node_id) else {
                report
                    .errors
                    .push(format!("导线 {} 的{side}节点不存在：{}", wire.id, end.node_id));
                continue;
            };
            if !node.pins.iter().any(|pin| pin == &end.pin_id) {
                report.errors.push(format!(
                    "导线 {} 的{side}引脚 {} 在节点 {} 上不存在",
                    wire.id,
                    end.pin_id,
                    node.label()
                ));
            }
        }
    }
}

fn check_page_objects(page: &SchematicPage, report: &mut ValidationReport) {
    let junction_wires = page
        .wires
        .iter()
        .filter_map(|wire| wire_polyline(&page.nodes, wire))
        .collect::<Vec<_>>();
    let mut junction_ids = BTreeSet::new();
    for junction in &page.junctions {
        if junction.id.is_empty() || !junction_ids.insert(junction.id.as_str()) {
            report
                .errors
                .push(format!("连接点 id 为空或重复：{}", junction.id));
        }
        let point = super::model::Point {
            x: junction.x,
            y: junction.y,
        };
        let hits = junction_wires
            .iter()
            .filter(|polyline| point_on_polyline(&point, polyline, JUNCTION_TOLERANCE))
            .count();
        if hits == 0 {
            report.errors.push(format!(
                "连接点 {} 没有落在任何导线上（坐标 {}，{}）",
                junction.id, junction.x, junction.y
            ));
        }
    }
    let mut label_ids = BTreeSet::new();
    for label in &page.net_labels {
        if label.id.is_empty() || !label_ids.insert(label.id.as_str()) {
            report
                .errors
                .push(format!("网络标签 id 为空或重复：{}", label.id));
        }
        if !page.wires.iter().any(|wire| wire.id == label.wire_id) {
            report.errors.push(format!(
                "网络标签「{}」挂在不存在的导线 {} 上",
                label.text, label.wire_id
            ));
        }
    }
}

/// 从导线、连接点和网络标签推导电气网络。
pub fn derive_nets(page: &SchematicPage) -> NetDerivation {
    let mut uf = UnionFind::new();
    let mut wire_polylines: Vec<Option<Vec<super::model::Point>>> = Vec::new();
    for wire in &page.wires {
        let a = endpoint_key(&wire.from.node_id, &wire.from.pin_id);
        let b = endpoint_key(&wire.to.node_id, &wire.to.pin_id);
        uf.union(&a, &b);
        wire_polylines.push(wire_polyline(&page.nodes, wire));
    }
    join_wires_by_junctions(page, &mut uf, &wire_polylines);
    group_nets(page, &mut uf)
}

fn join_wires_by_junctions(
    page: &SchematicPage,
    uf: &mut UnionFind,
    polylines: &[Option<Vec<super::model::Point>>],
) {
    for junction in &page.junctions {
        let point = super::model::Point {
            x: junction.x,
            y: junction.y,
        };
        let hits: Vec<usize> = polylines
            .iter()
            .enumerate()
            .filter_map(|(index, polyline)| {
                let polyline = polyline.as_ref()?;
                point_on_polyline(&point, polyline, JUNCTION_TOLERANCE).then_some(index)
            })
            .collect();
        for pair in hits.windows(2) {
            let first = &page.wires[pair[0]];
            let second = &page.wires[pair[1]];
            uf.union(
                &endpoint_key(&first.from.node_id, &first.from.pin_id),
                &endpoint_key(&second.from.node_id, &second.from.pin_id),
            );
        }
    }
}

fn group_nets(page: &SchematicPage, uf: &mut UnionFind) -> NetDerivation {
    let mut groups: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for wire in &page.wires {
        for end in [&wire.from, &wire.to] {
            let key = endpoint_key(&end.node_id, &end.pin_id);
            let root = uf.find(&key);
            groups
                .entry(root)
                .or_default()
                .push((end.node_id.clone(), end.pin_id.clone()));
        }
    }
    let mut out = NetDerivation::default();
    for (index, (root, mut endpoints)) in groups.into_iter().enumerate() {
        endpoints.sort();
        endpoints.dedup();
        let wire_ids: Vec<String> = page
            .wires
            .iter()
            .filter(|wire| {
                let key = endpoint_key(&wire.from.node_id, &wire.from.pin_id);
                uf.find(&key) == root
            })
            .map(|wire| wire.id.clone())
            .collect();
        let members = endpoints
            .iter()
            .map(|(node_id, pin_id)| member_of(page, node_id, pin_id))
            .collect::<Vec<_>>();
        let labels = collect_labels(page, &wire_ids);
        let kind = net_kind(page, &members);
        let name = net_name(page, &members, &labels, &kind, index, &mut out.warnings);
        out.nets.push(DerivedNet {
            name,
            kind,
            members,
            wire_ids,
        });
    }
    out
}

fn member_of(page: &SchematicPage, node_id: &str, pin_id: &str) -> NetMember {
    let port_id = find_node(&page.nodes, node_id)
        .and_then(|node| node.pin_bindings.get(pin_id))
        .cloned()
        .unwrap_or_default();
    NetMember {
        node_id: node_id.to_string(),
        pin_id: pin_id.to_string(),
        port_id,
    }
}

fn collect_labels(page: &SchematicPage, wire_ids: &[String]) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for wire_id in wire_ids {
        if let Some(wire) = page.wires.iter().find(|item| &item.id == wire_id) {
            if !wire.net.is_empty() {
                labels.push(wire.net.clone());
            }
        }
        for label in &page.net_labels {
            if &label.wire_id == wire_id && !label.text.is_empty() {
                labels.push(label.text.clone());
            }
        }
    }
    labels.sort();
    labels.dedup();
    labels
}

fn net_kind(page: &SchematicPage, members: &[NetMember]) -> String {
    if members.iter().any(|member| {
        find_node(&page.nodes, &member.node_id)
            .map(|node| node.is_ground())
            .unwrap_or(false)
    }) {
        return "ground".to_string();
    }
    if members.iter().any(|member| is_power_member(page, member)) {
        return "power".to_string();
    }
    "signal".to_string()
}

/// 只有电源类器件的正极 / 电源输出端才算“电源”，
/// 蓄电池 B-、设备 GND 接搭铁是正常回路，不能误判成电源搭铁短接。
fn is_power_member(page: &SchematicPage, member: &NetMember) -> bool {
    let Some(node) = find_node(&page.nodes, &member.node_id) else {
        return false;
    };
    if node.is_ground() {
        return false;
    }
    let kind = node.kind.to_ascii_lowercase();
    let port = member.port_id.to_ascii_uppercase();
    match kind.as_str() {
        "battery" | "source" | "kl30" | "kl15" => {
            matches!(port.as_str(), "B+" | "KL30" | "KL15" | "+")
        }
        "alternator" => matches!(port.as_str(), "B+"),
        "dcdc" => matches!(port.as_str(), "IN" | "OUT" | "B+" | "PWR" | "+"),
        _ => false,
    }
}

fn is_power_net(net: &DerivedNet, page: &SchematicPage) -> bool {
    net.members
        .iter()
        .any(|member| is_power_member(page, member))
}

fn net_name(
    page: &SchematicPage,
    members: &[NetMember],
    labels: &[String],
    kind: &str,
    index: usize,
    warnings: &mut Vec<String>,
) -> String {
    if labels.len() > 1 {
        warnings.push(format!(
            "同一个网络上有多个不同标签：{}（第一版不自动并网，按第一个命名）",
            labels.join(" / ")
        ));
    }
    if let Some(label) = labels.first() {
        return label.clone();
    }
    if kind == "ground" {
        return "GND".to_string();
    }
    if kind == "power" && members.iter().any(|m| is_power_member(page, m)) {
        return "KL30".to_string();
    }
    format!("N{}", index + 1)
}

pub fn unconnected_pins(page: &SchematicPage) -> Vec<(String, String)> {
    let connected: BTreeSet<String> = page
        .wires
        .iter()
        .flat_map(|wire| {
            [
                endpoint_key(&wire.from.node_id, &wire.from.pin_id),
                endpoint_key(&wire.to.node_id, &wire.to.pin_id),
            ]
        })
        .collect();
    let mut out = Vec::new();
    for node in &page.nodes {
        for pin in &node.pins {
            if !connected.contains(&endpoint_key(&node.id, pin)) {
                out.push((node.label().to_string(), pin.clone()));
            }
        }
    }
    out
}
