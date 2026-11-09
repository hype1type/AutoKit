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

/// 回收目录：`pages/.trash/`。
pub fn trash_dir() -> PathBuf {
    paths::pages_dir().join(".trash")
}

/// 回收站里的工具页：带「几条数据 / 用的哪个模板」。
pub fn trash_list() -> Vec<crate::trash::FileItem> {
    let mut items = crate::trash::list(&trash_dir());
    for item in &mut items {
        item.note = match load_page_from(&item.path) {
            Ok(p) => {
                let template = if p.template.trim().is_empty() {
                    "没绑模板".to_string()
                } else {
                    format!("模板 {}", p.template)
                };
                format!("{} 条 · {template}", p.entries.len())
            }
            Err(_) => "读不出来".to_string(),
        };
    }
    items
}

/// 回收站里跟这份页面文件同批次的图片目录。
///
/// 先按文件名主干精确找（新版本删页时两份已经同名了）；找不到再按
/// 「`<页名>-`」前缀找时间戳最新的一份 —— 旧版本删页时 json 和图片目录
/// 各取了一次时间戳，能差几毫秒，那时候删的页只能靠前缀配。
fn media_trash_for(item: &crate::trash::FileItem) -> Option<PathBuf> {
    let root = paths::pages_dir().join("media").join(".trash");
    let stem = item.path.file_stem().and_then(|s| s.to_str())?.to_string();
    let exact = root.join(&stem);
    if exact.is_dir() {
        return Some(exact);
    }
    let prefix = format!("{}-", item.name.trim());
    if item.name.trim().is_empty() {
        return None;
    }
    let mut best: Option<(String, PathBuf)> = None;
    for entry in std::fs::read_dir(&root).ok()?.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with(&prefix) {
            continue;
        }
        if best
            .as_ref()
            .map(|(old, _)| name.as_str() > old.as_str())
            .unwrap_or(true)
        {
            best = Some((name, path));
        }
    }
    best.map(|(_, path)| path)
}

/// 把回收站里的一页还原回去（**连它的图片目录一起**）。
///
/// 删页时 `pages/<页>.json` 和 `pages/media/<页>/` 是同一时刻挪走的，回收站里
/// 两份文件名的主干一模一样；按这个配对，不用猜。
/// 图片目录挪不动（同名的已经在了）不影响页面本身，返回里说明一句。
pub fn restore_from_trash(
    item: &crate::trash::FileItem,
) -> Result<(String, Option<String>), String> {
    let media_trash = media_trash_for(item);
    let landed = crate::trash::restore(item, &paths::pages_dir())?;
    let name = crate::trash::landed_name(&landed);
    let mut warn = None;
    if let Some(media_trash) = media_trash.filter(|path| path.is_dir()) {
        let target = paths::pages_dir().join("media").join(&name);
        if target.exists() {
            warn = Some(format!(
                "页面回来了，但图片目录「{}」已经存在，图片没跟着回来（在 {}）",
                name,
                media_trash.display()
            ));
        } else if let Some(parent) = target.parent() {
            let _ = std::fs::create_dir_all(parent);
            if std::fs::rename(&media_trash, &target).is_err() {
                warn = Some(format!(
                    "页面回来了，图片目录没挪回来（在 {}）",
                    media_trash.display()
                ));
            }
        }
    }
    Ok((name, warn))
}

/// 永久删除回收站里的一页：页面 json 和它那批图片目录一起删。
///
/// 这是**不可恢复**的 —— 界面上要先确认。图片目录按 `<页名>-<时间戳>` 配对，
/// 跟还原用的是同一套规则。
pub fn purge_from_trash(item: &crate::trash::FileItem) -> Result<(), String> {
    // 先找图片目录再删 json：配对要用到文件名。
    let media_trash = media_trash_for(item);
    crate::trash::purge(item)?;
    if let Some(media_trash) = media_trash.filter(|path| path.is_dir()) {
        std::fs::remove_dir_all(&media_trash)
            .map_err(|e| format!("页面删了，图片目录删不掉（{}）：{e}", media_trash.display()))?;
    }
    Ok(())
}

