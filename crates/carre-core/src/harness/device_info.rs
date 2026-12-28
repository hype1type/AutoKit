//! 器件「电气信息」自动推导：从端口绑定、孔位、保险丝、配电盒、接地点与信号名
//! 汇总安装位置之外的四个电气属性（供电方式 / 功率电流 / 接地位置 / 通信协议）。
//!
//! 不新增落盘字段：绑定关系只有孔位表一份权威来源，这里每次读取现算；
//! 换保险丝、改上游、挪接地点或给孔位补电流，器件页下一次刷新就跟着变。

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::device_view::DeviceBinding;
use super::functional::{resolve_fuse_feed, DistributionBox};
use super::logical_wire::DeviceLink;
use super::power::{amp_text, find_fuse, find_ground, fuse_label, ground_label};
use super::types::{Device, Fuse, GroundPoint, Pin};

/// 器件的一条供电路径（端口 → 接插件孔位 → 保险丝 → 配电盒馈电 / 上游）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DeviceSupplyInfo {
    pub port: String,
    pub port_name: String,
    pub connector_code: String,
    pub pin: String,
    pub fuse_id: String,
    pub fuse_code: String,
    /// 保险丝额定电流，mA；`None` = 未填。
    pub fuse_rating_ma: Option<u32>,
    /// 孔位在保险丝哪一侧：`IN` / `OUT`。
    pub terminal: String,
    /// 供电方式标签：`常电 KL30` / `点火 KL15` / `ACC 附件` / `上游保险丝` / `上游电源`。
    pub mode: String,
    /// 上游来源文本：如 `BAT1.B+` / `BAT` / `F01`。
    pub source: String,
    pub box_code: String,
    pub box_name: String,
    pub slot: String,
    pub place: String,
}

/// 器件的一条接地路径（端口 → 接插件孔位 → 接地点）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DeviceGroundInfo {
    pub port: String,
    pub port_name: String,
    pub connector_code: String,
    pub pin: String,
    pub ground_id: String,
    pub ground_code: String,
    pub place: String,
    pub kind: String,
}

/// 器件电气信息汇总（全部由现有关系推导）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DeviceElectricalInfo {
    /// 是否为电源端器件（自身供电，不参与「被谁供电」推导）。
    pub is_source: bool,
    /// 电源端器件的输出保险丝（如 `F01 · 30 A`）。
    pub source_outputs: Vec<String>,
    pub supplies: Vec<DeviceSupplyInfo>,
    pub grounds: Vec<DeviceGroundInfo>,
    /// 额定电流，mA：优先取供电类孔位的最大值，没有供电孔时退回全部绑定孔最大值。
    pub current_ma: Option<u32>,
    /// 电流取值依据：`supply` = 供电孔；`pin` = 绑定孔；空 = 无数据。
    pub current_basis: String,
    /// 取到最大电流的端口 / 孔位（如 `B+ · X04.1`），并列时都列出。
    pub current_refs: Vec<String>,
    /// 最大电流孔位的配线线径（mm² × 100），并列时取第一个已填的。
    pub wire_gauge: Option<u32>,
    /// 从引脚信号名 / 规范代号识别出的通信协议（CAN FD / CAN / LIN / K-Line / FlexRay / 车载以太网 / MOST）。
    pub protocols: Vec<String>,
    /// 是否存在信号类孔位（用于前端区分「硬线信号」与「没有信号脚」）。
    pub has_signal_pins: bool,
    /// 负载型端口（`load`）是否存在：没有独立供电孔时说明由前级驱动。
    pub driven_by_peer: bool,
    /// 已绑定但缺保险丝 / 接地点的提示。
    pub notes: Vec<String>,
}

