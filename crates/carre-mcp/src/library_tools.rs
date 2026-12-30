//! 标准件目录 / 接插件库 / 三类代号册的只读查询。

use std::collections::BTreeMap;

use carre_core::catalog::{Catalog, CatalogEntry};
use carre_core::constants::PARSED_FIELDS;
use carre_core::connector_library::{validate_part, ConnectorLibrary, ConnectorPart, PartKind, PartSpec};
use carre_core::symbol_library::{SymbolLibrary, SymbolRecord};
use carre_core::symbol_library_builtins;
use serde_json::{json, Map, Value};

use crate::args::{limit, offset, opt_str, paginate, require_str};
use crate::service::ServiceError;

pub fn call(name: &str, args: &Value) -> Result<Value, ServiceError> {
    match name {
        "search_standard_parts" => search_standard_parts(args),
        "lookup_standard_part" => lookup_standard_part(args),
        "search_connector_parts" => search_connector_parts(args),
        "list_symbols" => list_symbols(args),
        "get_symbol" => get_symbol(args),
        "list_code_books" => list_code_books(args),
        "get_code_book" => get_code_book(args),
        other => Err(ServiceError::new(
            "TOOL_NOT_FOUND",
            format!("未知工具：{other}"),
        )),
    }
}

fn entry_json(entry: &CatalogEntry) -> Value {
    json!({
        "code": entry.code,
        "name": entry.name,
        "standard": entry.standard,
        "remark": entry.remark,
        "page": entry.page,
    })
}

/// 查询串是否像一条标准件编号（单段、纯 ASCII 字母数字、至少含一个字母）。
///
/// 中文名称 / 标准号 / 多词检索（如「Q320 螺栓」「六角法兰面」）不按编号解析，
/// 避免把普通关键词误判成解析失败。
fn looks_like_part_code(text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty()
        && !trimmed.chars().any(char::is_whitespace)
        && trimmed.chars().all(|ch| ch.is_ascii_alphanumeric())
        && trimmed.chars().any(|ch| ch.is_ascii_alphabetic())
}

/// 按标准件编号规则解析一条编号 / 型号：目录最长前缀 + 逐段解析 + 规格视图。
fn standard_part_lookup(catalog: &Catalog, raw: &str) -> Value {
    let normalized = carre_core::parser::normalize_code(raw);
    let catalog_code = carre_core::partcode::catalog_code_of(catalog, raw);
    let entry = catalog.get(&catalog_code);
    let found = entry.is_some();
    let auto_diameter = carre_core::partcode::auto_diameter(catalog, raw);

    let mut parsed = carre_core::parser::parse_code(raw, Some(catalog));
    let specs = carre_core::specs::get_specs();
    carre_core::specs::attach_to(&mut parsed, specs);
    let spec_view = if parsed.is_error() {
        None
    } else {
        carre_core::specs::spec_view(specs, &parsed)
    };
    let mut fields = Map::new();
    for field in PARSED_FIELDS {
        let value = parsed.get(field);
        if !value.trim().is_empty() {
            fields.insert((*field).to_string(), Value::String(value));
        }
    }
    let kind = if parsed.is_error() {
        "error"
    } else if !parsed.warning.trim().is_empty() {
        "warning"
    } else {
        "ok"
    };
    let spec = match spec_view {
        Some(view) => json!({
            "partKey": view.part_key,
            "sizeCode": view.size_code,
            "segments": view.segments,
            "summary": view.summary,
            "checkStatus": view.check_status,
            "checkText": view.check_text,
            "found": view.found,
        }),
        None => Value::Null,
    };
    json!({
        "input": raw,
        "normalizedCode": normalized,
        "catalogCode": catalog_code,
        "found": found,
        "autoDiameter": auto_diameter,
        "entry": entry.map(entry_json).unwrap_or(Value::Null),
        "parse": {
            "kind": kind,
            "error": parsed.error,
            "warning": parsed.warning,
            "fields": fields,
        },
        "spec": spec,
    })
}

