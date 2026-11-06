//! 结果渲染规则。
//!
//! 卡片、极速文本模式、速查视图与 TXT / CSV 导出共用这一层：
//! 字段顺序、备注置顶、告警位置、错误分支只在这里实现一次，避免规则漂移。

use std::collections::BTreeMap;

use crate::parser::ParseResult;

pub const DUP_NONE: &str = "none";
pub const DUP_HISTORY: &str = "history";
pub const DUP_BATCH: &str = "batch";

const SEP: &str = "======================================================================";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DupSource {
    None,
    History,
    Batch,
}

impl DupSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            DupSource::None => DUP_NONE,
            DupSource::History => DUP_HISTORY,
            DupSource::Batch => DUP_BATCH,
        }
    }
}

/// 记录类型（决定卡片配色）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Normal,
    Dup,
    Warn,
    Error,
}

impl Kind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::Normal => "normal",
            Kind::Dup => "dup",
            Kind::Warn => "warn",
            Kind::Error => "error",
        }
    }
}

/// 一条编号的查重结论。
#[derive(Debug, Clone)]
pub struct DuplicateInfo {
    pub source: DupSource,
    pub count: i64,
    pub first_time: String,
}

impl Default for DuplicateInfo {
    fn default() -> Self {
        Self {
            source: DupSource::None,
            count: 0,
            first_time: String::new(),
        }
    }
}

impl DuplicateInfo {
    pub fn new(source: DupSource, count: i64, first_time: impl Into<String>) -> Self {
        Self {
            source,
            count,
            first_time: first_time.into(),
        }
    }

    pub fn is_dup(&self) -> bool {
        self.source != DupSource::None
    }

    /// 重复来源的中文描述。
    pub fn label(&self) -> String {
        match self.source {
            DupSource::History => format!("重复（历史 {} 次）", self.count),
            DupSource::Batch => format!("本批重复（第 {} 次出现）", self.count),
            DupSource::None => String::new(),
        }
    }
}

/// 录入标记的统一文案。
pub fn mark_label(batch_marked: bool, history_marked: bool) -> &'static str {
    if batch_marked {
        "本批已录入"
    } else if history_marked {
        "历史已录入"
    } else {
        "未录入"
    }
}

/// 把来自对照表的文本压成单行（导出时保持一行一字段）。
pub fn catalog_text(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 一条结果的统一表示。
#[derive(Debug, Clone)]
pub struct Record {
    pub index: usize,
    pub code: String,
    pub kind: Kind,
    pub title: String,
    pub rows: Vec<(String, String)>,
    pub plain: String,
    pub values: BTreeMap<String, String>,
    pub history_marked: bool,
    pub batch_marked: bool,
}

impl Record {
    pub fn mark_text(&self) -> &'static str {
        mark_label(self.batch_marked, self.history_marked)
    }

    pub fn value(&self, field: &str) -> String {
        self.values.get(field).cloned().unwrap_or_default()
    }

    /// 该记录是否命中筛选 / 搜索（界面层共用）。
    pub fn marked(&self) -> bool {
        self.batch_marked || self.history_marked
    }
}

/// 由查重结论推导「是否重复 / 历史次数 / 首次出现」。
pub fn dup_fields(dup: &DuplicateInfo, dup_enabled: bool) -> (String, String, String) {
    if !dup_enabled {
        return ("未启用查重".into(), "-".into(), String::new());
    }
    if dup.is_dup() {
        return ("是".into(), dup.count.to_string(), dup.first_time.clone());
    }
    ("否".into(), "0".into(), String::new())
}

/// 把若干记录拼成带分隔线的纯文本。
pub fn format_records(records: &[Record]) -> String {
    if records.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    out.push_str(SEP);
    out.push('\n');
    for r in records {
        out.push_str(&r.plain);
    }
    out
}

/// 字段名 → 给人看的标签（`目录备注` 得说明它是「对照表」里的那一列）。
///
/// 公开出来是因为「按自定义导出项拼文本」在 tauri 层也要用同一套标签，
/// 否则 CSV 表头和 TXT 正文里的叫法会对不上。
pub fn field_label(field: &str) -> String {
    if field == "目录备注" {
        "目录备注（对照表）".to_string()
    } else {
        field.to_string()
    }
}

fn label_for(field: &str) -> String {
    field_label(field)
}