/// 推导一个器件的电气信息。
pub fn device_electrical_info(
    device: &Device,
    bindings: &[DeviceBinding],
    devices: &[Device],
    fuses: &[Fuse],
    grounds: &[GroundPoint],
    boxes: &[DistributionBox],
) -> DeviceElectricalInfo {
    let is_source = device.functional.kind.trim() == "source"
        || device.category.contains("电源")
        || device.category.contains("蓄电");
    let mut info = DeviceElectricalInfo {
        is_source,
        ..DeviceElectricalInfo::default()
    };

    if is_source {
        info.source_outputs = source_outputs(device, fuses, boxes);
    } else {
        for binding in bindings {
            if binding.fuse.trim().is_empty() {
                continue;
            }
            info.supplies
                .push(supply_info(device, binding, devices, fuses, boxes));
        }
    }

    for binding in bindings {
        let key = binding.ground.trim();
        if key.is_empty() {
            continue;
        }
        let port_name = port_name(device, &binding.port);
        let ground = find_ground(grounds, key);
        info.grounds.push(DeviceGroundInfo {
            port: binding.port.clone(),
            port_name,
            connector_code: binding.connector_code.clone(),
            pin: binding.pin.clone(),
            ground_id: ground
                .map(|item| item.id.clone())
                .unwrap_or_else(|| key.to_string()),
            ground_code: ground.map(ground_label).unwrap_or_else(|| key.to_string()),
            place: ground
                .map(|item| item.place.trim().to_string())
                .unwrap_or_default(),
            kind: ground
                .map(|item| item.kind.trim().to_string())
                .unwrap_or_default(),
        });
    }

    if device.functional.kind.trim() == "ground" {
        let ground_id = device.functional.ground_id.trim();
        let port = device
            .functional
            .ports
            .iter()
            .find(|item| item.role.trim() == "ground")
            .or_else(|| device.functional.ports.first())
            .map(|item| item.id.clone())
            .unwrap_or_else(|| "GND".to_string());
        if ground_id.is_empty() {
            if info.grounds.is_empty() {
                info.notes.push("搭铁功能尚未绑定电源页接地点（仅原理图示意）".to_string());
            }
        } else if let Some(ground) = find_ground(grounds, ground_id) {
            // 同一条接地点可能已由物理孔位推导出来，功能绑定只补缺不重复。
            if !info.grounds.iter().any(|item| item.ground_id == ground.id) {
                info.grounds.push(DeviceGroundInfo {
                    port_name: port_name(device, &port),
                    port,
                    connector_code: String::new(),
                    pin: String::new(),
                    ground_id: ground.id.clone(),
                    ground_code: ground_label(ground),
                    place: ground.place.trim().to_string(),
                    kind: ground.kind.trim().to_string(),
                });
            }
        } else {
            info.notes.push("搭铁功能绑定的接地点在电源页里不存在".to_string());
        }
    }

    derive_current(device, bindings, &mut info);
    derive_protocols(bindings, &mut info);
    info.driven_by_peer = bindings
        .iter()
        .any(|binding| port_role(device, &binding.port) == "load");
    derive_notes(device, bindings, is_source, &mut info);
    info
}

/// 把显式逻辑导线 / 上游端口连接补进电气推导：
/// - 进入供电端口的逻辑连接补一条「逻辑连接」供电路径（已有同端口物理供电路径不重复）；
/// - 进入负载端口的逻辑连接标记为「由前级驱动」；
/// - 进入接地端口的逻辑连接补一条接地路径；
/// - 电源端器件从供电端口出发的逻辑连接补进输出清单。
///
/// 物理孔位绑定仍是主来源；逻辑连接只在物理路径缺失时补位，避免同一端口出现两条重复供电。
pub fn merge_logical_links(
    device: &Device,
    links: &[DeviceLink],
    info: &mut DeviceElectricalInfo,
) {
    for link in links {
        if link.source.trim() != "logical" {
            continue;
        }
        let role = port_role(device, &link.port);
        if link.direction == "in" {
            if role == "supply" && !info.is_source {
                if !info
                    .supplies
                    .iter()
                    .any(|item| item.port == link.port)
                {
                    info.supplies.push(DeviceSupplyInfo {
                        port: link.port.clone(),
                        port_name: port_name(device, &link.port),
                        mode: "逻辑连接".to_string(),
                        source: link.target.clone(),
                        ..DeviceSupplyInfo::default()
                    });
                }
            } else if role == "load" {
                info.driven_by_peer = true;
            } else if role == "ground" {
                if !info.grounds.iter().any(|item| item.port == link.port) {
                    info.grounds.push(DeviceGroundInfo {
                        port: link.port.clone(),
                        port_name: port_name(device, &link.port),
                        ground_code: link.target.clone(),
                        kind: "逻辑连接".to_string(),
                        ..DeviceGroundInfo::default()
                    });
                }
            }
        } else if link.direction == "out" && role == "supply" && info.is_source {
            let label = format!("逻辑 {}（{}）", link.target, link.code);
            if !info
                .source_outputs
                .iter()
                .any(|item| item.contains(&link.target))
            {
                info.source_outputs.push(label);
            }
        }
    }
}

fn port_name(device: &Device, port: &str) -> String {
    device
        .functional
        .ports
        .iter()
        .find(|item| item.id == port)
        .map(|item| item.name.trim().to_string())
        .unwrap_or_default()
}

fn port_role<'a>(device: &'a Device, port: &str) -> &'a str {
    device
        .functional
        .ports
        .iter()
        .find(|item| item.id == port)
        .map(|item| item.role.trim())
        .unwrap_or("")
}

