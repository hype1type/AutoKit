//! 线束相关的**传输结构**（界面 ↔ 命令层的那一层壳）。
//!
//! 全是「core 类型 ↔ 前端 camelCase」的翻译：`of` 把 core 的读出来给界面，
//! `into_*` 把界面传回来的还原成 core 的。**不含任何校验** —— 件号非空、孔数 > 0、
//! 端点必须在已用孔上，这些都在 `harness.rs` 的命令函数里挡（那里才拿得到全貌）。
//!
//! 单独一个文件只为一件事：`harness.rs` 已经压着 800 行的线，而这些结构体
//! 只增不减（每加一个分区就多一组 Row），跟业务逻辑混在一起会两头都改不动。

use serde::{Deserialize, Serialize};

use carre_core::harness::{
    Connector, Device, Harness, HarnessHead, Material, Node, Pin, PinSet, Progress, Segment, Wire,
    WireStats,
};

/// 清单里的一行。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessRow {
    pub id: String,
    pub code: String,
    pub name: String,
    pub connector_count: usize,
    pub remark: String,
}

impl HarnessRow {
    pub(super) fn of(head: &HarnessHead) -> Self {
        Self {
            id: head.id.clone(),
            code: head.code.clone(),
            name: head.name.clone(),
            connector_count: head.connector_count,
            remark: head.remark.clone(),
        }
    }
}

/// 一条孔位。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinRow {
    pub no: String,
    /// 已用 / 空置 / 预留。
    pub state: String,
    pub signal: String,
    pub desc: String,
    pub kind: String,
    pub dir: String,
    pub current_ma: Option<u32>,
    /// `mm² × 100`。
    pub wire: Option<u32>,
    pub terminal: String,
    pub remark: String,
}

impl PinRow {
    pub(super) fn of(pin: &Pin) -> Self {
        Self {
            no: pin.no.clone(),
            state: pin.state.clone(),
            signal: pin.signal.clone(),
            desc: pin.desc.clone(),
            kind: pin.kind.clone(),
            dir: pin.dir.clone(),
            current_ma: pin.current_ma,
            wire: pin.wire,
            terminal: pin.terminal.clone(),
            remark: pin.remark.clone(),
        }
    }

    pub(super) fn into_pin(self) -> Pin {
        Pin {
            no: self.no.trim().to_string(),
            state: self.state,
            signal: self.signal.trim().to_string(),
            desc: self.desc,
            kind: self.kind,
            dir: self.dir,
            current_ma: self.current_ma,
            wire: self.wire,
            terminal: self.terminal,
            remark: self.remark,
        }
    }
}

/// 一个接插件的孔位表（按配置）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinSetRow {
    pub connector: String,
    /// 配置名 → 孔位。v1 只有 `标准`。
    pub configs: std::collections::BTreeMap<String, Vec<PinRow>>,
}

impl PinSetRow {
    pub(super) fn of(set: &PinSet) -> Self {
        Self {
            connector: set.connector.clone(),
            configs: set
                .configs
                .iter()
                .map(|(name, pins)| (name.clone(), pins.iter().map(PinRow::of).collect()))
                .collect(),
        }
    }
}

/// 接插件。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorRow {
    pub id: String,
    pub code: String,
    pub device_id: String,
    pub role: String,
    pub model: String,
    pub cavities: u32,
    pub mate: String,
    pub pin_map: String,
    pub remark: String,
}

impl ConnectorRow {
    pub(super) fn of(item: &Connector) -> Self {
        Self {
            id: item.id.clone(),
            code: item.code.clone(),
            device_id: item.device_id.clone(),
            role: item.role.clone(),
            model: item.model.clone(),
            cavities: item.cavities,
            mate: item.mate.clone(),
            pin_map: item.pin_map.clone(),
            remark: item.remark.clone(),
        }
    }

    pub(super) fn into_connector(self) -> Connector {
        Connector {
            id: self.id.trim().to_string(),
            code: self.code.trim().to_string(),
            device_id: self.device_id,
            role: self.role,
            model: self.model.trim().to_string(),
            cavities: self.cavities,
            mate: self.mate,
            pin_map: self.pin_map,
            remark: self.remark,
        }
    }
}

