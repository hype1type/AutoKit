//! 数据页 + 模板：列举、读写、条目增删、导入导出、回收站。
//!
//! 序列化边界（迁移文档 §5.7）：`Page` / `Entry` / `Template` / `ColumnDef` /
//! `BlockDef` 都是 core 的 serde 结构，**直接序列化**给前端、**直接反序列化**
//! 回来，不手工映射成另一套 DTO —— 前端改完的 `Entry` 原样存回，字段一个不丢。
//!
//! 只有 core 里没有 derive Serialize 的小结构（`PageMeta` / `Orphan` /
//! `Problem` / `TrashItem`）才做一层薄 DTO。

use std::collections::BTreeMap;

use serde::Serialize;


use carre_core::entry_history;
use carre_core::page::{self, Entry, Orphan, Page, PageMeta};

use carre_core::template::{self, Problem, Starter, TableDef, Template, TemplateMeta};

use crate::error::{CmdResult, invalid};

// ---------------------------------------------------------------------------
// 页面
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageMetaDto {
    pub name: String,
    pub title: String,
    pub template: String,
    pub icon: String,
    pub entries: usize,
    pub modified: String,
    pub error: Option<String>,
}

impl From<&PageMeta> for PageMetaDto {
    fn from(meta: &PageMeta) -> Self {
        Self {
            name: meta.name.clone(),
            title: meta.title.clone(),
            template: meta.template.clone(),
            icon: meta.icon.clone(),
            entries: meta.entries,
            modified: meta.modified.clone(),
            error: meta.error.clone(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProblemDto {
    pub text: String,
    pub error: bool,
}

impl From<&Problem> for ProblemDto {
    fn from(problem: &Problem) -> Self {
        Self {
            text: problem.text.clone(),
            error: problem.is_error(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanDto {
    pub entry: String,
    pub title: String,
    pub key: String,
}

impl From<&Orphan> for OrphanDto {
    fn from(orphan: &Orphan) -> Self {
        Self {
            entry: orphan.entry.clone(),
            title: orphan.title.clone(),
            key: orphan.key.clone(),
        }
    }
}

/// 一页的全部内容：页面本体 + 模板 + 每条生效的表列 + 表单要画的块。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PagePayload {
    /// core 的 Page 原样序列化（键是中文，与磁盘格式一致）
    pub page: Page,
    pub template: Option<Template>,
    /// 模板里的块声明（表单按它画）；模板缺失时为空
    pub blocks: Vec<carre_core::block::BlockDef>,
    /// 每个条目**生效**的表列（模板「列不固定」时来自条目自己）
    pub columns: BTreeMap<String, Vec<carre_core::template::ColumnDef>>,
    /// 每个条目的表各列最终宽度（core 的 `layout::table_widths` 算的：
    /// 首列总按内容自适应，其余列跟列宽设置，编辑态下不低于可编辑宽度）
    pub widths: BTreeMap<String, Vec<f32>>,
    /// 模板里已经没有的键：数据还在，界面要提示
    pub orphans: Vec<OrphanDto>,
    /// 校验问题（页面级 + 模板级）
    pub problems: Vec<ProblemDto>,
}

#[tauri::command]
pub fn list_pages() -> Vec<PageMetaDto> {
    page::list_pages().iter().map(PageMetaDto::from).collect()
}

#[tauri::command]
pub fn get_page(name: String) -> CmdResult<PagePayload> {
    load_payload(&name)
}

pub fn load_payload(name: &str) -> CmdResult<PagePayload> {
    // 老模板可能还没有 ID：先补齐，下面「按 ID 认模板」才认得出老页面
    template::ensure_ids();
    let mut page = page::load_page(name)?;
    // **先按 ID、再按名字**：模板改名后 ID 不变，页面照样找得到自己的模板
    let resolved = template::resolve_for_page(&page);
    if let Some((stem, tpl)) = resolved.as_ref() {
        // 老页面只有模板名：把 ID 补进文件，下次改名就跟名字无关了
        let mut changed = false;
        if page.template_id.trim().is_empty() {
            page.template_id = tpl.id.clone();
            changed = true;
        }
        if &page.template != stem {
            page.template = stem.clone();
            changed = true;
        }
        if changed {
            // 补元数据失败不该让整页打不开：界面照常显示，只是下次打开再试一遍
            let _ = page::save_page(&page);
        }
    }
    let template = resolved.map(|(_, tpl)| tpl);

    let mut columns = BTreeMap::new();
    let mut widths = BTreeMap::new();
    for entry in &page.entries {
        let cols = entry.effective_columns(template.as_ref());
        widths.insert(
            entry.id.clone(),
            layout_widths(entry, template.as_ref(), &cols),
        );
        columns.insert(entry.id.clone(), cols);
    }

    let blocks = template
        .as_ref()
        .map(|t| t.blocks.clone())
        .unwrap_or_default();

    let mut problems: Vec<ProblemDto> = page
        .validate()
        .iter()
        .map(ProblemDto::from)
        .collect();
    if let Some(tpl) = &template {
        problems.extend(tpl.validate().iter().map(ProblemDto::from));
    }
    let orphans: Vec<OrphanDto> = template
        .as_ref()
        .map(|tpl| page.orphans(tpl).iter().map(OrphanDto::from).collect())
        .unwrap_or_default();

    Ok(PagePayload {
        page,
        template,
        blocks,
        columns,
        widths,
        orphans,
        problems,
    })
}

/// 一条条目的表各列宽度：规则全在 core（`layout::table_widths`）。
///
/// 为什么不让前端算：首列总按内容自适应、编辑态有最小可编辑宽度、列宽回退链
/// （列自己的 > 这一条的 > 模板的 > 90）—— 这些是业务规则，重写一遍迟早走样。
fn layout_widths(
    entry: &Entry,
    template: Option<&Template>,
    columns: &[carre_core::template::ColumnDef],
) -> Vec<f32> {
    use carre_core::layout::{column_needs, table_widths, WidthOpts};
    let headers: Vec<String> = columns.iter().map(|c| c.header_text()).collect();
    let rows: Vec<Vec<String>> = entry
        .table
        .as_ref()
        .and_then(|t| t.get("行"))
        .and_then(|r| r.as_array())
        .map(|list| {
            list.iter()
                .map(|row| {
                    columns
                        .iter()
                        .map(|column| carre_core::block::as_text(row.get(&column.key)))
                        .collect()
                })
                .collect()
        })
        .unwrap_or_default();
    let needs = column_needs(&headers, &rows);
    table_widths(
        columns,
        &needs,
        WidthOpts {
            col_width: entry.table_col_width,
            auto_width: entry.table_auto_width,
            // 「编辑态」在这里传 false：编辑态的下限是 116px（留给列名输入框 + 删列按钮），
            // 而我们的列是弹窗改的、格子里没有输入框。传 true 的话「列宽自适应」会被
            // 116 的底一夹，短列全变成一样宽 —— 看着就像没生效。
            editing: false,
            open_cols: template.map(|t| t.table.as_ref().is_some_and(|x| x.open_columns)).unwrap_or(false),
        },
    )
}

/// 新建一个空的数据页（带模板）。
#[tauri::command]
pub fn create_page(
    name: String,
    template_name: String,
    icon: Option<String>,
    note: Option<String>,
) -> CmdResult<PageMetaDto> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(invalid("页面名不能为空"));
    }
    let path = page::page_path(&name)?;
    if path.exists() {
        return Err(format!("已经有一个叫「{name}」的页面了"));
    }
    let mut page = Page::new(&name, template_name.trim());
    page.icon = icon.unwrap_or_default();
    page.note = note.unwrap_or_default();
    page::save_page(&page)?;
    crate::log_info!("新建数据页：{name}（模板 {template_name}）");
    Ok(PageMetaDto::from(
        &page::list_pages()
            .into_iter()
            .find(|meta| meta.name == name)
            .unwrap_or(PageMeta {
                name: name.clone(),
                title: name.clone(),
                template: template_name,
                icon: String::new(),
                entries: 0,
                modified: String::new(),
                error: None,
            }),
    ))
}

/// 新建一个「工具页」：页面 + 随页锁定的模板（旧版 create_tool_page）。
#[tauri::command]
pub fn create_tool_page(
    name: String,
    note: Option<String>,
    blocks: Vec<carre_core::block::BlockDef>,
    table: Option<TableDef>,
) -> CmdResult<String> {
    let page = page::create_tool_page(&name, note.as_deref().unwrap_or(""), blocks, table)?;
    crate::log_info!("新建工具页：{}", page.name);
    Ok(page.name)
}

#[tauri::command]
pub fn rename_page(old_name: String, new_name: String) -> CmdResult<String> {
    let (landed, _) = page::rename_page(&old_name, &new_name)?;
    crate::log_info!("页面改名：{old_name} → {landed}");
    Ok(landed)
}

#[tauri::command]
pub fn delete_page(name: String) -> CmdResult<String> {
    // 优先用「整页删除」：连图片目录和锁定模板一起进回收站
    match page::delete_tool_page(&name) {
        Ok(message) => Ok(message),
        Err(_) => {
            let trashed = page::delete_page(&name)?;
            Ok(format!("页面已移入回收站：{}", trashed.display()))
        }
    }
}

/// 改页面标题 / 图标 / 说明（改名走 rename_page）。
#[tauri::command]
pub fn save_page_meta(
    name: String,
    title: Option<String>,
    icon: Option<String>,
    note: Option<String>,
) -> CmdResult<PageMetaDto> {
    // 改名 / 改图标 / 改备注都是整页读改写，走 `update` 才不会和「存条目」互相覆盖
    let meta = page::update(&name, move |page| {
        if let Some(title) = title {
            page.name = title;
        }
        if let Some(icon) = icon {
            page.icon = icon;
        }
        if let Some(note) = note {
            page.note = note;
        }
        Ok(PageMeta {
            name: page.name.clone(),
            title: page.name.clone(),
            template: page.template.clone(),
            icon: page.icon.clone(),
            entries: page.entries.len(),
            modified: String::new(),
            error: None,
        })
    })?;
    Ok(PageMetaDto::from(&meta))
}

// ---------------------------------------------------------------------------
// 条目
// ---------------------------------------------------------------------------

/// 新建一条空条目（`Entry::new` 只给标题，值和表都要前端填）。
#[tauri::command]
pub fn new_entry(title: Option<String>) -> Entry {
    let mut entry = Entry::new(title.as_deref().unwrap_or("新条目"));
    entry.id = page::fresh_id();
    entry.updated = page::now_text();
    entry
}

/// 存一条条目（按 id upsert；id 为空就当新增）。
#[tauri::command]
pub fn save_entry(page_name: String, entry: Entry) -> CmdResult<PagePayload> {
    if entry.title.trim().is_empty() {
        return Err(invalid("条目标题不能为空"));
    }
    // 整页读改写必须在锁里：和「改页图标」「批量操作」同时到的时候，
    // 不锁就是后写的整份覆盖先写的（见 `carre_core::store`）。
    let before = page::update(&page_name, move |page| {
        // 必填真的挡一下：这一项以前只有 core 里的判定、没有任何调用方，
        // 于是模板上勾了「没填就不让存」也照样能存（见 AGENTS §2.1）。
        // 模板读不出来就放行 —— 别让一个丢了模板文件的页连条目都存不了。
        if let Ok(template) = template::load_template(&page.template) {
            let missing = page.missing_required_of(&entry, &template);
            if !missing.is_empty() {
                return Err(format!("必填项还没填：{}", missing.join("、")));
            }
        }
        // 覆盖之前把**旧的那一份**留档：条目历史就是靠这一步攒起来的。
        // 内容没变（点一下保存、切回查看）就不留档，否则历史里全是重复。
        let old = page.entries.iter().find(|e| e.id == entry.id).cloned();
        // 只比内容（不比 `更新时间`）：每次 upsert 都会刷它，带上它比就永远「变了」，
        // 历史里会攒一串一模一样的版本
        let changed = old
            .as_ref()
            .is_some_and(|previous| !entry_history::same_content(previous, &entry));
        page.upsert(entry);
        Ok(if changed { old } else { None })
    })?;
    if let Some(old) = before {
        // 留档失败不该挡住保存：数据已经写进去了，历史少一条比丢数据轻
        let _ = entry_history::record(&page_name, &old);
    }
    load_payload(&page_name)
}

/// 一条条目的历史版本（新的在前）。
#[tauri::command]
pub fn entry_history(page_name: String, entry_id: String) -> CmdResult<Vec<entry_history::Item>> {
    Ok(entry_history::list(&page_name, &entry_id))
}

/// 读某一版历史（预览用，不落盘）。
#[tauri::command]
pub fn entry_history_read(
    page_name: String,
    entry_id: String,
    file: String,
) -> CmdResult<Entry> {
    entry_history::read(&page_name, &entry_id, &file)
}

/// 还原到某一版：把它当成一次普通保存写回去（所以「还原」本身也能再被还原）。
#[tauri::command]
pub fn entry_history_restore(
    page_name: String,
    entry_id: String,
    file: String,
) -> CmdResult<PagePayload> {
    let mut entry = entry_history::read(&page_name, &entry_id, &file)?;
    entry.id = entry_id;
    save_entry(page_name, entry)
}

/// 一条**草稿**的表列宽（编辑态切「列宽自适应」时当场重算用）。
///
/// 为什么单独开一个：`load_payload` 里的 widths 是按**已保存**的条目算的，
/// 编辑态刚把开关拨过去、还没保存，列宽不会跟着变 —— 看起来就像「自适应没生效」。
#[tauri::command]
pub fn entry_widths(page_name: String, entry: Entry) -> CmdResult<Vec<f32>> {
    let page = page::load_page(&page_name)?;
    let template = if page.template.trim().is_empty() {
        None
    } else {
        template::load_template(&page.template).ok()
    };
    let columns = entry.effective_columns(template.as_ref());
    Ok(layout_widths(&entry, template.as_ref(), &columns))
}

/// 复制一条条目：块值、表格、列定义都原样带走，只换 id 和标题。
///
/// 标题加「副本」后缀（连开几次就带编号），免得列表里两条一模一样分不清。
/// 新条目**追加到末尾**（core 的 `Page::add` 就是 push），所以前端取最后一条即可。
#[tauri::command]
pub fn duplicate_entry(page_name: String, entry_id: String) -> CmdResult<PagePayload> {
    let (index, title) = page::update(&page_name, |page| {
        let Some(source) = page.entry(&entry_id).cloned() else {
            return Err(format!("这一页里没有条目 {entry_id}"));
        };

        let mut copy = source.clone();
        copy.id = page::fresh_id();
        copy.updated = page::now_text();
        copy.title = copy_title(page, &source.title);

        let index = page.upsert(copy);
        Ok((index, source.title))
    })?;
    crate::log_info!("复制条目：{page_name} / {title} → 第 {} 条", index + 1);
    load_payload(&page_name)
}

/// 生成一个不和现有条目重名的标题：`X 副本`、`X 副本 2`、`X 副本 3`…
fn copy_title(page: &Page, title: &str) -> String {
    let base = title.trim();
    let base = if base.is_empty() { "未命名" } else { base };
    let taken = |candidate: &str| page.entries.iter().any(|entry| entry.title == candidate);
    let first = format!("{base} 副本");
    if !taken(&first) {
        return first;
    }
    for n in 2..1000 {
        let candidate = format!("{first} {n}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    format!("{first} {}", page::fresh_id())
}

/// 删一条条目（进条目回收站，不真删）。
#[tauri::command]
pub fn remove_entry(page_name: String, entry_id: String) -> CmdResult<PagePayload> {
    let title = page::update(&page_name, |page| {
        let Some(entry) = page.entry(&entry_id).cloned() else {
            return Err(format!("这一页里没有条目 {entry_id}"));
        };
        // 先进回收站再删（回收站是另一个文件，不在这把锁管的范围里）
        page::trash_entry(&page_name, &entry)?;
        page.remove(&entry_id);
        Ok(entry.title)
    })?;
    crate::log_info!("删除条目：{page_name} / {title}");
    load_payload(&page_name)
}

/// 条目上移 / 下移（列表里的顺序就是录入顺序，值得能调）。
#[tauri::command]
pub fn move_entry(page_name: String, entry_id: String, delta: i32) -> CmdResult<PagePayload> {
    // 越界时闭包不改内容，`update` 自己会发现「和磁盘上一样」而跳过写盘
    page::update(&page_name, |page| {
        let Some(index) = page.index_of(&entry_id) else {
            return Err(format!("这一页里没有条目 {entry_id}"));
        };
        let target = index as i32 + delta;
        if target < 0 || target as usize >= page.entries.len() {
            return Ok(());
        }
        let entry = page.entries.remove(index);
        page.entries.insert(target as usize, entry);
        Ok(())
    })?;
    load_payload(&page_name)
}

// ---------------------------------------------------------------------------
// 模板
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateMetaDto {
    pub name: String,
    pub title: String,
    pub blocks: usize,
    pub has_table: bool,
    pub note: String,
    pub locked: bool,
    pub error: Option<String>,
}

impl From<&TemplateMeta> for TemplateMetaDto {
    fn from(meta: &TemplateMeta) -> Self {
        Self {
            name: meta.name.clone(),
            title: meta.title.clone(),
            blocks: meta.blocks,
            has_table: meta.has_table,
            note: meta.note.clone(),
            locked: meta.locked,
            error: meta.error.clone(),
        }
    }
}

#[tauri::command]
pub fn list_templates() -> Vec<TemplateMetaDto> {
    template::list_templates()
        .iter()
        .map(TemplateMetaDto::from)
        .collect()
}

#[tauri::command]
pub fn get_template(name: String) -> CmdResult<Template> {
    template::load_template(&name)
}

#[tauri::command]
pub fn save_template(template: Template) -> CmdResult<String> {
    let path = template::save_template(&template)?;
    crate::log_info!("保存模板：{}", path.display());
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn new_template(name: String, starter: Option<String>) -> CmdResult<Template> {
    let starter = match starter.as_deref().unwrap_or("blank") {
        "clause" | "标准条文" => Starter::Clause,
        "part" | "零件数据" => Starter::Part,
        _ => Starter::Blank,
    };
    let template = Template::from_starter(&name, starter);
    let problems: Vec<ProblemDto> = template.validate().iter().map(ProblemDto::from).collect();
    if let Some(first) = problems.iter().find(|p| p.error) {
        return Err(first.text.clone());
    }
    template::save_template(&template)?;
    Ok(template)
}

#[tauri::command]
pub fn rename_template(old_name: String, new_name: String) -> CmdResult<String> {
    let path = template::rename_template(&old_name, &new_name)?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn delete_template(name: String) -> CmdResult<String> {
    let path = template::delete_template(&name)?;
    Ok(path.display().to_string())
}

/// 模板校验结果（保存前先看一眼）。
///
/// 块类型认不认识由 core 的 `BlockKind` 说了算 —— 这里**不再补一份白名单**去过滤
/// 「类型不认识」的提示。以前那份额外数组（标准件 / 知识工程 / 脚本 / CATIA宏 /
/// 复制 / 判断）和 `BLOCK_KINDS`、和前端的分支链三处各写一遍，加个块类型就漏一处。
#[tauri::command]
pub fn validate_template(template: Template) -> Vec<ProblemDto> {
    template.validate().iter().map(ProblemDto::from).collect()
}

/// 这个模板被哪些页面用着（删模板前的提醒）。
#[tauri::command]
pub fn pages_using_template(name: String) -> Vec<String> {
    page::pages_using_template(&name)
}

// ---------------------------------------------------------------------------
// 模板里的块类型
// ---------------------------------------------------------------------------

/// 模板里的块类型清单（模板编辑器的新增块下拉）。
///
/// 直接返回 core 的 `BLOCK_KINDS`：那份常量现在是唯一真源，和 `BlockKind` 由
/// core 里的两个用例钉在一起。这里以前自己补过一份「扩展类型」数组，
/// 结果是 core 加一个类型、这里就少一个。
#[tauri::command]
pub fn block_kinds() -> Vec<String> {
    carre_core::block::BLOCK_KINDS
        .iter()
        .map(|kind| kind.to_string())
        .collect()
}

/// 组块的出厂内容（选型 / 原理图 / 线束）。
///
/// 模板编辑器在「类型」下拉切到这几个名字时拿它铺开默认子字段 ——
/// **内容只在 core 一份**（`GroupPreset::sub_blocks`）。前端要是自己抄一份，
/// 下次加字段就又变成两处白名单各说各话（`BLOCK_KINDS` 栽过一次）。
#[tauri::command]
pub fn block_presets() -> Vec<carre_core::block::BlockDef> {
    use carre_core::block::{BlockDef, BlockKind, GroupPreset};
    [
        GroupPreset::Select,
        GroupPreset::Schematic,
        GroupPreset::Harness,
    ]
    .into_iter()
    .map(|preset| {
        let mut block = BlockDef::new(preset.as_str(), BlockKind::Group(preset));
        block.sub = preset.sub_blocks();
        block.with_layout_defaults()
    })
    .collect()
}

// 测试搬到 `pages_tests.rs`：命令文件只留命令
#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;
