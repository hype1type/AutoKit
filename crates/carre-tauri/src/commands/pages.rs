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
use serde_json::{json, Value};

use crate::state::AppState;
use carre_core::template::{self, Problem, Starter, TableDef, Template, TemplateMeta};

use crate::error::{CmdResult, context, invalid};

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
// 导入 / 导出
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn export_page_markdown(page_name: String) -> CmdResult<String> {
    let page = page::load_page(&page_name)?;
    let template = if page.template.trim().is_empty() {
        None
    } else {
        template::load_template(&page.template).ok()
    };
    Ok(carre_core::export::export_markdown(
        &page,
        template.as_ref(),
        &carre_core::paths::data_dir(),
    ))
}

#[tauri::command]
pub fn export_page_json(page_name: String) -> CmdResult<String> {
    let page = page::load_page(&page_name)?;
    let template = if page.template.trim().is_empty() {
        None
    } else {
        template::load_template(&page.template).ok()
    };
    carre_core::export::export_json(&page, template.as_ref())
}

/// 只导出某一条（旧版条目右键菜单的「导出这一条…」）。
#[tauri::command]
pub fn export_single_entry(
    page_name: String,
    entry_id: String,
    path: String,
) -> CmdResult<usize> {
    let page = page::load_page(&page_name)?;
    let entry = page
        .entry(&entry_id)
        .cloned()
        .ok_or_else(|| format!("这一页里没有条目 {entry_id}"))?;
    let template = if page.template.trim().is_empty() {
        None
    } else {
        template::load_template(&page.template).ok()
    };
    let text = carre_core::export::export_single_entry(&entry, template.as_ref())?;
    std::fs::write(&path, &text).map_err(|e| context(&format!("写 {path} 失败"), e))?;
    crate::log_info!("导出条目：{page_name} / {} → {path}", entry.title);
    Ok(text.len())
}

/// 从文件导入一页数据（`carre-page` 格式），落盘后返回新页面名。
#[tauri::command]
pub fn import_page_file(path: String) -> CmdResult<String> {
    let text = std::fs::read_to_string(&path).map_err(|e| context(&format!("读 {path} 失败"), e))?;
    let imported = carre_core::export::read_import(&text)?;
    let (page, notes) = carre_core::export::save_import(imported)?;
    crate::log_info!("导入页面：{} → {notes:?}", page.name);
    Ok(page.name)
}

// ---------------------------------------------------------------------------
// 「填写用」JSON：导出字段骨架 + 现有数据，交给 AI / 别人填，再导回来
// ---------------------------------------------------------------------------
//
// 两种现有交换格式各缺一半：
//   * 整页导出（`carre-page`）能再导入，但导入是**另存新页**，改完回不来本页；
//   * 单条导出（`carre-entry`）根本没有导入口。
// 所以这里加一套「填写用」：导出时把模板的字段/列解释成给人看的样子，
// 导入时按条目 id（没有 id 就按标题）**就地写回**，不另存新页。

/// 填写用文件里的一条字段说明。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FillField {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub required: bool,
    pub unit: String,
    pub options: Vec<String>,
    pub hint: String,
}

/// 填写用文件里的一列说明。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FillColumn {
    pub key: String,
    pub header: String,
    pub unit: String,
    pub kind: String,
}

