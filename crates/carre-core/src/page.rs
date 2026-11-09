//! 一个工具页 = 一套自己的数据 + 指向一个模板。
//!
//! 页面落在 `carre/data/pages/<页名>.json`。侧栏扫这个目录得到「有哪些页」，
//! 所以加一页（制图标准 / 零件数据 / 检验记录…）不用改 Rust。
//!
//! 条目里的值统一是 `键 → 原样 JSON`，由模板决定怎么显示。这样换模板、
//! 改类型都不会动到存量数据；模板删掉的块，值还在（`orphans` 会报出来）。
//!
//! `id` 是内部主键（随机短串），`标题` 才是列表上那行。同规格不同供应商
//! 这类场景里编号会重复，拿编号当主键会打架。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::block::{as_text, is_empty_value};
use crate::paths;
use crate::template::{safe_name, ColumnDef, Level, Problem, Template};

/// 当前页面格式版本。真正的常量在 `crate::schema`，别在这里另起一个数值。
pub const FORMAT_VERSION: u32 = crate::schema::PAGE_VERSION;

fn version_default() -> u32 {
    FORMAT_VERSION
}

/// 一个条目。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Entry {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "标题", default)]
    pub title: String,
    /// 块的值：`键 → 值`。值的形状由类型决定，这里不校验。
    #[serde(rename = "块", default)]
    pub blocks: Map<String, Value>,
    /// 表数据（行），列定义在模板里；模板说「列不固定」时列定义在下面那个字段。
    #[serde(rename = "表", default, skip_serializing_if = "Option::is_none")]
    pub table: Option<Value>,
    /// 这一条自己的列定义 —— 只在模板开了「列不固定」时有值。
    ///
    /// 同一条模板下，这一条可以是「规格 / 基本尺寸 / 公差」三列，那一条
    /// 可以是「供应商 / 单价 / 交期」三列，互不影响。模板关着这个开关时
    /// 一律用模板的列，这里留空（存量数据也是空的，语义一样）。
    #[serde(rename = "表列", default, skip_serializing_if = "Vec::is_empty")]
    pub table_columns: Vec<ColumnDef>,
    /// 这一条的表按哪一列对行。
    ///
    /// 模板里把 `行键列` 定死了就用模板的；留空（不固定的表）时，新建条目
    /// 这一步才挑一列记在这儿 —— 同一条模板下，这一条按「规格代号」对行、
    /// 那一条按「供应商」对行都行。
    #[serde(rename = "行键列", default, skip_serializing_if = "String::is_empty")]
    pub key_column: String,
    #[serde(rename = "更新时间", default)]
    pub updated: String,
    /// 这一条的表是否「整栏」（独占一行）。`None` = 跟随模板的「整栏」默认。
    ///
    /// 表格怎么摆是「这一份数据怎么看」的问题，同一条模板下这一条想铺满、
    /// 那一条想跟别的块并排都行；所以跟「行键列」一样记在条目上，模板的值
    /// 只是新建条目时的起点。
    #[serde(rename = "表整栏", default, skip_serializing_if = "Option::is_none")]
    pub table_full_width: Option<bool>,
    /// 这一条的表列宽（像素）。`0` = 用模板的「统一列宽」。
    #[serde(rename = "表列宽", default, skip_serializing_if = "is_zero_f32")]
    pub table_col_width: f32,
    /// 这一条的表行高（像素）。`0` = 用模板的「行高」。
    #[serde(rename = "表行高", default, skip_serializing_if = "is_zero_f32")]
    pub table_row_height: f32,
    /// 这一条的表内容对齐。`None` = 跟随模板的「内容对齐」。
    #[serde(rename = "表对齐", default, skip_serializing_if = "Option::is_none")]
    pub table_align: Option<crate::template::TableAlign>,
    /// 列宽自适应：每一列都按「表头 + 内容里最长的格子」算宽，忽略列宽设置。
    #[serde(
        rename = "表自适应列宽",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub table_auto_width: bool,
}

