//! 端子代号书：一套「代号 → 名称 / 别名 / 类型」的表，按公司分册。
//!
//! ## 为什么是一份数据文件，而不是代码里的常量
//!
//! 代号表是**公司标准**：同一家厂的图纸上 `30` 可能叫「蓄电池正极电源」，另一家
//! 叫「常电」，还有把 `KL30` 写成正名的。写死在代码里意味着每来一家客户就要改
//! 一次代码、重新编译一次 —— 而这件事本来只是换一张表。
//!
//! 所以：一册一个文件 `data/terminal-codes/<id>.json`，首启时把内置两册
//! （通用 DIN / YX）落盘；落过之后**只读用户的那一份**，内置内容不再覆盖它
//! （用户可以在设置里改、删、再导入）。
//!
//! ## 三条边界
//!
//! 1. **代号是键，同一册里不许重复**（不区分大小写）。重复了就是「同一个孔位写
//!    出来两个意思」，归一也无从下手 —— 这条是硬校验，挡保存。
//! 2. **别名冲突只警告、不挡**（用户明确要「不严格」）。两家写法撞车是常态，
//!    硬拦会让人没法把自己那张表导进来；撞了取先出现的那条，界面上把冲突列出来。
//! 3. **认不出的写法留空代号，不硬凑**。查不到就查不到，编一个像的比空着更坏
//!    （会被当成事实抄进 BOM）。
//!
//! 归一（`KL30` → `30`）在**前端**的 `ui/signalRules.ts` 里做，那是纯字符串处理；
//! 这里只管存和校验，不做匹配 —— 匹配要跟着「当前用哪一册」动，放在界面侧最省事。
//!
//! ## 为什么有一个 `Store`
//!
//! 所有读写都挂在 `Store` 上（目录 + 「当前册」文件两个路径），顶层那几个同名
//! 函数只是 `Store::app()` 的快捷方式。这样用例可以拿一个临时目录直接构造，
//! **不必碰进程级的数据根** —— `paths::init_with` 一辈子只认第一个调用者，
//! 而 `cargo test --lib` 的所有用例挤在同一个进程里（`harness` 那组已经占了它）。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::code_book_db;
use crate::paths;
mod db;

/// 当前的文件格式版本。读到更高的版本直接报错（见 `schema` 同一套口径）。
pub const BOOK_VERSION: u32 = 1;

/// 内置两册的种子内容（编进二进制，首启落盘）。
const SEED_DIN: &str = include_str!("../assets/terminal-codes/din.json");
const SEED_YX: &str = include_str!("../assets/terminal-codes/yx.json");

/// 一条端子代号。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CodeEntry {
    /// 代号（`30` / `15a` / `77A`）：**这一册里的唯一键**。
    #[serde(rename = "代号")]
    pub code: String,
    /// 功能名称。
    #[serde(rename = "名称", default)]
    pub name: String,
    /// 别名 / 其它写法（`KL30` / `B+`）：检索和归一都认它们。
    #[serde(rename = "别名", default)]
    pub aliases: Vec<String>,
    /// 分组（下拉里按它分段：`DIN 72552` / `通信总线` / `电源与搭铁` …）。
    #[serde(rename = "分组", default)]
    pub group: String,
    /// 连带填的类型 / 方向 / 线径：**只填空位**，不覆盖手写的。
    #[serde(rename = "类型", default)]
    pub kind: String,
    #[serde(rename = "方向", default)]
    pub dir: String,
    /// 线径 mm²（`1.5`），落库仍是 `mm² × 100` —— 这里是给人看的写法。
    #[serde(rename = "线径", default)]
    pub wire: Option<f64>,
    /// 悬停看的解释，不写进孔位备注。
    #[serde(rename = "备注", default)]
    pub note: String,
}

/// 一册代号书（一家公司 / 一套标准）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CodeBook {
    #[serde(rename = "格式版本", default = "default_version")]
    pub version: u32,
    #[serde(rename = "id", default)]
    pub id: String,
    /// 显示名（公司名 / 标准名）。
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

