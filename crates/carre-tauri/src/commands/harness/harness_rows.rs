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
    self, Attachment, Connector, Device, DrawingProps, FixedPoint, Harness, HarnessHead, Material,
    Node, NodeKind, Pin, PinSet, Progress, Protection, RevisionEntry, Segment, Wire, WireStats,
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
    /// 规范代号（`30` / `CAN_H`）：归一键，查重与规则匹配用；空 = 没归到规则。
    pub code: String,
    pub desc: String,
    /// 描述来源：`规则` / `手动` / `沿用`，空 = 老数据。手动改过的不再自动覆盖。
    pub desc_src: String,
    pub kind: String,
    pub dir: String,
    pub current_ma: Option<u32>,
    /// `mm² × 100`。
    pub wire: Option<u32>,
    pub terminal: String,
    /// 供电来源：保险丝 id（`f-0001`），空 = 没指定。只有「电源」孔用（§21）。
    pub fuse: String,
    /// 保险丝虚拟端子：`IN` / `OUT`，空 = 老数据按 `OUT`。
    #[serde(default)]
    pub fuse_terminal: String,
    /// 接地点 id（`gp-0001`），空 = 没指定。只有「接地」孔用（§21）。
    pub ground: String,
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub device_port: String,
    pub remark: String,
}

impl PinRow {
    pub(super) fn of(pin: &Pin) -> Self {
        Self {
            no: pin.no.clone(),
            state: pin.state.clone(),
            signal: pin.signal.clone(),
            code: pin.code.clone(),
            desc: pin.desc.clone(),
            desc_src: pin.desc_src.clone(),
            kind: pin.kind.clone(),
            dir: pin.dir.clone(),
            current_ma: pin.current_ma,
            wire: pin.wire,
            terminal: pin.terminal.clone(),
            fuse: pin.fuse.clone(),
            fuse_terminal: pin.fuse_terminal.clone(),
            ground: pin.ground.clone(),
            device_id: pin.device_id.clone(),
            device_port: pin.device_port.clone(),
            remark: pin.remark.clone(),
        }
    }

