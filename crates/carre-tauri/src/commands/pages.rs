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


use carre_core::page::{self, Entry, Orphan, Page, PageMeta};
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
    let page = page::load_page(name)?;
    let template = if page.template.trim().is_empty() {
        None
    } else {
        template::load_template(&page.template).ok()
    };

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
            editing: true,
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
    let mut page = page::load_page(&name)?;
    if let Some(title) = title {
        page.name = title;
    }
    if let Some(icon) = icon {
        page.icon = icon;
    }
    if let Some(note) = note {
        page.note = note;
    }
    page::save_page(&page)?;
    Ok(PageMetaDto::from(&PageMeta {
        name: page.name.clone(),
        title: page.name.clone(),
        template: page.template.clone(),
        icon: page.icon.clone(),
        entries: page.entries.len(),
        modified: String::new(),
        error: None,
    }))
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
    let mut page = page::load_page(&page_name)?;
    if entry.title.trim().is_empty() {
        return Err(invalid("条目标题不能为空"));
    }
    page.upsert(entry);
    page::save_page(&page)?;
    load_payload(&page_name)
}

/// 删一条条目（进条目回收站，不真删）。
#[tauri::command]
pub fn remove_entry(page_name: String, entry_id: String) -> CmdResult<PagePayload> {
    let mut page = page::load_page(&page_name)?;
    let Some(entry) = page.entry(&entry_id).cloned() else {
        return Err(format!("这一页里没有条目 {entry_id}"));
    };
    page::trash_entry(&page_name, &entry)?;
    page.remove(&entry_id);
    page::save_page(&page)?;
    crate::log_info!("删除条目：{} / {}", page_name, entry.title);
    load_payload(&page_name)
}

/// 条目上移 / 下移（列表里的顺序就是录入顺序，值得能调）。
#[tauri::command]
pub fn move_entry(page_name: String, entry_id: String, delta: i32) -> CmdResult<PagePayload> {
    let mut page = page::load_page(&page_name)?;
    let Some(index) = page.index_of(&entry_id) else {
        return Err(format!("这一页里没有条目 {entry_id}"));
    };
    let target = index as i32 + delta;
    if target < 0 || target as usize >= page.entries.len() {
        return Ok(load_payload(&page_name)?);
    }
    let entry = page.entries.remove(index);
    page.entries.insert(target as usize, entry);
    page::save_page(&page)?;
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
/// 不能直接用 `carre_core::block::BLOCK_KINDS`：那份常量停留在 `BlockKind::Parts`
/// （「标准件」引用块）之前，漏了它 —— 界面上就加不出标准件块，而 core 的解析、
/// 校验和数据页渲染其实都支持。这里按 `BlockKind::as_str` 的权威名字补齐
/// （core 已冻结，不能去改那个常量）。
#[tauri::command]
pub fn block_kinds() -> Vec<String> {
    let mut kinds: Vec<String> = carre_core::block::BLOCK_KINDS
        .iter()
        .map(|k| k.to_string())
        .collect();
    for extra in ["标准件"] {
        if !kinds.iter().any(|kind| kind == extra) {
            kinds.push(extra.to_string());
        }
    }
    kinds
}

#[cfg(test)]
mod block_kinds_tests {
    #[test]
    fn kinds_include_the_parts_block() {
        let kinds = super::block_kinds();
        assert!(kinds.iter().any(|kind| kind == "标准件"), "缺少标准件块：{kinds:?}");
        // core 的解析器认得这个名字，别写成别的串
        assert_eq!(
            carre_core::block::BlockKind::parse("标准件").as_str(),
            "标准件"
        );
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_carries_columns_for_every_entry() {
        let pages = page::list_pages();
        if pages.is_empty() {
            return; // 没有数据时跳过（换台机器可能没有 data/pages）
        }
        let payload = load_payload(&pages[0].name).expect("页面读不出来");
        for entry in &payload.page.entries {
            assert!(
                payload.columns.contains_key(&entry.id),
                "条目 {} 没有生效列",
                entry.id
            );
        }
    }

    #[test]
    fn unknown_page_is_an_error_not_a_panic() {
        assert!(load_payload("不存在的页面名").is_err());
    }

    #[test]
    fn template_round_trips_through_serialization() {
        let templates = template::list_templates();
        if templates.is_empty() {
            return;
        }
        let tpl = template::load_template(&templates[0].name).expect("模板读不出来");
        let text = serde_json::to_string(&tpl).expect("序列化模板失败");
        let back: Template = serde_json::from_str(&text).expect("反序列化模板失败");
        assert_eq!(tpl.name, back.name);
        assert_eq!(tpl.blocks.len(), back.blocks.len());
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
