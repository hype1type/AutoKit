//! 编号解析：解析一批输入、筛选、导出、录入标记。
//!
//! 这一整个工具的业务都在 Rust 侧（迁移文档 §1 铁律 2）：拆行、查重、组装
//! 记录、筛选、导出文本/CSV 全走 core 的 `parser` / `report` / `tabular`。
//! 前端只拿到画卡片需要的字段。
//!
//! 与旧 gpui 版逐行为对齐：解析流程见 `parse_batch`，它就是旧版
//! `parse_all()` 的翻版（行序、查重顺序、新编号入历史的时机都一样）。

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};

use carre_core::constants::{all_fields, DEFAULT_FIELDS};
use carre_core::parser::{normalize_code, parse_code};
use carre_core::report::{build_record, build_summary, DupSource, DuplicateInfo, Kind, Record};
use carre_core::specs::attach_to;
use carre_core::tabular::MARK_COLUMN;

use crate::error::{context, invalid, CmdResult};
use crate::state::{AppState, ParseState};

/// 结果卡片的序列化形态（`Record` 没有 derive Serialize，这里是一层薄 DTO）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordRow {
    pub index: usize,
    pub code: String,
    /// `normal` / `dup` / `warn` / `error`（与 core 的 `Kind::as_str` 一致）。
    pub kind: String,
    pub title: String,
    /// 卡片上那几行 `(标签, 值)`，顺序就是界面显示顺序。
    pub rows: Vec<(String, String)>,
    /// 纯文本形态（复制 / 导出用）。
    pub plain: String,
    /// 字段名 → 值（CSV 导出与搜索用）。
    pub values: BTreeMap<String, String>,
    /// 录入状态标签（「已录入」/「未录入」…）。
    pub mark_text: String,
    pub history_marked: bool,
    pub batch_marked: bool,
}

impl From<&Record> for RecordRow {
    fn from(record: &Record) -> Self {
        Self {
            index: record.index,
            code: record.code.clone(),
            kind: record.kind.as_str().to_string(),
            title: record.title.clone(),
            rows: record.rows.clone(),
            plain: record.plain.clone(),
            values: record.values.clone(),
            mark_text: record.mark_text().to_string(),
            history_marked: record.history_marked,
            batch_marked: record.batch_marked,
        }
    }
}

/// 一次解析的整包结果。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseBatch {
    pub total: usize,
    pub success: usize,
    pub fail: usize,
    pub dup: usize,
    pub new_count: usize,
    pub summary: String,
    /// 这一批用的输出字段（前端「输出字段」面板回显）。
    pub fields: Vec<String>,
    pub records: Vec<RecordRow>,
}

fn snapshot(state: &AppState) -> ParseBatch {
    let parser = state.parser.lock().unwrap_or_else(|e| e.into_inner());
    ParseBatch {
        total: parser.total,
        success: parser.success,
        fail: parser.fail,
        dup: parser.dup,
        new_count: parser.new_count,
        summary: parser.summary.clone(),
        fields: parser.fields.clone(),
        // 标记状态由 `AppState` 在每次改标记时同步回这批记录（见 `sync_marks`），
        // 所以这里直接抄记录上的就行 —— 别在别处另算一份。
        records: parser.records.iter().map(RecordRow::from).collect(),
    }
}

/// 把输入文本拆成 `[(编号, 备注)]`。
///
/// 与旧版一致：一行一条，行首第一个空白之前是编号，后面全算备注（备注里的
/// 空格原样保留）；空行跳过。全角空格也算分隔符（中文输入法默认打全角）。
pub fn read_input_lines(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let code = normalize_code(parts.next().unwrap_or(""));
        let remark = parts.next().unwrap_or("").trim().to_string();
        out.push((code, remark));
    }
    out
}

/// 解析一批编号（旧版 `parse_all` 的翻版）。
#[tauri::command]
pub fn parse_codes(state: State<'_, AppState>, text: String) -> CmdResult<ParseBatch> {
    parse_batch(&state, &text)
}