/// 一册的摘要（设置页 / 查询页的下拉只要这些）。
#[derive(Debug, Clone, Serialize)]
pub struct BookSummary {
    pub id: String,
    pub name: String,
    pub source: String,
    pub count: usize,
    /// 是不是当前在用的那一册。
    pub current: bool,
}

/// 一册代号书落在哪儿 + 当前用哪一册，两个路径绑在一起。
#[derive(Debug, Clone)]
pub struct Store {
    /// 册子目录（`data/terminal-codes/`）。
    pub dir: PathBuf,
    /// 「当前册」那个小文件（`config/terminal.json`）。
    pub current_file: PathBuf,
    /// 正式运行时走 SQLite；`Store::new` 走临时目录文件，保住单测语义。
    pub(crate) db: bool,
}

impl Store {
    /// 正式运行时的那一份。
    pub fn app() -> Self {
        Store {
            dir: paths::terminal_dir(),
            current_file: paths::terminal_current_file(),
            db: true,
        }
    }

    /// 用例用：目录随便给（临时目录），不碰进程级数据根。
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

    /// 首启把内置两册落盘。**只写缺的那几个**：用户改过的、删过的都不动。
    ///
    /// 幂等：两册都在时什么也不做（每次启动都会调一次）。
    pub fn ensure_seeded(&self) -> Result<(), String> {
        if self.db {
            return db::ensure_seeded(self);
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("代号表目录建不出来：{e}"))?;
        for (id, text) in [("din", SEED_DIN), ("yx", SEED_YX)] {
            let path = self.book_path(id);
            if path.is_file() {
                continue;
            }
            crate::catalog::write_atomic(&path, text.as_bytes())?;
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
        let read = std::fs::read_dir(&self.dir).map_err(|e| format!("读代号表目录失败：{e}"))?;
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

    /// 读一册。`id` 认不出时报错（界面上就是「这本没了，刷新一下」）。
    pub fn load(&self, id: &str) -> Result<CodeBook, String> {
        if self.db {
            return db::load_book(self, id);
        }
        self.ensure_seeded()?;
        let id = sanitize_id(id);
        if id.is_empty() {
            return Err("没给代号表 id".to_string());
        }
        let path = self.book_path(&id);
        if !path.is_file() {
            return Err(format!("找不到代号表「{id}」"));
        }
        load_file(&path)
    }

    /// 存一册：校验 → 补 id / 版本 → 原子写。返回**实际落盘的 id**与「不挡保存的警告」（别名冲突等）。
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
            return Err("这册一条代号都没有，存下去没有意义".to_string());
        }
        if self.db {
            db::save_book(&book)?;
            return Ok((book.id, warnings));
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("代号表目录建不出来：{e}"))?;
        let text = serde_json::to_string_pretty(&book).map_err(|e| format!("序列化失败：{e}"))?;
        crate::catalog::write_atomic(&self.book_path(&book.id), text.as_bytes())?;
        Ok((book.id, warnings))
    }

    /// 删一册：挪进 `data/terminal-codes/.trash/`（不真删）。
    pub fn delete(&self, id: &str) -> Result<PathBuf, String> {
        let id = sanitize_id(id);
        if id.is_empty() {
            return Err("没给代号表 id".to_string());
        }
        if id == self.current_id() {
            return Err("这一册正在用，先切到别的册子再删".to_string());
        }
        if self.db {
            return db::delete_book(self, &id);
        }
        let path = self.book_path(&id);
        if !path.is_file() {
            return Err(format!("找不到代号表「{id}」"));
        }
        let dir = self.trash_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("回收目录建不出来：{e}"))?;
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
        let target = dir.join(format!("{id}-{stamp}.json"));
        std::fs::rename(&path, &target).map_err(|e| format!("代号表挪进回收目录失败：{e}"))?;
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