fn source_outputs(device: &Device, fuses: &[Fuse], boxes: &[DistributionBox]) -> Vec<String> {
    let mut out = Vec::new();
    for fuse in fuses {
        let direct = port_belongs_to(&fuse.upstream_port, &device.id);
        let fed = resolve_fuse_feed(fuse, boxes)
            .map(|feed| port_belongs_to(&feed.upstream_port, &device.id))
            .unwrap_or(false);
        if !direct && !fed {
            continue;
        }
        let label = match fuse.rating_ma {
            Some(ma) => format!("{} · {}", fuse_label(fuse), amp_text(ma as u64)),
            None => fuse_label(fuse),
        };
        if !out.contains(&label) {
            out.push(label);
        }
    }
    out
}

fn port_belongs_to(raw: &str, device_id: &str) -> bool {
    raw.trim()
        .split_once(':')
        .map(|(id, port)| id.trim() == device_id.trim() && !port.trim().is_empty())
        .unwrap_or(false)
}

fn supply_info(
    device: &Device,
    binding: &DeviceBinding,
    devices: &[Device],
    fuses: &[Fuse],
    boxes: &[DistributionBox],
) -> DeviceSupplyInfo {
    let mut out = DeviceSupplyInfo {
        port: binding.port.clone(),
        port_name: port_name(device, &binding.port),
        connector_code: binding.connector_code.clone(),
        pin: binding.pin.clone(),
        fuse_id: binding.fuse.clone(),
        fuse_code: binding.fuse.clone(),
        terminal: {
            let value = Pin::normalize_fuse_terminal(&binding.fuse_terminal);
            if value.is_empty() {
                "OUT".to_string()
            } else {
                value
            }
        },
        mode: "上游未指定".to_string(),
        ..DeviceSupplyInfo::default()
    };
    let Some(fuse) = find_fuse(fuses, &binding.fuse) else {
        out.mode = "保险丝未找到".to_string();
        return out;
    };
    out.fuse_id = fuse.id.clone();
    out.fuse_code = fuse_label(fuse);
    out.fuse_rating_ma = fuse.rating_ma;
    out.place = fuse.place.trim().to_string();

    let feed = resolve_fuse_feed(fuse, boxes);
    let upstream = feed
        .as_ref()
        .map(|item| item.upstream.trim())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| fuse.upstream.trim())
        .to_string();
    let upstream = if upstream.is_empty() {
        feed.as_ref()
            .map(|item| item.code.trim().to_string())
            .unwrap_or_default()
    } else {
        upstream
    };
    let upstream_port = feed
        .as_ref()
        .map(|item| item.upstream_port.trim())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| fuse.upstream_port.trim())
        .to_string();

    if let Some(found_box) = boxes.iter().find(|item| item.id == fuse.box_id.trim()) {
        out.box_code = if found_box.code.trim().is_empty() {
            found_box.id.clone()
        } else {
            found_box.code.trim().to_string()
        };
        out.box_name = found_box.name.trim().to_string();
        if out.place.is_empty() {
            out.place = out.box_name.clone();
        }
    }
    out.slot = fuse.slot.trim().to_string();
    out.source = source_label(&upstream_port, &upstream, devices, fuses);
    out.mode = mode_label(&upstream, fuses);
    out
}

fn source_label(port_ref: &str, upstream: &str, devices: &[Device], fuses: &[Fuse]) -> String {
    if let Some((device_id, port)) = port_ref.trim().split_once(':') {
        let device_id = device_id.trim();
        let port = port.trim();
        if !device_id.is_empty() && !port.is_empty() {
            return match devices.iter().find(|item| item.id == device_id) {
                Some(device) if !device.tag.trim().is_empty() => {
                    format!("{}.{}", device.tag.trim(), port)
                }
                Some(device) => format!("{}.{}", device.id, port),
                None => port_ref.trim().to_string(),
            };
        }
    }
    let raw = upstream.trim();
    if raw.is_empty() {
        return "未指定".to_string();
    }
    if let Some(fuse) = find_fuse(fuses, raw) {
        return fuse_label(fuse);
    }
    raw.to_string()
}

fn mode_label(upstream: &str, fuses: &[Fuse]) -> String {
    let raw = upstream.trim();
    if raw.is_empty() {
        return "上游未指定".to_string();
    }
    match raw.to_ascii_uppercase().as_str() {
        "BAT" => "常电 KL30".to_string(),
        "IG" => "点火 KL15".to_string(),
        "ACC" => "ACC 附件".to_string(),
        _ => {
            if find_fuse(fuses, raw).is_some() {
                "上游保险丝".to_string()
            } else {
                "上游电源".to_string()
            }
        }
    }
}

