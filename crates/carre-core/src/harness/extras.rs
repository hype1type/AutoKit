//! 阶段 3：展开图所需的工艺 / 附件数据（3.1 段表、3.2 固定点、3.3 包覆、3.5 附件物料）。
//!
//! 全部挂在 `Harness` 上随 `meta.json` 落盘，老数据没有这些字段时按空表读，
//! 不升格式版本、不写迁移。坐标是**沿分支段起点的里程（mm）**，不是屏幕像素；
//! 布局怎么画由界面层决定（`docs/harness-drawing-standard.md` §3.4）。

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::harness::{Connector, Harness, Node, Segment, Wire};

use super::types::{number_at, text_at};

/// 固定点（3.2）：卡扣 / 扎带 / 支架 / 胶带固定点，位置是距所属分支段起点的 mm。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FixedPoint {
    pub id: String,
    pub segment_id: String,
    /// 距段起点的里程 mm；空 = 没定位置（只列出、不画在段上）。
    pub position_mm: Option<u32>,
    /// 卡扣 / 扎带 / 支架 / 胶带固定点。
    pub kind: String,
    /// 件号（可空，空时 BOM 会报缺项）。
    pub code: String,
    pub name: String,
    /// 朝向 / 固定面说明（如「朝车身」「扎在支架孔」）。
    pub orientation: String,
    pub remark: String,
}

impl FixedPoint {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "id": self.id, "分支段": self.segment_id, "位置": self.position_mm,
            "类型": self.kind, "件号": self.code, "名称": self.name,
            "朝向": self.orientation, "备注": self.remark,
        })
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let id = text_at(value, "id");
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            segment_id: text_at(value, "分支段"),
            position_mm: number_at(value, "位置").map(|n| n as u32),
            kind: text_at(value, "类型").if_empty("卡扣"),
            code: text_at(value, "件号"),
            name: text_at(value, "名称"),
            orientation: text_at(value, "朝向"),
            remark: text_at(value, "备注"),
        })
    }
}

/// 包覆 / 保护件（3.3）：胶带、波纹管、热缩管、护套、过孔护圈，起止位置是段里程 mm。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Protection {
    pub id: String,
    pub segment_id: String,
    /// 起点里程 mm；空按 0 处理（从段起点开始）。
    pub start_mm: Option<u32>,
    /// 终点里程 mm；空 = 到段终点（整段）。
    pub end_mm: Option<u32>,
    /// 胶带 / 波纹管 / 热缩管 / 护套 / 护圈。
    pub material: String,
    /// 规格：如 `PVC 19mm`、`Φ10`。
    pub spec: String,
    pub color: String,
    /// 胶带搭接率 %（只对胶带有意义，其它材料留空）。
    pub overlap_pct: Option<u32>,
    pub remark: String,
}

impl Protection {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "id": self.id, "分支段": self.segment_id, "起点": self.start_mm,
            "终点": self.end_mm, "材料": self.material, "规格": self.spec,
            "颜色": self.color, "搭接率": self.overlap_pct, "备注": self.remark,
        })
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let id = text_at(value, "id");
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            segment_id: text_at(value, "分支段"),
            start_mm: number_at(value, "起点").map(|n| n as u32),
            end_mm: number_at(value, "终点").map(|n| n as u32),
            material: text_at(value, "材料"),
            spec: text_at(value, "规格"),
            color: text_at(value, "颜色"),
            overlap_pct: number_at(value, "搭接率").map(|n| n as u32),
            remark: text_at(value, "备注"),
        })
    }
}

/// 手工附件物料（3.5）：不随孔位表自动推导的支架 / 搭铁端子 / 标签 / 护圈等。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Attachment {
    pub id: String,
    /// 支架 / 搭铁端子 / 标签 / 护圈 / 其他。
    pub kind: String,
    pub code: String,
    pub name: String,
    pub qty: u32,
    /// 个 / 件 / m 等，空按 个。
    pub unit: String,
    pub remark: String,
}

impl Attachment {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "id": self.id, "类型": self.kind, "件号": self.code,
            "名称": self.name, "数量": self.qty, "单位": self.unit, "备注": self.remark,
        })
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let id = text_at(value, "id");
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            kind: text_at(value, "类型"),
            code: text_at(value, "件号"),
            name: text_at(value, "名称"),
            qty: number_at(value, "数量").unwrap_or(1) as u32,
            unit: text_at(value, "单位").if_empty("个"),
            remark: text_at(value, "备注"),
        })
    }
}

