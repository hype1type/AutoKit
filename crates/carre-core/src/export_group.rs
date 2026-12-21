//! 复合块的导出渲染（组 / 表格块）。
//!
//! 从 `export.rs` 拆出来的：那边顶到行数上限了，而这两块是「结构化值 → Markdown」
//! 的独立一小摊（组是字段列表，表格块是管道表），放在一起不影响任何调用方。

use serde_json::Value;

use crate::block::{as_text, BlockDef, BlockKind};
use crate::export::{cell_text, list_items};

pub(crate) fn render_group(block: &BlockDef, value: Option<&Value>) -> Option<String> {
    let map = value?.as_object()?;
    let mut lines: Vec<String> = Vec::new();
    for sub in &block.sub {
        let Some(raw) = map.get(&sub.key) else {
            continue;
        };
        if crate::block::is_empty_value(Some(raw)) {
            continue;
        }
        let text = if sub.kind == BlockKind::Attach {
            list_items(raw)
                .iter()
                .map(|path| {
                    std::path::Path::new(path)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.clone())
                })
                .collect::<Vec<_>>()
                .join("、")
        } else {
            as_text(Some(raw)).replace('\n', " ")
        };
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let unit = if sub.unit.trim().is_empty() {
            String::new()
        } else {
            format!("（{}）", sub.unit.trim())
        };
        lines.push(format!("- {}{unit}：{text}", sub.title()));
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines.join("\n"))
    }
}

/// 表格块 → 管道表。值的形状是 `{列: [{键, 表头, 单位}], 行: [{列键: 值}]}`。
pub(crate) fn render_block_table(value: Option<&Value>) -> Option<String> {
    let value = value?;
    let columns = value.get("列")?.as_array()?;
    let rows = value.get("行").and_then(Value::as_array)?;
    if columns.is_empty() {
        return None;
    }
    let mut out = String::new();
    out.push('|');
    for column in columns {
        let mut head = column
            .get("表头")
            .and_then(Value::as_str)
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                column
                    .get("键")
                    .and_then(Value::as_str)
                    .map(|s| s.to_string())
            })
            .unwrap_or_default();
        if let Some(unit) = column.get("单位").and_then(Value::as_str) {
            if !unit.trim().is_empty() {
                head = format!("{head}（{}）", unit.trim());
            }
        }
        out.push_str(&format!(" {} |", head.replace('|', "\\|")));
    }
    out.push('\n');
    out.push('|');
    for _ in columns {
        out.push_str(" --- |");
    }
    out.push('\n');
    for row in rows {
        out.push('|');
        for column in columns {
            let key = column.get("键").and_then(Value::as_str).unwrap_or("");
            out.push_str(&format!(" {} |", cell_text(row.get(key))));
        }
        out.push('\n');
    }
    Some(out)
}
