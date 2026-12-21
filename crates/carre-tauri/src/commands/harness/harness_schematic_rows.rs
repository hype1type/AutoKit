//! 回路图的传输结构（线维图，§22）。
//!
//! 单独成文件而不是塞进 `harness_rows.rs`：那个文件贴着 800 行上限，而这一块
//! 自己还会长（元数据、并接点分支、结构化问题）。
//!
//! **全是只读的**：这里没有任何 `into_*`（写回）的函数。图上不存任何东西，
//! 改图只能改导线表 / 孔位表（`docs/harness-model.md` §8 第 6 条）。

use serde::{Deserialize, Serialize};

use carre_core::harness;

/// 图上的一侧孔。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchematicPinRow {
    pub no: String,
    pub signal: String,
    pub desc: String,
    /// 信号 / 电源 / 接地。
    pub kind: String,
    /// 孔位表要求的线径（`mm² × 100`）；`null` = 没要求。
    pub wire_req: Option<u32>,
}

impl SchematicPinRow {
    pub(super) fn of(pin: &harness::SchematicPin) -> Self {
        Self {
            no: pin.no.clone(),
            signal: pin.signal.clone(),
            desc: pin.desc.clone(),
            kind: pin.kind.clone(),
            wire_req: pin.wire_req,
        }
    }
}

/// 图上的一根线。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchematicWireRow {
    pub id: String,
    pub no: String,
    /// 线径 `mm² × 100`；`null` = 没填（界面画 `?`，不是 0）。
    pub size: Option<u32>,
    pub color: String,
    pub color2: String,
    /// 线组组号（`P1`），空 = 不在任何组里。
    pub group: String,
    pub length_mm: Option<u32>,
    pub length_src: String,
    pub remark: String,
    pub group_name: String,
    pub group_kind: String,
    pub group_pitch_mm: Option<u32>,
    pub group_shield: String,
}

/// 并接点的一个分支。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchematicSpliceBranchRow {
    pub connector: String,
    pub code: String,
    pub pin: String,
    pub wire: String,
    pub wire_id: String,
}

/// 图上对端的那个圆点（并接点，§23）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchematicSpliceRow {
    pub id: String,
    /// 图上标的字（`466`）。
    pub label: String,
    /// 这个并接点一共挂了几根线（图上标「还有 N 路」）。
    pub wires: usize,
    pub branches: Vec<SchematicSpliceBranchRow>,
}

/// 一行 = 一个连了线的孔。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchematicRow {
    pub near: SchematicPinRow,
    pub far: SchematicPinRow,
    pub far_connector: String,
    pub far_code: String,
    pub wire: SchematicWireRow,
    /// 本端是导线起点（箭头朝外）。
    pub outward: bool,
    /// 对端是并接点时非空；此时 `far` 与 `far_connector` 都是空的。
    pub far_node: Option<SchematicSpliceRow>,
}

/// 结构化校核问题。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchematicIssueRow {
    pub id: String,
    /// `error` / `warn`。
    pub severity: String,
    /// `wire` / `pin` / `connector`。
    pub target_kind: String,
    pub target: String,
    pub title: String,
    pub detail: String,
}

/// 接插件清单里的一行（左上角的选择器）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorOutlineRow {
    pub id: String,
    pub code: String,
    pub name: String,
    pub model: String,
    pub role: String,
    pub cavities: u32,
    pub used: usize,
    /// 连了线的孔数。**和 `used` 差出来的就是数据缺的线**。
    pub wired: usize,
    pub spare: usize,
    pub empty: usize,
    pub dangling: usize,
    pub issues: usize,
}

impl ConnectorOutlineRow {
    pub(super) fn of(row: &harness::ConnectorOutline) -> Self {
        Self {
            id: row.id.clone(),
            code: row.code.clone(),
            name: row.name.clone(),
            model: row.model.clone(),
            role: row.role.clone(),
            cavities: row.cavities,
            used: row.used,
            wired: row.wired,
            spare: row.spare,
            empty: row.empty,
            dangling: row.dangling,
            issues: row.issues,
        }
    }
}