/// 导出「填写用」JSON：字段说明 + 表列说明 + 现有条目（原样带 id）。
#[tauri::command]
pub fn export_page_fill(name: String, path: String) -> CmdResult<usize> {
    let page = page::load_page(&name)?;
    let template = if page.template.trim().is_empty() {
        None
    } else {
        template::load_template(&page.template).ok()
    };

    let fields: Vec<FillField> = template
        .as_ref()
        .map(|t| {
            t.blocks
                .iter()
                .map(|block| FillField {
                    key: block.key.clone(),
                    label: block.label.clone(),
                    kind: block.kind.as_str().to_string(),
                    required: block.required,
                    unit: block.unit.clone(),
                    options: block.options.clone(),
                    hint: block.hint.clone(),
                })
                .collect()
        })
        .unwrap_or_default();

    let table = template.as_ref().and_then(|t| t.table.as_ref());
    let columns: Vec<FillColumn> = table
        .map(|def| {
            def.columns
                .iter()
                .map(|column| FillColumn {
                    key: column.key.clone(),
                    header: column.header_text(),
                    unit: column.unit.clone(),
                    kind: column.kind.clone(),
                })
                .collect()
        })
        .unwrap_or_default();

    let entries: Vec<Value> = page
        .entries
        .iter()
        .map(|entry| {
            json!({
                "id": entry.id,
                "标题": entry.title,
                "块": entry.blocks,
                "表": entry.table,
            })
        })
        .collect();

    let value = json!({
        "格式": FILL_FORMAT,
        "版本": 1,
        "说明": [
            "改「条目」数组：块里按「字段」的 key 填值；表按「表列」的 key 填每行的格子。",
            "id 不要删也不要改（导回时靠它对上是哪一条）；想新增一条就把 id 留空、写个标题。",
            "字段 / 表列里没有的 key 会被忽略；填完用「导入填写结果…」导回本页。",
            "块类型：文字 / 长文本 / 数值 / 日期 / 下拉 / 链接 / 图片 / 标准件（一组编号）/ 小标题 / 分隔线。",
        ],
        "页面": page.name,
        "模板": page.template,
        "字段": fields,
        "表列": columns,
        "行键列": table.map(|def| def.key_column.clone()).unwrap_or_default(),
        "条目": entries,
    });
    let text = serde_json::to_string_pretty(&value).map_err(|e| format!("序列化失败：{e}"))?;
    std::fs::write(&path, format!("{text}\n")).map_err(|e| context(&format!("写 {path} 失败"), e))?;
    crate::log_info!("导出填写用 JSON：{name} → {path}");
    Ok(text.len() + 1)
}

/// 填写用文件的格式标记。
const FILL_FORMAT: &str = "carre-fill";

/// 导入填写结果：按 id（其次标题）就地写回条目，多出来的追加，返回（改了, 新增, 跳过）。
#[tauri::command]
pub fn import_page_fill(state: tauri::State<'_, AppState>, name: String, path: String) -> CmdResult<(usize, usize, usize)> {
    let text = std::fs::read_to_string(&path).map_err(|e| context(&format!("读 {path} 失败"), e))?;
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("这个文件不是 JSON：{e}"))?;
    if let Some(mark) = value.get("格式").and_then(Value::as_str) {
        if !mark.trim().is_empty() && mark.trim() != FILL_FORMAT {
            return Err(format!(
                "这个文件是「{}」，不是填写用 JSON（先用「导出填写用 JSON」生成）",
                mark.trim()
            ));
        }
    }
    // 页面名对不上就拦下来：填错页再导回本页，会把别的页数据塞进来
    if let Some(target) = value.get("页面").and_then(Value::as_str) {
        if !target.trim().is_empty() && target.trim() != name.trim() {
            return Err(format!(
                "这份填写文件是「{target}」的，当前页是「{name}」—— 先切到那一页再导入"
            ));
        }
    }
    let items = value
        .get("条目")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| "文件里没有「条目」数组".to_string())?;

    // 整段导入是一次读改写：包进 update，别让「导入」把同时进行的单条保存盖掉
    let (updated, added, skipped) = page::update(&name, move |page| {
        let mut updated = 0usize;
        let mut added = 0usize;
        let mut skipped = 0usize;

        for item in items {
            let id = item.get("id").and_then(Value::as_str).unwrap_or("").trim().to_string();
            let title = item.get("标题").and_then(Value::as_str).unwrap_or("").trim().to_string();
            let blocks = item.get("块").cloned().unwrap_or_else(|| json!({}));
            let table = item.get("表").cloned().unwrap_or(Value::Null);

            let target = if !id.is_empty() {
                page.entries.iter().position(|entry| entry.id == id)
            } else if !title.is_empty() {
                page.entries.iter().position(|entry| entry.title.trim() == title)
            } else {
                None
            };

            match target {
                Some(index) => {
                    // 就地写回：块与表整份替换（这就是「填写」的意思）
                    let entry = &mut page.entries[index];
                    if let Some(map) = blocks.as_object() {
                        let mut next = carre_core::page::Entry::new(&entry.title).blocks;
                        for (key, value) in map {
                            next.insert(key.clone(), value.clone());
                        }
                        entry.blocks = next;
                    }
                    if !table.is_null() {
                        entry.table = Some(table);
                    }
                    if !title.is_empty() {
                        entry.title = title;
                    }
                    entry.updated = page::now_text();
                    updated += 1;
                }
                None => {
                    if blocks.as_object().map(|map| map.is_empty()).unwrap_or(true) && table.is_null() {
                        // 一行空骨架（导出模板时预填的那种）不算数据
                        skipped += 1;
                        continue;
                    }
                    let mut entry = Entry::new(if title.is_empty() { "新条目" } else { &title });
                    if let Some(map) = blocks.as_object() {
                        for (key, value) in map {
                            entry.blocks.insert(key.clone(), value.clone());
                        }
                    }
                    if !table.is_null() {
                        entry.table = Some(table);
                    }
                    page.add(entry);
                    added += 1;
                }
            }
        }

        if updated == 0 && added == 0 {
            return Ok((0, 0, skipped));
        }
        // 校验一遍再落盘：填错类型（比如数值里写汉字）要拦在写盘之前
        let problems = page.validate();
        if let Some(first) = problems.iter().find(|problem| problem.is_error()) {
            return Err(format!("没导入：{}", first.text));
        }
        Ok((updated, added, skipped))
    })?;
    state.reload();
    crate::log_info!("导入填写结果：{name}（改 {updated} · 新 {added} · 跳过 {skipped}）");
    Ok((updated, added, skipped))
}

