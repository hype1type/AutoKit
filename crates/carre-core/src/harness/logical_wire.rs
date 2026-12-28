//! 原理图显式逻辑导线：在器件功能端口之间直接连一条线。
//!
//! 和线束里的物理导线表（接插件孔 ↔ 接插件孔）不同：这里连的是两个器件端口
//! （`deviceId + portId`），用于表达「电源 B+ → 保险丝 IN」「保险丝 OUT → 开关 1」
//! 这类原理图上的串联关系。落盘在项目 `devices.json` 的「逻辑导线」数组里，
//! 和器件一起走项目派生 / 回收，不另开文件。

use serde::{Deserialize, Serialize};

use super::Device;

/// 最多允许的逻辑导线数量（防止误操作一次塞几万条撑爆页面）。
pub const MAX_LOGICAL_WIRES: usize = 500;

/// 一条显式逻辑导线。`from_*` 是起点器件端口，`to_*` 是终点器件端口。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LogicalWire {
    /// 内部 id（`lw-0001`），保存时自动补。
    pub id: String,
    /// 显示编号（`W01`，空 = 用 id 显示）。
    pub code: String,
    pub from_device: String,
    pub from_port: String,
    pub to_device: String,
    pub to_port: String,
    pub remark: String,
}

impl LogicalWire {
    pub fn normalize(&mut self) {
        self.id = self.id.trim().to_string();
        self.code = self.code.trim().to_string();
        self.from_device = self.from_device.trim().to_string();
        self.from_port = self.from_port.trim().to_string();
        self.to_device = self.to_device.trim().to_string();
        self.to_port = self.to_port.trim().to_string();
        self.remark = self.remark.trim().to_string();
    }

    pub fn label(&self) -> String {
        if self.code.is_empty() {
            self.id.clone()
        } else {
            self.code.clone()
        }
    }
}

/// 校验逻辑导线：两端器件与端口都必须存在、不能自己连自己、不能重复连同一对端口。
///
/// 方向不参与判重：`A.30 → B.1` 和 `B.1 → A.30` 算同一对，避免画两条重叠的线。
pub fn logical_wire_problems(wires: &[LogicalWire], devices: &[Device]) -> Vec<String> {
    let mut out = Vec::new();
    let mut device_map = std::collections::BTreeMap::new();
    for device in devices {
        device_map.insert(device.id.as_str(), device);
    }
    let mut seen = std::collections::BTreeSet::new();
    for wire in wires {
        let label = if wire.label().is_empty() {
            "逻辑导线".to_string()
        } else {
            wire.label()
        };
        let mut endpoint_bad = false;
        for (side, device_id, port_id) in [
            ("起点", wire.from_device.as_str(), wire.from_port.as_str()),
            ("终点", wire.to_device.as_str(), wire.to_port.as_str()),
        ] {
            let Some(device) = device_map.get(device_id) else {
                out.push(format!("逻辑导线 {label} 的{side}器件不存在：{device_id}"));
                endpoint_bad = true;
                continue;
            };
            if port_id.is_empty()
                || !device.functional.ports.iter().any(|port| port.id == port_id)
            {
                out.push(format!(
                    "逻辑导线 {label} 的{side}端口 {} 在器件 {} 里不存在",
                    if port_id.is_empty() { "（空）" } else { port_id },
                    if device.tag.is_empty() {
                        device.id.as_str()
                    } else {
                        device.tag.as_str()
                    }
                ));
                endpoint_bad = true;
            }
        }
        if wire.from_device == wire.to_device && wire.from_port == wire.to_port {
            out.push(format!("逻辑导线 {label} 两端是同一个器件端口"));
            continue;
        }
        if endpoint_bad {
            continue;
        }
        let a = format!("{}.{}", wire.from_device, wire.from_port);
        let b = format!("{}.{}", wire.to_device, wire.to_port);
        let key = if a <= b { format!("{a}|{b}") } else { format!("{b}|{a}") };
        if !seen.insert(key) {
            out.push(format!(
                "逻辑导线 {label} 重复连接了同一对端口（{a} ↔ {b}）"
            ));
        }
    }
    out
}

/// 自动补 id：和 `next_id` 一样的口径（`lw-0001` 起，取最大号 + 1）。
pub fn next_logical_wire_id<'a>(existing: impl IntoIterator<Item = &'a str>) -> String {
    let mut max = 0usize;
    for id in existing {
        if let Some(rest) = id.strip_prefix("lw-") {
            if let Ok(number) = rest.parse::<usize>() {
                max = max.max(number);
            }
        }
    }
    format!("lw-{:04}", max + 1)
}
/// 器件页「端口连接」里的一行非物理连接：显式逻辑导线，或电源上游端口引用。
///
/// 物理孔位绑定仍然走 `DeviceBinding`（孔位表是唯一权威来源）；这里把
/// 逻辑导线、保险丝/配电盒上游端口这些「不算孔位但确实是连接」的关系单独列出，
/// 不硬塞进孔位绑定字段，界面上可以明确标注来源。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DeviceLink {
    pub port: String,
    /// `logical`（显式逻辑导线） / `upstream`（保险丝或配电盒上游端口）。
    pub source: String,
    /// `out`（本器件端口出发） / `in`（进入本器件端口）。
    pub direction: String,
    /// 逻辑导线编号，或保险丝编号 / 配电盒馈电代号。
    pub code: String,
    pub peer_device: String,
    pub peer_device_label: String,
    pub peer_port: String,
    /// 直接显示的目标：`BT1.B+` / `保险丝 F01` / `配电盒 IP-1`。
    pub target: String,
    pub remark: String,
}

