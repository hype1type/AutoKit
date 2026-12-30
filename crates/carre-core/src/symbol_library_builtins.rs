//! 标准符号库内置符号（只读，GB/T 4728 / IEC 60617 / DIN 72552 摘编）。
//!
//! 与前端 `ui/src/ui/symbolLibraryBuiltins.json` 共用同一份数据：
//! 前端页面用 `BUILTIN_SYMBOLS`，MCP 只读工具通过本模块读取，避免两套内置符号漂移。
//! 用户自绘 / 覆盖的自定义符号仍由 [`crate::symbol_library::SymbolLibrary`] 管理。

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::symbol_library::SymbolPin;

/// 一条内置符号。字段口径与前端 `SymbolDef` 一致。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltinSymbol {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub en: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub standard: String,
    #[serde(default)]
    pub clause: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub usage: u32,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub pins: Vec<SymbolPin>,
    #[serde(default)]
    pub template: String,
    /// 24×24 坐标系下的内联 SVG 内容（图元片段，不含外层 `<svg>`）。
    #[serde(default)]
    pub svg: String,
}

fn symbols() -> &'static [BuiltinSymbol] {
    static BUILTIN: OnceLock<Vec<BuiltinSymbol>> = OnceLock::new();
    BUILTIN.get_or_init(|| {
        serde_json::from_str::<Vec<BuiltinSymbol>>(include_str!(
            "../../../ui/src/ui/symbolLibraryBuiltins.json"
        ))
        .unwrap_or_default()
    })
}

/// 全部内置符号（保持数据文件顺序）。
pub fn all() -> &'static [BuiltinSymbol] {
    symbols()
}

/// 按 id 查内置符号（大小写不敏感）。
pub fn get(id: &str) -> Option<&'static BuiltinSymbol> {
    let key = id.trim();
    if key.is_empty() {
        return None;
    }
    symbols()
        .iter()
        .find(|symbol| symbol.id.eq_ignore_ascii_case(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_symbols_load_from_shared_json() {
        assert_eq!(all().len(), 97);
        let connector = get("connector").expect("内置接插件符号");
        assert_eq!(connector.source, "内置");
        assert!(!connector.svg.is_empty());
        assert!(get("FUSE").is_some(), "按 id 查询应大小写不敏感");
        assert!(get("missing-symbol").is_none());
    }
}
