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