/// 线束本体（界面打开一条线束时要的全部）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessDoc {
    pub id: String,
    pub code: String,
    pub name: String,
    pub remark: String,
    pub drawings: Vec<String>,
    pub connectors: Vec<ConnectorRow>,
    /// 各接插件的孔位表（没建过的接插件不在里面）。
    pub pins: Vec<PinSetRow>,
    pub progress: ProgressRow,
}

/// 完成度：只统计「缺什么」，不判对错（校核页 v1 不做）。
///
/// 空置与预留分开数：只有空置要装盲堵，混起来 BOM 就会多算。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressRow {
    pub connectors: usize,
    pub missing_pins: usize,
    pub pins_without_signal: usize,
    pub blank_pins: usize,
    pub reserved_pins: usize,
}

impl ProgressRow {
    pub(super) fn of(value: &Progress) -> Self {
        Self {
            connectors: value.connectors,
            missing_pins: value.missing_pins,
            pins_without_signal: value.pins_without_signal,
            blank_pins: value.blank_pins,
            reserved_pins: value.reserved_pins,
        }
    }
}

/// 器件。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRow {
    pub id: String,
    pub tag: String,
    pub name: String,
    pub category: String,
    pub system_tag: String,
    pub location: String,
    pub coord: String,
    pub remark: String,
}

impl DeviceRow {
    pub(super) fn of(device: &Device) -> Self {
        Self {
            id: device.id.clone(),
            tag: device.tag.clone(),
            name: device.name.clone(),
            category: device.category.clone(),
            system_tag: device.system_tag.clone(),
            location: device.location.clone(),
            coord: device.coord.clone(),
            remark: device.remark.clone(),
        }
    }

    pub(super) fn into_device(self) -> Device {
        Device {
            id: self.id.trim().to_string(),
            tag: self.tag.trim().to_string(),
            name: self.name.trim().to_string(),
            category: self.category,
            system_tag: self.system_tag,
            location: self.location,
            coord: self.coord,
            remark: self.remark,
        }
    }
}

/// 一根导线。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireRow {
    pub id: String,
    /// 线号 `W0001`：空的由后端分配（与 id 一起）。
    pub no: String,
    pub from_connector: String,
    pub from_pin: String,
    pub to_connector: String,
    pub to_pin: String,
    /// `mm² × 100`。
    pub wire: Option<u32>,
    pub color: String,
    pub color2: String,
    pub length_mm: Option<u32>,
    /// 实测 / 计算 / 估算；有长度时不许空。
    pub length_src: String,
    pub group: String,
    pub segments: Vec<String>,
    pub remark: String,
}

impl WireRow {
    pub(super) fn of(wire: &Wire) -> Self {
        Self {
            id: wire.id.clone(),
            no: wire.no.clone(),
            from_connector: wire.from_connector.clone(),
            from_pin: wire.from_pin.clone(),
            to_connector: wire.to_connector.clone(),
            to_pin: wire.to_pin.clone(),
            wire: wire.wire,
            color: wire.color.clone(),
            color2: wire.color2.clone(),
            length_mm: wire.length_mm,
            length_src: wire.length_src.clone(),
            group: wire.group.clone(),
            segments: wire.segments.clone(),
            remark: wire.remark.clone(),
        }
    }

    pub(super) fn into_wire(self) -> Wire {
        Wire {
            id: self.id.trim().to_string(),
            no: self.no.trim().to_string(),
            from_connector: self.from_connector.trim().to_string(),
            from_pin: self.from_pin.trim().to_string(),
            to_connector: self.to_connector.trim().to_string(),
            to_pin: self.to_pin.trim().to_string(),
            wire: self.wire,
            color: self.color,
            color2: self.color2,
            length_mm: self.length_mm,
            length_src: self.length_src,
            group: self.group,
            segments: self.segments,
            remark: self.remark,
        }
    }
}

/// 一份历史快照的摘要（**不带导线内容** —— 清单只要时间，取内容另走恢复）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireHistoryRow {
    pub stamp: String,
    pub at: String,
    pub rows: usize,
}

/// 导线统计（完成度用）。只统计，不判对错。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireStatsRow {
    pub total: usize,
    pub no_wire: usize,
    pub no_length: usize,
    pub no_length_src: usize,
    pub dangling: usize,
    pub duplicate_no: usize,
}