fn device_display_label(devices: &[Device], id: &str) -> String {
    devices
        .iter()
        .find(|item| item.id == id)
        .map(|item| {
            if item.tag.trim().is_empty() {
                item.id.clone()
            } else {
                item.tag.trim().to_string()
            }
        })
        .unwrap_or_else(|| id.to_string())
}

/// 汇总一台器件的逻辑连接（显式逻辑导线 + 电源上游端口引用）。
pub fn device_links(
    device: &Device,
    devices: &[Device],
    wires: &[LogicalWire],
    fuses: &[super::types::Fuse],
    grounds: &[super::types::GroundPoint],
    boxes: &[super::functional::DistributionBox],
) -> Vec<DeviceLink> {
    let mut out = Vec::new();
    let id = device.id.as_str();
    for wire in wires {
        if wire.from_device == id {
            out.push(DeviceLink {
                port: wire.from_port.clone(),
                source: "logical".to_string(),
                direction: "out".to_string(),
                code: wire.label(),
                peer_device: wire.to_device.clone(),
                peer_device_label: device_display_label(devices, &wire.to_device),
                peer_port: wire.to_port.clone(),
                target: format!(
                    "{}.{}",
                    device_display_label(devices, &wire.to_device),
                    wire.to_port
                ),
                remark: wire.remark.clone(),
            });
        }
        if wire.to_device == id {
            out.push(DeviceLink {
                port: wire.to_port.clone(),
                source: "logical".to_string(),
                direction: "in".to_string(),
                code: wire.label(),
                peer_device: wire.from_device.clone(),
                peer_device_label: device_display_label(devices, &wire.from_device),
                peer_port: wire.from_port.clone(),
                target: format!(
                    "{}.{}",
                    device_display_label(devices, &wire.from_device),
                    wire.from_port
                ),
                remark: wire.remark.clone(),
            });
        }
    }
    let mut seen_upstream = std::collections::BTreeSet::new();
    if device.functional.kind.trim() == "ground" {
        let ground_id = device.functional.ground_id.trim();
        if !ground_id.is_empty() {
            if let Some(ground) = grounds.iter().find(|item| item.id == ground_id) {
                let port = device
                    .functional
                    .ports
                    .iter()
                    .find(|item| item.role.trim() == "ground")
                    .or_else(|| device.functional.ports.first())
                    .map(|item| item.id.clone())
                    .unwrap_or_else(|| "GND".to_string());
                out.push(DeviceLink {
                    port,
                    source: "ground".to_string(),
                    direction: "out".to_string(),
                    code: super::power::ground_label(ground),
                    peer_device: String::new(),
                    peer_device_label: String::new(),
                    peer_port: String::new(),
                    target: format!("接地点 {}", super::power::ground_label(ground)),
                    remark: "器件功能绑定的物理搭铁点".to_string(),
                });
            }
        }
    }
    let mut add_upstream = |raw: &str, target: String, code: String, remark: String| {
        let Some((device_id, port_id)) = super::functional::split_port_ref(raw) else {
            return;
        };
        if device_id != id {
            return;
        }
        if !seen_upstream.insert(format!("{port_id}|{target}")) {
            return;
        }
        out.push(DeviceLink {
            port: port_id.to_string(),
            source: "upstream".to_string(),
            direction: "out".to_string(),
            code,
            peer_device: String::new(),
            peer_device_label: String::new(),
            peer_port: String::new(),
            target,
            remark,
        });
    };
    for fuse in fuses {
        let fuse_code = super::power::fuse_label(fuse);
        add_upstream(
            &fuse.upstream_port,
            format!("保险丝 {fuse_code}"),
            fuse_code.clone(),
            "保险丝上游端口".to_string(),
        );
        if let Some(feed) = super::functional::resolve_fuse_feed(fuse, boxes) {
            let box_label = boxes
                .iter()
                .find(|item| item.id == fuse.box_id.trim())
                .map(|item| {
                    if item.code.trim().is_empty() {
                        item.id.clone()
                    } else {
                        item.code.trim().to_string()
                    }
                })
                .unwrap_or_else(|| fuse.box_id.clone());
            add_upstream(
                &feed.upstream_port,
                format!("配电盒 {box_label}"),
                feed.code.clone(),
                "配电盒馈电上游端口".to_string(),
            );
        }
    }
    out
}