/// 导入一条条目文件（`carre-entry` 格式）：同 id / 同内容就写回，否则追加。
#[tauri::command]
pub fn import_entry_file(
    state: tauri::State<'_, AppState>,
    page_name: String,
    path: String,
) -> CmdResult<String> {
    let text = std::fs::read_to_string(&path).map_err(|e| context(&format!("读 {path} 失败"), e))?;
    let (entry, _template) = carre_core::export::read_entry_import(&text)?;
    let message = page::update(&page_name, move |page| {
        let duplicates = carre_core::export::duplicate_positions(page, &entry);
        Ok(if let Some(index) = duplicates.first().copied() {
            let mut fresh = entry.clone();
            fresh.id = page.entries[index].id.clone();
            page.entries[index] = fresh;
            format!("已覆盖「{}」", page.entries[index].title)
        } else {
            let title = entry.title.clone();
            page.add(entry);
            format!("已新增「{title}」")
        })
    })?;
    state.reload();
    crate::log_info!("导入条目：{page_name} ← {path}");
    Ok(message)
}

/// 把一张图片拷进某个页面的 `media/` 目录（块里的 `image` 值用它）。
#[tauri::command]
pub fn import_media(page_name: String, source: String) -> CmdResult<String> {
    let source = std::path::PathBuf::from(&source);
    if !source.is_file() {
        return Err(invalid(&format!("文件不存在：{}", source.display())));
    }
    let stored = carre_core::media::import(&page_name, &source)?;
    crate::log_info!("导入图片：{page_name} ← {}", source.display());
    Ok(stored)
}

/// 导出 Markdown 到文件（前端只给路径，内容由 core 生成）。
#[tauri::command]
pub fn export_page_markdown_file(page_name: String, path: String) -> CmdResult<usize> {
    let text = export_page_markdown(page_name)?;
    std::fs::write(&path, &text).map_err(|e| context(&format!("写 {path} 失败"), e))?;
    crate::log_info!("导出 Markdown：{path}（{} 字节）", text.len());
    Ok(text.len())
}

/// 导出页面 JSON 到文件。
#[tauri::command]
pub fn export_page_json_file(page_name: String, path: String) -> CmdResult<usize> {
    let text = export_page_json(page_name)?;
    std::fs::write(&path, &text).map_err(|e| context(&format!("写 {path} 失败"), e))?;
    crate::log_info!("导出页面 JSON：{path}");
    Ok(text.len())
}

/// 把 `media/...` 这种**相对**存储路径解析成绝对路径（`media::resolve`）。
///
/// 前端要缩略图就得给 `read_image` 一个绝对路径；拼接规则只能来自 core，
/// 前端不许自己拼（迁移文档 §4）。
#[tauri::command]
pub fn resolve_media(stored: String) -> String {
    carre_core::media::resolve(&stored).display().to_string()
}

/// 页面 `media/` 目录里有哪些图（块选图时列出来）。
#[tauri::command]
pub fn page_media(page_name: String) -> Vec<String> {
    let dir = carre_core::media::media_dir(&page_name);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| {
            let path = e.path();
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp")
                .then(|| path.display().to_string())
        })
        .collect();
    files.sort();
    files
}

/// 条目回收站（整份条目 json）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryTrashRow {
    pub file: String,
    pub note: String,
    pub time: String,
    pub size_text: String,
    pub path: String,
}