fn is_zero_f32(value: &f32) -> bool {
    *value <= 0.0
}

impl Entry {
    /// 新建一条空条目，id 立刻分配好（列表要用它当行 key）。
    pub fn new(title: &str) -> Self {
        Self {
            id: fresh_id(),
            title: title.trim().to_string(),
            ..Self::default()
        }
    }

    pub fn value(&self, key: &str) -> Option<&Value> {
        self.blocks.get(key)
    }

    /// 写一个值；值算空就直接删键，省得文件里堆一堆 `""`。
    pub fn set(&mut self, key: &str, value: Value) {
        if is_empty_value(Some(&value)) {
            self.blocks.remove(key);
        } else {
            self.blocks.insert(key.to_string(), value);
        }
    }

    pub fn clear(&mut self, key: &str) {
        self.blocks.remove(key);
    }

    /// 这一条的表实际用哪几列。
    ///
    /// - 模板没开「列不固定」→ 一律用模板的列（改模板，所有条目跟着变）
    /// - 模板开了 → 用这一条自己的；自己还没定（新建、老数据）就先拿模板
    ///   那份「初始列」顶上，改一次列就落到这一条身上了
    pub fn effective_columns(&self, template: Option<&Template>) -> Vec<ColumnDef> {
        let def = template.and_then(|t| t.table.as_ref());
        let Some(def) = def else {
            return self.table_columns.clone();
        };
        if !def.columns_open() {
            return def.columns.clone();
        }
        if !self.table_columns.is_empty() {
            return self.table_columns.clone();
        }
        def.columns.clone()
    }

    /// 这一条的表实际按哪一列对行：模板定死的优先，其次条目自己挑的。
    /// 都没定就退回第一列（老数据 / 老模板的行为）。
    pub fn table_key_column(&self, template: Option<&Template>) -> String {
        let Some(def) = template.and_then(|t| t.table.as_ref()) else {
            return self.key_column.clone();
        };
        // 列可能只在这一条里有，必须拿「这一条的实际列」来对
        def.effective_key_column_in(&self.effective_columns(template), &self.key_column)
    }

    /// 这一条的表是否整栏：条目自己定过就用条目的，否则退回模板的默认。
    pub fn table_full_width(&self, def: &crate::template::TableDef) -> bool {
        self.table_full_width.unwrap_or(def.full_width)
    }

    /// 这一条的表列宽：条目写了（>0）就用条目的，否则用模板的「统一列宽」。
    pub fn table_col_width(&self, def: &crate::template::TableDef) -> f32 {
        if self.table_col_width > 0.0 {
            self.table_col_width
        } else {
            def.default_col_width
        }
    }

    /// 这一条的表行高：条目写了（>0）就用条目的，否则用模板的「行高」。
    pub fn table_row_height(&self, def: &crate::template::TableDef) -> f32 {
        if self.table_row_height > 0.0 {
            self.table_row_height
        } else {
            def.row_height
        }
    }

    /// 这一条的表内容对齐：条目定过就用条目的，否则用模板的「内容对齐」。
    pub fn table_align(&self, def: &crate::template::TableDef) -> crate::template::TableAlign {
        self.table_align.unwrap_or(def.align)
    }

    /// 表里这一行的键值（按实际行键列取）。对不上就是空串。
    pub fn row_key(&self, row: &Value, template: Option<&Template>) -> String {
        let column = self.table_key_column(template);
        if column.is_empty() {
            return String::new();
        }
        row.get(&column)
            .map(|value| crate::block::as_text(Some(value)))
            .unwrap_or_default()
    }

    /// 列表上显示的那行：没写标题就退到模板第一个有值的块。
    ///
    /// 用标题而不是第一个块，是因为「同规格不同供应商」这种数据里
    /// 第一块往往一样，一列下来分不清谁是谁。
    pub fn display_title(&self, template: Option<&Template>) -> String {
        let title = self.title.trim();
        if !title.is_empty() {
            return title.to_string();
        }
        let Some(template) = template else {
            return self.id.clone();
        };
        for block in &template.blocks {
            let text = as_text(self.blocks.get(&block.key));
            if !text.trim().is_empty() {
                return clip(&text, 24);
            }
        }
        "（空白条目）".to_string()
    }