impl WireStatsRow {
    pub(super) fn of(value: &WireStats) -> Self {
        Self {
            total: value.total,
            no_wire: value.no_wire,
            no_length: value.no_length,
            no_length_src: value.no_length_src,
            dangling: value.dangling,
            duplicate_no: value.duplicate_no,
        }
    }
}

/// 导线页要的全部：表 + 统计 + 历史清单。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireDoc {
    pub wires: Vec<WireRow>,
    pub stats: WireStatsRow,
    pub history: Vec<WireHistoryRow>,
}

/// 一行物料。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialRow {
    pub kind: String,
    pub code: String,
    pub name: String,
    pub qty: u32,
    pub unit: String,
    pub length_mm: u64,
    pub used_in: Vec<String>,
    pub remark: Vec<String>,
}

impl MaterialRow {
    pub(super) fn of(item: &Material) -> Self {
        Self {
            kind: item.kind.clone(),
            code: item.code.clone(),
            name: item.name.clone(),
            qty: item.qty,
            unit: item.unit.clone(),
            length_mm: item.length_mm,
            used_in: item.used_in.clone(),
            remark: item.remark.clone(),
        }
    }
}

/// 物料清单：**现算的，不落盘**（用量是孔位表的函数，存一份必然不同步）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BomRow {
    pub materials: Vec<MaterialRow>,
    /// 算不出来 / 算不全的地方。界面上必须显示，不许折叠。
    pub gaps: Vec<String>,
    pub wire_count: usize,
    pub wire_length_mm: u64,
    pub wire_no_length: usize,
    pub wire_no_src: usize,
}

/// 走向树的一个节点。`id` 为空表示新节点（后端分配 `n-0001`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeRow {
    pub id: String,
    /// 接插件 / 分支点 / 过孔 / 固定点。
    pub kind: String,
    /// 接插件 id（只有接插件类节点才有）。
    pub connector: String,
    pub name: String,
    pub coord: String,
}

impl NodeRow {
    pub(super) fn of(node: &Node) -> Self {
        Self {
            id: node.id.clone(),
            kind: node.kind.clone(),
            connector: node.connector.clone(),
            name: node.name.clone(),
            coord: node.coord.clone(),
        }
    }

    pub(super) fn into_node(self) -> Node {
        Node {
            id: self.id.trim().to_string(),
            kind: self.kind,
            connector: self.connector.trim().to_string(),
            name: self.name,
            coord: self.coord,
        }
    }
}

/// 走向树的一条边（分支段）。长度 mm 整数；填了就必须有来源。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentRow {
    pub id: String,
    pub from: String,
    pub to: String,
    pub length_mm: Option<u32>,
    pub length_src: String,
    pub wrap: String,
}

impl SegmentRow {
    pub(super) fn of(segment: &Segment) -> Self {
        Self {
            id: segment.id.clone(),
            from: segment.from.clone(),
            to: segment.to.clone(),
            length_mm: segment.length_mm,
            length_src: segment.length_src.clone(),
            wrap: segment.wrap.clone(),
        }
    }

    pub(super) fn into_segment(self) -> Segment {
        Segment {
            id: self.id.trim().to_string(),
            from: self.from.trim().to_string(),
            to: self.to.trim().to_string(),
            length_mm: self.length_mm,
            length_src: self.length_src,
            wrap: self.wrap,
        }
    }
}

/// 走向页要的全部：节点 + 分支段 + 问题清单。
///
/// **坐标不在里面**：布局是「树 → 坐标」的纯函数，在界面层算（§8 第 3、5 条）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeDoc {
    pub nodes: Vec<NodeRow>,
    pub segments: Vec<SegmentRow>,
    /// 能画就不会有内容；有内容时界面必须显示（画不出来就是画不出来）。
    pub problems: Vec<String>,
}

impl TreeDoc {
    pub(super) fn of(harness: &Harness) -> Self {
        Self {
            nodes: harness.nodes.iter().map(NodeRow::of).collect(),
            segments: harness.segments.iter().map(SegmentRow::of).collect(),
            problems: carre_core::harness::tree_problems(
                &harness.nodes,
                &harness.segments,
                &harness.connectors,
            ),
        }
    }
}

