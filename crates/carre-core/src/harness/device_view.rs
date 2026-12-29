//! 器件页「引脚与连接」的只读聚合：把散在各线束孔位表里的绑定收成一张表。
//!
//! 绑定关系只有一份权威来源 —— 孔位上的 `器件` / `功能端口`（以及导线表里的线）。
//! 器件文档不另存一份绑定清单，否则拔掉孔位后器件页还会显示旧连接。
//! 符号映射图与绑定表都吃这里的结果，保证图和表说的是同一件事。

use std::collections::{HashMap, HashSet};

use super::{external_endpoint_label, Connector, Harness, Node, Wire};

/// 器件一个功能端口在某个接插件孔位上的绑定（只读汇总）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeviceBinding {
    /// 器件功能端口 id（继电器 `86` / 开关 `1`）。
    pub port: String,
    pub harness_id: String,
    pub harness_code: String,
    pub connector_id: String,
    pub connector_code: String,
    pub connector_name: String,
    /// 孔号。
    pub pin: String,
    /// 网络名：优先孔上的信号名，没有就退回规范代号。
    pub signal: String,
    /// 规范代号（信号规则解析后的归一键；空 = 未归类）。
    pub code: String,
    /// 孔位电气类型：电源 / 接地 / 信号。
    pub pin_kind: String,
    /// 孔位额定电流，mA。
    pub current_ma: Option<u32>,
    /// 孔位指定的保险丝 id（空 = 未指定）。
    pub fuse: String,
    /// 保险丝虚拟端子：`IN` / `OUT`（空 = 按 `OUT` 处理）。
    pub fuse_terminal: String,
    /// 孔位指定的接地点 id（空 = 未指定）。
    pub ground: String,
    /// 孔里穿过的导线（没有导线时以下四项为空）。
    pub wire_no: String,
    pub wire_color: String,
    pub wire_color2: String,
    /// 线径 `mm² × 100`。
    pub wire_gauge: Option<u32>,
    /// 对端：另一头接插件孔位，或并接点；找不到显示空串。
    pub peer: String,
}

/// 收集一个器件在全部线束里的端口绑定。
///
/// 一个端口可以出现多行（配电盒一个端口常并到多个孔位），调用方按端口分组；
/// 孔位没绑器件或没填功能端口的都不算。结果按端口、接插件、孔号排序，保证图不跳。
pub fn device_bindings(harnesses: &[Harness], device_id: &str) -> Vec<DeviceBinding> {
    let target = device_id.trim();
    if target.is_empty() {
        return Vec::new();
    }
    device_bindings_many(harnesses, &[target.to_string()])
        .remove(target)
        .unwrap_or_default()
}