fn search_standard_parts(args: &Value) -> Result<Value, ServiceError> {
    let query = require_str(args, "query")?;
    let catalog = Catalog::load_default();
    let mut hits: Vec<&CatalogEntry> = catalog.search(&query, None);
    let mut lookup = None;
    if looks_like_part_code(&query) {
        let resolved = standard_part_lookup(&catalog, &query);
        let catalog_code = resolved
            .get("catalogCode")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        // 完整型号 / 带规格后缀的编号在模糊目录检索里不一定命中：把最长前缀对上的
        // 目录条目补到结果最前（同一编号只留一条）。
        if let Some(entry) = catalog.get(&catalog_code) {
            hits.retain(|hit| hit.code != entry.code);
            hits.insert(0, entry);
        }
        lookup = Some(resolved);
    }
    let mut page = paginate(hits, offset(args)?, limit(args)?, |entry| entry_json(entry));
    page["query"] = Value::String(query);
    if let Some(lookup) = lookup {
        page["lookup"] = lookup;
    }
    Ok(page)
}

fn lookup_standard_part(args: &Value) -> Result<Value, ServiceError> {
    let code = require_str(args, "code")?;
    let catalog = Catalog::load_default();
    Ok(standard_part_lookup(&catalog, &code))
}

fn search_connector_parts(args: &Value) -> Result<Value, ServiceError> {
    let query = opt_str(args, "query").unwrap_or_default();
    let kind = opt_str(args, "kind").map(|raw| PartKind::parse(&raw));
    let connector_library = ConnectorLibrary::load_default();
    let hits: Vec<_> = connector_library
        .search(&query)
        .into_iter()
        .filter(|part| kind.map(|wanted| part.kind() == wanted).unwrap_or(true))
        .collect();
    let page = paginate(hits, offset(args)?, limit(args)?, |part| part_json(part));
    Ok(page)
}

/// 接插件物料的 MCP 输出：公共字段 + 当前类别专属的 `spec`。
///
/// 不再把孔数 / 线径 / 额定电流等全部平铺给所有类别，避免 AI 把护套字段填到端子里。
/// 老数据如果缺当前类别必填字段，在 `issues` 里说明，方便先补录再选型。
fn part_json(part: &ConnectorPart) -> Value {
    let spec = match &part.spec {
        PartSpec::Sheath(spec) => json!({
            "cavities": spec.cavities,
            "gender": spec.gender,
            "sealing": spec.sealing,
        }),
        PartSpec::Terminal(spec) => json!({
            "gender": spec.gender,
            "wireMin": spec.wire_lo,
            "wireMax": spec.wire_hi,
            "wireMinMm2": spec.wire_lo.map(|w| w as f64 / 100.0),
            "wireMaxMm2": spec.wire_hi.map(|w| w as f64 / 100.0),
            "ratedCurrentMa": spec.rated_current_ma,
            "fits": spec.fits,
        }),
        PartSpec::Seal(spec) => json!({
            "wireMin": spec.wire_lo,
            "wireMax": spec.wire_hi,
            "wireMinMm2": spec.wire_lo.map(|w| w as f64 / 100.0),
            "wireMaxMm2": spec.wire_hi.map(|w| w as f64 / 100.0),
            "fits": spec.fits,
        }),
        PartSpec::Plug(spec) => json!({ "fits": spec.fits }),
        PartSpec::Other => json!({}),
    };
    let issues: Vec<String> = validate_part(part).err().into_iter().collect();
    json!({
        "code": part.code,
        "name": part.name,
        "kind": part.kind().as_str(),
        "group": part.group,
        "series": part.series,
        "spec": spec,
        "remark": part.remark,
        "issues": issues,
    })
}

/// 内置符号与自定义符号合并后的统一视图（自定义同 id 覆盖内置，与前端 `mergeSymbols` 一致）。
#[derive(Debug, Clone)]
struct SymbolItem {
    id: String,
    name: String,
    en: String,
    category: String,
    standard: String,
    clause: String,
    status: String,
    source: String,
    usage: u32,
    version: String,
    description: String,
    keywords: Vec<String>,
    pins: Value,
    template: String,
    svg: String,
    elements: Value,
    builtin: bool,
    created_at: String,
    updated_at: String,
}

