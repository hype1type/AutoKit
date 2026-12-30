//! 独立 `autokit-mcp` 进程的数据根解析。
//!
//! 优先级：`--data-root` > `%APPDATA%\com.carre.toolbox\bootstrap.json` 里的
//! `dataRoot` > 留给 `carre_core::paths` 的 `CARRE_HOME` / 可执行文件自动探测。
//! 这里只解析路径，不创建目录、不碰数据库。

use std::path::{Path, PathBuf};

use crate::ServiceError;

pub const BOOTSTRAP_FILE: &str = "bootstrap.json";
pub const APP_IDENTIFIER: &str = "com.carre.toolbox";

pub fn default_bootstrap_file() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    if appdata.is_empty() {
        return None;
    }
    Some(PathBuf::from(appdata).join(APP_IDENTIFIER).join(BOOTSTRAP_FILE))
}

/// 从 bootstrap.json 文本里取 `dataRoot`；空串 / 字段缺失都当没配置。
pub fn parse_bootstrap_root(text: &str) -> Result<Option<String>, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("启动配置格式不对：{e}"))?;
    let root = value
        .get("dataRoot")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string);
    Ok(root)
}

pub fn read_bootstrap_root(path: &Path) -> Result<Option<PathBuf>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("读不到启动配置 {}：{e}", path.display()))?;
    Ok(parse_bootstrap_root(&text)?.map(PathBuf::from))
}

/// 解析并应用数据根；返回显式/配置指定的根（`None` 表示交给 core 自动探测）。
pub fn resolve_and_apply(explicit: Option<&Path>) -> Result<(Option<PathBuf>, Option<PathBuf>), String> {
    if let Some(root) = explicit {
        carre_core::paths::init_with(root.to_path_buf());
        return Ok((Some(root.to_path_buf()), None));
    }
    let bootstrap = default_bootstrap_file();
    if let Some(file) = bootstrap.as_deref() {
        if let Some(root) = read_bootstrap_root(file)? {
            carre_core::paths::init_with(root.clone());
            return Ok((Some(root), bootstrap));
        }
    }
    Ok((None, bootstrap))
}

pub fn tool_not_found(message: &str) -> ServiceError {
    ServiceError::new("TOOL_NOT_FOUND", message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bootstrap_root_and_ignores_blank() {
        assert_eq!(
            parse_bootstrap_root(r#"{"dataRoot":"D:\\AutoKitData"}"#).unwrap(),
            Some("D:\\AutoKitData".to_string())
        );
        assert_eq!(parse_bootstrap_root(r#"{"dataRoot":"  "}"#).unwrap(), None);
        assert_eq!(parse_bootstrap_root("{}").unwrap(), None);
        assert!(parse_bootstrap_root("not json").is_err());
    }
}