pub fn parse_batch(state: &AppState, text: &str) -> CmdResult<ParseBatch> {
    let lines = read_input_lines(text);
    if lines.is_empty() {
        return Err(invalid("请输入至少一个编号"));
    }
    let cfg = state.cfg();
    let fields = cfg.selected_fields();
    if fields.is_empty() {
        return Err(invalid("请至少选择一个输出字段（输出字段设置）"));
    }
    let field_refs: Vec<&str> = fields.iter().map(|s| s.as_str()).collect();
    let dup_enabled = cfg.enable_dup_check;
    let catalog = state.catalog();
    let book = state.specs();

    let mut success = 0usize;
    let mut fail = 0usize;
    let mut dup_count = 0usize;
    let mut new_codes: Vec<String> = Vec::new();
    let mut new_seen: BTreeSet<String> = BTreeSet::new();
    let mut batch_seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut records: Vec<Record> = Vec::new();

    for (idx, (code, remark)) in lines.iter().enumerate() {
        let mut parsed = parse_code(code, Some(&catalog));
        attach_to(&mut parsed, &book);

        let occurrences = *batch_seen.get(code).unwrap_or(&0);
        batch_seen.insert(code.clone(), occurrences + 1);

        let dup = duplicate_of(state, code, parsed.is_error(), occurrences, dup_enabled);

        let mut record = build_record(
            idx + 1,
            code,
            remark,
            &parsed,
            &dup,
            &field_refs,
            dup_enabled,
        );
        record.history_marked = state.marks().is_marked(code);

        if record.kind == Kind::Error {
            fail += 1;
        } else {
            success += 1;
        }
        if dup.is_dup() {
            dup_count += 1;
        } else if record.kind != Kind::Error && !new_seen.contains(code) {
            new_seen.insert(code.clone());
            new_codes.push(code.clone());
        }
        records.push(record);
    }

    let summary = build_summary(lines.len(), success, fail, dup_count, new_codes.len());
    let new_count = new_codes.len();

    // 本批「第一次出现」的编号写进历史库（旧版 `auto_add_new_codes`）
    if cfg.auto_add_history && !new_codes.is_empty() {
        let mut history = state.history();
        for code in &new_codes {
            history.add(code, None);
        }
        if let Err(err) = history.save() {
            crate::log_warn!("历史库保存失败：{err}");
        }
    }

    // 本批标记与持久化标记同步到记录上（旧版 `sync_marks`）
    let batch = state.batch_marks();
    let marks = state.marks();
    for record in &mut records {
        record.batch_marked = batch.contains(&record.code);
        record.history_marked = record.kind != Kind::Error && marks.is_marked(&record.code);
    }
    drop(marks);

    let mut slot = state.parser.lock().unwrap_or_else(|e| e.into_inner());
    *slot = ParseState {
        records,
        summary: summary.clone(),
        total: lines.len(),
        success,
        fail,
        dup: dup_count,
        new_count,
        fields: fields.clone(),
    };
    drop(slot);

    crate::log_info!(
        "解析 {} 行：成功 {}，失败 {}，重复 {}，新增 {}",
        lines.len(),
        success,
        fail,
        dup_count,
        new_count
    );

    Ok(ParseBatch {
        total: lines.len(),
        success,
        fail,
        dup: dup_count,
        new_count,
        summary,
        fields,
        records: snapshot(state).records,
    })
}

/// 这一条算不算重复：先查历史库，再看本批前面出现过没有。
///
/// 解析失败的条目不参与查重（字段都没拆出来，拿去比对只会污染结果）。
fn duplicate_of(
    state: &AppState,
    code: &str,
    parse_failed: bool,
    seen_in_batch: usize,
    enabled: bool,
) -> DuplicateInfo {
    if parse_failed || !enabled {
        return DuplicateInfo::default();
    }
    let (in_history, count, first_time) = state.history().query(code);
    if in_history {
        DuplicateInfo::new(DupSource::History, count, first_time)
    } else if seen_in_batch > 0 {
        DuplicateInfo::new(DupSource::Batch, (seen_in_batch + 1) as i64, "")
    } else {
        DuplicateInfo::default()
    }
}