    /// 有没有任何内容（体检里用来找空条目）。
    pub fn is_blank(&self) -> bool {
        self.title.trim().is_empty()
            && self.blocks.values().all(|v| is_empty_value(Some(v)))
            && self
                .table
                .as_ref()
                .map(|v| is_empty_value(Some(v)))
                .unwrap_or(true)
    }
}

/// 一个工具页。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Page {
    #[serde(rename = "格式版本", default = "version_default")]
    pub version: u32,
    #[serde(rename = "名称", default)]
    pub name: String,
    /// 引用的模板名（= 模板文件名主干）。空表示还没选。
    ///
    /// 只用来「按名字兜底」和给人看：模板改名后这里会过期，真正认模板的是
    /// 下面那个 ID（见 `template::resolve_for_page`）。
    #[serde(rename = "模板", default)]
    pub template: String,
    /// 引用模板的稳定 ID。老页面没有这个字段，第一次打开时按上面的名字补上。
    #[serde(rename = "模板ID", default)]
    pub template_id: String,
    /// 侧栏图标：先用一个汉字（「标」「零」），省得引图标资源。
    #[serde(rename = "图标", default)]
    pub icon: String,
    #[serde(rename = "说明", default)]
    pub note: String,
    #[serde(rename = "条目", default)]
    pub entries: Vec<Entry>,
}

/// 页面列举用的一条摘要。
#[derive(Clone, Debug)]
pub struct PageMeta {
    pub name: String,
    pub title: String,
    pub template: String,
    /// 侧栏图标（一个汉字）。空则由标题首字代替。
    pub icon: String,
    pub entries: usize,
    /// 文件修改时间 `2026-10-22 19:40`，列表按它倒序。
    pub modified: String,
    pub error: Option<String>,
}

/// 一条孤儿数据：模板里已经没有这个键了，值还留着。
#[derive(Clone, Debug)]
pub struct Orphan {
    pub entry: String,
    pub title: String,
    pub key: String,
}

impl Page {
    pub fn new(name: &str, template: &str) -> Self {
        Self {
            version: FORMAT_VERSION,
            name: name.trim().to_string(),
            template: template.trim().to_string(),
            template_id: String::new(),
            icon: String::new(),
            note: String::new(),
            entries: Vec::new(),
        }
    }

    pub fn title(&self) -> String {
        let name = self.name.trim();
        if name.is_empty() {
            "未命名页".to_string()
        } else {
            name.to_string()
        }
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.id == id)
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn entry_mut(&mut self, id: &str) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    /// 分配一个本页没被占用的 id。
    pub fn next_id(&self) -> String {
        let mut id = fresh_id();
        let mut guard = 0;
        while self.entries.iter().any(|e| e.id == id) {
            id = fresh_id();
            guard += 1;
            if guard > 16 {
                // 基本不可能走到；真撞上了也得给个不冲突的
                id = format!("{}-{}", id, self.entries.len());
                break;
            }
        }
        id
    }

    /// 新增一条。id 空或跟已有条目撞了就重新分配，免得悄悄覆盖别人的数据。
    pub fn add(&mut self, mut entry: Entry) -> usize {
        if entry.id.trim().is_empty() || self.index_of(&entry.id).is_some() {
            entry.id = self.next_id();
        }
        if entry.updated.is_empty() {
            entry.updated = now_text();
        }
        self.entries.push(entry);
        self.entries.len() - 1
    }

    /// 按 id 更新（找不到就当新增）。返回下标。
    ///
    /// 顺带把「更新时间」刷成现在 —— 界面不必自己记着刷，漏一次时间就不准了。
    pub fn upsert(&mut self, mut entry: Entry) -> usize {
        entry.updated = now_text();
        match self.index_of(&entry.id) {
            Some(index) => {
                self.entries[index] = entry;
                index
            }
            None => self.add(entry),
        }
    }

