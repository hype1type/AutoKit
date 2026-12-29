//! 参数解析与分页辅助：所有错误统一成结构化 `ServiceError`。

use serde_json::Value;

use crate::service::ServiceError;

pub fn require_str(args: &Value, key: &str) -> Result<String, ServiceError> {
    match args.get(key).and_then(Value::as_str) {
        Some(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        Some(_) => Err(ServiceError::invalid(format!("{key} 不能为空"))),
        None => Err(ServiceError::invalid(format!("缺少必填参数 {key}"))),
    }
}

pub fn opt_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

pub fn opt_usize(args: &Value, key: &str, default: usize) -> Result<usize, ServiceError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Number(number)) => number
            .as_u64()
            .map(|value| value as usize)
            .ok_or_else(|| ServiceError::invalid(format!("{key} 必须是非负整数"))),
        Some(Value::String(text)) => text
            .trim()
            .parse::<usize>()
            .map_err(|_| ServiceError::invalid(format!("{key} 必须是非负整数"))),
        Some(_) => Err(ServiceError::invalid(format!("{key} 必须是非负整数"))),
    }
}

pub fn limit(args: &Value) -> Result<usize, ServiceError> {
    let value = opt_usize(args, "limit", 100)?;
    if value == 0 {
        return Err(ServiceError::invalid("limit 至少为 1"));
    }
    Ok(value.min(500))
}

pub fn offset(args: &Value) -> Result<usize, ServiceError> {
    opt_usize(args, "offset", 0)
}

/// 对内存列表做分页并返回统一的分页结构。
pub fn paginate<T>(
    items: Vec<T>,
    offset: usize,
    limit: usize,
    serialize: impl Fn(&T) -> Value,
) -> Value {
    let total = items.len();
    let page: Vec<Value> = items
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|item| serialize(&item))
        .collect();
    let next = offset.saturating_add(limit);
    let has_more = next < total;
    serde_json::json!({
        "total": total,
        "offset": offset,
        "limit": limit,
        "hasMore": has_more,
        "nextOffset": if has_more { Value::from(next) } else { Value::Null },
        "items": page,
    })
}