/// 给空 id 补正式编号（`fp-0001` / `pr-0001` / `at-0001`），从现存最大值 + 1 起。
/// 和节点 id 一样只增不减：删掉末尾一条后旧引用不会指到新记录上。
pub fn assign_extra_ids(
    fixed_points: &mut [FixedPoint],
    protections: &mut [Protection],
    attachments: &mut [Attachment],
) {
    fn next_id(prefix: &str, used: &mut u32, id: &mut String) {
        if !id.trim().is_empty() {
            return;
        }
        *used += 1;
        *id = format!("{prefix}-{used:04}");
    }
    let max_num = |ids: Vec<&str>, prefix: &str| {
        ids.into_iter()
            .filter_map(|id| id.trim().strip_prefix(prefix))
            .filter_map(|rest| rest.strip_prefix('-'))
            .filter_map(|rest| rest.split('-').next())
            .filter_map(|rest| rest.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
    };
    let mut fp_used = max_num(fixed_points.iter().map(|x| x.id.as_str()).collect(), "fp");
    let mut pr_used = max_num(protections.iter().map(|x| x.id.as_str()).collect(), "pr");
    let mut at_used = max_num(attachments.iter().map(|x| x.id.as_str()).collect(), "at");
    for item in fixed_points.iter_mut() {
        next_id("fp", &mut fp_used, &mut item.id);
    }
    for item in protections.iter_mut() {
        next_id("pr", &mut pr_used, &mut item.id);
    }
    for item in attachments.iter_mut() {
        next_id("at", &mut at_used, &mut item.id);
    }
}

/// 保存前清洗：去首尾空白、补默认值、给附件数量兜底。
pub fn normalize_extras(
    fixed_points: &mut [FixedPoint],
    protections: &mut [Protection],
    attachments: &mut [Attachment],
) {
    for item in fixed_points.iter_mut() {
        item.kind = item.kind.trim().to_string();
        if item.kind.is_empty() {
            item.kind = "卡扣".to_string();
        }
        for field in [
            &mut item.code,
            &mut item.name,
            &mut item.orientation,
            &mut item.remark,
        ] {
            *field = field.trim().to_string();
        }
        item.segment_id = item.segment_id.trim().to_string();
    }
    for item in protections.iter_mut() {
        item.segment_id = item.segment_id.trim().to_string();
        item.material = item.material.trim().to_string();
        if item.material.is_empty() {
            item.material = "胶带".to_string();
        }
        for field in [&mut item.spec, &mut item.color, &mut item.remark] {
            *field = field.trim().to_string();
        }
    }
    for item in attachments.iter_mut() {
        item.kind = item.kind.trim().to_string();
        if item.kind.is_empty() {
            item.kind = "附件".to_string();
        }
        for field in [&mut item.code, &mut item.name, &mut item.remark] {
            *field = field.trim().to_string();
        }
        item.unit = item.unit.trim().to_string();
        if item.unit.is_empty() {
            item.unit = "个".to_string();
        }
        if item.qty == 0 {
            item.qty = 1;
        }
    }
}

/// 校验工艺 / 附件数据：分支段必须存在、里程不超段长、包覆起止有序。
pub fn extras_problems(
    fixed_points: &[FixedPoint],
    protections: &[Protection],
    attachments: &[Attachment],
    segments: &[Segment],
) -> Vec<String> {
    let mut problems = Vec::new();
    let seg_len = |id: &str| -> Option<Option<u32>> {
        segments
            .iter()
            .find(|seg| seg.id.trim() == id)
            .map(|seg| seg.length_mm)
    };
    for item in fixed_points {
        let label = if item.name.is_empty() {
            &item.kind
        } else {
            &item.name
        };
        match seg_len(&item.segment_id) {
            None => problems.push(format!(
                "固定点 {label} 没选分支段（或指向了不存在的段 {}）",
                item.segment_id
            )),
            Some(Some(length)) => {
                if let Some(pos) = item.position_mm {
                    if pos > length {
                        problems.push(format!(
                            "固定点 {label} 的位置 {pos} mm 超出了所属分支段的长度 {length} mm"
                        ));
                    }
                }
            }
            Some(None) => {}
        }
    }
    for item in protections {
        let label = if item.spec.is_empty() {
            item.material.clone()
        } else {
            format!("{} {}", item.material, item.spec)
        };
        match seg_len(&item.segment_id) {
            None => problems.push(format!(
                "包覆 {label} 没选分支段（或指向了不存在的段 {}）",
                item.segment_id
            )),
            Some(length) => {
                let start = item.start_mm.unwrap_or(0);
                if let (Some(end), Some(len)) = (item.end_mm, length) {
                    if end > len {
                        problems.push(format!(
                            "包覆 {label} 的终点 {end} mm 超出了所属分支段的长度 {len} mm"
                        ));
                    }
                }
                if let Some(end) = item.end_mm {
                    if start >= end {
                        problems.push(format!(
                            "包覆 {label} 的起点 {start} mm 必须小于终点 {end} mm"
                        ));
                    }
                }
                if let Some(len) = length {
                    if start > len {
                        problems.push(format!(
                            "包覆 {label} 的起点 {start} mm 超出了所属分支段的长度 {len} mm"
                        ));
                    }
                }
            }
        }
        if let Some(pct) = item.overlap_pct {
            if pct > 100 {
                problems.push(format!("包覆 {label} 的搭接率 {pct}% 不能超过 100%"));
            }
        }
    }
    for item in attachments {
        if item.code.is_empty() && item.name.is_empty() {
            problems.push(format!("附件 {} 既没有件号也没有名称", item.id));
        }
    }
    problems
}

/// 3.1 线束段表的一行（从 `segments` + `nodes` + 工艺数据派生，不落盘）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SegmentTableRow {
    pub id: String,
    pub from: String,
    pub to: String,
    pub from_label: String,
    pub to_label: String,
    pub length_mm: Option<u32>,
    pub length_src: String,
    pub wrap: String,
    /// 导线表里写了「经过分支」指向本段的导线根数（未关联的线不计）。
    pub wire_count: usize,
    pub fixed_summary: String,
    pub protection_summary: String,
}

