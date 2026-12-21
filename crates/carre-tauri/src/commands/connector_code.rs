//! 接插件代号书的命令层。
//!
//! 规则、校验、落盘全在 `carre_core::connector_code`；这里只把中文键的文件
//! 格式翻成前端用的 camelCase，再翻回来（与 `commands/harness_code.rs` 同口径）。

use serde::{Deserialize, Serialize};

use carre_core::connector_code::{self, CodeBook, CodeEntry};

use crate::error::CmdResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorCodeEntryDto {
    pub code: String,
    /// 分组（对应文件里的「分组」）；空 = 前端按代号前缀自动识别。
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorCodeBookDto {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub entries: Vec<ConnectorCodeEntryDto>,
}

impl From<CodeEntry> for ConnectorCodeEntryDto {
    fn from(e: CodeEntry) -> Self {
        Self {
            code: e.code,
            group: e.group,
            name: e.name,
            note: e.note,
        }
    }
}

impl From<ConnectorCodeEntryDto> for CodeEntry {
    fn from(e: ConnectorCodeEntryDto) -> Self {
        Self {
            code: e.code,
            group: e.group,
            name: e.name,
            note: e.note,
        }
    }
}

impl From<CodeBook> for ConnectorCodeBookDto {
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

impl From<ConnectorCodeBookDto> for CodeBook {
    fn from(b: ConnectorCodeBookDto) -> Self {
        Self {
            version: connector_code::BOOK_VERSION,
            id: b.id,
            name: b.name,
            source: b.source,
            note: b.note,
            entries: b.entries.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorCodeSaveResult {
    pub id: String,
    pub warnings: Vec<String>,
}

#[tauri::command]
pub fn connector_code_books() -> CmdResult<Vec<connector_code::BookSummary>> {
    connector_code::list()
}

#[tauri::command]
pub fn connector_code_book(id: String) -> CmdResult<ConnectorCodeBookDto> {
    connector_code::load(&id).map(Into::into)
}

#[tauri::command]
pub fn connector_code_book_save(book: ConnectorCodeBookDto) -> CmdResult<ConnectorCodeSaveResult> {
    let (id, warnings) = connector_code::save(&book.into())?;
    Ok(ConnectorCodeSaveResult { id, warnings })
}

#[tauri::command]
pub fn connector_code_book_delete(id: String) -> CmdResult<String> {
    let moved = connector_code::delete(&id)?;
    Ok(moved.to_string_lossy().to_string())
}

#[tauri::command]
pub fn connector_code_book_import(text: String) -> CmdResult<ConnectorCodeBookDto> {
    connector_code::import_text(&text).map(Into::into)
}

#[tauri::command]
pub fn connector_code_current() -> CmdResult<String> {
    Ok(connector_code::current_id())
}

#[tauri::command]
pub fn connector_code_set_current(id: String) -> CmdResult<String> {
    connector_code::set_current(&id)
}