    /// 导入一份 JSON 文本（从别的电脑 / 手上那张表）。id 撞了自动加序号，不覆盖。
    pub fn import_text(&self, text: &str) -> Result<CodeBook, String> {
        let mut book: CodeBook = serde_json::from_str(text.trim())
            .map_err(|e| format!("这段 JSON 读不出一册代号表：{e}"))?;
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
                return Err("同名代号表太多了，先删几册".to_string());
            }
        }
        book.id = candidate;
        book.source = "导入".to_string();
        self.save(&book)?;
        self.load(&book.id)
    }

    /// 当前用哪一册。文件不在 / 指向不存在的册子时退回第一册（并顺手写回）。
    pub fn current_id(&self) -> String {
        // 首次启动时目录还是空的：先落种子，再把第一册写成当前（免得界面拿到空 id）
        let _ = self.ensure_seeded();
        let id = self.current_id_readonly();
        if !id.is_empty() {
            let _ = self.write_current(&id);
        }
        id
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
        // 退回第一册（目录里第一个 json，按名字排 —— 内置两册里 `din` 在前）
        let mut names: Vec<String> = if self.db {
            code_book_db::ids(code_book_db::KIND_TERMINAL).unwrap_or_default()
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
            code_book_db::exists(code_book_db::KIND_TERMINAL, id).unwrap_or(false)
        } else {
            self.book_path(id).is_file()
        }
    }

    fn write_current(&self, id: &str) -> Result<(), String> {
        let text = serde_json::json!({ "current": id }).to_string();
        crate::catalog::write_atomic(&self.current_file, text.as_bytes())
    }

    /// 切换当前册。指向不存在的册子直接拒（不能让界面以为切成功了）。
    pub fn set_current(&self, id: &str) -> Result<String, String> {
        let id = sanitize_id(id);
        if id.is_empty() || !self.book_exists(&id) {
            return Err(format!("找不到代号表「{id}」"));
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
    let bytes = std::fs::read(path).map_err(|e| format!("读不到代号表：{e}"))?;
    // 文件可能是用户手改过的（记事本另存过就是 GBK/UTF-16），读不出来不该整页崩。
    let text = String::from_utf8_lossy(&bytes)
        .trim_start_matches('\u{feff}')
        .to_string();
    let mut book: CodeBook =
        serde_json::from_str(&text).map_err(|e| format!("代号表格式不对：{e}"))?;
    if book.version > BOOK_VERSION {
        return Err(format!(
            "这册代号表是更新版本（{}）存的，当前程序只认到 {BOOK_VERSION}；先升级程序再打开",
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

/// 规范化条目：去空、去重（代号不区分大小写）、裁掉别名里的空项。
///
/// 返回警告（**不挡保存**）：同一册里别名和别人的代号撞车。用户要求「不严格」——
/// 撞了取先出现的那条，把冲突列出来让人自己决定要不要清。
pub fn normalize(book: &mut CodeBook) -> Vec<String> {
    let mut warnings = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut kept: Vec<CodeEntry> = Vec::new();
    for mut entry in book.entries.drain(..) {
        entry.code = entry.code.trim().to_string();
        entry.name = entry.name.trim().to_string();
        entry.group = entry.group.trim().to_string();
        entry.note = entry.note.trim().to_string();
        entry.kind = entry.kind.trim().to_string();
        entry.dir = entry.dir.trim().to_string();
        entry.aliases = entry
            .aliases
            .into_iter()
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .collect();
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

    // 别名撞别人的代号 / 别人的别名：不挡，只报（认的时候取先出现的）
    let mut claimed: Vec<(String, String)> = kept
        .iter()
        .map(|e| (e.code.to_lowercase(), e.code.clone()))
        .collect();
    for entry in &kept {
        for alias in &entry.aliases {
            let key = alias.to_lowercase();
            if key == entry.code.to_lowercase() {
                continue;
            }
            match claimed.iter().find(|(k, _)| *k == key) {
                Some((_, owner)) if *owner != entry.code => warnings.push(format!(
                    "{} 的别名「{alias}」和 {owner} 撞了；认的时候取先出现的那条",
                    entry.code
                )),
                Some(_) => {}
                None => claimed.push((key, entry.code.clone())),
            }
        }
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
    format!("book-{}", chrono::Local::now().format("%Y%m%d-%H%M%S"))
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
#[path = "terminal_tests.rs"]
mod tests;