    pub(super) fn into_pin(self) -> Pin {
        Pin {
            no: self.no.trim().to_string(),
            state: self.state,
            signal: self.signal.trim().to_string(),
            code: self.code.trim().to_string(),
            desc: self.desc,
            desc_src: self.desc_src.trim().to_string(),
            kind: self.kind,
            dir: self.dir,
            current_ma: self.current_ma,
            wire: self.wire,
            terminal: self.terminal,
            fuse: self.fuse.trim().to_string(),
            fuse_terminal: Pin::normalize_fuse_terminal(&self.fuse_terminal),
            ground: self.ground.trim().to_string(),
            device_id: self.device_id.trim().to_string(),
            device_port: self.device_port.trim().to_string(),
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
    pub name: String,
    pub device_id: String,
    pub role: String,
    pub model: String,
    pub cavities: u32,
    pub mate: String,
    pub pin_map: String,
    /// 画在哪几张图上（`图号/页次`）。导线从两端接插件继承，不用自己填。
    pub sheets: Vec<String>,
    pub remark: String,
    /// 图纸视角 / 孔号起始 / 锁扣（1.4）。
    #[serde(default)]
    pub view_side: String,
    #[serde(default)]
    pub pin_start: String,
    #[serde(default)]
    pub latch: String,
}

impl ConnectorRow {
    pub(super) fn of(item: &Connector) -> Self {
        Self {
            id: item.id.clone(),
            code: item.code.clone(),
            name: item.name.clone(),
            device_id: item.device_id.clone(),
            role: item.role.clone(),
            model: item.model.clone(),
            cavities: item.cavities,
            mate: item.mate.clone(),
            pin_map: item.pin_map.clone(),
            sheets: item.sheets.clone(),
            remark: item.remark.clone(),
            view_side: item.view_side.clone(),
            pin_start: item.pin_start.clone(),
            latch: item.latch.clone(),
        }
    }

    pub(super) fn into_connector(self) -> Connector {
        Connector {
            id: self.id.trim().to_string(),
            code: self.code.trim().to_string(),
            name: self.name.trim().to_string(),
            device_id: self.device_id,
            role: self.role,
            model: self.model.trim().to_string(),
            cavities: self.cavities,
            mate: self.mate,
            pin_map: self.pin_map,
            sheets: self
                .sheets
                .into_iter()
                .map(|item| item.trim().to_string())
                .filter(|item| !item.is_empty())
                .collect(),
            remark: self.remark,
            view_side: self.view_side.trim().to_string(),
            pin_start: self.pin_start.trim().to_string(),
            latch: self.latch.trim().to_string(),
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
    /// 图纸属性 / 修订记录（1.1 / 1.2）：老前端不带这两个字段时按空值读。
    #[serde(default)]
    pub drawing_props: DrawingProps,
    #[serde(default)]
    pub revisions: Vec<RevisionEntry>,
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
    #[serde(default)]
    pub functional: carre_core::harness::DeviceFunctional,
    /// 符号库引用（空 = 自动匹配）。
    #[serde(default)]
    pub symbol_id: String,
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
            functional: device.functional.clone(),
            symbol_id: device.symbol_id.clone(),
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
            functional: self.functional,
            symbol_id: self.symbol_id.trim().to_string(),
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
    /// 起点是并接点时：节点 id（`n-0007`），此时上面两项为空（§23）。
    pub from_node: String,
    pub to_connector: String,
    pub to_pin: String,
    /// 终点是并接点时的节点 id。
    pub to_node: String,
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
            from_node: wire.from_node.clone(),
            to_connector: wire.to_connector.clone(),
            to_pin: wire.to_pin.clone(),
            to_node: wire.to_node.clone(),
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
            from_node: self.from_node.trim().to_string(),
            to_connector: self.to_connector.trim().to_string(),
            to_pin: self.to_pin.trim().to_string(),
            to_node: self.to_node.trim().to_string(),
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
    /// 本束的并接点（导线端点可以从里面选，§23）。
    pub splices: Vec<SpliceRow>,
    pub stats: WireStatsRow,
    pub history: Vec<WireHistoryRow>,
}

/// 一个并接点：几根导线在这里是通的。
///
/// 只有 id 与名称：并接点在图上是个圆点，没有位置也没有孔 —— 界面上需要它的
/// 全部信息就是「叫什么」。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpliceRow {
    /// 空 = 新建的，保存时由后端分配（`n-0007`）。
    pub id: String,
    /// 图上标的字（`466`）。名称重复挡保存。
    pub name: String,
}

impl SpliceRow {
    pub(super) fn of(node: &Node) -> Self {
        Self {
            id: node.id.clone(),
            name: node.name.clone(),
        }
    }

    pub(super) fn into_node(self) -> Node {
        Node {
            id: self.id.trim().to_string(),
            kind: NodeKind::Splice.as_str().to_string(),
            connector: String::new(),
            name: self.name.trim().to_string(),
            remark: String::new(),
            coord: String::new(),
        }
    }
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
    /// 分支点等节点的备注：老数据不带这个字段，`default` 兜住。
    #[serde(default)]
    pub remark: String,
    pub coord: String,
}

impl NodeRow {
    pub(super) fn of(node: &Node) -> Self {
        Self {
            id: node.id.clone(),
            kind: node.kind.clone(),
            connector: node.connector.clone(),
            name: node.name.clone(),
            remark: node.remark.clone(),
            coord: node.coord.clone(),
        }
    }

    pub(super) fn into_node(self) -> Node {
        Node {
            id: self.id.trim().to_string(),
            kind: self.kind,
            connector: self.connector.trim().to_string(),
            name: self.name,
            remark: self.remark,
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
    /// `上` / `下` / `右`，空 = 自动。老前端不带这个字段，`default` 兜住。
    #[serde(default)]
    pub dir: String,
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
            dir: segment.dir.clone(),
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
            dir: self.dir,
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
    /// 阶段 3：固定点 / 包覆 / 手工附件。
    #[serde(default)]
    pub fixed_points: Vec<FixedPoint>,
    #[serde(default)]
    pub protections: Vec<Protection>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
}

impl TreeDoc {
    pub(super) fn of(harness: &Harness) -> Self {
        Self {
            // 并接点不在走向树上（§23）：混进去会被画成 0,0 的盒子，还会
            // 让「有几个根」算错
            nodes: harness
                .nodes
                .iter()
                .filter(|node| NodeKind::parse(&node.kind) != NodeKind::Splice)
                .map(NodeRow::of)
                .collect(),
            segments: harness.segments.iter().map(SegmentRow::of).collect(),
            problems: carre_core::harness::tree_problems(
                &harness.nodes,
                &harness.segments,
                &harness.connectors,
            ),
            fixed_points: harness.fixed_points.clone(),
            protections: harness.protections.clone(),
            attachments: harness.attachments.clone(),
        }
    }
}

/// 配对页的一行：接插件 + 配对状态 + 对方在哪儿。
///
/// 状态由后端算（`MateState`），**界面不自己推**：前端推一套、后端存一套，
/// 迟早出现「界面说已配对、导出说单向」。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MateRow {
    pub id: String,
    /// 自己的引用（`h-0002/c-0001`）：配对下拉的取值就用它。
    pub key: String,
    pub harness_id: String,
    pub harness_code: String,
    pub code: String,
    /// 接插件名称（图纸上写在编号下面）。
    pub name: String,
    pub role: String,
    pub model: String,
    pub cavities: u32,
    pub device_id: String,
    pub mate: String,
    pub pin_map: String,
    /// 未配对 / 已配对 / 单向 / 悬空（`MateState::as_str`）。
    pub state: String,
    /// 对方的编号与线束（悬空时为空）。
    pub mate_code: String,
    pub mate_harness: String,
}

impl MateRow {
    pub(super) fn of(entry: &harness::MateEntry, catalog: &harness::MateCatalog) -> Self {
        let state = catalog.state(entry);
        let other = carre_core::harness::parse_mate(&entry.mate)
            .and_then(|(harness, connector)| catalog.get(&harness, &connector));
        Self {
            id: entry.id.clone(),
            key: entry.key(),
            harness_id: entry.harness_id.clone(),
            harness_code: entry.harness_code.clone(),
            code: entry.code.clone(),
            name: entry.name.clone(),
            role: entry.role.clone(),
            model: entry.model.clone(),
            cavities: entry.cavities,
            device_id: entry.device_id.clone(),
            mate: entry.mate.clone(),
            pin_map: entry.pin_map.clone(),
            state: state.as_str().to_string(),
            mate_code: other.map(|item| item.label()).unwrap_or_default(),
            mate_harness: other
                .map(|item| item.harness_code.clone())
                .unwrap_or_default(),
        }
    }
}

/// 一个器件 + 它下面的接插件（跨线束）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceConnRow {
    pub id: String,
    pub tag: String,
    pub name: String,
    pub category: String,
    pub system_tag: String,
    pub location: String,
    pub coord: String,
    pub functional: carre_core::harness::DeviceFunctional,
    /// 符号库引用（空 = 自动匹配）。
    #[serde(default)]
    pub symbol_id: String,
    pub remark: String,
    pub connectors: Vec<MateRow>,
    /// 从各线束孔位表汇总的端口绑定：图与表共用这一份。
    #[serde(default)]
    pub bindings: Vec<DeviceBindingRow>,
    /// 逻辑连接：来自显式逻辑导线与保险丝 / 配电盒上游端口引用（不落盘，每次读取现算）。
    #[serde(default)]
    pub links: Vec<DeviceLinkRow>,
    /// 由现有绑定关系推导的电气信息（不落盘，每次读取现算）。
    #[serde(default)]
    pub electrical: carre_core::harness::DeviceElectricalInfo,
}

/// 器件端口绑定（只读汇总：来自孔位上的「器件 / 功能端口」与导线表）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceBindingRow {
    pub port: String,
    pub harness_id: String,
    pub harness_code: String,
    pub connector_id: String,
    pub connector_code: String,
    pub connector_name: String,
    pub pin: String,
    pub signal: String,
    /// 规范代号（信号规则解析后的归一键；空 = 未归类）。
    pub code: String,
    /// 孔位电气类型：电源 / 接地 / 信号。
    pub pin_kind: String,
    /// 孔位额定电流，mA。
    pub current_ma: Option<u32>,
    /// 孔位指定的保险丝 id。
    pub fuse: String,
    /// 保险丝虚拟端子：`IN` / `OUT`。
    pub fuse_terminal: String,
    /// 孔位指定的接地点 id。
    pub ground: String,
    pub wire_no: String,
    pub wire_color: String,
    pub wire_color2: String,
    pub wire_gauge: Option<u32>,
    pub peer: String,
}

impl DeviceBindingRow {
    pub(super) fn of(value: &harness::DeviceBinding) -> Self {
        Self {
            port: value.port.clone(),
            harness_id: value.harness_id.clone(),
            harness_code: value.harness_code.clone(),
            connector_id: value.connector_id.clone(),
            connector_code: value.connector_code.clone(),
            connector_name: value.connector_name.clone(),
            pin: value.pin.clone(),
            signal: value.signal.clone(),
            code: value.code.clone(),
            pin_kind: value.pin_kind.clone(),
            current_ma: value.current_ma,
            fuse: value.fuse.clone(),
            fuse_terminal: value.fuse_terminal.clone(),
            ground: value.ground.clone(),
            wire_no: value.wire_no.clone(),
            wire_color: value.wire_color.clone(),
            wire_color2: value.wire_color2.clone(),
            wire_gauge: value.wire_gauge,
            peer: value.peer.clone(),
        }
    }
}

/// 器件的一条非物理连接汇总（显式逻辑导线 / 电源上游端口）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLinkRow {
    pub port: String,
    /// `logical` / `upstream`。
    pub source: String,
    /// `out` / `in`。
    pub direction: String,
    pub code: String,
    pub peer_device: String,
    pub peer_device_label: String,
    pub peer_port: String,
    pub target: String,
    pub remark: String,
}

impl DeviceLinkRow {
    pub(super) fn of(value: &harness::DeviceLink) -> Self {
        Self {
            port: value.port.clone(),
            source: value.source.clone(),
            direction: value.direction.clone(),
            code: value.code.clone(),
            peer_device: value.peer_device.clone(),
            peer_device_label: value.peer_device_label.clone(),
            peer_port: value.peer_port.clone(),
            target: value.target.clone(),
            remark: value.remark.clone(),
        }
    }
}

/// 器件页要的全部：本项目所有器件 + 挂接的接插件（跨线束）+ 没挂器件 / 失效引用 + 问题。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceDoc {
    pub devices: Vec<DeviceConnRow>,
    pub orphans: Vec<MateRow>,
    pub problems: Vec<String>,
}