    pub fn remove(&mut self, id: &str) -> Option<Entry> {
        let index = self.index_of(id)?;
        Some(self.entries.remove(index))
    }

    /// 模板里没有的键，但数据里还有值 —— 「删块不删数据」的那一半。
    ///
    /// 报出来是为了让人知道：这些值还在文件里，想找回就建一个同名块。
    pub fn orphans(&self, template: &Template) -> Vec<Orphan> {
        let mut out = Vec::new();
        for entry in &self.entries {
            for (key, value) in &entry.blocks {
                if template.block(key).is_none() && !is_empty_value(Some(value)) {
                    out.push(Orphan {
                        entry: entry.id.clone(),
                        title: entry.display_title(Some(template)),
                        key: key.clone(),
                    });
                }
            }
        }
        out
    }

    /// 必填但空着的块，返回 `(条目 id, 块键)`（页面体检用）。
    pub fn missing_required(&self, template: &Template) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for entry in &self.entries {
            for key in missing_required_keys(entry, template) {
                out.push((entry.id.clone(), key));
            }
        }
        out
    }

    /// **正在保存的这一条**缺哪些必填块，返回显示名（`save_entry` 拿它挡保存）。
    ///
    /// 两条例外，都是「按字面查会把正常操作卡死」的那种：
    ///
    /// - 页里还没有这个 id（新建）→ 不查。新建出来的是一条空壳，一建就查等于
    ///   不让人建条目（`add_entry` 是先存空条目再进编辑态的）。
    /// - 动作块不算（脚本 / 宏 / 复制 / 判断 / 知识工程）：它们的值来自运行结果
    ///   或别的块，勾了必填也永远填不出来。排版块同理（它们本来就不占数据）。
    pub fn missing_required_of(&self, entry: &Entry, template: &Template) -> Vec<String> {
        let known = self.entries.iter().any(|item| item.id == entry.id);
        if !known {
            return Vec::new();
        }
        missing_required_keys(entry, template)
            .into_iter()
            .map(|key| {
                template
                    .blocks
                    .iter()
                    .find(|block| block.key == key)
                    .map(|block| block.title().to_string())
                    .unwrap_or(key)
            })
            .collect()
    }

    /// 页面体检。`Error` 挡保存，其余只提示。
    pub fn validate(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        if self.name.trim().is_empty() {
            out.push(Problem::error("页面还没有名字"));
        }
        if self.template.trim().is_empty() {
            out.push(Problem::warn("还没选模板，选一个才能按块录入"));
        }
        let mut seen: Vec<&str> = Vec::new();
        for entry in &self.entries {
            if entry.id.trim().is_empty() {
                out.push(Problem::error(format!(
                    "有条目没有 id（标题：{}）",
                    entry.display_title(None)
                )));
            } else if seen.contains(&entry.id.as_str()) {
                out.push(Problem::error(format!("条目 id「{}」重复了", entry.id)));
            } else {
                seen.push(&entry.id);
            }
            if entry.is_blank() {
                out.push(Problem::warn(format!(
                    "空白条目：{}",
                    entry.display_title(None)
                )));
            }
            for key in entry.blocks.keys() {
                if let Err(msg) = crate::block::BlockDef::check_key(key) {
                    out.push(Problem::error(format!("条目里的键「{key}」不合格：{msg}")));
                }
            }
        }
        out
    }

    pub fn first_error(&self) -> Option<String> {
        self.validate()
            .into_iter()
            .find(|p| p.level == Level::Error)
            .map(|p| p.text)
    }
}