fn derive_current(device: &Device, bindings: &[DeviceBinding], info: &mut DeviceElectricalInfo) {
    let supply_like: Vec<&DeviceBinding> = bindings
        .iter()
        .filter(|binding| {
            !binding.fuse.trim().is_empty()
                || binding.pin_kind.trim() == "电源"
                || port_role(device, &binding.port) == "supply"
        })
        .collect();
    let mut scope: Vec<&DeviceBinding> = supply_like
        .iter()
        .copied()
        .filter(|binding| binding.current_ma.is_some())
        .collect();
    let mut basis = "supply";
    if scope.is_empty() {
        scope = bindings
            .iter()
            .filter(|binding| binding.current_ma.is_some())
            .collect();
        basis = "pin";
    }
    let Some(max) = scope.iter().filter_map(|binding| binding.current_ma).max() else {
        return;
    };
    info.current_ma = Some(max);
    info.current_basis = basis.to_string();
    let mut refs = Vec::new();
    let mut gauge = None;
    for binding in scope {
        if binding.current_ma != Some(max) {
            continue;
        }
        let label = format!(
            "{} · {}.{}",
            binding.port, binding.connector_code, binding.pin
        );
        if !refs.contains(&label) {
            refs.push(label);
        }
        if gauge.is_none() {
            gauge = binding.wire_gauge;
        }
    }
    info.current_refs = refs;
    info.wire_gauge = gauge;
}

fn derive_protocols(bindings: &[DeviceBinding], info: &mut DeviceElectricalInfo) {
    let mut found = BTreeSet::new();
    for binding in bindings {
        if binding.pin_kind.trim() == "信号" {
            info.has_signal_pins = true;
        }
        for raw in [binding.signal.as_str(), binding.code.as_str()] {
            for protocol in detect_protocols(raw) {
                found.insert(protocol);
            }
        }
    }
    const ORDER: [&str; 7] = [
        "CAN FD",
        "CAN",
        "LIN",
        "K-Line",
        "FlexRay",
        "车载以太网",
        "MOST",
    ];
    info.protocols = ORDER
        .into_iter()
        .filter(|name| found.contains(*name))
        .map(str::to_string)
        .collect();
}

/// 从信号名 / 规范代号的词元里识别常见车载通信协议。
///
/// 只认完整词元（`CAN_H` → `CAN` + `H`、`CANFD`、`LIN1`、`K_LINE`），
/// 不在 `CANARY` 这类普通单词里误报。
pub fn detect_protocols(raw: &str) -> Vec<String> {
    let text = raw.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let tokens: Vec<String> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|item| !item.is_empty())
        .map(|item| item.to_ascii_uppercase())
        .collect();
    let mut out = Vec::new();
    let mut add = |name: &str| {
        if !out.iter().any(|item| item == name) {
            out.push(name.to_string());
        }
    };
    for (index, token) in tokens.iter().enumerate() {
        let next = tokens.get(index + 1).map(String::as_str);
        if token == "CANFD" || (token == "CAN" && next == Some("FD")) {
            add("CAN FD");
            continue;
        }
        if token == "CAN" || (token.starts_with("CAN") && digits_after(token, "CAN")) {
            add("CAN");
        } else if token == "LIN" || (token.starts_with("LIN") && digits_after(token, "LIN")) {
            add("LIN");
        } else if token == "KLINE" || token == "KLIN" || (token == "K" && next == Some("LINE")) {
            add("K-Line");
        } else if token == "FLEXRAY" {
            add("FlexRay");
        } else if token == "ETH" || token == "ETHERNET" {
            add("车载以太网");
        } else if token == "MOST" {
            add("MOST");
        }
    }
    out
}

fn digits_after(token: &str, prefix: &str) -> bool {
    let rest = &token[prefix.len()..];
    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
}

fn derive_notes(
    device: &Device,
    bindings: &[DeviceBinding],
    is_source: bool,
    info: &mut DeviceElectricalInfo,
) {
    let mut notes = Vec::new();
    for binding in bindings {
        let role = port_role(device, &binding.port);
        let place = format!("{}.{}", binding.connector_code, binding.pin);
        if role == "ground"
            && binding.ground.trim().is_empty()
            && binding.pin_kind.trim() == "接地"
            && !notes
                .iter()
                .any(|item: &String| item.contains(&binding.port))
        {
            notes.push(format!(
                "接地端口 {} 已绑定 {place}，但孔位未指定接地点",
                binding.port
            ));
        }
        if role == "supply"
            && binding.fuse.trim().is_empty()
            && !is_source
            && !notes
                .iter()
                .any(|item: &String| item.contains(&binding.port))
        {
            notes.push(format!(
                "供电端口 {} 已绑定 {place}，但孔位未指定保险丝",
                binding.port
            ));
        }
    }
    info.notes = notes;
}

#[cfg(test)]
#[path = "device_info_tests.rs"]
mod tests;
