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
use carre_core::report::{
    build_record, build_summary, DupSource, DuplicateInfo, Kind, Record,
};
use carre_core::specs::attach_to;
use carre_core::tabular::MARK_COLUMN;

use crate::error::{CmdResult, context, invalid};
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
        .save(&order, &checked, enable_dup_check, auto_add_history, &cfg.ui)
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
    state.history().clear().map_err(|e| context("清空历史库失败", e))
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
    history
        .save()
        .map_err(|e| context("还原历史记录失败", e))?;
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
    let label = if marked { "标记为已录入" } else { "取消已录入" };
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

// ---------------------------------------------------------------------------
// 筛选 + 导出
// ---------------------------------------------------------------------------

/// 结果筛选（与旧版 `Filter` 一一对应）。
fn matches_filter(record: &Record, filter: &str) -> bool {
    match filter {
        "dup" => record.kind == Kind::Dup,
        "warn" => record.kind == Kind::Warn,
        "error" => record.kind == Kind::Error,
        "unmarked" => {
            record.kind != Kind::Error && !record.batch_marked && !record.history_marked
        }
        "marked" => record.batch_marked || record.history_marked,
        _ => true,
    }
}

/// 结果里搜：空格 = 且，中文逗号 = 或（见 [`crate::query`]）。
fn matches_search(record: &Record, keyword: &str, query: &crate::query::Query) -> bool {
    if keyword.is_empty() {
        return true;
    }
    let mut haystack = format!("{} {}", record.code, record.title);
    for value in record.values.values() {
        haystack.push(' ');
        haystack.push_str(value);
    }
    query.matches(&haystack)
}

/// 这一批里被筛出来的记录下标。
fn visible_indices(state: &AppState, filter: &str, keyword: &str) -> Vec<usize> {
    let parser = state.parser.lock().unwrap_or_else(|e| e.into_inner());
    // 解析一次，整批判定共用（几百条记录一次搜索，别每条都重新切词）
    let query = crate::query::parse(keyword);
    parser
        .records
        .iter()
        .enumerate()
        .filter(|(_, record)| matches_filter(record, filter) && matches_search(record, keyword, &query))
        .map(|(index, _)| index)
        .collect()
}

/// 只返回符合筛选的记录（前端切 chip / 搜索时调）。
#[tauri::command]
pub fn filter_records(
    state: State<'_, AppState>,
    filter: String,
    keyword: String,
) -> Vec<RecordRow> {
    filtered(&state, &filter, keyword.trim())
}

pub fn filtered(state: &AppState, filter: &str, keyword: &str) -> Vec<RecordRow> {
    let indices = visible_indices(state, filter, keyword);
    let parser = state.parser.lock().unwrap_or_else(|e| e.into_inner());
    indices
        .iter()
        .filter_map(|&index| parser.records.get(index))
        .map(RecordRow::from)
        .collect()
}

/// 结果导出成纯文本（旧版 `export_text`：卡片纯文本 + 分隔线 + 汇总）。
#[tauri::command]
pub fn export_text(state: State<'_, AppState>, filter: String, keyword: String) -> String {
    export_text_of(&state, &filter, keyword.trim())
}

/// 同上，但只输出用户勾选的项（「导出项」里配的那一份）。
///
/// `columns` 为空 = 老行为（整段卡片文本原样输出），这样不配也不会变样。
#[tauri::command]
pub fn export_text_columns(
    state: State<'_, AppState>,
    filter: String,
    keyword: String,
    columns: Vec<String>,
) -> String {
    export_text_columns_of(&state, &filter, keyword.trim(), &columns)
}

pub fn export_text_of(state: &AppState, filter: &str, keyword: &str) -> String {
    export_text_columns_of(state, filter, keyword, &[])
}