/// 清空工具页回收站：页面 json + 挪过去的图片一起删。返回（页数, 字节）。
///
/// `media/.trash/` 里的**目录**都是删页时整目录挪进来的、散**文件**是「清理未引用
/// 图片」挪进来的单张；两者都只属于这一栏，所以一起清掉，别留一堆看不见的残渣。
pub fn purge_all() -> Result<(usize, u64), String> {
    let (count, bytes) = crate::trash::purge_dir(&trash_dir())?;
    let media_trash = paths::pages_dir().join("media").join(".trash");
    let failed = purge_media_trash(&media_trash);
    if failed.is_empty() {
        return Ok((count, bytes));
    }
    // 以前这里是 `let _ = remove_*`：图片还占着几百兆，界面照样弹「已清空」。
    // 清不掉的必须说出来 —— 用户据此才知道是文件被占用、还是该重开程序。
    Err(format!(
        "清空了 {count} 份，但图片回收目录还有 {} 项删不掉（{}）",
        failed.len(),
        failed.join("；")
    ))
}

/// 清空 `media/.trash/`，返回删不掉的项（附原因）。
fn purge_media_trash(dir: &Path) -> Vec<String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        // 目录不在 = 本来就没东西可清
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(err) => return vec![format!("{}：{err}", dir.display())],
    };
    let mut failed = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let result = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        if let Err(err) = result {
            failed.push(format!("{}：{err}", path.display()));
        }
    }
    failed
}

/// 条目回收目录：`pages/.trash/entries/`。跟「删掉的工具页」分开，因为它俩
/// 的粒度不同 —— 一页是一整份 json，一条只是页里的一行。
pub fn entry_trash_dir() -> PathBuf {
    trash_dir().join("entries")
}

/// 被删条目的回收文件：包一层，记下它原来属于哪一页，还原时才知道放回哪。
#[derive(Serialize, Deserialize)]
struct EntryTrashFile {
    /// 原页面名。
    #[serde(rename = "页面", default)]
    page: String,
    /// 条目本身。
    #[serde(rename = "条目")]
    entry: Entry,
}

/// 把一条条目挪进回收站（不删，只挪）。返回它在回收站里的文件名主干。
///
/// 文件名叫 `<标题>-<时间戳>.json`，和工具页 / 模板的回收站同一套约定；
/// 标题里可能有非法文件名字符，这里只取能安全当名字的前 40 个字符，
/// 取不到就用「未命名条目」。
pub fn trash_entry(page_name: &str, entry: &Entry) -> Result<PathBuf, String> {
    let dir = entry_trash_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("条目回收目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let title = entry
        .title
        .trim()
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .take(40)
        .collect::<String>();
    let stem = if title.is_empty() {
        "未命名条目".to_string()
    } else {
        title
    };
    let target = dir.join(format!("{stem}-{stamp}.json"));
    let payload = EntryTrashFile {
        page: page_name.to_string(),
        entry: entry.clone(),
    };
    let text =
        serde_json::to_string_pretty(&payload).map_err(|e| format!("条目序列化失败：{e}"))?;
    std::fs::write(&target, text).map_err(|e| format!("条目写不进回收站：{e}"))?;
    Ok(target)
}

/// 列出条目回收站里的条目，note 填「原来属于哪一页」。
pub fn entry_trash_list() -> Vec<crate::trash::FileItem> {
    let mut items = crate::trash::list(&entry_trash_dir());
    for item in &mut items {
        item.note = match std::fs::read_to_string(&item.path) {
            Ok(text) => {
                match serde_json::from_str::<EntryTrashFile>(text.trim_start_matches('\u{feff}')) {
                    Ok(payload) => {
                        if payload.page.trim().is_empty() {
                            "来源页不明".to_string()
                        } else {
                            format!("来自「{}」", payload.page)
                        }
                    }
                    Err(_) => "读不出来".to_string(),
                }
            }
            Err(_) => "读不出来".to_string(),
        };
    }
    items
}

/// 把回收站里的一条条目还原回原页面（追加到末尾，重分配 id）。
///
/// 原页面已经不在了就报错：没法凭空猜放哪，让用户自己处理。
pub fn restore_entry_from_trash(item: &crate::trash::FileItem) -> Result<String, String> {
    let text = std::fs::read_to_string(&item.path).map_err(|e| format!("条目读不出来：{e}"))?;
    let payload: EntryTrashFile = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("条目格式不对：{e}"))?;
    let page_name = payload.page.trim();
    if page_name.is_empty() {
        return Err("这条条目没记下来源页，手动到回收目录里处理".to_string());
    }
    // 「读页面 → 加一条 → 写回」要在锁里，不然和同时进行的编辑互相覆盖
    let mut entry = payload.entry.clone();
    entry.id.clear();
    let title = entry.title.clone();
    update(page_name, |page| {
        page.add(entry);
        Ok(())
    })?;
    // 页面确实写进去了才清回收站里的那份；反过来的话写失败就等于永久删了
    crate::trash::purge(item)?;
    Ok(if title.trim().is_empty() {
        format!("「{page_name}」里加回一条")
    } else {
        format!("「{title}」回到「{page_name}」")
    })
}