#[tauri::command]
pub fn entry_trash() -> Vec<EntryTrashRow> {
    page::entry_trash_list()
        .iter()
        .map(|item| EntryTrashRow {
            file: item.name.clone(),
            note: item.note.clone(),
            time: item.time.clone(),
            size_text: item.size_text(),
            path: item.path.display().to_string(),
        })
        .collect()
}

#[tauri::command]
pub fn restore_entry(file: String) -> CmdResult<String> {
    let item = page::entry_trash_list()
        .into_iter()
        .find(|item| item.name == file)
        .ok_or_else(|| format!("条目回收站里没有 {file}"))?;
    page::restore_entry_from_trash(&item)
}

#[tauri::command]
pub fn purge_entry_trash() -> CmdResult<usize> {
    let items = page::entry_trash_list();
    let mut count = 0;
    for item in &items {
        carre_core::trash::purge(item)?;
        count += 1;
    }
    Ok(count)
}

/// 数据目录里有哪几页（给「页面列表」下拉用）。
#[tauri::command]
pub fn page_titles() -> Vec<(String, String)> {
    page::list_pages()
        .into_iter()
        .map(|meta| (meta.name, meta.title))
        .collect()
}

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

#[cfg(test)]
mod block_kinds_tests {
    use std::collections::HashSet;

    /// 清单要能直接喂给模板编辑器：不重复、每一项 core 都认。
    #[test]
    fn kinds_are_unique_and_parseable() {
        let kinds = super::block_kinds();
        let unique: HashSet<&String> = kinds.iter().collect();
        assert_eq!(unique.len(), kinds.len(), "块类型有重复：{kinds:?}");
        for kind in &kinds {
            assert!(
                carre_core::block::BlockKind::parse(kind).is_known(),
                "「{kind}」core 不认识"
            );
        }
    }

