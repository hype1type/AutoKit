//! 端子代号书的命令层。
//!
//! 规则、校验、落盘全在 `carre_core::terminal`（那一册文件长什么样、撞名怎么办
//! 都在它的模块注释里）；这里只做一件事：**把中文键的文件格式翻成前端用的
//! camelCase**，再翻回来。
//!
//! 为什么翻：磁盘上那份是**给人改的**（用户会直接用记事本打开 `yx.json` 加一条），
//! 所以键用中文（`代号` / `名称` / `别名`）；前端代码里一律 camelCase（`code` /
//! `name` / `aliases`），跟别处的 DTO 一个风格。两头都要求的规范不一样，只能
//! 在边界上翻一次 —— 别让前端去拼中文键，那会把文件格式焊进界面。

use serde::{Deserialize, Serialize};

use carre_core::terminal::{self, CodeBook, CodeEntry};

use crate::error::CmdResult;

/// 一条代号（前端形态）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalEntryDto {
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub dir: String,
    #[serde(default)]
    pub wire: Option<f64>,
    #[serde(default)]
    pub note: String,
}

/// 一册代号书（前端形态）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalBookDto {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub entries: Vec<TerminalEntryDto>,
}

impl From<CodeEntry> for TerminalEntryDto {
    fn from(e: CodeEntry) -> Self {
        Self {
            code: e.code,
            name: e.name,
            aliases: e.aliases,
            group: e.group,
            kind: e.kind,
            dir: e.dir,
            wire: e.wire,
            note: e.note,
        }
    }
}

impl From<TerminalEntryDto> for CodeEntry {
    fn from(e: TerminalEntryDto) -> Self {
        Self {
            code: e.code,
            name: e.name,
            aliases: e.aliases,
            group: e.group,
            kind: e.kind,
            dir: e.dir,
            wire: e.wire,
            note: e.note,
        }
    }
}

impl From<CodeBook> for TerminalBookDto {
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

impl From<TerminalBookDto> for CodeBook {
    fn from(b: TerminalBookDto) -> Self {
        Self {
            version: terminal::BOOK_VERSION,
            id: b.id,
            name: b.name,
            source: b.source,
            note: b.note,
            entries: b.entries.into_iter().map(Into::into).collect(),
        }
    }
}

/// 存一册的结果：**存下去了**，同时把「不挡保存的问题」带回去。
///
/// `warnings` 不是错误：别名撞车按用户要求「不严格」，只提示。所以不能走 `Err`
/// —— 走了前端就会以为没存上，白改一遍。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSaveResult {
    pub id: String,
    pub warnings: Vec<String>,
}

/// 目录里所有册子的摘要（设置页 / 查询页的下拉）。
#[tauri::command]
pub fn terminal_books() -> CmdResult<Vec<terminal::BookSummary>> {
    terminal::list()
}

/// 读一整册。
#[tauri::command]
pub fn terminal_book(id: String) -> CmdResult<TerminalBookDto> {
    terminal::load(&id).map(Into::into)
}

/// 存一整册（新增 / 改名 / 删条目都走这一个）。
#[tauri::command]
pub fn terminal_book_save(book: TerminalBookDto) -> CmdResult<TerminalSaveResult> {
    let id = terminal::sanitize_id(&book.id);
    let warnings = terminal::save(&book.into())?;
    // 存盘时 core 可能给 id 补了个新的（原来是空的），回读一次把真 id 告诉前端
    let id = if id.is_empty() { terminal::current_id() } else { id };
    Ok(TerminalSaveResult { id, warnings })
}

/// 删一册（进 `data/terminal-codes/.trash/`，不真删）。返回落进回收站的文件名。
#[tauri::command]
pub fn terminal_book_delete(id: String) -> CmdResult<String> {
    let moved = terminal::delete(&id)?;
    Ok(moved
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_string())
}

/// 导入一份 JSON 文本（用户手上那张表 / 别的电脑导出的）。撞名自动加序号。
#[tauri::command]
pub fn terminal_book_import(text: String) -> CmdResult<TerminalBookDto> {
    terminal::import_text(&text).map(Into::into)
}

/// 当前在用哪一册（孔位表的下拉、类型/线径连带填空都按它）。
#[tauri::command]
pub fn terminal_current() -> CmdResult<String> {
    Ok(terminal::current_id())
}

/// 切换当前册。
#[tauri::command]
pub fn terminal_set_current(id: String) -> CmdResult<String> {
    terminal::set_current(&id)
}