/// 按选中列拼纯文本。
///
/// 与「整段 plain」的区别：**只留勾选的字段**，但告警 / 错误这两类结论行
/// 永远保留 —— 它们是这条编号的判定结果，漏掉就不是「精简」而是「错误」了。
pub fn export_text_columns_of(
    state: &AppState,
    filter: &str,
    keyword: &str,
    columns: &[String],
) -> String {
    let indices = visible_indices(state, filter, keyword);
    let parser = state.parser.lock().unwrap_or_else(|e| e.into_inner());
    if indices.is_empty() {
        return String::new();
    }
    let any_marked = indices
        .iter()
        .filter_map(|&i| parser.records.get(i))
        .any(|r| r.batch_marked || r.history_marked);

    // 没勾就照旧：整段 plain（含备注、告警、全部字段）
    let picked: Vec<&String> = columns
        .iter()
        .filter(|column| !column.trim().is_empty())
        .collect();
    let custom = !picked.is_empty();

    let mut out = String::new();
    for &index in &indices {
        let Some(record) = parser.records.get(index) else {
            continue;
        };
        if !custom {
            out.push_str(&record.plain);
            if any_marked {
                out.push_str(&format!("  录入状态：{}\n", record.mark_text()));
            }
            continue;
        }

        out.push_str(&record.title);
        out.push('\n');
        // 结论行（⚠ 告警 / ✗ 错误）不受勾选影响
        for (label, value) in &record.rows {
            if label.starts_with('⚠') || label.starts_with('✗') {
                out.push_str(&format!("  {label}：{value}\n"));
            }
        }
        for column in &picked {
            if column.as_str() == MARK_COLUMN {
                out.push_str(&format!("  {MARK_COLUMN}：{}\n", record.mark_text()));
                continue;
            }
            let value = record.value(column.as_str());
            if value.trim().is_empty() {
                continue;
            }
            out.push_str(&format!(
                "  {}：{}\n",
                carre_core::report::field_label(column),
                carre_core::report::catalog_text(&value)
            ));
        }
    }
    out.push('\n');
    out.push_str(&summary_sep());
    out.push('\n');
    out.push_str(&parser.summary);
    if let Some(note) = filter_note(filter, keyword, indices.len(), parser.records.len()) {
        out.push_str(&note);
    }
    out.push('\n');
    out
}

/// 导出的表头：勾了就用勾的，没勾就是「输出字段 + 录入状态」（老行为）。
fn export_headers(fields: &[String], columns: &[String]) -> Vec<String> {
    let mut headers: Vec<String> = Vec::new();
    let mut seen = BTreeSet::new();
    for column in columns {
        let name = column.trim();
        if name.is_empty() || !seen.insert(name.to_string()) {
            continue;
        }
        headers.push(name.to_string());
    }
    if headers.is_empty() {
        headers.extend(fields.iter().cloned());
        headers.push(MARK_COLUMN.to_string());
    }
    headers
}

/// 一行数据：`录入状态` 是算出来的，其它都从 `values` 里取。
fn export_row(record: &Record, headers: &[String]) -> Vec<String> {
    headers
        .iter()
        .map(|header| {
            if header == MARK_COLUMN {
                record.mark_text().to_string()
            } else {
                record.value(header)
            }
        })
        .collect()
}

/// 导出 CSV（表头 = 自定义导出项；没配就是输出字段 + 录入状态）。
#[tauri::command]
pub fn export_csv(
    state: State<'_, AppState>,
    path: String,
    filter: String,
    keyword: String,
    columns: Vec<String>,
) -> CmdResult<usize> {
    export_csv_impl(&state, &path, &filter, keyword.trim(), &columns)
}

