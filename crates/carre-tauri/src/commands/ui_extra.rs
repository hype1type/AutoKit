//! 前端自己的一点界面状态（不属于 core 的 `UiState`，core 每次保存会丢掉不认识的字段）。
//!
//! 目前只有一项：标准件目录里「左栏（标准件）↔ 右栏（技术条件/规格）」的分割比例。
//! 存 `carre/data/ui_extra.json`，形状就是一层扁平 `{ 键: 值 }`，加新键不用改代码。

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::error::CmdResult;

/// 配置文件：`carre/data/ui_extra.json`。
pub fn config_path() -> std::path::PathBuf {
    carre_core::paths::data_dir().join("ui_extra.json")
}

fn load() -> BTreeMap<String, Value> {
    let Ok(text) = std::fs::read_to_string(config_path()) else {
        return BTreeMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn store(map: &BTreeMap<String, Value>) -> CmdResult<()> {
    if let Some(dir) = config_path().parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("建目录失败：{e}"))?;
    }
    let text = serde_json::to_string_pretty(map).map_err(|e| format!("序列化失败：{e}"))?;
    std::fs::write(config_path(), text).map_err(|e| format!("保存失败：{e}"))
}

/// 读一个键（没有就返回 null）。
#[tauri::command]
pub fn ui_extra_get(key: String) -> Value {
    load().remove(&key).unwrap_or(Value::Null)
}

/// 写一个键；`value` 传 null 等于删掉它。
#[tauri::command]
pub fn ui_extra_set(key: String, value: Value) -> CmdResult<Value> {
    let mut map = load();
    if value.is_null() {
        map.remove(&key);
    } else {
        map.insert(key, value.clone());
    }
    store(&map)?;
    Ok(json!(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_lives_under_data_dir() {
        let path = config_path();
        assert!(path.ends_with("ui_extra.json"), "{}", path.display());
    }
}