/// 这一条里「必填但空着」的块键。
///
/// 只认人手填的类型：动作块的值是运行结果或别的块的副本，勾了必填也填不出来；
/// 小标题 / 分隔线压根不占数据。
fn missing_required_keys(entry: &Entry, template: &Template) -> Vec<String> {
    template
        .blocks
        .iter()
        .filter(|block| block.required && block.kind.is_input() && !block.kind.is_action())
        .filter(|block| is_empty_value(entry.blocks.get(&block.key)))
        .map(|block| block.key.clone())
        .collect()
}

/// 把长文本截断成一行（列表用）。
fn clip(text: &str, max_chars: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = flat.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

/// 纳秒时间戳转 36 进制：7 位左右，肉眼可读，不引 rand 依赖。
pub fn fresh_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut n = (nanos % (1u128 << 44)) as u64;
    if n == 0 {
        return "0".to_string();
    }
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = String::new();
    while n > 0 {
        out.push(DIGITS[(n % 36) as usize] as char);
        n /= 36;
    }
    out
}

pub fn now_text() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

// ---------------------------------------------------------------------------
// 文件读写
// ---------------------------------------------------------------------------

pub fn page_path(name: &str) -> Result<PathBuf, String> {
    let file = safe_name(name)?;
    Ok(paths::pages_dir().join(format!("{file}.json")))
}

pub fn load_page(name: &str) -> Result<Page, String> {
    load_page_from(&page_path(name)?)
}

pub fn load_page_from(path: &Path) -> Result<Page, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("页面读不出来：{e}"))?;
    let text = text.trim_start_matches('\u{feff}');
    let mut page: Page = serde_json::from_str(text).map_err(|e| format!("页面格式不对：{e}"))?;
    if page.name.trim().is_empty() {
        page.name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
    }
    // 比本机新的页面不读：读了再存会把新字段冲掉（见 `schema`）。
    crate::schema::check(&format!("页面「{}」", page.name), page.version, FORMAT_VERSION)?;
    Ok(page)
}

pub fn save_page(page: &Page) -> Result<PathBuf, String> {
    if let Some(err) = page.first_error() {
        return Err(err);
    }
    let path = page_path(&page.name)?;
    save_page_to(page, &path)?;
    Ok(path)
}

pub fn save_page_to(page: &Page, path: &Path) -> Result<(), String> {
    let _guard = crate::store::write_guard();
    save_page_to_locked(page, path)
}

/// 真正写盘（**调用方必须已经持有写锁**）。见 `crate::store`。
fn save_page_to_locked(page: &Page, path: &Path) -> Result<(), String> {
    crate::schema::refuse_downgrade(path, FORMAT_VERSION)?;
    let text = serde_json::to_string_pretty(page).map_err(|e| format!("页面序列化失败：{e}"))?;
    crate::catalog::write_atomic(path, format!("{text}\n").as_bytes())
}

/// 在写锁里做一次「读整页 → 你改 → 写回」，返回你给的返回值。
///
/// **改一整份页面就该用它**，不要自己在外面 `load_page` 了再 `save_page`：
/// 那样锁只盖住写那一瞬间，中间的读和改之间别的命令能插进来，后写的那个把
/// 先写的整份覆盖掉（详见 `crate::store` 的文件头）。
///
/// 闭包返回 `Err` 时**不写盘**，页面留在原样 —— 校验不通过就该什么都不发生。
///
/// ```ignore
/// page::update(&name, |page| {
///     page.upsert(entry);
///     Ok(())
/// })?;
/// ```
///
/// 注意：闭包里**别**再调 `save_page`（锁不可重入，会死锁）。
pub fn update<T>(
    name: &str,
    f: impl FnOnce(&mut Page) -> Result<T, String>,
) -> Result<T, String> {
    let _guard = crate::store::write_guard();
    let old_path = page_path(name)?;
    let mut page = load_page(name)?;
    let before = serde_json::to_vec_pretty(&page).ok();
    let out = f(&mut page)?;
    if let Some(err) = page.first_error() {
        return Err(err);
    }
    // 名字被闭包改掉时（"改名"那种操作）写到新路径，顺手把旧文件删掉
    let target = page_path(&page.name)?;
    let after = serde_json::to_vec_pretty(&page).map_err(|e| format!("页面序列化失败：{e}"))?;
    // 闭包什么都没改就别写盘：省一次 IO，也免得把修改时间顶新 ——
    // 页面列表是按修改时间倒序的，"点开看一眼"不该让它跳到最前面。
    if target == old_path && before.as_deref() == Some(after.as_slice()) {
        return Ok(out);
    }
    save_page_to_locked(&page, &target)?;
    if target != old_path && old_path.exists() {
        let _ = std::fs::remove_file(&old_path);
    }
    Ok(out)
}

