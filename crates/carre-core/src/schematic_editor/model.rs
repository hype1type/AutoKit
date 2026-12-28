//! 原理图绘制模式的结构化图纸模型。
//!
//! 图纸不是一张 SVG 字符串：节点、引脚映射、导线、连接点、网络标签和回写绑定
//! 都保存为可计算的数据。这样同一份图纸既能在画布上编辑，也能推导网络并回写到
//! 现有器件 / 显式逻辑导线体系。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const PAPER_A3_LANDSCAPE: &str = "A3-landscape";
pub const PAPER_A3_PORTRAIT: &str = "A3-portrait";

pub fn paper_size(paper: &str) -> (f64, f64) {
    if paper == PAPER_A3_PORTRAIT {
        (297.0, 420.0)
    } else {
        (420.0, 297.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TitleBlock {
    pub title: String,
    pub number: String,
    pub version: String,
    pub designer: String,
    pub checker: String,
    pub approver: String,
    pub date: String,
}

impl TitleBlock {
    pub fn normalize(&mut self) {
        self.title = self.title.trim().to_string();
        self.number = self.number.trim().to_string();
        self.version = self.version.trim().to_string();
        self.designer = self.designer.trim().to_string();
        self.checker = self.checker.trim().to_string();
        self.approver = self.approver.trim().to_string();
        self.date = self.date.trim().to_string();
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SchematicNode {
    pub id: String,
    pub symbol_id: String,
    /// 语义类型：`battery` / `fuse` / `switch` / `lamp` …；`ground` 是搭铁符号。
    pub kind: String,
    #[serde(rename = "ref")]
    pub ref_name: String,
    pub name: String,
    pub model: String,
    pub remark: String,
    pub x: f64,
    pub y: f64,
    /// 0 / 90 / 180 / 270，顺时针。
    pub rotation: i32,
    pub mirror: bool,
    /// 符号引脚顺序（用于几何定位与校验）。
    pub pins: Vec<String>,
    /// 图纸引脚 → 器件功能端口代号；搭铁符号可留空。
    pub pin_bindings: BTreeMap<String, String>,
}

impl SchematicNode {
    pub fn is_ground(&self) -> bool {
        self.kind.eq_ignore_ascii_case("ground")
            || self.symbol_id.eq_ignore_ascii_case("ground")
    }

    pub fn label(&self) -> &str {
        if self.ref_name.trim().is_empty() {
            self.id.as_str()
        } else {
            self.ref_name.trim()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WireEnd {
    pub node_id: String,
    pub pin_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SchematicWire {
    pub id: String,
    pub from: WireEnd,
    pub to: WireEnd,
    /// 手工拐点（世界坐标，毫米）；空 = 自动正交走线。
    pub points: Vec<Point>,
    pub net: String,
    pub style: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SchematicJunction {
    pub id: String,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SchematicNetLabel {
    pub id: String,
    pub wire_id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SchematicAnnotation {
    pub id: String,
    pub text: String,
    pub x: f64,
    pub y: f64,
}

/// 图纸 ↔ 现有业务数据的稳定绑定。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SchematicBindings {
    /// 图纸节点 id → 器件 id（`d-0008`）。
    pub nodes: BTreeMap<String, String>,
    /// `nodeId:pinId` → 功能端口 id（`B+` / `IN`）。
    pub pins: BTreeMap<String, String>,
    /// 逻辑端点对 key → 逻辑导线 id（`lw-0003`）。
    pub wires: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SchematicPage {
    pub id: String,
    pub project_id: String,
    /// 可选：回写目标线束（项目级器件 / 逻辑导线的落点约束）。
    pub harness_id: String,
    pub name: String,
    pub paper: String,
    pub title_block: TitleBlock,
    pub nodes: Vec<SchematicNode>,
    pub wires: Vec<SchematicWire>,
    pub junctions: Vec<SchematicJunction>,
    pub net_labels: Vec<SchematicNetLabel>,
    pub annotations: Vec<SchematicAnnotation>,
    pub bindings: SchematicBindings,
    pub updated_at: String,
}

impl Default for SchematicPage {
    fn default() -> Self {
        Self {
            id: String::new(),
            project_id: String::new(),
            harness_id: String::new(),
            name: "未命名原理图".to_string(),
            paper: PAPER_A3_LANDSCAPE.to_string(),
            title_block: TitleBlock::default(),
            nodes: Vec::new(),
            wires: Vec::new(),
            junctions: Vec::new(),
            net_labels: Vec::new(),
            annotations: Vec::new(),
            bindings: SchematicBindings::default(),
            updated_at: String::new(),
        }
    }
}

impl SchematicPage {
    pub fn normalize(&mut self) {
        self.id = self.id.trim().to_string();
        self.project_id = self.project_id.trim().to_string();
        self.harness_id = self.harness_id.trim().to_string();
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            self.name = "未命名原理图".to_string();
        }
        if self.paper != PAPER_A3_PORTRAIT {
            self.paper = PAPER_A3_LANDSCAPE.to_string();
        }
        self.title_block.normalize();
        for node in &mut self.nodes {
            node.id = node.id.trim().to_string();
            node.symbol_id = node.symbol_id.trim().to_string();
            node.kind = node.kind.trim().to_string();
            node.ref_name = node.ref_name.trim().to_string();
            node.name = node.name.trim().to_string();
            node.model = node.model.trim().to_string();
            node.remark = node.remark.trim().to_string();
            node.rotation = normalize_rotation(node.rotation);
            node.pins = node
                .pins
                .drain(..)
                .map(|item| item.trim().to_string())
                .filter(|item| !item.is_empty())
                .collect();
            node.pin_bindings = std::mem::take(&mut node.pin_bindings)
                .into_iter()
                .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
                .filter(|(key, _)| !key.is_empty())
                .collect();
        }
        for wire in &mut self.wires {
            wire.id = wire.id.trim().to_string();
            wire.from.node_id = wire.from.node_id.trim().to_string();
            wire.from.pin_id = wire.from.pin_id.trim().to_string();
            wire.to.node_id = wire.to.node_id.trim().to_string();
            wire.to.pin_id = wire.to.pin_id.trim().to_string();
            wire.net = wire.net.trim().to_string();
            wire.style = wire.style.trim().to_string();
        }
        for junction in &mut self.junctions {
            junction.id = junction.id.trim().to_string();
        }
        for label in &mut self.net_labels {
            label.id = label.id.trim().to_string();
            label.wire_id = label.wire_id.trim().to_string();
            label.text = label.text.trim().to_string();
        }
        self.net_labels.retain(|label| !label.text.is_empty());
        for annotation in &mut self.annotations {
            annotation.id = annotation.id.trim().to_string();
            annotation.text = annotation.text.trim().to_string();
        }
    }
}

pub fn normalize_rotation(value: i32) -> i32 {
    let mut next = value % 360;
    if next < 0 {
        next += 360;
    }
    match next {
        45..=134 => 90,
        135..=224 => 180,
        225..=314 => 270,
        _ => 0,
    }
}

/// 图纸列表里的摘要。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SchematicPageSummary {
    pub id: String,
    pub project_id: String,
    pub harness_id: String,
    pub name: String,
    pub paper: String,
    pub updated_at: String,
    pub node_count: usize,
    pub wire_count: usize,
    /// 是否已与现有器件 / 逻辑导线建立回写绑定。
    pub bound: bool,
}

impl SchematicPageSummary {
    pub fn of(page: &SchematicPage) -> Self {
        Self {
            id: page.id.clone(),
            project_id: page.project_id.clone(),
            harness_id: page.harness_id.clone(),
            name: page.name.clone(),
            paper: page.paper.clone(),
            updated_at: page.updated_at.clone(),
            node_count: page.nodes.len(),
            wire_count: page.wires.len(),
            bound: !page.bindings.nodes.is_empty() || !page.bindings.wires.is_empty(),
        }
    }
}