fn export_csv_impl(
    state: &AppState,
    path: &str,
    filter: &str,
    keyword: &str,
    columns: &[String],
) -> CmdResult<usize> {
    let indices = visible_indices(state, filter, keyword);
    if indices.is_empty() {
        return Err(invalid("没有可导出的结果"));
    }
    let parser = state.parser.lock().unwrap_or_else(|e| e.into_inner());
    let headers = export_headers(&parser.fields, columns);
    let mut rows: Vec<Vec<String>> = Vec::new();
    for &index in &indices {
        if let Some(record) = parser.records.get(index) {
            rows.push(export_row(record, &headers));
        }
    }
    let count = rows.len();
    carre_core::tabular::write_csv(std::path::Path::new(path), &headers, &rows)
        .map_err(|e| context("写 CSV 失败", e))?;
    crate::log_info!("导出 CSV：{count} 条 × {} 列 → {path}", headers.len());
    Ok(count)
}

/// 导出 XLSX（Excel 直接打开；表头加粗、冻结首行）。
///
/// **必须是 `async`**：几万行的 OOXML 打包 + 写盘是秒级的，同步跑会把窗口冻住
/// （导出按钮点下去一片白，用户会再点一次）。
#[tauri::command]
pub async fn export_xlsx<R: Runtime>(
    app: AppHandle<R>,
    path: String,
    filter: String,
    keyword: String,
    columns: Vec<String>,
) -> CmdResult<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        export_xlsx_impl(&state, &path, &filter, keyword.trim(), &columns)
    })
    .await
    .map_err(|e| format!("导出线程异常：{e}"))?
}

fn export_xlsx_impl(
    state: &AppState,
    path: &str,
    filter: &str,
    keyword: &str,
    columns: &[String],
) -> CmdResult<usize> {
    let indices = visible_indices(state, filter, keyword);
    if indices.is_empty() {
        return Err(invalid("没有可导出的结果"));
    }
    let parser = state.parser.lock().unwrap_or_else(|e| e.into_inner());
    let headers = export_headers(&parser.fields, columns);
    let mut rows: Vec<Vec<String>> = Vec::new();
    for &index in &indices {
        if let Some(record) = parser.records.get(index) {
            rows.push(export_row(record, &headers));
        }
    }
    let count = rows.len();
    crate::xlsx::write(std::path::Path::new(path), "解析结果", &headers, &rows)?;
    Ok(count)
}

/// 导出纯文本到文件。
#[tauri::command]
pub fn export_text_file(
    state: State<'_, AppState>,
    path: String,
    filter: String,
    keyword: String,
    columns: Vec<String>,
) -> CmdResult<usize> {
    export_text_impl(&state, &path, &filter, keyword.trim(), &columns)
}

fn export_text_impl(
    state: &AppState,
    path: &str,
    filter: &str,
    keyword: &str,
    columns: &[String],
) -> CmdResult<usize> {
    let text = export_text_columns_of(state, filter, keyword, columns);
    if text.trim().is_empty() {
        return Err(invalid("没有可导出的结果"));
    }
    std::fs::write(path, &text).map_err(|e| context(&format!("写文件 {path} 失败"), e))?;
    let count = visible_indices(state, filter, keyword).len();
    crate::log_info!("导出 TXT：{count} 条 → {path}");
    Ok(count)
}

fn summary_sep() -> String {
    "=".repeat(70)
}

// ---------------------------------------------------------------------------
// 编号速查（单条、不查重、不写历史库）
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickResult {
    pub code: String,
    /// 解析失败 / 有告警 / 正常（与 `Kind::as_str` 一致）。
    pub kind: String,
    /// 纯文本结果（旧版就是把这个写进只读框）。
    pub text: String,
    pub title: String,
    pub rows: Vec<(String, String)>,
}