/// 列出所有页面，按修改时间倒序（最近动过的排前面）。
pub fn list_pages() -> Vec<PageMeta> {
    let dir = paths::pages_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if stem.is_empty() || stem.ends_with(".tmp") {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .map(|t| {
                chrono::DateTime::<chrono::Local>::from(t)
                    .format("%Y-%m-%d %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        match load_page_from(&path) {
            Ok(p) => out.push(PageMeta {
                name: stem.to_string(),
                title: p.title(),
                template: p.template.clone(),
                icon: p.icon.clone(),
                entries: p.entries.len(),
                modified,
                error: None,
            }),
            Err(err) => out.push(PageMeta {
                name: stem.to_string(),
                title: stem.to_string(),
                template: String::new(),
                icon: String::new(),
                entries: 0,
                modified,
                error: Some(err),
            }),
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

/// 哪些页面正在用这个模板 —— 删/改名前提示用（引用了就先把页面换过去）。
pub fn pages_using_template(template: &str) -> Vec<String> {
    list_pages()
        .into_iter()
        .filter(|p| p.template == template)
        .map(|p| p.title)
        .collect()
}

/// 改工具页的名字（改文件名 `pages/<页名>.json`，图标 / 标题不动）。
///
/// 要一起办的还有两件事，少一件这一页就「图全丢」：
/// 1. 图片目录 `pages/media/<页名>/` 跟着改名；
/// 2. 块里存的 `media/<页名>/x.png` 前缀跟着重写。
///
/// 先写新文件、再删旧文件：中途断了只是多一份副本，不会一条数据都不剩。
/// 返回（新页名, 新文件路径）；名字没变就什么都不做。
pub fn rename_page(old_name: &str, new_name: &str) -> Result<(String, PathBuf), String> {
    let old_file = safe_name(old_name)?;
    let new_file = safe_name(new_name)?;
    let old_path = page_path(&old_file)?;
    if old_file == new_file {
        return Ok((new_file, old_path));
    }
    if page_path(&new_file)?.exists() {
        return Err(format!("已经有一个叫「{new_file}」的页面了"));
    }

    let mut page = load_page_from(&old_path)?;
    page.name = new_file.clone();
    for entry in &mut page.entries {
        for (_, value) in entry.blocks.iter_mut() {
            crate::media::retarget_page_paths(value, &old_file, &new_file);
        }
        if let Some(table) = entry.table.as_mut() {
            crate::media::retarget_page_paths(table, &old_file, &new_file);
        }
    }
    let new_path = page_path(&new_file)?;
    save_page_to(&page, &new_path)?;
    if let Err(err) = delete_page(&old_file) {
        // 旧文件删不掉：撤掉新文件，别留两份看着一样的页
        let _ = delete_page(&new_file);
        return Err(format!("旧页面文件挪不走：{err}"));
    }
    // 图片目录改名失败不影响页面本身（图会变成「读不出来」），但要说清楚
    crate::media::rename_page_dir(&old_file, &new_file)?;
    Ok((new_file, new_path))
}

// ---- 拆出来的两块 ----
//
// 页面本身（结构 / 存读 / 改名）在本文件；回收站和工具页各自一个子模块，
// `pub use` 出去以后外面照旧写 `page::delete_page`。
mod recycle;
mod tool_page;

pub use recycle::*;
pub use tool_page::*;

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