/// 当前解析结果（重画界面时用，不用重新解析）。
#[tauri::command]
pub fn parser_batch(state: State<'_, AppState>) -> ParseBatch {
    snapshot(&state)
}

/// 清空解析结果（输入框由前端自己管）。
#[tauri::command]
pub fn parser_clear(state: State<'_, AppState>) {
    if let Ok(mut parser) = state.parser.lock() {
        *parser = ParseState::default();
    }
}

// ---------------------------------------------------------------------------
// 输出字段 / 查重设置
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParserConfig {
    /// 全部可选字段（顺序即界面上的顺序）。
    pub all: Vec<String>,
    /// 默认勾选的字段。
    pub defaults: Vec<String>,
    /// 当前顺序。
    pub order: Vec<String>,
    /// 当前勾选。
    pub checked: BTreeMap<String, bool>,
    /// 当前生效的输出字段（= 勾选 ∩ 顺序）。
    pub selected: Vec<String>,
    pub enable_dup_check: bool,
    pub auto_add_history: bool,
}

#[tauri::command]
pub fn parser_config(state: State<'_, AppState>) -> ParserConfig {
    let cfg = state.cfg();
    ParserConfig {
        all: all_fields().into_iter().map(|f| f.to_string()).collect(),
        defaults: DEFAULT_FIELDS.iter().map(|f| f.to_string()).collect(),
        order: cfg.field_order(),
        checked: cfg.checked_fields(),
        selected: cfg.selected_fields(),
        enable_dup_check: cfg.enable_dup_check,
        auto_add_history: cfg.auto_add_history,
    }
}

/// 存一份输出字段 / 查重设置（只碰这三项，ui 段原样保留）。
#[tauri::command]
pub fn save_parser_config(
    state: State<'_, AppState>,
    order: Vec<String>,
    checked: BTreeMap<String, bool>,
    enable_dup_check: bool,
    auto_add_history: bool,
) -> CmdResult<Vec<String>> {
    save_config_impl(&state, order, checked, enable_dup_check, auto_add_history)
}

fn save_config_impl(
    state: &AppState,
    order: Vec<String>,
    checked: BTreeMap<String, bool>,
    enable_dup_check: bool,
    auto_add_history: bool,
) -> CmdResult<Vec<String>> {
    let cfg = state.cfg();
    state
        .config
        .save(
            &order,
            &checked,
            enable_dup_check,
            auto_add_history,
            &cfg.ui,
        )
        .map_err(|e| context("保存配置失败", e))?;
    Ok(state.cfg().selected_fields())
}

// ---------------------------------------------------------------------------
// 历史库（查重依据）
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRow {
    pub code: String,
    pub count: i64,
    pub first: String,
    pub last: String,
}

#[tauri::command]
pub fn parser_history(state: State<'_, AppState>) -> Vec<HistoryRow> {
    let history = state.history();
    history
        .history
        .iter()
        .map(|(code, entry)| HistoryRow {
            code: code.clone(),
            count: entry.count,
            first: entry.first.clone(),
            last: entry.last.clone(),
        })
        .collect()
}

