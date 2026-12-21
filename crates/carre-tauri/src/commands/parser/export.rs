//! 筛选、导出（文本 / CSV / XLSX）。

use super::*;

// ---------------------------------------------------------------------------
// 筛选 + 导出
// ---------------------------------------------------------------------------

/// 结果筛选（与旧版 `Filter` 一一对应）。
fn matches_filter(record: &Record, filter: &str) -> bool {
    match filter {
        "dup" => record.kind == Kind::Dup,
        "warn" => record.kind == Kind::Warn,
        "error" => record.kind == Kind::Error,
        "unmarked" => record.kind != Kind::Error && !record.batch_marked && !record.history_marked,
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
        .filter(|(_, record)| {
            matches_filter(record, filter) && matches_search(record, keyword, &query)
        })
        .map(|(index, _)| index)
        .collect()
}

/// 六个筛子各有多少条（工具栏徽标用）。
///
/// 判定直接复用 [`matches_filter`] —— 徽标和点进去看到的行数必须永远一致，
/// 前端再算一套只会多出一个「数字对不上」的 bug。
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RecordCounts {
    pub all: usize,
    pub dup: usize,
    pub warn: usize,
    pub error: usize,
    pub unmarked: usize,
    pub marked: usize,
}

/// 筛选结果 + 各筛子的计数（一次调用同时给，省得徽标和行数来自两次不同的读取）。
#[derive(Serialize)]
pub struct FilteredRows {
    pub rows: Vec<RecordRow>,
    pub counts: RecordCounts,
}

pub(crate) fn counts_of(state: &AppState, keyword: &str) -> RecordCounts {
    let parser = state.parser.lock().unwrap_or_else(|e| e.into_inner());
    let query = crate::query::parse(keyword);
    let mut counts = RecordCounts::default();
    for record in parser.records.iter() {
        // 计数跟着搜索词走：搜了「Q120」以后，每个筛子显示的是这批结果里的分布
        if !matches_search(record, keyword, &query) {
            continue;
        }
        counts.all += 1;
        counts.dup += matches_filter(record, "dup") as usize;
        counts.warn += matches_filter(record, "warn") as usize;
        counts.error += matches_filter(record, "error") as usize;
        counts.unmarked += matches_filter(record, "unmarked") as usize;
        counts.marked += matches_filter(record, "marked") as usize;
    }
    counts
}

/// 只返回符合筛选的记录（前端切 chip / 搜索时调）。
#[tauri::command]
pub fn filter_records(state: State<'_, AppState>, filter: String, keyword: String) -> FilteredRows {
    let keyword = keyword.trim();
    FilteredRows {
        rows: filtered(&state, &filter, keyword),
        counts: counts_of(&state, keyword),
    }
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
pub(crate) fn export_headers(fields: &[String], columns: &[String]) -> Vec<String> {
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

pub(crate) fn export_csv_impl(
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

pub(crate) fn filter_note(
    filter: &str,
    keyword: &str,
    shown: usize,
    total: usize,
) -> Option<String> {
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
