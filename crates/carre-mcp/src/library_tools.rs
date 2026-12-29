//! 标准件目录 / 电器件库 / 三类代号册的只读查询。

use carre_core::catalog::Catalog;
use carre_core::electric::{Electric, PartKind};
use serde_json::{json, Value};

use crate::args::{limit, offset, opt_str, paginate, require_str};
use crate::service::ServiceError;

pub fn call(name: &str, args: &Value) -> Result<Value, ServiceError> {
    match name {
        "search_standard_parts" => search_standard_parts(args),
        "search_electric_parts" => search_electric_parts(args),
        "list_code_books" => list_code_books(args),
        "get_code_book" => get_code_book(args),
        other => Err(ServiceError::new(
            "TOOL_NOT_FOUND",
            format!("未知工具：{other}"),
        )),
    }
}

fn search_standard_parts(args: &Value) -> Result<Value, ServiceError> {
    let query = require_str(args, "query")?;
    let catalog = Catalog::load_default();
    let hits = catalog.search(&query, None);
    let page = paginate(hits, offset(args)?, limit(args)?, |entry| {
        json!({
            "code": entry.code,
            "name": entry.name,
            "standard": entry.standard,
            "remark": entry.remark,
            "page": entry.page,
        })
    });
    Ok(page)
}

fn search_electric_parts(args: &Value) -> Result<Value, ServiceError> {
    let query = opt_str(args, "query").unwrap_or_default();
    let kind = opt_str(args, "kind").map(|raw| PartKind::parse(&raw));
    let electric = Electric::load_default();
    let hits: Vec<_> = electric
        .search(&query)
        .into_iter()
        .filter(|part| kind.map(|wanted| part.kind == wanted).unwrap_or(true))
        .collect();
    let page = paginate(hits, offset(args)?, limit(args)?, |part| {
        json!({
            "code": part.code,
            "name": part.name,
            "kind": part.kind.as_str(),
            "group": part.group,
            "series": part.series,
            "cavities": part.cavities,
            "gender": part.gender,
            "wireMin": part.wire_lo,
            "wireMax": part.wire_hi,
            "wireMinMm2": part.wire_lo.map(|w| w as f64 / 100.0),
            "wireMaxMm2": part.wire_hi.map(|w| w as f64 / 100.0),
            "ratedCurrentMa": part.rated_current_ma,
            "sealing": part.sealing,
            "fits": part.fits,
            "remark": part.remark,
        })
    });
    Ok(page)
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