/// 全路径上的一站。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceHopRow {
    pub harness: String,
    pub connector: String,
    pub pin: String,
    pub signal: String,
    pub wire: String,
    /// 空线号 = 穿过配对件过来的（跨线束的断点）。
    pub via_mate: bool,
}

/// 全路径 + 在哪儿断的。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceDoc {
    pub hops: Vec<TraceHopRow>,
    pub notes: Vec<String>,
}

impl TraceDoc {
    pub(super) fn of(trace: &harness::Trace) -> Self {
        Self {
            hops: trace
                .hops
                .iter()
                .map(|hop| TraceHopRow {
                    harness: hop.harness.clone(),
                    connector: hop.connector.clone(),
                    pin: hop.pin.clone(),
                    signal: hop.signal.clone(),
                    wire: hop.wire.clone(),
                    via_mate: hop.via_mate(),
                })
                .collect(),
            notes: trace.notes.clone(),
        }
    }
}

/// 连接页要的全部：本束的配对表、配对问题、跨线束的器件视角。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionsDoc {
    /// 本束接插件（配对关系可改，改完随线束一起存）。
    pub mates: Vec<MateRow>,
    /// 配对填错的地方 + 读不出来的线束。
    pub problems: Vec<String>,
    /// 器件 → 它的接插件（跨线束）：回答「用电器有哪些接插件」。
    pub devices: Vec<DeviceConnRow>,
    /// 没挂器件的接插件（对接件 / 悬空端 / 挂在已删器件上的）。
    pub orphans: Vec<MateRow>,
}

