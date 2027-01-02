//! 线束代号书：一套「线束代号 → 线束名称」的表，按公司分册。
//!
//! 和端子代号书（`terminal.rs`）同一套口径：一册一个文件
//! `data/harness-codes/<id>.json`，首启落内置的吉利册，之后只读用户那份；
//! 当前用哪一册记在 `config/harness-code.json`。
//!
//! ## 与线束号的关系
//!
//! - **线束号可以重复**：内置 id（`h-0001`）才是唯一身份，列表 / 配对 / 项目归属
//!   全按 id 走，`store::create` 不再按线束号查重。
//! - **接插件编号 = 线束代号 + 两位序号**（`EN03` / `EN35`），规则在
//!   `harness::rules::connector_code`；接插件同样保留内置唯一 id（`c-0003`）。
//!
//! ## 四条边界
//!
//! 1. **代号是键，同一册里不许重复**（不区分大小写）：重复只留第一条并给警告。
//! 2. **空册不落盘**：一条都没有的册子存下去没有意义（与端子代号一致）。
//! 3. **删册只进回收站**（`harness-codes/.trash/`），正在用的那册不许删。
//! 4. **内置种子只写缺的那份**：用户改过 / 删过的，重启不再覆盖。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::code_book_db;
use crate::paths;
mod db;

/// 当前的文件格式版本。读到更高的版本直接报错。
pub const BOOK_VERSION: u32 = 1;

/// 内置种子：吉利线束代号册。
const SEED_GEELY: &str = include_str!("../assets/harness-codes/geely.json");
const SEED_ID: &str = "geely";

/// 一条线束代号。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CodeEntry {
    /// 代号（`EN` / `CA` / `IP`）：**这一册里的唯一键**。
    #[serde(rename = "代号")]
    pub code: String,
    /// 线束名称（`发动机线束`）。
    #[serde(rename = "名称", default)]
    pub name: String,
    /// 说明（机型限制 / 包含哪些门线束等）。
    #[serde(rename = "备注", default)]
    pub note: String,
}

/// 一册线束代号书（一家公司 / 一套命名标准）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CodeBook {
    #[serde(rename = "格式版本", default = "default_version")]
    pub version: u32,
    #[serde(rename = "id", default)]
    pub id: String,
    #[serde(rename = "名称", default)]
    pub name: String,
    /// `内置` / `导入` / `自定义`：只作说明，校验不看它。
    #[serde(rename = "来源", default)]
    pub source: String,
    #[serde(rename = "备注", default)]
    pub note: String,
    #[serde(rename = "条目", default)]
    pub entries: Vec<CodeEntry>,
}

fn default_version() -> u32 {
    BOOK_VERSION
}

fn display_name(book: &CodeBook) -> String {
    let name = book.name.trim();
    if name.is_empty() {
        book.id.clone()
    } else {
        name.to_string()
    }
}

/// 一册的摘要（设置页 / 下拉只要这些）。
#[derive(Debug, Clone, Serialize)]
pub struct BookSummary {
    pub id: String,
    pub name: String,
    pub source: String,
    pub count: usize,
    pub current: bool,
}

/// 一册代号书落在哪儿 + 当前用哪一册。
#[derive(Debug, Clone)]
pub struct Store {
    /// 册子目录（`data/harness-codes/`）。
    pub dir: PathBuf,
    /// 「当前册」小文件（`config/harness-code.json`）。
    pub current_file: PathBuf,
    /// 正式运行时走 SQLite；`Store::new` 走临时目录文件，保住单测语义。
    pub(crate) db: bool,
}

impl Store {
    pub fn app() -> Self {
        Store {
            dir: paths::harness_code_dir(),
            current_file: paths::harness_code_current_file(),
            db: true,
        }
    }

    /// 用例用：临时目录，不碰进程级数据根。
    pub fn new(dir: impl Into<PathBuf>, current_file: impl Into<PathBuf>) -> Self {
        Store {
            dir: dir.into(),
            current_file: current_file.into(),
            db: false,
        }
    }

    pub fn trash_dir(&self) -> PathBuf {
        self.dir.join(".trash")
    }