    /// 界面上加得出来的类型，必须包含所有需要专用录入控件的块。
    #[test]
    fn kinds_include_action_and_parts_blocks() {
        let kinds = super::block_kinds();
        for wanted in ["标准件", "知识工程", "脚本", "CATIA宏", "复制", "判断"] {
            assert!(kinds.iter().any(|kind| kind == wanted), "缺少「{wanted}」：{kinds:?}");
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_carries_columns_for_every_entry() {
        // 只看**能读出来**的页面：这条用例跑在真实数据目录上（别的用例会并发建 / 删页），
        // 固定取 `pages[0]` 会偶发「文件刚被删掉」而红 —— 那不是被测逻辑的问题。
        // 一条都读不出来才算失败（说明连正常页面都打不开）。
        let pages = page::list_pages();
        if pages.is_empty() {
            return; // 没有数据时跳过（换台机器可能没有 data/pages）
        }
        let mut readable = 0;
        for meta in &pages {
            let Ok(payload) = load_payload(&meta.name) else {
                continue;
            };
            readable += 1;
            for entry in &payload.page.entries {
                assert!(
                    payload.columns.contains_key(&entry.id),
                    "条目 {} 没有生效列",
                    entry.id
                );
            }
        }
        assert!(readable > 0, "所有页面都读不出来，数据目录可能坏了");
    }

    #[test]
    fn unknown_page_is_an_error_not_a_panic() {
        assert!(load_payload("不存在的页面名").is_err());
    }

    /// 模板的序列化往返。
    ///
    /// **不读磁盘**：这个用例要验的是「字段能不能原样存回去」，不是「能不能从目录里
    /// 找到文件」。以前它读 `list_templates()[0]`，于是顺带依赖了数据根 —— 并行跑时
    /// 只要有别的用例在它 `list` 和 `load` 之间把数据根切到临时目录，就会报
    /// 「模板读不出来：系统找不到指定的文件」，而且只在某些机器上复现。
    #[test]
    fn template_round_trips_through_serialization() {
        let tpl = Template::from_starter("往返测试", Starter::Clause);
        let text = serde_json::to_string(&tpl).expect("序列化模板失败");
        let back: Template = serde_json::from_str(&text).expect("反序列化模板失败");
        assert_eq!(tpl.name, back.name);
        assert_eq!(tpl.blocks.len(), back.blocks.len());
        assert!(!tpl.blocks.is_empty(), "Clause 起点应该有块，否则这个用例什么也没验");
    }

    #[test]
    fn entry_round_trips_through_serialization() {
        let mut entry = Entry::new("测试条目");
        entry.id = "abc".to_string();
        entry.set("名称", serde_json::json!("值"));
        let text = serde_json::to_string(&entry).unwrap();
        let back: Entry = serde_json::from_str(&text).unwrap();
        assert_eq!(back.title, "测试条目");
        assert_eq!(back.value("名称").and_then(|v| v.as_str()), Some("值"));
    }
}

#[cfg(test)]
mod template_id_tests {
    use super::*;

    fn unique(prefix: &str) -> String {
        format!("{prefix}-{}", std::process::id())
    }

    /// 建一份模板 + 一个引用它的页面（走 ID 绑定），返回（页名, 模板名）。
    fn setup(tag: &str, with_id: bool) -> (String, String) {
        let tpl_name = unique(&format!("{tag}-模板"));
        let mut tpl = template::Template::blank(&tpl_name);
        tpl.blocks = vec![carre_core::block::BlockDef::new(
            "名称",
            carre_core::block::BlockKind::Text,
        )];
        tpl.locked = false;
        template::save_template(&tpl).unwrap();

        let page_name = unique(&format!("{tag}-页"));
        let mut page = page::Page::new(&page_name, &tpl_name);
        if with_id {
            page.template_id = tpl.id.clone();
        }
        page.add(Entry::new("一条"));
        page::save_page(&page).unwrap();
        (page_name, tpl_name)
    }

    /// 模板改名后，页面靠 **ID** 仍然找得到它（旧实现按名字，改完就成孤儿数据）。
    #[test]
    fn page_follows_template_after_rename() {
        let _ = crate::test_support::home();
        let (page_name, tpl_name) = setup("tid", true);
        let new_name = format!("{tpl_name}-改名");
        template::rename_template(&tpl_name, &new_name).unwrap();

        let payload = load_payload(&page_name).unwrap();
        let tpl = payload.template.expect("改名后仍应找得到模板");
        assert_eq!(tpl.name, new_name);
        // 顺手把页面里那份过期的模板名刷成新的（导出 / 按名字兜底时要用）
        assert_eq!(payload.page.template, new_name);
        assert_eq!(payload.blocks.len(), 1, "块声明要跟着模板回来");
    }

    /// 老页面只有模板名、没有 ID：第一次打开时补上，之后改名就不影响了。
    #[test]
    fn legacy_page_gets_an_id_on_first_open() {
        let _ = crate::test_support::home();
        let (page_name, _) = setup("legacy", false);

        let first = load_payload(&page_name).unwrap();
        assert!(first.template.is_some());
        let id = first.page.template_id.clone();
        assert!(!id.is_empty(), "打开一次就该把 ID 补进页面");

        // 再打开一次：读到的还是同一个 ID（补一次就够，不会每次换）
        let again = load_payload(&page_name).unwrap();
        assert_eq!(again.page.template_id, id);
    }
}

#[cfg(test)]
mod entry_history_tests {
    use super::*;

    /// 保存一次 = 把**旧的那一份**留档；同一内容重复保存不刷两条。
    #[test]
    fn save_keeps_the_previous_version() {
        let _ = crate::test_support::home();
        let page_name = format!("hist-页-{}", std::process::id());
        let mut page = page::Page::new(&page_name, "");
        let mut entry = Entry::new("历史测试");
        entry.set("名称", serde_json::json!("第一版"));
        let entry_id = entry.id.clone();
        page.add(entry);
        page::save_page(&page).unwrap();

        // 第一次保存：旧版本（第一版）进历史
        let mut next = page.entries[0].clone();
        next.set("名称", serde_json::json!("第二版"));
        save_entry(page_name.clone(), next.clone()).unwrap();

        let items = entry_history::list(&page_name, &entry_id);
        assert_eq!(items.len(), 1, "保存一次应该留一份旧版");

        // 同样的内容再存一次：不该多一条
        save_entry(page_name.clone(), next).unwrap();
        assert_eq!(entry_history::list(&page_name, &entry_id).len(), 1);

        // 留档里确实是旧值，能读出来也能还原回去
        let old = entry_history::read(&page_name, &entry_id, &items[0].file).unwrap();
        assert_eq!(old.value("名称").and_then(|v| v.as_str()), Some("第一版"));

        let payload = entry_history_restore(
            page_name.clone(),
            entry_id.clone(),
            items[0].file.clone(),
        )
        .unwrap();
        let restored = payload
            .page
            .entries
            .iter()
            .find(|e| e.id == entry_id)
            .expect("还原后条目还在");
        assert_eq!(restored.value("名称").and_then(|v| v.as_str()), Some("第一版"));
    }
}