/// 永久清空条目回收站。返回（条数, 字节）。
pub fn purge_entry_trash() -> Result<(usize, u64), String> {
    crate::trash::purge_dir(&entry_trash_dir())
}

/// 删页面：挪进 `pages/.trash/`。整页数据动辄几百条，直接删太狠。
pub fn delete_page(name: &str) -> Result<PathBuf, String> {
    let path = page_path(name)?;
    let dir = trash_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("回收目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("页面");
    let target = dir.join(format!("{stem}-{stamp}.json"));
    std::fs::rename(&path, &target).map_err(|e| format!("页面挪进回收目录失败：{e}"))?;
    Ok(target)
}

/// 新建一个工具页：**页面 + 它会锁定的模板一起写**。
///
/// 两件事必须一起成功：只写了页面而模板没写成，那一页打开就是一片空白，
/// 用户还得自己去猜原因。所以先写模板、再写页面，任一步失败都把已写的挪回去。
///
/// 模板名默认跟页面同名（`页名.json`），重名就加序号，绝不覆盖已有的模板文件。
pub fn create_tool_page(
    page_name: &str,
    note: &str,
    blocks: Vec<crate::block::BlockDef>,
    table: Option<crate::template::TableDef>,
) -> Result<Page, String> {
    let page_name = page_name.trim();
    if page_name.is_empty() {
        return Err("页面名不能为空".to_string());
    }
    if page_path(page_name)?.exists() {
        return Err(format!("已经有一个叫「{page_name}」的页面了"));
    }
    // 模板名跟着页面走，撞了就加 2、3……
    let base = page_name.to_string();
    let mut n = 1;
    let template_name = loop {
        let candidate = if n == 1 {
            base.clone()
        } else {
            format!("{base}{n}")
        };
        let taken = crate::template::template_path(&candidate)
            .map(|p| p.exists())
            .unwrap_or(true);
        if !taken {
            break candidate;
        }
        n += 1;
    };

    let mut template = crate::template::Template::blank(&template_name);
    template.note = format!("工具页「{page_name}」的字段（随页面锁定）");
    template.blocks = blocks;
    template.table = table;
    template.locked = true;
    crate::template::save_template(&template)?;

    let mut page = Page::new(page_name, &template_name);
    page.template_id = template.id.clone();
    page.note = note.trim().to_string();
    page.icon = page_name
        .chars()
        .next()
        .map(|c| c.to_string())
        .unwrap_or_default();
    if let Err(err) = save_page(&page) {
        // 页面没写成，把刚建的模板也撤回去，别留一个没人用的孤儿文件
        let _ = crate::template::delete_template(&template_name);
        return Err(err);
    }
    Ok(page)
}

/// 删工具页：页面连同它锁定的模板一起挪进各自的 `.trash`。
///
/// 解锁的模板（「数据模板」里手工建的）不动 —— 可能还有别的页在用它。
/// **这一页的图片目录也一起挪走**：页面没了，`pages/media/<页名>/` 里的图没人
/// 再引用，留着只是白占磁盘（以前就是这么攒下一堆没人用的图）。
/// 返回一句给人看的说明。
pub fn delete_tool_page(name: &str) -> Result<String, String> {
    let page = load_page(name)?;
    let template = page.template.clone();
    // 页面 json 挪进回收站后拿到它的名字主干，图片目录**照着这个名字挪** ——
    // 还原 / 清空全靠这个名字配对，两边各取一次时间戳能差几毫秒，就配不上了。
    let trashed = delete_page(name)?;
    let stem = trashed
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_string();
    let images = crate::media::trash_page_dir(name, Some(&stem)).unwrap_or(None);
    let template_trash = if template.trim().is_empty() {
        None
    } else {
        match crate::template::load_template(&template) {
            Ok(t) if t.locked => crate::template::delete_template(&template).ok(),
            _ => None,
        }
    };
    let mut extras = Vec::new();
    if images.is_some() {
        extras.push("图片目录一起挪进 pages/media/.trash");
    }
    if template_trash.is_some() {
        extras.push("锁定的模板也一起挪走了");
    }
    Ok(format!(
        "「{}」和它的 {} 条数据一起挪进回收目录{}",
        page.title(),
        page.entries.len(),
        if extras.is_empty() {
            String::new()
        } else {
            format!("（{}）", extras.join("；"))
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{BlockDef, BlockKind};
    use crate::template::Starter;
    use serde_json::json;

    fn template() -> Template {
        Template::from_starter("零件数据", Starter::Part)
    }

    /// id 空或撞车时重新分配 —— 绝不能悄悄覆盖已有条目。
    #[test]
    fn add_never_overwrites() {
        let mut page = Page::new("页", "模板");
        let mut first = Entry::new("甲");
        first.id = "dup".to_string();
        page.add(first);

        let mut second = Entry::new("乙");
        second.id = "dup".to_string();
        let index = page.add(second);
        assert_ne!(page.entries[index].id, "dup");
        assert_eq!(page.entries.len(), 2);
        assert_eq!(page.entries[0].title, "甲");
    }

    /// upsert 按 id 更新、刷新时间；不存在则新增。
    #[test]
    fn upsert_updates_in_place() {
        let mut page = Page::new("页", "模板");
        let entry = Entry::new("甲");
        let id = entry.id.clone();
        page.add(entry);
        page.entries[0].updated.clear();

        let mut edit = page.entries[0].clone();
        edit.title = "甲2".to_string();
        let index = page.upsert(edit);
        assert_eq!(index, 0);
        assert_eq!(page.entries.len(), 1);
        assert_eq!(page.entries[0].id, id);
        assert_eq!(page.entries[0].title, "甲2");
        assert!(!page.entries[0].updated.is_empty());

        let mut fresh = Entry::new("丙");
        fresh.id = "brand-new".to_string();
        assert_eq!(page.upsert(fresh), 1);
    }

    /// 设成空值等于删键：文件里不留一堆 `""`。
    #[test]
    fn setting_empty_removes_key() {
        let mut entry = Entry::new("甲");
        entry.set("名称", json!("螺栓"));
        assert_eq!(entry.value("名称"), Some(&json!("螺栓")));
        entry.set("名称", json!("   "));
        assert!(entry.value("名称").is_none());
        entry.set("数量", json!(0));
        assert_eq!(entry.value("数量"), Some(&json!(0)));
    }

    /// 模板删掉的块，值还在，孤儿检查要报出来 —— 这是「删块不删数据」的凭据。
    #[test]
    fn orphans_report_values_without_block() {
        let mut t = template();
        let mut page = Page::new("页", "零件数据");
        let mut entry = Entry::new("M12");
        entry.set("名称", json!("六角头螺栓"));
        entry.set("旧字段", json!("还留着"));
        entry.set("空字段", json!(""));
        page.add(entry);

        let orphans = page.orphans(&t);
        assert_eq!(orphans.len(), 1);
        assert_eq!(orphans[0].key, "旧字段");
        assert_eq!(orphans[0].title, "M12");

        // 建回同名块，孤儿就归位了
        let mut block = crate::block::BlockDef::new("旧字段", BlockKind::Text);
        block.label = "旧字段".to_string();
        t.blocks.push(block);
        assert!(page.orphans(&t).is_empty());
    }

    /// 必填但空着的要能点出来（按条目 + 键）。
    #[test]
    fn missing_required_points_at_entries() {
        let t = template();
        let mut page = Page::new("页", "零件数据");
        page.add(Entry::new("没填名称的"));
        let missing = page.missing_required(&t);
        assert!(missing.iter().any(|(_, key)| key == "名称"));
    }

    /// 保存前查必填：返回的是**显示名**（弹窗里认得出是哪一项）。
    #[test]
    fn missing_required_of_names_the_field() {
        let mut t = template();
        for block in t.blocks.iter_mut() {
            if block.key == "名称" {
                block.label = "零件名称".to_string();
            }
        }
        let mut page = Page::new("页", "零件数据");
        let entry = Entry::new("没填名称的");
        page.add(entry.clone());
        assert_eq!(page.missing_required_of(&entry, &t), vec!["零件名称"]);

        let mut filled = entry.clone();
        filled.set("名称", json!("挡圈"));
        assert!(page.missing_required_of(&filled, &t).is_empty());
    }

    /// 新建的空壳不查：`add_entry` 是先存空条目再进编辑态的，
    /// 这里查了就没法新建条目。
    #[test]
    fn missing_required_of_skips_entries_not_in_page() {
        let t = template();
        let page = Page::new("页", "零件数据");
        let fresh = Entry::new("新条目");
        assert!(page.missing_required_of(&fresh, &t).is_empty());
    }

    /// 动作块勾了必填也不算缺：值来自运行结果 / 别的块，永远不会有内容。
    #[test]
    fn missing_required_ignores_action_and_layout_blocks() {
        let mut t = template();
        for kind in [BlockKind::Script, BlockKind::CatiaMacro, BlockKind::Heading] {
            let name = kind.as_str().to_string();
            let mut block = BlockDef::new(&name, kind);
            block.required = true;
            t.blocks.push(block);
        }
        let mut page = Page::new("页", "零件数据");
        let mut entry = Entry::new("只填了名称的");
        entry.set("名称", json!("挡圈"));
        page.add(entry.clone());
        assert!(page.missing_required_of(&entry, &t).is_empty());
    }

    /// 列表标题：有标题用标题，没标题退到第一个有值的块。
    #[test]
    fn display_title_falls_back_to_first_block() {
        let t = template();
        let mut entry = Entry::new("");
        entry.set("名称", json!("六角头螺栓 M12×40"));
        assert_eq!(entry.display_title(Some(&t)), "六角头螺栓 M12×40");

        entry.title = "常青五金".to_string();
        assert_eq!(entry.display_title(Some(&t)), "常青五金");

        assert_eq!(Entry::new("").display_title(Some(&t)), "（空白条目）");
    }

    /// 行键：模板留空的表，按条目自己挑的那一列对行；模板定死了以模板为准。
    #[test]
    fn entry_key_column_follows_open_template() {
        let mut t = template();
        t.table.as_mut().unwrap().key_column.clear();
        let mut entry = Entry::new("M12");
        entry.key_column = "公差".to_string();
        assert_eq!(entry.table_key_column(Some(&t)), "公差");
        assert_eq!(
            entry.row_key(&json!({"公差": "±0.1", "规格代号": "M12"}), Some(&t)),
            "±0.1"
        );
        // 没挑 → 第一列
        entry.key_column.clear();
        assert_eq!(entry.table_key_column(Some(&t)), "规格代号");
        // 模板定死 → 条目挑的不管用
        t.table.as_mut().unwrap().key_column = "规格代号".to_string();
        entry.key_column = "公差".to_string();
        assert_eq!(entry.table_key_column(Some(&t)), "规格代号");
    }

    /// 存的字段名要稳定（页文件是给人也能读的）：`行键列`，没挑就不写。
    #[test]
    fn key_column_serializes_only_when_chosen() {
        let mut entry = Entry::new("M12");
        let text = serde_json::to_string(&entry).unwrap();
        assert!(!text.contains("行键列"));
        entry.key_column = "公差".to_string();
        let text = serde_json::to_string(&entry).unwrap();
        assert!(text.contains("\"行键列\":\"公差\""));
    }

    /// 列不固定：同一条模板下，两条数据可以各有各的列，互不影响。
    #[test]
    fn open_table_columns_live_per_entry() {
        let mut t = template();
        let def = t.table.as_mut().unwrap();
        def.open_columns = true;
        def.key_column.clear();
        // 模板这三列留着，但只是「新建条目时预填什么」

        // 这一条把列换成了供应商 / 单价
        let mut cheap = Entry::new("甲");
        cheap.table_columns = vec![ColumnDef::new("供应商"), ColumnDef::new("单价")];
        cheap.key_column = "供应商".to_string();

        // 那一条还留着初始列
        let plain = Entry::new("乙");

        let cheap_cols: Vec<_> = cheap
            .effective_columns(Some(&t))
            .into_iter()
            .map(|c| c.key)
            .collect();
        assert_eq!(cheap_cols, ["供应商", "单价"]);
        let plain_cols: Vec<_> = plain
            .effective_columns(Some(&t))
            .into_iter()
            .map(|c| c.key)
            .collect();
        assert_eq!(plain_cols, ["规格代号", "基本尺寸", "公差"]);

        // 行键跟着各自的列走
        assert_eq!(cheap.table_key_column(Some(&t)), "供应商");
        assert_eq!(plain.table_key_column(Some(&t)), "规格代号");

        // 模板把开关关回去 → 一律以模板的列为准，条目自己那份暂时用不上
        t.table.as_mut().unwrap().open_columns = false;
        t.table.as_mut().unwrap().key_column = "规格代号".to_string();
        let back: Vec<_> = cheap
            .effective_columns(Some(&t))
            .into_iter()
            .map(|c| c.key)
            .collect();
        assert_eq!(back, ["规格代号", "基本尺寸", "公差"]);
        assert_eq!(cheap.table_key_column(Some(&t)), "规格代号");
        // 但那两条数据本身没被改坏，开关打开又回来了
        assert_eq!(cheap.table_columns.len(), 2);
        assert!(plain.table_columns.is_empty());
    }

    /// 「表列」只在列不固定时才写进文件，老条目的格式不变。
    #[test]
    fn entry_columns_serialize_only_when_set() {
        let entry = Entry::new("M12");
        let text = serde_json::to_string(&entry).unwrap();
        assert!(!text.contains("表列"));

        let mut entry = Entry::new("M12");
        entry.table_columns = vec![ColumnDef::new("供应商")];
        let text = serde_json::to_string(&entry).unwrap();
        assert!(text.contains("\"表列\":["));
        assert!(text.contains("供应商"));
    }

    /// 更新版写的页面：读不进来，且报错要说清是哪一页、为什么。
    #[test]
    fn newer_format_is_refused() {
        let dir = std::env::temp_dir().join("carre-test-page-newer-version");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("未来页.json");
        let mut value = serde_json::to_value(Page::new("未来页", "零件数据")).unwrap();
        value["格式版本"] = json!(FORMAT_VERSION + 3);
        std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap()).unwrap();

        let err = load_page_from(&path).expect_err("更新版的页面不许读进来");
        assert!(err.contains("更新版"), "{err}");
        assert!(err.contains("未来页"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 存盘再读回：中文键名、块值、表数据都要原样。
    #[test]
    fn round_trips_through_file() {
        let dir = std::env::temp_dir().join("carre-test-page-roundtrip");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.json");

        let mut page = Page::new("供应商价目 2026", "零件数据");
        let mut entry = Entry::new("M12 · 常青");
        entry.set("名称", json!("六角头螺栓"));
        entry.set("示意图", json!(["a.png", "b.png"]));
        entry.table = Some(json!({"行": [{"规格代号": "M12"}]}));
        page.add(entry);
        save_page_to(&page, &path).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"模板\": \"零件数据\""));
        assert!(text.contains("\"更新时间\""));

        let back = load_page_from(&path).unwrap();
        assert_eq!(back.entries.len(), 1);
        assert_eq!(back.entries[0].title, "M12 · 常青");
        assert_eq!(back.entries[0].blocks.len(), 2);
        assert_eq!(
            crate::block::as_texts(back.entries[0].value("示意图")).len(),
            2
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 页面重名会互相覆盖文件，必须挡。
    #[test]
    fn duplicate_entry_ids_are_errors() {
        let mut page = Page::new("页", "模板");
        let mut a = Entry::new("甲");
        a.id = "same".to_string();
        let mut b = Entry::new("乙");
        b.id = "same".to_string();
        page.entries.push(a);
        page.entries.push(b);
        assert!(page.first_error().is_some());
    }

    /// 表的展示偏好（整栏 / 列宽 / 行高）记在条目上：没定就退回模板默认，
    /// 定过就压过模板。这样同一张模板下每条数据能各摆各的。
    #[test]
    fn entry_table_display_overrides_template() {
        let t = template();
        let def = t.table.clone().unwrap();
        assert!(!def.full_width);

        // 没定过的条目：退回模板默认（非整栏、列宽/行高都是模板的 0）
        let plain = Entry::new("甲");
        assert!(!plain.table_full_width(&def));
        assert_eq!(plain.table_col_width(&def), def.default_col_width);
        assert_eq!(plain.table_row_height(&def), def.row_height);

        // 定过的条目：压过模板
        let mut big = Entry::new("乙");
        big.table_full_width = Some(true);
        big.table_col_width = 160.0;
        big.table_row_height = 36.0;
        assert!(big.table_full_width(&def));
        assert_eq!(big.table_col_width(&def), 160.0);
        assert_eq!(big.table_row_height(&def), 36.0);

        // 显式非整栏也能覆盖「模板整栏」
        let mut wide_def = def.clone();
        wide_def.full_width = true;
        let mut narrow = Entry::new("丙");
        narrow.table_full_width = Some(false);
        assert!(!narrow.table_full_width(&wide_def));
    }

    /// 「表整栏 / 表列宽 / 表行高」只在条目真的定过时才写进文件，老条目格式不变。
    #[test]
    fn entry_table_display_serializes_only_when_set() {
        let entry = Entry::new("M12");
        let text = serde_json::to_string(&entry).unwrap();
        assert!(!text.contains("表整栏"));
        assert!(!text.contains("表列宽"));
        assert!(!text.contains("表行高"));
        assert!(!text.contains("表对齐"));
        assert!(!text.contains("表自适应列宽"));

        let mut entry = Entry::new("M12");
        entry.table_full_width = Some(true);
        entry.table_col_width = 150.0;
        entry.table_row_height = 30.0;
        entry.table_align = Some(crate::template::TableAlign::Center);
        entry.table_auto_width = true;
        let text = serde_json::to_string(&entry).unwrap();
        assert!(text.contains("\"表整栏\":true"));
        assert!(text.contains("\"表列宽\":150.0"));
        assert!(text.contains("\"表行高\":30.0"));
        assert!(text.contains("\"表对齐\":\"居中\""));
        assert!(text.contains("\"表自适应列宽\":true"));
    }

    /// 内容对齐也是「条目定过压过模板」：没定跟模板，定了就跟条目。
    #[test]
    fn entry_table_align_overrides_template() {
        use crate::template::TableAlign;
        let t = template();
        let def = t.table.clone().unwrap();
        assert_eq!(def.align, TableAlign::Left);

        let plain = Entry::new("甲");
        assert_eq!(plain.table_align(&def), TableAlign::Left);

        let mut centered = Entry::new("乙");
        centered.table_align = Some(TableAlign::Center);
        assert_eq!(centered.table_align(&def), TableAlign::Center);

        // 模板改成居右，条目没定就跟着变
        let mut right_def = def.clone();
        right_def.align = TableAlign::Right;
        assert_eq!(plain.table_align(&right_def), TableAlign::Right);
        // 条目定过居中的，仍然居中
        assert_eq!(centered.table_align(&right_def), TableAlign::Center);
    }
}
