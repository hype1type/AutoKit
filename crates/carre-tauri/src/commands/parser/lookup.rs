//! 编号速查与清单导入：单条、不查重、不写历史库。

use super::*;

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
