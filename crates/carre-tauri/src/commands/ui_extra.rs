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

// ---------------------------------------------------------------------------
// 脚本目录：所有「跑 Python」的地方（知识工程块、脚本块）都从这里找脚本
// ---------------------------------------------------------------------------

/// 脚本目录的默认值（就是现在放 `read_current_admin.py` 的那个目录）。
pub fn default_script_dir() -> String {
    r"D:\CarRe\python-3.10.2".to_string()
}

/// 脚本目录：`ui_extra.json` 里配了就用它，否则用默认。
pub fn script_dir() -> String {
    let saved = load().remove("scriptDir");
    match saved.and_then(|value| value.as_str().map(|text| text.trim().to_string())) {
        Some(text) if !text.is_empty() => text,
        _ => default_script_dir(),
    }
}

/// 命令：读脚本目录。
#[tauri::command]
pub fn script_dir_get() -> String {
    script_dir()
}

/// 命令：设脚本目录（必须是个存在的目录）。
#[tauri::command]
pub fn script_dir_set(path: String) -> Result<String, String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("脚本目录不能为空".to_string());
    }
    if !std::path::Path::new(path).is_dir() {
        return Err(format!("找不到这个目录：{path}"));
    }
    let mut map = load();
    map.insert("scriptDir".to_string(), json!(path));
    store(&map)?;
    Ok(path.to_string())
}

/// 命令：列脚本目录里的 `.py`（脚本块的下拉框用）。
#[tauri::command]
pub fn script_list() -> Vec<String> {
    let dir = std::path::PathBuf::from(script_dir());
    let mut names: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("py") {
                if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                    names.push(name.to_string());
                }
            }
        }
    }
    names.sort();
    names
}

// ---------------------------------------------------------------------------
// 宏目录：「CATIA宏」块用的 .catvbs 放这里；没单独配就跟脚本目录走
// ---------------------------------------------------------------------------

/// 宏目录：`ui_extra.json` 的 `catiaMacroDir`，没配就退回脚本目录。
///
/// 单独一项是因为宏可能和 Python 脚本分开放（宏必须给 CATIA 的
/// `ExecuteScript` 当「库目录」用，路径必须是绝对的）。
pub fn catia_macro_dir() -> String {
    let saved = load().remove("catiaMacroDir");
    match saved.and_then(|value| value.as_str().map(|text| text.trim().to_string())) {
        Some(text) if !text.is_empty() => text,
        _ => script_dir(),
    }
}

/// 命令：读宏目录。
#[tauri::command]
pub fn catia_macro_dir_get() -> String {
    catia_macro_dir()
}

/// 命令：设宏目录（必须是个存在的目录）。
#[tauri::command]
pub fn catia_macro_dir_set(path: String) -> Result<String, String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("宏目录不能为空".to_string());
    }
    if !std::path::Path::new(path).is_dir() {
        return Err(format!("找不到这个目录：{path}"));
    }
    let mut map = load();
    map.insert("catiaMacroDir".to_string(), json!(path));
    store(&map)?;
    Ok(path.to_string())
}

/// 命令：列宏目录里的 CATIA 宏（`.catvbs` / `.CATScript`，「CATIA宏」块的下拉框用）。
///
/// 内置宏（编译进 exe 的那几个）也会一起列出来 —— 它们在宏目录里可能
/// 还没有对应文件，但点下去就能用，不该让人以为「没得选」。
#[tauri::command]
pub fn catia_macro_list() -> Vec<String> {
    let dir = std::path::PathBuf::from(catia_macro_dir());
    let mut names: Vec<String> = crate::catia::builtin_macro_names();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if crate::catia::is_macro_file(&path) {
                if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                    names.push(name.to_string());
                }
            }
        }
    }
    names.sort();
    names.dedup();
    names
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
