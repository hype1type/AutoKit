//! 线束代号书的命令层。
//!
//! 规则、校验、落盘全在 `carre_core::harness_code`；这里只把中文键的文件格式
//! 翻成前端用的 camelCase，再翻回来（与 `commands/terminal.rs` 同一口径）。

use serde::{Deserialize, Serialize};

use carre_core::harness_code::{self, CodeBook, CodeEntry};

use crate::error::CmdResult;

/// 一条线束代号（前端形态）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessCodeEntryDto {
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub note: String,
}

/// 一册线束代号书（前端形态）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessCodeBookDto {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub entries: Vec<HarnessCodeEntryDto>,
}

impl From<CodeEntry> for HarnessCodeEntryDto {
    fn from(e: CodeEntry) -> Self {
        Self {
            code: e.code,
            name: e.name,
            note: e.note,
        }
    }
}

impl From<HarnessCodeEntryDto> for CodeEntry {
    fn from(e: HarnessCodeEntryDto) -> Self {
        Self {
            code: e.code,
            name: e.name,
            note: e.note,
        }
    }
}

impl From<CodeBook> for HarnessCodeBookDto {
    fn from(b: CodeBook) -> Self {
        Self {
            id: b.id,
            name: b.name,
            source: b.source,
            note: b.note,
            entries: b.entries.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<HarnessCodeBookDto> for CodeBook {
    fn from(b: HarnessCodeBookDto) -> Self {
        Self {
            version: harness_code::BOOK_VERSION,
            id: b.id,
            name: b.name,
            source: b.source,
            note: b.note,
            entries: b.entries.into_iter().map(Into::into).collect(),
        }
    }
}

/// 存一册的结果：存下去了，同时带回不挡保存的提醒（重复代号等）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessCodeSaveResult {
    pub id: String,
    pub warnings: Vec<String>,
}

#[tauri::command]
pub fn harness_code_books() -> CmdResult<Vec<harness_code::BookSummary>> {
    harness_code::list()
}

#[tauri::command]
pub fn harness_code_book(id: String) -> CmdResult<HarnessCodeBookDto> {
    harness_code::load(&id).map(Into::into)
}

#[tauri::command]
pub fn harness_code_book_save(book: HarnessCodeBookDto) -> CmdResult<HarnessCodeSaveResult> {
    let (id, warnings) = harness_code::save(&book.into())?;
    Ok(HarnessCodeSaveResult { id, warnings })
}

#[tauri::command]
pub fn harness_code_book_delete(id: String) -> CmdResult<String> {
    let moved = harness_code::delete(&id)?;
    Ok(moved.to_string_lossy().to_string())
}

#[tauri::command]
pub fn harness_code_book_import(text: String) -> CmdResult<HarnessCodeBookDto> {
    harness_code::import_text(&text).map(Into::into)
}

#[tauri::command]
pub fn harness_code_current() -> CmdResult<String> {
    Ok(harness_code::current_id())
}

#[tauri::command]
pub fn harness_code_set_current(id: String) -> CmdResult<String> {
    harness_code::set_current(&id)
}