/// 一次收集多台器件在全部线束里的端口绑定。
///
/// 每条线束只读一次孔位表与导线表（数据库模式下只开一次连接），再按孔位上的
/// `device_id` 分到各台器件名下。器件页一次要所有器件，逐台调
/// [`device_bindings`] 会把同样的孔位表重复读 N 遍。
pub fn device_bindings_many(
    harnesses: &[Harness],
    device_ids: &[String],
) -> HashMap<String, Vec<DeviceBinding>> {
    let targets: HashSet<&str> = device_ids
        .iter()
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .collect();
    let mut out: HashMap<String, Vec<DeviceBinding>> = HashMap::new();
    if targets.is_empty() {
        return out;
    }

    for harness in harnesses {
        let tables = harness.load_tables();
        let connectors: HashMap<&str, &Connector> = harness
            .connectors
            .iter()
            .map(|item| (item.id.as_str(), item))
            .collect();
        let nodes: HashMap<&str, &Node> = harness
            .nodes
            .iter()
            .map(|item| (item.id.as_str(), item))
            .collect();
        for connector in &harness.connectors {
            let Some(set) = tables.pins.get(&connector.id) else {
                continue;
            };
            let pins = set.pins(&set.active_config());
            for pin in pins {
                let target = pin.device_id.trim();
                let port = pin.device_port.trim();
                if port.is_empty() || !targets.contains(target) {
                    continue;
                }
                let wire = wire_of_pin(&tables.wires, &connector.id, &pin.no);
                let signal = if pin.signal.trim().is_empty() {
                    pin.code.trim().to_string()
                } else {
                    pin.signal.trim().to_string()
                };
                out.entry(target.to_string())
                    .or_default()
                    .push(DeviceBinding {
                        port: port.to_string(),
                        harness_id: harness.id.clone(),
                        harness_code: harness.code.clone(),
                        connector_id: connector.id.clone(),
                        connector_code: if connector.code.trim().is_empty() {
                            connector.id.clone()
                        } else {
                            connector.code.trim().to_string()
                        },
                        connector_name: connector.name.trim().to_string(),
                        pin: pin.no.trim().to_string(),
                        signal,
                        code: pin.code.trim().to_string(),
                        pin_kind: pin.kind.trim().to_string(),
                        current_ma: pin.current_ma,
                        fuse: pin.fuse.trim().to_string(),
                        fuse_terminal: pin.fuse_terminal.trim().to_string(),
                        ground: pin.ground.trim().to_string(),
                        wire_no: wire.map(|w| w.no.clone()).unwrap_or_default(),
                        wire_color: wire.map(|w| w.color.clone()).unwrap_or_default(),
                        wire_color2: wire.map(|w| w.color2.clone()).unwrap_or_default(),
                        wire_gauge: wire.and_then(|w| w.wire),
                        peer: wire
                            .map(|w| peer_label(w, &connector.id, &pin.no, &connectors, &nodes))
                            .unwrap_or_default(),
                    });
            }
        }
    }

    for list in out.values_mut() {
        sort_bindings(list);
    }
    out
}

fn sort_bindings(list: &mut [DeviceBinding]) {
    list.sort_by(|a, b| {
        (
            a.port.as_str(),
            a.harness_code.as_str(),
            a.connector_code.as_str(),
            a.pin.as_str(),
        )
            .cmp(&(
                b.port.as_str(),
                b.harness_code.as_str(),
                b.connector_code.as_str(),
                b.pin.as_str(),
            ))
    });
}

fn wire_of_pin<'a>(wires: &'a [Wire], connector_id: &str, pin: &str) -> Option<&'a Wire> {
    wires.iter().find(|wire| {
        (wire.from_connector == connector_id && wire.from_pin == pin)
            || (wire.to_connector == connector_id && wire.to_pin == pin)
    })
}

fn peer_label(
    wire: &Wire,
    connector_id: &str,
    pin: &str,
    connectors: &HashMap<&str, &Connector>,
    nodes: &HashMap<&str, &Node>,
) -> String {
    let (other_connector, other_pin, other_node) =
        if wire.from_connector == connector_id && wire.from_pin == pin {
            (&wire.to_connector, &wire.to_pin, &wire.to_node)
        } else {
            (&wire.from_connector, &wire.from_pin, &wire.from_node)
        };
    if !other_node.trim().is_empty() {
        let id = other_node.trim();
        if let Some(label) = external_endpoint_label(id) {
            return label;
        }
        let name = nodes
            .get(id)
            .map(|node| node.name.trim())
            .filter(|name| !name.is_empty())
            .unwrap_or(id);
        return format!("并接点 {name}");
    }
    if !other_connector.trim().is_empty() {
        let id = other_connector.trim();
        let code = connectors
            .get(id)
            .map(|item| item.code.trim())
            .filter(|code| !code.is_empty())
            .unwrap_or(id);
        let other_pin = other_pin.trim();
        return if other_pin.is_empty() {
            code.to_string()
        } else {
            format!("{code} · 孔 {other_pin}")
        };
    }
    String::new()
}

#[cfg(test)]
#[path = "device_view_tests.rs"]
mod tests;
