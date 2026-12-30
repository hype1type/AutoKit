//! 数据模板与工具数据页的只读查询（Windows 数据工具）。
//!
//! 只调用 `list_templates` / `load_template` / `list_pages` / `load_page` 这些
//! 纯读入口；不调用会补 ID / 回写页面的界面辅助（`ensure_ids` / `load_payload`），
//! 保证只读 MCP 不会改任何文件。

use carre_core::block::{as_text, is_empty_value};
use carre_core::page::Entry;
use carre_core::template::Template;
use serde_json::{json, Value};

use crate::args::{limit, offset, opt_str, paginate, require_str};
use crate::service::ServiceError;

pub fn call(name: &str, args: &Value) -> Result<Value, ServiceError> {
    match name {
        "list_templates" => list_templates(),
        "get_template" => get_template(args),
        "list_pages" => list_pages(),
        "get_page" => get_page(args),
        "list_page_entries" => list_page_entries(args),
        "get_page_entry" => get_page_entry(args),
        other => Err(ServiceError::new(
            "TOOL_NOT_FOUND",
            format!("未知工具：{other}"),
        )),
    }
}

fn template_meta_json(meta: &carre_core::template::TemplateMeta) -> Value {
    json!({
        "name": meta.name,
        "title": meta.title,
        "blockCount": meta.blocks,
        "hasTable": meta.has_table,
        "note": meta.note,
        "locked": meta.locked,
        "error": meta.error,
    })
}

fn list_templates() -> Result<Value, ServiceError> {
    let items: Vec<Value> = carre_core::template::list_templates()
        .iter()
        .map(template_meta_json)
        .collect();
    Ok(json!({ "total": items.len(), "items": items }))
}

fn template_json(name: String, template: &Template) -> Value {
    json!({
        "name": name,
        "id": template.id,
        "title": template.title(),
        "version": template.version,
        "note": template.note,
        "unit": template.unit,
        "locked": template.locked,
        "blocks": template.blocks,
        "table": template.table,
    })
}

fn get_template(args: &Value) -> Result<Value, ServiceError> {
    let name = require_str(args, "name")?;
    let template = carre_core::template::load_template(&name)
        .map_err(|err| ServiceError::not_found(format!("读不到模板「{name}」：{err}")))?;
    Ok(template_json(name, &template))
}

fn page_meta_json(meta: &carre_core::page::PageMeta) -> Value {
    json!({
        "name": meta.name,
        "title": meta.title,
        "template": meta.template,
        "icon": meta.icon,
        "entryCount": meta.entries,
        "modified": meta.modified,
        "error": meta.error,
    })
}

fn list_pages() -> Result<Value, ServiceError> {
    let items: Vec<Value> = carre_core::page::list_pages()
        .iter()
        .map(page_meta_json)
        .collect();
    Ok(json!({ "total": items.len(), "items": items }))
}

fn entry_summary(entry: &Entry, template: Option<&Template>) -> Value {
    let filled_blocks = entry
        .blocks
        .values()
        .filter(|value| !is_empty_value(Some(value)))
        .count();
    let table_rows = entry
        .table
        .as_ref()
        .and_then(|table| table.get("行"))
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    json!({
        "id": entry.id,
        "title": entry.display_title(template),
        "updated": entry.updated,
        "filledBlockCount": filled_blocks,
        "tableRowCount": table_rows,
    })
}

fn entry_matches(entry: &Entry, query: &str) -> bool {
    if entry.title.to_lowercase().contains(query) {
        return true;
    }
    entry.blocks.values().any(|value| {
        as_text(Some(value)).to_lowercase().contains(query)
    })
}

fn load_page_and_template(name: &str) -> Result<(carre_core::page::Page, Option<Template>), ServiceError> {
    let page = carre_core::page::load_page(name)
        .map_err(|err| ServiceError::not_found(format!("读不到数据页「{name}」：{err}")))?;
    let template = carre_core::template::resolve_for_page(&page).map(|(_, template)| template);
    Ok((page, template))
}

fn get_page(args: &Value) -> Result<Value, ServiceError> {
    let name = require_str(args, "name")?;
    let (page, template) = load_page_and_template(&name)?;
    let entries: Vec<&Entry> = page.entries.iter().collect();
    let page_no = paginate(entries, offset(args)?, limit(args)?, |entry| {
        entry_summary(entry, template.as_ref())
    });
    Ok(json!({
        "page": {
            "name": page.name,
            "title": page.title(),
            "template": page.template,
            "templateId": page.template_id,
            "icon": page.icon,
            "note": page.note,
            "entryCount": page.entries.len(),
        },
        "template": template.as_ref().map(|tpl| json!({
            "id": tpl.id,
            "title": tpl.title(),
            "blockCount": tpl.blocks.len(),
            "hasTable": tpl.table.is_some(),
        })),
        "entries": page_no,
    }))
}

fn list_page_entries(args: &Value) -> Result<Value, ServiceError> {
    let name = require_str(args, "name")?;
    let (page, template) = load_page_and_template(&name)?;
    let query = opt_str(args, "query").map(|text| text.to_lowercase());
    let entries: Vec<&Entry> = page
        .entries
        .iter()
        .filter(|entry| {
            query
                .as_deref()
                .map(|needle| entry_matches(entry, needle))
                .unwrap_or(true)
        })
        .collect();
    let page_no = paginate(entries, offset(args)?, limit(args)?, |entry| {
        entry_summary(entry, template.as_ref())
    });
    Ok(json!({ "pageName": name, "entries": page_no }))
}

fn get_page_entry(args: &Value) -> Result<Value, ServiceError> {
    let name = require_str(args, "name")?;
    let entry_id = require_str(args, "entryId")?;
    let (page, _template) = load_page_and_template(&name)?;
    let entry = page
        .entries
        .iter()
        .find(|entry| entry.id == entry_id)
        .ok_or_else(|| {
            ServiceError::not_found(format!(
                "数据页「{name}」里没有条目 {entry_id}；先用 list_page_entries 确认 id"
            ))
        })?;
    Ok(json!({
        "pageName": name,
        "entry": serde_json::to_value(entry).map_err(|e| ServiceError::internal(format!("条目序列化失败：{e}")))?,
    }))
}