#[tauri::command]
pub fn remove_history(state: State<'_, AppState>, code: String) -> CmdResult<bool> {
    // 先把它挪进回收站再删：删错了能从侧栏回收站还原（旧版是直接没）
    {
        let history = state.history();
        if let Some(entry) = history.history.get(&carre_core::normalize_code(&code)) {
            let item = crate::history_trash::HistoryTrashItem {
                code: carre_core::normalize_code(&code),
                count: entry.count,
                first: entry.first.clone(),
                last: entry.last.clone(),
                at: crate::history_trash::now(),
            };
            let _ = crate::history_trash::push(item);
        }
    }
    state
        .history()
        .remove(&code)
        .map_err(|e| context("删除历史记录失败", e))
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) -> CmdResult<()> {
    {
        let history = state.history();
        for (code, entry) in history.history.iter() {
            let item = crate::history_trash::HistoryTrashItem {
                code: code.clone(),
                count: entry.count,
                first: entry.first.clone(),
                last: entry.last.clone(),
                at: crate::history_trash::now(),
            };
            let _ = crate::history_trash::push(item);
        }
    }
    state
        .history()
        .clear()
        .map_err(|e| context("清空历史库失败", e))
}

/// 历史库回收站的一行。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryTrashRow {
    pub code: String,
    pub count: i64,
    pub first: String,
    pub last: String,
    pub at: String,
}

#[tauri::command]
pub fn history_trash() -> Vec<HistoryTrashRow> {
    let mut rows: Vec<HistoryTrashRow> = crate::history_trash::load()
        .into_iter()
        .map(|item| HistoryTrashRow {
            code: item.code,
            count: item.count,
            first: item.first,
            last: item.last,
            at: item.at,
        })
        .collect();
    rows.sort_by(|a, b| b.at.cmp(&a.at));
    rows
}

/// 从回收站还原一条历史记录（连次数与首末时间一起放回去）。
#[tauri::command]
pub fn restore_history_trash(state: State<'_, AppState>, code: String) -> CmdResult<()> {
    let Some(item) = crate::history_trash::take(&code) else {
        return Err(context("回收站里没有这条历史记录", code));
    };
    let mut history = state.history();
    history.history.insert(
        item.code.clone(),
        carre_core::storage::HistoryEntry {
            count: item.count,
            first: item.first,
            last: item.last,
        },
    );
    history.save().map_err(|e| context("还原历史记录失败", e))?;
    crate::log_info!("从回收站还原历史记录：{}", item.code);
    Ok(())
}

#[tauri::command]
pub fn purge_history_trash(code: String) -> CmdResult<bool> {
    crate::history_trash::purge(&code)
}

#[tauri::command]
pub fn purge_all_history_trash() -> CmdResult<usize> {
    crate::history_trash::purge_all()
}

// ---------------------------------------------------------------------------
// 录入标记
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn marked_codes(state: State<'_, AppState>) -> Vec<String> {
    let mut codes: BTreeSet<String> = state.marks().marks.clone();
    codes.extend(state.batch_marks());
    codes.into_iter().collect()
}

#[tauri::command]
pub fn set_marked(state: State<'_, AppState>, codes: Vec<String>, marked: bool) -> CmdResult<()> {
    let label = if marked {
        "标记为已录入"
    } else {
        "取消已录入"
    };
    state
        .apply_marks(&codes, marked, label)
        .map_err(|e| context("录入标记保存失败", e))
}

#[tauri::command]
pub fn undo_marks(state: State<'_, AppState>) -> Option<String> {
    state.undo_marks()
}

#[tauri::command]
pub fn clear_marks(state: State<'_, AppState>) -> CmdResult<()> {
    state.clear_marks().map_err(|e| context("清除标记失败", e))
}

// ---- 拆出来的三块 ----
//
// 命令名不变（前端 `call(...)` 一个都没动），只是实现搬进了子模块；
// `pub use` 之后 `commands::parser::export_csv` 这类路径照旧能用。
mod board;
mod export;
mod lookup;

pub use board::*;
pub use export::*;
pub use lookup::*;

/// 测试要用的几个模块内部函数（对外不开放，只在 crate 内的测试里用）。
#[cfg(test)]
pub(crate) use export::{export_csv_impl, export_headers, filter_note};

#[cfg(test)]
#[path = "parser_tests.rs"]
mod tests;