/// 反查结果的一行：图纸 / 接插件 / 导线 / 器件。
///
/// `search` 是后端拼好的小写串 —— 界面只做 `contains`。在前端拼一套搜索串，
/// 就会出现「在这儿能搜到、在那儿搜不到」，而且每加一个字段要改两个地方。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexEntryRow {
    /// 图纸 / 接插件 / 导线 / 器件。
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub harness_id: String,
    pub harness_code: String,
    /// 点一行要跳到线束详情并选中它；图纸 / 器件条目为空。
    pub connector: String,
    pub sheets: Vec<String>,
    /// 装配位置 / 坐标。
    pub place: String,
    pub search: String,
}

impl IndexEntryRow {
    pub(super) fn of(entry: &harness::IndexEntry) -> Self {
        Self {
            kind: entry.kind.to_string(),
            title: entry.title.clone(),
            subtitle: entry.subtitle.clone(),
            harness_id: entry.harness_id.clone(),
            harness_code: entry.harness_code.clone(),
            connector: entry.connector.clone(),
            sheets: entry.sheets.clone(),
            place: entry.place.clone(),
            search: entry.search.clone(),
        }
    }
}

/// 一张图的汇总：图上画了谁的什么。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetStatRow {
    pub code: String,
    pub harnesses: Vec<String>,
    pub connectors: usize,
    pub wires: usize,
}