    fn book_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{}.json", sanitize_id(id)))
    }

    /// 首启把内置吉利册落盘；只写缺的那份，幂等。
    pub fn ensure_seeded(&self) -> Result<(), String> {
        if self.db {
            return db::ensure_seeded(self);
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("线束代号目录建不出来：{e}"))?;
        let path = self.book_path(SEED_ID);
        if !path.is_file() {
            crate::catalog::write_atomic(&path, SEED_GEELY.as_bytes())?;
        }
        Ok(())
    }

    /// 目录里所有册子的摘要，按名称排。
    /// 只读列册（MCP 等只读入口）：不触发内置种子写入，未落种子时返回空清单。
    pub fn list_readonly(&self) -> Result<Vec<BookSummary>, String> {
        if !self.db {
            return Err("只读查询需要在 SQLite 数据库模式下使用".to_string());
        }
        db::list_books_readonly(self)
    }

    /// 只读读一册（MCP 等只读入口）：不触发内置种子写入。
    pub fn load_readonly(&self, id: &str) -> Result<CodeBook, String> {
        if !self.db {
            return Err("只读查询需要在 SQLite 数据库模式下使用".to_string());
        }
        db::load_book_readonly(self, id)
    }

    pub fn list(&self) -> Result<Vec<BookSummary>, String> {
        if self.db {
            return db::list_books(self);
        }
        self.ensure_seeded()?;
        let current = self.current_id();
        let mut out: Vec<BookSummary> = Vec::new();
        let read = std::fs::read_dir(&self.dir).map_err(|e| format!("读线束代号目录失败：{e}"))?;
        for entry in read.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let Ok(book) = load_file(&path) else { continue };
            let shown = if book.name.trim().is_empty() {
                book.id.clone()
            } else {
                book.name.clone()
            };
            out.push(BookSummary {
                current: book.id == current,
                id: book.id,
                name: shown,
                source: book.source,
                count: book.entries.len(),
            });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    pub fn load(&self, id: &str) -> Result<CodeBook, String> {
        if self.db {
            return db::load_book(self, id);
        }
        self.ensure_seeded()?;
        let id = sanitize_id(id);
        if id.is_empty() {
            return Err("没给线束代号表 id".to_string());
        }
        let path = self.book_path(&id);
        if !path.is_file() {
            return Err(format!("找不到线束代号表「{id}」"));
        }
        load_file(&path)
    }

    /// 存一册：校验 → 补 id / 版本 → 原子写。返回实际落盘 id 与警告。
    pub fn save(&self, book: &CodeBook) -> Result<(String, Vec<String>), String> {
        let mut book = book.clone();
        book.id = sanitize_id(&book.id);
        if book.id.is_empty() {
            book.id = new_id();
        }
        book.version = BOOK_VERSION;
        let warnings = normalize(&mut book);
        if book.name.trim().is_empty() {
            book.name = book.id.clone();
        }
        if book.entries.is_empty() {
            return Err("这册一条线束代号都没有，存下去没有意义".to_string());
        }
        if self.db {
            db::save_book(&book)?;
            return Ok((book.id, warnings));
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("线束代号目录建不出来：{e}"))?;
        let text = serde_json::to_string_pretty(&book).map_err(|e| format!("序列化失败：{e}"))?;
        crate::catalog::write_atomic(&self.book_path(&book.id), text.as_bytes())?;
        Ok((book.id, warnings))
    }

    /// 删一册：挪进 `data/harness-codes/.trash/`（不真删）。
    pub fn delete(&self, id: &str) -> Result<PathBuf, String> {
        let id = sanitize_id(id);
        if id.is_empty() {
            return Err("没给线束代号表 id".to_string());
        }
        if id == self.current_id() {
            return Err("这一册正在用，先切到别的册子再删".to_string());
        }
        if self.db {
            return db::delete_book(self, &id);
        }
        let path = self.book_path(&id);
        if !path.is_file() {
            return Err(format!("找不到线束代号表「{id}」"));
        }
        let dir = self.trash_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("回收目录建不出来：{e}"))?;
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
        let target = dir.join(format!("{id}-{stamp}.json"));
        std::fs::rename(&path, &target).map_err(|e| format!("线束代号表挪进回收目录失败：{e}"))?;
        Ok(target)
    }

    /// 列出回收目录里的代号册，note 填「名称 · 条数」。
    pub fn trash_list(&self) -> Vec<crate::trash::FileItem> {
        let mut items = crate::trash::list(&self.trash_dir());
        for item in &mut items {
            item.note = match load_file(&item.path) {
                Ok(book) => format!("{} · {} 条", display_name(&book), book.entries.len()),
                Err(_) => "读不出来".to_string(),
            };
        }
        items
    }

    /// 从回收目录还原一册：按原 id 写回，同 id 已存在时拒绝并保留快照。
    pub fn restore_trash(&self, item: &crate::trash::FileItem) -> Result<String, String> {
        let book = load_file(&item.path).map_err(|e| format!("代号册快照读不出来：{e}"))?;
        let id = sanitize_id(&book.id);
        if id.is_empty() {
            return Err("这份代号册快照没有 id，恢复不了".to_string());
        }
        if self.book_exists(&id) {
            return Err(format!(
                "代号册「{}」已经存在（{id}），没有覆盖；快照仍留在回收站",
                display_name(&book)
            ));
        }
        self.save(&book)?;
        let detail = format!("{}（{} 条）", display_name(&book), book.entries.len());
        if let Err(err) = crate::trash::purge(item) {
            // 书已经写回去了，只是快照没删掉 —— 不能报「还原失败」。
            return Ok(format!("{detail}（但回收快照没删掉：{err}）"));
        }
        Ok(detail)
    }

    /// 导入一份 JSON 文本。id 撞了自动加序号，不覆盖。
    pub fn import_text(&self, text: &str) -> Result<CodeBook, String> {
        let mut book: CodeBook = serde_json::from_str(text.trim())
            .map_err(|e| format!("这段 JSON 读不出一册线束代号表：{e}"))?;
        if book.version > BOOK_VERSION {
            return Err(format!(
                "这份是更新版本（{}）存的，当前程序只认到 {BOOK_VERSION}",
                book.version
            ));
        }
        let base = sanitize_id(&book.id);
        let base = if base.is_empty() { new_id() } else { base };
        let mut candidate = base.clone();
        let mut n = 2;
        while self.book_exists(&candidate) {
            candidate = format!("{base}-{n}");
            n += 1;
            if n > 200 {
                return Err("同名线束代号表太多了，先删几册".to_string());
            }
        }
        book.id = candidate;
        book.source = "导入".to_string();
        self.save(&book)?;
        self.load(&book.id)
    }

    /// 当前用哪一册；文件不在 / 指向不存在的册子时退回第一册。
    pub fn current_id(&self) -> String {
        // 首次启动时目录还是空的：先落种子，再把第一册写成当前（免得界面拿到空 id）
        let _ = self.ensure_seeded();
        self.current_id_readonly()
    }

    /// 只读取当前册 id：不触发内置种子落库，供只读入口（MCP）使用。
    fn current_id_readonly(&self) -> String {
        let raw = std::fs::read_to_string(&self.current_file).unwrap_or_default();
        let parsed: serde_json::Value =
            serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null);
        let id = sanitize_id(
            parsed
                .get("current")
                .and_then(|v| v.as_str())
                .unwrap_or_default(),
        );
        if !id.is_empty() && self.book_exists(&id) {
            return id;
        }
        let mut names: Vec<String> = if self.db {
            code_book_db::ids(code_book_db::KIND_HARNESS).unwrap_or_default()
        } else {
            std::fs::read_dir(&self.dir)
                .map(|read| {
                    read.flatten()
                        .filter_map(|e| {
                            let p = e.path();
                            (p.extension().and_then(|s| s.to_str()) == Some("json"))
                                .then(|| {
                                    p.file_stem().and_then(|s| s.to_str()).map(str::to_string)
                                })
                                .flatten()
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        names.sort();
        let fallback = names.first().cloned().unwrap_or_default();
        fallback
    }
    fn book_exists(&self, id: &str) -> bool {
        if self.db {
            code_book_db::exists(code_book_db::KIND_HARNESS, id).unwrap_or(false)
        } else {
            self.book_path(id).is_file()
        }
    }

    fn write_current(&self, id: &str) -> Result<(), String> {
        let text = serde_json::json!({ "current": id }).to_string();
        crate::catalog::write_atomic(&self.current_file, text.as_bytes())
    }

    pub fn set_current(&self, id: &str) -> Result<String, String> {
        let id = sanitize_id(id);
        if id.is_empty() || !self.book_exists(&id) {
            return Err(format!("找不到线束代号表「{id}」"));
        }
        self.write_current(&id)?;
        Ok(id)
    }
}

/// 首次升级时把旧 JSON 册子导入数据库（由 `db::import` 调用）。
pub(crate) fn import_legacy(conn: &mut rusqlite::Connection, dir: &Path) -> Result<usize, String> {
    db::import_legacy(conn, dir)
}

fn load_file(path: &Path) -> Result<CodeBook, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读不到线束代号表：{e}"))?;
    let text = String::from_utf8_lossy(&bytes)
        .trim_start_matches('\u{feff}')
        .to_string();
    let mut book: CodeBook =
        serde_json::from_str(&text).map_err(|e| format!("线束代号表格式不对：{e}"))?;
    if book.version > BOOK_VERSION {
        return Err(format!(
            "这册线束代号表是更新版本（{}）存的，当前程序只认到 {BOOK_VERSION}；先升级程序再打开",
            book.version
        ));
    }
    if book.id.trim().is_empty() {
        book.id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
    }
    Ok(book)
}

/// 规范化条目：去空、代号去重（不区分大小写），返回警告。
pub fn normalize(book: &mut CodeBook) -> Vec<String> {
    let mut warnings = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut kept: Vec<CodeEntry> = Vec::new();
    for mut entry in book.entries.drain(..) {
        entry.code = entry.code.trim().to_string();
        entry.name = entry.name.trim().to_string();
        entry.note = entry.note.trim().to_string();
        if entry.code.is_empty() {
            warnings.push(format!(
                "跳过一个没写代号的条目（{}）",
                if entry.name.is_empty() {
                    "名称也空"
                } else {
                    entry.name.as_str()
                }
            ));
            continue;
        }
        let key = entry.code.to_lowercase();
        if seen.contains(&key) {
            warnings.push(format!("代号 {} 重复，只留第一条", entry.code));
            continue;
        }
        seen.push(key);
        kept.push(entry);
    }
    book.entries = kept;
    warnings
}

/// 只留字母数字和 `-` `_`，转小写：文件名要能安全落盘。
pub fn sanitize_id(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if (ch == '-' || ch == '_' || ch == ' ') && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

fn new_id() -> String {
    format!("hbook-{}", chrono::Local::now().format("%Y%m%d-%H%M%S"))
}

// ---------------------------------------------------------------------------
// 正式运行时的那一份（命令层只调这几个）
// ---------------------------------------------------------------------------

pub fn list() -> Result<Vec<BookSummary>, String> {
    Store::app().list()
}

pub fn list_readonly() -> Result<Vec<BookSummary>, String> {
    Store::app().list_readonly()
}

pub fn load_readonly(id: &str) -> Result<CodeBook, String> {
    Store::app().load_readonly(id)
}

pub fn load(id: &str) -> Result<CodeBook, String> {
    Store::app().load(id)
}

pub fn save(book: &CodeBook) -> Result<(String, Vec<String>), String> {
    Store::app().save(book)
}

pub fn delete(id: &str) -> Result<PathBuf, String> {
    Store::app().delete(id)
}

pub fn import_text(text: &str) -> Result<CodeBook, String> {
    Store::app().import_text(text)
}

pub fn current_id() -> String {
    Store::app().current_id()
}

pub fn set_current(id: &str) -> Result<String, String> {
    Store::app().set_current(id)
}

#[cfg(test)]
#[path = "harness_code_tests.rs"]
mod tests;