fn symbol_item_from_builtin(symbol: &symbol_library_builtins::BuiltinSymbol) -> SymbolItem {
    SymbolItem {
        id: symbol.id.clone(),
        name: symbol.name.clone(),
        en: symbol.en.clone(),
        category: symbol.category.clone(),
        standard: symbol.standard.clone(),
        clause: symbol.clause.clone(),
        status: symbol.status.clone(),
        source: if symbol.source.trim().is_empty() {
            "内置".to_string()
        } else {
            symbol.source.clone()
        },
        usage: symbol.usage,
        version: symbol.version.clone(),
        description: symbol.description.clone(),
        keywords: symbol.keywords.clone(),
        pins: serde_json::to_value(&symbol.pins).unwrap_or(Value::Array(Vec::new())),
        template: symbol.template.clone(),
        svg: symbol.svg.clone(),
        elements: Value::Array(Vec::new()),
        builtin: true,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

fn symbol_item_from_custom(symbol: &SymbolRecord) -> SymbolItem {
    SymbolItem {
        id: symbol.id.clone(),
        name: symbol.name.clone(),
        en: symbol.en.clone(),
        category: if symbol.category.trim().is_empty() {
            "自定义".to_string()
        } else {
            symbol.category.clone()
        },
        standard: symbol.standard.clone(),
        clause: symbol.clause.clone(),
        status: if symbol.status.trim().is_empty() {
            "草稿".to_string()
        } else {
            symbol.status.clone()
        },
        source: if symbol.source.trim().is_empty() {
            "项目自定义".to_string()
        } else {
            symbol.source.clone()
        },
        usage: symbol.usage,
        version: symbol.version.clone(),
        description: symbol.description.clone(),
        keywords: symbol.keywords.clone(),
        pins: serde_json::to_value(&symbol.pins).unwrap_or(Value::Array(Vec::new())),
        template: symbol.template.clone(),
        svg: String::new(),
        elements: serde_json::to_value(&symbol.elements).unwrap_or(Value::Array(Vec::new())),
        builtin: false,
        created_at: symbol.created_at.clone(),
        updated_at: symbol.updated_at.clone(),
    }
}

/// 全部符号：内置在前，自定义同 id 覆盖；按使用频次降序、同频次按名称稳定排序。
fn merged_symbols() -> Vec<SymbolItem> {
    let mut map: BTreeMap<String, SymbolItem> = BTreeMap::new();
    for symbol in symbol_library_builtins::all() {
        map.insert(symbol.id.clone(), symbol_item_from_builtin(symbol));
    }
    let custom = SymbolLibrary::load_default();
    for symbol in custom.list() {
        map.insert(symbol.id.clone(), symbol_item_from_custom(&symbol));
    }
    let mut items: Vec<SymbolItem> = map.into_values().collect();
    items.sort_by(|a, b| {
        b.usage
            .cmp(&a.usage)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });
    items
}

fn symbol_summary(item: &SymbolItem) -> Value {
    let pin_count = item.pins.as_array().map(Vec::len).unwrap_or(0);
    json!({
        "id": item.id,
        "name": item.name,
        "en": item.en,
        "category": item.category,
        "standard": item.standard,
        "clause": item.clause,
        "status": item.status,
        "source": item.source,
        "usage": item.usage,
        "version": item.version,
        "description": item.description,
        "keywords": item.keywords,
        "pinCount": pin_count,
        "template": item.template,
        "builtin": item.builtin,
    })
}

fn symbol_detail(item: &SymbolItem) -> Value {
    let mut value = symbol_summary(item);
    value["pins"] = item.pins.clone();
    value["createdAt"] = Value::String(item.created_at.clone());
    value["updatedAt"] = Value::String(item.updated_at.clone());
    let graphics = if item.builtin {
        json!({
            "viewBox": "0 0 24 24",
            "svg": item.svg,
        })
    } else {
        json!({
            "viewBox": "0 0 24 24",
            "template": item.template,
            "elements": item.elements,
        })
    };
    value["graphics"] = graphics;
    value
}

fn symbol_match_query(item: &SymbolItem, tokens: &[String]) -> bool {
    if tokens.is_empty() {
        return true;
    }
    let mut hay = vec![
        item.id.clone(),
        item.name.clone(),
        item.en.clone(),
        item.category.clone(),
        item.standard.clone(),
        item.clause.clone(),
        item.description.clone(),
    ];
    hay.extend(item.keywords.iter().cloned());
    let hay = hay.join(" ").to_lowercase();
    tokens.iter().all(|token| hay.contains(token.as_str()))
}

fn list_symbols(args: &Value) -> Result<Value, ServiceError> {
    let tokens: Vec<String> = opt_str(args, "query")
        .unwrap_or_default()
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let category = opt_str(args, "category").filter(|text| text != "全部");
    let status = opt_str(args, "status").filter(|text| text != "全部");
    let source = opt_str(args, "source").filter(|text| text != "全部");

    let all = merged_symbols();
    let builtin_count = all.iter().filter(|item| item.builtin).count();
    let custom_count = all.len() - builtin_count;
    let mut categories: Vec<String> = Vec::new();
    for item in &all {
        if !categories.contains(&item.category) {
            categories.push(item.category.clone());
        }
    }
    categories.sort();

    let filtered: Vec<SymbolItem> = all
        .into_iter()
        .filter(|item| category.as_deref().map(|c| item.category == c).unwrap_or(true))
        .filter(|item| status.as_deref().map(|s| item.status == s).unwrap_or(true))
        .filter(|item| {
            source
                .as_deref()
                .map(|s| match s {
                    "内置" => item.builtin,
                    "自定义" | "项目自定义" => !item.builtin,
                    _ => item.source == s,
                })
                .unwrap_or(true)
        })
        .filter(|item| symbol_match_query(item, &tokens))
        .collect();
    let mut page = paginate(filtered, offset(args)?, limit(args)?, symbol_summary);
    page["builtinCount"] = json!(builtin_count);
    page["customCount"] = json!(custom_count);
    page["categories"] = json!(categories);
    Ok(page)
}

fn get_symbol(args: &Value) -> Result<Value, ServiceError> {
    let id = require_str(args, "id")?;
    let items = merged_symbols();
    let key = id.trim();
    items
        .iter()
        .find(|item| item.id == key)
        .or_else(|| items.iter().find(|item| item.id.eq_ignore_ascii_case(key)))
        .map(symbol_detail)
        .ok_or_else(|| {
            ServiceError::not_found(format!(
                "符号 {id} 不存在；先用 list_symbols 按名称或分类查找可用符号 id"
            ))
        })
}

fn list_code_books(args: &Value) -> Result<Value, ServiceError> {
    let kind = require_str(args, "kind")?;
    let rows: Vec<Value> = match kind.as_str() {
        "terminal" => carre_core::terminal::list_readonly()
            .map_err(ServiceError::internal)?
            .iter()
            .filter_map(|book| serde_json::to_value(book).ok())
            .collect(),
        "harness" => carre_core::harness_code::list_readonly()
            .map_err(ServiceError::internal)?
            .iter()
            .filter_map(|book| serde_json::to_value(book).ok())
            .collect(),
        "connector" => carre_core::connector_code::list_readonly()
            .map_err(ServiceError::internal)?
            .iter()
            .filter_map(|book| serde_json::to_value(book).ok())
            .collect(),
        other => {
            return Err(ServiceError::invalid(format!(
                "kind 只能是 terminal / harness / connector，收到 {other}"
            )))
        }
    };
    Ok(json!({ "kind": kind, "total": rows.len(), "items": rows }))
}

fn get_code_book(args: &Value) -> Result<Value, ServiceError> {
    let kind = require_str(args, "kind")?;
    let id = require_str(args, "id")?;
    let book: Value = match kind.as_str() {
        "terminal" => carre_core::terminal::load_readonly(&id)
            .map_err(|err| ServiceError::not_found(format!("读不到代号册 terminal/{id}：{err}")))
            .and_then(|book| {
                serde_json::to_value(&book)
                    .map_err(|e| ServiceError::internal(format!("代号册序列化失败：{e}")))
            })?,
        "harness" => carre_core::harness_code::load_readonly(&id)
            .map_err(|err| ServiceError::not_found(format!("读不到代号册 harness/{id}：{err}")))
            .and_then(|book| {
                serde_json::to_value(&book)
                    .map_err(|e| ServiceError::internal(format!("代号册序列化失败：{e}")))
            })?,
        "connector" => carre_core::connector_code::load_readonly(&id)
            .map_err(|err| ServiceError::not_found(format!("读不到代号册 connector/{id}：{err}")))
            .and_then(|book| {
                serde_json::to_value(&book)
                    .map_err(|e| ServiceError::internal(format!("代号册序列化失败：{e}")))
            })?,
        other => {
            return Err(ServiceError::invalid(format!(
                "kind 只能是 terminal / harness / connector，收到 {other}"
            )))
        }
    };
    Ok(json!({ "kind": kind, "book": book }))
}