/// 反查页要的全部。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexDocRow {
    pub entries: Vec<IndexEntryRow>,
    pub sheets: Vec<SheetStatRow>,
    /// 图页标注的问题 + 读不出来的线束。
    pub problems: Vec<String>,
}

impl IndexDocRow {
    pub(super) fn of(doc: &harness::IndexDoc) -> Self {
        Self {
            entries: doc.entries.iter().map(IndexEntryRow::of).collect(),
            sheets: doc
                .sheets
                .iter()
                .map(|sheet| SheetStatRow {
                    code: sheet.code.clone(),
                    harnesses: sheet.harnesses.clone(),
                    connectors: sheet.connectors,
                    wires: sheet.wires,
                })
                .collect(),
            problems: doc.problems.clone(),
        }
    }
}

/// 一条变更影响。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImpactItemRow {
    /// 受牵连的东西：导线 / 配对件 / 走向节点 / 孔位 / 接插件 / 线束内容。
    pub kind: String,
    /// `断引用` / `一起没了`：两档必须分开显示，混在一起人分不出哪几处要收拾。
    pub level: String,
    /// 在哪儿（`HX-0101 · HX-0101.C03`）。
    pub place: String,
    pub detail: String,
}

/// 删之前「谁在用着它」。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImpactDocRow {
    pub target: String,
    pub items: Vec<ImpactItemRow>,
    /// 会留断引用的条数。
    pub broken: usize,
    /// 不留断引用、但会跟着没的条数。
    pub lost: usize,
}

impl ImpactDocRow {
    pub(super) fn of(doc: &harness::Impact) -> Self {
        let lost = doc
            .items
            .iter()
            .filter(|item| item.level == harness::ImpactLevel::Lost)
            .count();
        Self {
            target: doc.target.clone(),
            items: doc
                .items
                .iter()
                .map(|item| ImpactItemRow {
                    kind: item.kind.clone(),
                    level: item.level.as_str().to_string(),
                    place: item.place.clone(),
                    detail: item.detail.clone(),
                })
                .collect(),
            broken: doc.broken_count(),
            lost,
        }
    }
}