/// 速查一个编号（旧版 `quick_lookup`：字段固定用 `PARSED_FIELDS`）。
#[tauri::command]
pub fn quick_lookup(state: State<'_, AppState>, code: String) -> CmdResult<QuickResult> {
    let code = code.trim().to_string();
    if code.is_empty() {
        return Err(invalid("请输入一个编号，例如：HGQ32012T13F61"));
    }
    let catalog = state.catalog();
    let book = state.specs();
    let mut parsed = parse_code(&code, Some(&catalog));
    attach_to(&mut parsed, &book);
    let fields: Vec<&str> = carre_core::constants::PARSED_FIELDS.to_vec();
    let record = build_record(
        1,
        &code,
        "",
        &parsed,
        &DuplicateInfo::default(),
        &fields,
        false,
    );
    let text = carre_core::report::format_records(std::slice::from_ref(&record)) + "\n";
    Ok(QuickResult {
        code,
        kind: record.kind.as_str().to_string(),
        text,
        title: record.title.clone(),
        rows: record.rows.clone(),
    })
}

// ---------------------------------------------------------------------------
// 导入编号清单（CSV / XLSX）
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedEntry {
    pub code: String,
    pub remark: String,
}

/// 从表格里读编号清单（`tabular::load_entries` 已经处理了表头识别与编码）。
#[tauri::command]
pub fn import_entries(path: String) -> CmdResult<Vec<ImportedEntry>> {
    let entries = carre_core::tabular::load_entries(&path)?;
    if entries.is_empty() {
        return Err(invalid("未从文件中读取到任何编号"));
    }
    crate::log_info!("导入清单：{} 条 ← {path}", entries.len());
    Ok(entries
        .into_iter()
        .map(|(code, remark)| ImportedEntry { code, remark })
        .collect())
}

