//! 回路图的传输结构（线维图，§22）。
//!
//! 单独成文件而不是塞进 `harness_rows.rs`：那个文件贴着 800 行上限，而这一块
//! 自己还会长（以后加并接点、加屏蔽层、加「跨线束的对接件画成出入口」）。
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
}

impl SchematicPinRow {
    pub(super) fn of(pin: &harness::SchematicPin) -> Self {
        Self {
            no: pin.no.clone(),
            signal: pin.signal.clone(),
            desc: pin.desc.clone(),
            kind: pin.kind.clone(),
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

/// 接插件清单里的一行（左上角的选择器）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorOutlineRow {
    pub id: String,
    pub code: String,
    pub model: String,
    pub cavities: u32,
    pub used: usize,
    /// 连了线的孔数。**和 `used` 差出来的就是数据缺的线**。
    pub wired: usize,
}

impl ConnectorOutlineRow {
    pub(super) fn of(row: &harness::ConnectorOutline) -> Self {
        Self {
            id: row.id.clone(),
            code: row.code.clone(),
            model: row.model.clone(),
            cavities: row.cavities,
            used: row.used,
            wired: row.wired,
        }
    }
}

/// 一张回路图 + 接插件清单（切接插件时清单不用再取一次）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchematicDocRow {
    pub connector: String,
    pub code: String,
    pub model: String,
    pub cavities: u32,
    pub rows: Vec<SchematicRow>,
    /// 预留孔（图上画虚线标「备用」）。
    pub spare: Vec<SchematicPinRow>,
    /// 空置孔（要装盲堵，图上不画）。
    pub empty: Vec<SchematicPinRow>,
    /// 已用但没接线：图上画不出来，只能列出来。
    pub dangling: Vec<SchematicPinRow>,
    pub notes: Vec<String>,
    pub outline: Vec<ConnectorOutlineRow>,
}

impl SchematicDocRow {
    pub(super) fn of(doc: &harness::SchematicDoc, outline: Vec<ConnectorOutlineRow>) -> Self {
        Self {
            connector: doc.connector.clone(),
            code: doc.code.clone(),
            model: doc.model.clone(),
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
                    },
                    outward: row.outward,
                    far_node: row.far_node.as_ref().map(|node| SchematicSpliceRow {
                        id: node.id.clone(),
                        label: node.label.clone(),
                        wires: node.wires,
                    }),
                })
                .collect(),
            spare: doc.spare.iter().map(SchematicPinRow::of).collect(),
            empty: doc.empty.iter().map(SchematicPinRow::of).collect(),
            dangling: doc.dangling.iter().map(SchematicPinRow::of).collect(),
            notes: doc.notes.clone(),
            outline,
        }
    }
}