/// 把一次解析整理成 Record。
pub fn build_record(
    index: usize,
    code: &str,
    remark: &str,
    parsed: &ParseResult,
    dup: &DuplicateInfo,
    fields: &[&str],
    dup_enabled: bool,
) -> Record {
    let warning = parsed.warning.clone();

    // ---- 错误记录 ----
    if let Some(err) = &parsed.error {
        let mut rows: Vec<(String, String)> = Vec::new();
        if !remark.is_empty() && fields.contains(&"备注") {
            rows.push(("备注".into(), remark.to_string()));
        }
        if !warning.is_empty() {
            rows.push(("⚠ 告警".into(), warning.clone()));
        }
        rows.push(("✗ 错误".into(), err.clone()));

        let mut plain = String::new();
        plain.push_str(&format!("【{}】编号：{}\n", index, code));
        if !remark.is_empty() && fields.contains(&"备注") {
            plain.push_str(&format!("  备注：{}\n", remark));
        }
        if !warning.is_empty() {
            plain.push_str(&format!("  ⚠ 告警：{}\n", warning));
        }
        plain.push_str(&format!("  ✗ 错误：{}\n", err));

        return Record {
            index,
            code: code.to_string(),
            kind: Kind::Error,
            title: format!("【{}】编号：{}", index, code),
            rows,
            plain,
            values: BTreeMap::new(),
            history_marked: false,
            batch_marked: false,
        };
    }

    // ---- 取值表 ----
    let mut values: BTreeMap<String, String> = parsed.fields.clone();
    values.insert("备注".into(), remark.to_string());
    let (dup_flag, dup_count, dup_first) = dup_fields(dup, dup_enabled);
    values.insert("是否重复".into(), dup_flag);
    values.insert("历史次数".into(), dup_count);
    values.insert("首次出现".into(), dup_first);

    let (kind, title) = if dup.is_dup() {
        (
            Kind::Dup,
            format!("⚠ 【{}】编号：{}  ← {}", index, code, dup.label()),
        )
    } else if !warning.is_empty() {
        (
            Kind::Warn,
            format!("⚠ 【{}】编号：{}  ← {}", index, code, warning),
        )
    } else {
        (Kind::Normal, format!("【{}】编号：{}", index, code))
    };

    // ---- 卡片内容行：备注置顶，其次告警，再按勾选顺序 ----
    let mut rows: Vec<(String, String)> = Vec::new();
    let remark_value = values.get("备注").cloned().unwrap_or_default();
    if fields.contains(&"备注") && !remark_value.is_empty() {
        rows.push(("备注".into(), remark_value.clone()));
    }
    if !warning.is_empty() {
        rows.push(("⚠ 告警".into(), warning.clone()));
    }

    let mut plain = String::new();
    plain.push_str(&title);
    plain.push('\n');
    if fields.contains(&"备注") && !remark_value.is_empty() {
        plain.push_str(&format!("  备注：{}\n", remark_value));
    }
    if !warning.is_empty() {
        plain.push_str(&format!("  ⚠ 告警：{}\n", warning));
    }

    for field in fields {
        if *field == "备注" {
            continue;
        }
        if let Some(value) = values.get(*field) {
            let label = label_for(field);
            rows.push((label.clone(), value.clone()));
            plain.push_str(&format!("  {}：{}\n", label, catalog_text(value)));
        }
    }

    Record {
        index,
        code: code.to_string(),
        kind,
        title,
        rows,
        plain,
        values,
        history_marked: false,
        batch_marked: false,
    }
}

/// 按勾选字段取出一行值（CSV 导出用）。
pub fn record_values(record: &Record, fields: &[&str]) -> Vec<String> {
    fields
        .iter()
        .map(|f| record.values.get(*f).cloned().unwrap_or_default())
        .collect()
}

/// 生成一次批量解析的汇总行。
pub fn build_summary(
    total: usize,
    success: usize,
    fail: usize,
    dup_count: usize,
    new_count: usize,
) -> String {
    format!(
        "共解析 {} 条，成功 {} 条，失败 {} 条，重复 {} 条，新增 {} 条。",
        total, success, fail, dup_count, new_count
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use crate::parser::parse_code;

    fn rec(code: &str) -> Record {
        let parsed = parse_code(code, Some(&Catalog::empty()));
        build_record(
            1,
            code,
            "",
            &parsed,
            &DuplicateInfo::default(),
            &["原始编号", "品种名称"],
            true,
        )
    }

    #[test]
    fn error_record_has_error_row() {
        let r = rec("X123");
        assert_eq!(r.kind, Kind::Error);
        assert!(r.rows.iter().any(|(k, _)| k == "✗ 错误"));
    }

    #[test]
    fn dup_beats_warn_in_kind() {
        let parsed = parse_code("Q32012T13F61", Some(&Catalog::empty()));
        let dup = DuplicateInfo::new(DupSource::History, 3, "2026-01-01 00:00:00");
        let r = build_record(1, "Q32012T13F61", "", &parsed, &dup, &["原始编号"], true);
        assert_eq!(r.kind, Kind::Dup);
        assert!(r.title.contains("重复（历史 3 次）"));
    }
}