// ---------------------------------------------------------------------------
// 挂图进度看板
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageBoard {
    pub total: usize,
    /// 三个槽位各挂了多少（顺序同 `specs::IMAGE_SLOTS`）。
    pub slot_names: Vec<String>,
    pub slot_have: Vec<usize>,
    /// 三个槽位里至少一个有图的条数。
    pub any: usize,
    /// 三个槽位都空着的条数。
    pub missing: usize,
    /// 完成度（0.0 ~ 1.0，按槽位计）。
    pub ratio: f32,
    /// 分组维度的进度（挂图看板的卡片）。
    pub groups: Vec<GroupCoverage>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupCoverage {
    pub key: String,
    pub title: String,
    pub page: i64,
    pub codes: Vec<String>,
    pub total: usize,
    pub slot_have: Vec<usize>,
    pub missing: usize,
    /// 这一组的图**实际存在哪个编号的目录里**（旧版卡片上写「图来自 X」）。
    pub source: Option<String>,
    /// 是不是手动并出来的组（不是按页次自动分的）。
    pub manual: bool,
}

#[tauri::command]
pub fn coverage_board(state: State<'_, AppState>) -> CoverageBoard {
    let catalog = state.catalog();
    let book = state.specs();
    let codes: Vec<String> = catalog.entries.keys().cloned().collect();
    let coverage = carre_core::standards::coverage_of_effective(&catalog, &book, &codes);

    let groups = carre_core::standards::groups(&catalog)
        .into_iter()
        .map(|group| {
            let cov = carre_core::standards::coverage_of_effective(&catalog, &book, &group.codes);
            let title = group
                .codes
                .iter()
                .filter_map(|code| catalog.get(code))
                .map(|entry| entry.name.clone())
                .find(|name| !name.is_empty())
                .unwrap_or_else(|| group.key.clone());
            // 组里**真正存了图**的那个编号：旧版取「规格分片里声明了三张图中任意一张」
            // 的第一个，界面就写「图来自 X」（只有一个，不是一个列表）。
            let source = group
                .codes
                .iter()
                .find(|code| {
                    book.get(code.as_str()).is_some_and(|part| {
                        carre_core::specs::IMAGE_SLOTS
                            .iter()
                            .any(|slot| carre_core::specs::part_image_decl(part, slot).is_some())
                    })
                })
                .cloned();
            let manual = group
                .codes
                .first()
                .map(|code| catalog.is_manual_group(code))
                .unwrap_or(false);
            GroupCoverage {
                key: group.key,
                title,
                page: group.page,
                total: cov.total,
                slot_have: vec![cov.part, cov.tech, cov.spec],
                missing: cov.missing(),
                codes: group.codes,
                source,
                manual,
            }
        })
        .collect();

    CoverageBoard {
        total: coverage.total,
        slot_names: carre_core::specs::IMAGE_SLOTS
            .iter()
            .map(|s| s.to_string())
            .collect(),
        slot_have: vec![coverage.part, coverage.tech, coverage.spec],
        any: coverage.any,
        missing: coverage.missing(),
        ratio: coverage.ratio(),
        groups,
    }
}

fn filter_note(filter: &str, keyword: &str, shown: usize, total: usize) -> Option<String> {
    let mut parts = Vec::new();
    if filter != "all" {
        parts.push(match filter {
            "dup" => "重复".to_string(),
            "warn" => "告警".to_string(),
            "error" => "错误".to_string(),
            "unmarked" => "未录入".to_string(),
            "marked" => "已录入".to_string(),
            other => other.to_string(),
        });
    }
    if !keyword.is_empty() {
        parts.push(format!("搜索「{keyword}」"));
    }
    if parts.is_empty() {
        return None;
    }
    Some(format!(
        "（当前筛选：{}，显示 {shown}/{total} 条）",
        parts.join(" + ")
    ))
}

/// 缺图清单（旧版 coverage.rs 的 `export_missing_list`）：一行一个「三个槽位都缺」的编号。
///
/// 格式与旧版一致：`编号\t产品名称\t页次\t缺什么`，Tab 分隔，粘进 Excel 正好四列。
#[tauri::command]
pub fn missing_list_text(state: State<'_, AppState>) -> String {
    let catalog = state.catalog();
    let book = state.specs();
    let codes: Vec<String> = catalog.entries.keys().cloned().collect();
    let mut lines: Vec<String> = Vec::new();
    for group in carre_core::standards::groups(&catalog) {
        let page = if group.page > 0 {
            format!("P{}", group.page)
        } else {
            "无页次".to_string()
        };
        for code in &group.codes {
            let has_any = carre_core::standards::effective_slots(&catalog, &book, code)
                .iter()
                .any(|on| *on);
            if has_any {
                continue;
            }
            let name = catalog.get(code).map(|e| e.name.clone()).unwrap_or_default();
            lines.push(format!("{code}\t{name}\t{page}\t标准件/规格/技术条件 都缺"));
        }
    }
    let _ = codes;
    if lines.is_empty() {
        return String::new();
    }
    format!("编号\t产品名称\t页次\t缺什么\n{}\n", lines.join("\n"))
}

/// 把缺图清单写到文件（前端选路径）。
#[tauri::command]
pub fn export_missing_list(path: String, state: State<'_, AppState>) -> CmdResult<usize> {
    let text = missing_list_text(state);
    if text.trim().is_empty() {
        return Err(invalid("没有缺图的条目（每个组三个槽位至少都挂了一张）"));
    }
    std::fs::write(&path, &text).map_err(|e| context(&format!("写 {path} 失败"), e))?;
    let count = text.lines().count().saturating_sub(2);
    crate::log_info!("导出缺图清单：{count} 条 → {path}");
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> AppState {
        crate::test_support::state()
    }

    /// 导出列：没勾 = 老行为（输出字段 + 录入状态）；勾了 = 就按勾的来，保持顺序、
    /// 去掉空白和重复（同一项勾两次不该出现两列）。
    #[test]
    fn export_headers_follow_the_selection() {
        let fields = vec!["原始编号".to_string(), "品种名称".to_string()];

        let default = export_headers(&fields, &[]);
        assert_eq!(default, vec!["原始编号", "品种名称", MARK_COLUMN]);

        let picked = export_headers(
            &fields,
            &["品种名称".into(), " 备注 ".into(), "品种名称".into(), "".into()],
        );
        assert_eq!(picked, vec!["品种名称", "备注"]);
    }

    /// 自定义导出项后，TXT 里只该出现勾选的字段；但告警 / 错误行必须留着。
    #[test]
    fn custom_text_export_keeps_conclusion_lines() {
        let state = state();
        parse_batch(&state, "Q32012T13F61\n不是编号\n").unwrap();
        let text = export_text_columns_of(&state, "all", "", &["原始编号".to_string()]);
        assert!(text.contains("编号：Q32012T13F61"), "标题行要留：{text}");
        assert!(text.contains("✗ 错误"), "错误结论不能被筛掉：{text}");
    }

    #[test]
    fn input_lines_split_code_from_remark() {        let lines = read_input_lines("q32012t13f61 备注一\n\n  \nQ32006\t备注二 带空格\n");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].0, "Q32012T13F61");
        assert_eq!(lines[0].1, "备注一");
        assert_eq!(lines[1].0, "Q32006");
        assert_eq!(lines[1].1, "备注二 带空格");
    }

    #[test]
    fn empty_input_is_an_error() {
        let state = state();
        assert!(parse_batch(&state, "   \n\n").is_err());
    }

    #[test]
    fn parsing_keeps_order_and_counts() {
        let state = state();
        let batch = parse_batch(&state, "Q32012T13F61\nQ32012T13F61\n不是编号\n").unwrap();
        assert_eq!(batch.total, 3);
        assert_eq!(batch.success + batch.fail, 3);
        assert!(batch.fail >= 1, "「不是编号」应该解析失败");
        // 同一批里第二次出现要算重复
        assert!(batch.dup >= 1, "同批重复应该被查出来");
        assert_eq!(
            batch.records.iter().map(|r| r.index).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
    }

    #[test]
    fn filters_split_the_batch_by_kind() {
        let state = state();
        parse_batch(&state, "Q32012T13F61\n不是编号\n").unwrap();
        let errors = filtered(&state, "error", "");
        assert_eq!(errors.len(), 1);
        assert_eq!(filtered(&state, "all", "").len(), 2);
        // 搜索：编号 / 名称 / 字段值都能命中
        let found = filtered(&state, "all", "Q320");
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn marks_round_trip_and_undo() {
        let state = state();
        parse_batch(&state, "Q32012T13F61\n").unwrap();
        state
            .apply_marks(&["Q32012T13F61".to_string()], true, "测试标记")
            .unwrap();
        assert!(state.batch_marks().contains("Q32012T13F61"));
        assert!(state.marks().is_marked("Q32012T13F61"));
        let label = state.undo_marks().expect("应该能撤销");
        assert_eq!(label, "测试标记");
        assert!(!state.batch_marks().contains("Q32012T13F61"));
        assert!(!state.marks().is_marked("Q32012T13F61"));
    }

    #[test]
    fn export_text_contains_summary_and_records() {
        let state = state();
        parse_batch(&state, "Q32012T13F61\n").unwrap();
        let text = export_text_of(&state, "all", "");
        assert!(text.contains("Q32012T13F61"));
        assert!(text.contains("共解析 1 条"));
    }

    #[test]
    fn export_csv_writes_a_file_with_the_mark_column() {
        let state = state();
        parse_batch(&state, "Q32012T13F61\n").unwrap();
        let path = std::env::temp_dir().join(format!("carre-export-{}.csv", std::process::id()));
        let count = export_csv_impl(&state, path.display().to_string().as_str(), "all", "", &[])
            .expect("导出 CSV 失败");
        assert_eq!(count, 1);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(MARK_COLUMN));
        assert!(text.contains("Q32012T13F61"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn filter_note_only_shows_when_narrowed() {
        assert!(filter_note("all", "", 3, 3).is_none());
        assert!(filter_note("error", "", 1, 3).unwrap().contains("错误"));
    }
}