/// 一张回路图 + 接插件清单（切接插件时清单不用再取一次）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchematicDocRow {
    pub connector: String,
    pub code: String,
    pub name: String,
    pub model: String,
    pub role: String,
    /// 挂载器件显示名（`A1 组合仪表`）；未挂载为空。
    pub device: String,
    /// 配对件（同线束内是编号，跨线束保留原引用）。
    pub mate: String,
    pub cavities: u32,
    pub rows: Vec<SchematicRow>,
    /// 预留孔（图上画虚线标「备用」）。
    pub spare: Vec<SchematicPinRow>,
    /// 空置孔（要装盲堵，图上不画）。
    pub empty: Vec<SchematicPinRow>,
    /// 已用但没接线：图上画不出来，只能列出来。
    pub dangling: Vec<SchematicPinRow>,
    pub notes: Vec<String>,
    pub issues: Vec<SchematicIssueRow>,
    pub outline: Vec<ConnectorOutlineRow>,
}

impl SchematicDocRow {
    pub(super) fn of(
        doc: &harness::SchematicDoc,
        outline: Vec<ConnectorOutlineRow>,
        devices: &[harness::Device],
    ) -> Self {
        Self {
            connector: doc.connector.clone(),
            code: doc.code.clone(),
            name: doc.name.clone(),
            model: doc.model.clone(),
            role: doc.role.clone(),
            device: device_label(devices, &doc.device_id),
            mate: doc.mate.clone(),
            cavities: doc.cavities,
            rows: doc
                .rows
                .iter()
                .map(|row| SchematicRow {
                    near: SchematicPinRow::of(&row.near),
                    far: SchematicPinRow::of(&row.far),
                    far_connector: row.far_connector.clone(),
                    far_code: row.far_code.clone(),
                    wire: SchematicWireRow {
                        id: row.wire.id.clone(),
                        no: row.wire.no.clone(),
                        size: row.wire.size,
                        color: row.wire.color.clone(),
                        color2: row.wire.color2.clone(),
                        group: row.wire.group.clone(),
                        length_mm: row.wire.length_mm,
                        length_src: row.wire.length_src.clone(),
                        remark: row.wire.remark.clone(),
                        group_name: row.wire.group_name.clone(),
                        group_kind: row.wire.group_kind.clone(),
                        group_pitch_mm: row.wire.group_pitch_mm,
                        group_shield: row.wire.group_shield.clone(),
                    },
                    outward: row.outward,
                    far_node: row.far_node.as_ref().map(|node| SchematicSpliceRow {
                        id: node.id.clone(),
                        label: node.label.clone(),
                        wires: node.wires,
                        branches: node
                            .branches
                            .iter()
                            .map(|branch| SchematicSpliceBranchRow {
                                connector: branch.connector.clone(),
                                code: branch.code.clone(),
                                pin: branch.pin.clone(),
                                wire: branch.wire.clone(),
                                wire_id: branch.wire_id.clone(),
                            })
                            .collect(),
                    }),
                })
                .collect(),
            spare: doc.spare.iter().map(SchematicPinRow::of).collect(),
            empty: doc.empty.iter().map(SchematicPinRow::of).collect(),
            dangling: doc.dangling.iter().map(SchematicPinRow::of).collect(),
            notes: doc.notes.clone(),
            issues: doc
                .issues
                .iter()
                .map(|issue| SchematicIssueRow {
                    id: issue.id.clone(),
                    severity: issue.severity.clone(),
                    target_kind: issue.target_kind.clone(),
                    target: issue.target.clone(),
                    title: issue.title.clone(),
                    detail: issue.detail.clone(),
                })
                .collect(),
            outline,
        }
    }
}

/// 器件 id 换成图纸上认得的显示名：`位号 名称`；找不到就退回 id。
fn device_label(devices: &[harness::Device], id: &str) -> String {
    let id = id.trim();
    if id.is_empty() {
        return String::new();
    }
    match devices.iter().find(|device| device.id == id) {
        Some(device) => {
            let parts: Vec<&str> = [device.tag.trim(), device.name.trim()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect();
            if parts.is_empty() {
                device.id.clone()
            } else {
                parts.join(" ")
            }
        }
        None => id.to_string(),
    }
}