fn node_label(nodes: &[Node], connectors: &[Connector], id: &str) -> String {
    let Some(node) = nodes.iter().find(|node| node.id == id) else {
        return id.to_string();
    };
    if !node.connector.trim().is_empty() {
        if let Some(conn) = connectors.iter().find(|item| item.id == node.connector) {
            let code = if conn.code.trim().is_empty() {
                conn.id.clone()
            } else {
                conn.code.clone()
            };
            return if conn.name.trim().is_empty() {
                code
            } else {
                format!("{code}（{}）", conn.name)
            };
        }
    }
    let name = if !node.name.trim().is_empty() {
        node.name.clone()
    } else if !node.remark.trim().is_empty() {
        node.remark.clone()
    } else {
        node.id.clone()
    };
    name
}

/// 由整束数据算段表（3.1）：每段一行，带固定点 / 包覆摘要和导线数。
pub fn segment_table(harness: &Harness, wires: &[Wire]) -> Vec<SegmentTableRow> {
    harness
        .segments
        .iter()
        .map(|seg| {
            let fixed: Vec<String> = harness
                .fixed_points
                .iter()
                .filter(|item| item.segment_id == seg.id)
                .map(|item| {
                    let name = if item.name.is_empty() {
                        &item.kind
                    } else {
                        &item.name
                    };
                    match item.position_mm {
                        Some(pos) => format!("{name}@{pos}"),
                        None => name.clone(),
                    }
                })
                .collect();
            let protections: Vec<String> = harness
                .protections
                .iter()
                .filter(|item| item.segment_id == seg.id)
                .map(|item| {
                    let range = match (item.start_mm, item.end_mm) {
                        (Some(s), Some(e)) => format!(" {s}-{e}"),
                        (None, Some(e)) => format!(" 0-{e}"),
                        (Some(s), None) => format!(" {s}-末"),
                        (None, None) => String::new(),
                    };
                    format!("{}{range}", item.material)
                })
                .collect();
            SegmentTableRow {
                id: seg.id.clone(),
                from: seg.from.clone(),
                to: seg.to.clone(),
                from_label: node_label(&harness.nodes, &harness.connectors, &seg.from),
                to_label: node_label(&harness.nodes, &harness.connectors, &seg.to),
                length_mm: seg.length_mm,
                length_src: seg.length_src.clone(),
                wrap: seg.wrap.clone(),
                wire_count: wires
                    .iter()
                    .filter(|wire| wire.segments.iter().any(|id| id == &seg.id))
                    .count(),
                fixed_summary: fixed.join("、"),
                protection_summary: protections.join("、"),
            }
        })
        .collect()
}

/// 段表 CSV（带 BOM，WPS/Excel 打开中文不乱码）。
pub fn segment_table_csv(rows: &[SegmentTableRow]) -> String {
    let esc = |value: &str| -> String {
        if value.contains([',', '"', '\r', '\n']) {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value.to_string()
        }
    };
    let mut lines =
        vec!["段号,起点,终点,长度(mm),长度来源,包扎方式,关联导线数,固定点,包覆".to_string()];
    for row in rows {
        let cells = [
            row.id.clone(),
            format!("{} {}", row.from, row.from_label),
            format!("{} {}", row.to, row.to_label),
            row.length_mm.map(|v| v.to_string()).unwrap_or_default(),
            row.length_src.clone(),
            row.wrap.clone(),
            row.wire_count.to_string(),
            row.fixed_summary.clone(),
            row.protection_summary.clone(),
        ];
        lines.push(
            cells
                .iter()
                .map(|cell| esc(cell))
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    format!("\u{feff}{}\r\n", lines.join("\r\n"))
}

/// 与 `types` 里的 `IfEmpty` 同名，但 `extras` 只需处理字符串；避免把 trait 变成公开 API。
trait IfEmpty {
    fn if_empty(self, fallback: &str) -> String;
}

impl IfEmpty for String {
    fn if_empty(self, fallback: &str) -> String {
        if self.trim().is_empty() {
            fallback.to_string()
        } else {
            self
        }
    }
}

#[cfg(test)]
#[path = "extras_tests.rs"]
mod tests;
