//! 数据根目录启动配置（放在数据根之外）。
//!
//! 目录布局保持 `root/carre/{config,data,logs,backups}` 不变；这里只负责
//! “用户选的那个 root 存在哪里、怎么校验、怎么写回”。
//!
//! 默认配置文件放在各平台的应用配置目录（由启动层传入）：
//! - Windows：`%APPDATA%\com.carre.toolbox\bootstrap.json`
//! - Android：应用内部配置目录
//!
//! 修改后需要重启生效：`carre_core::paths::base_dir()` 是进程级 `OnceLock`。

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const BOOTSTRAP_FILE: &str = "bootstrap.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_root: Option<String>,
}

pub fn bootstrap_file(config_dir: &Path) -> PathBuf {
    config_dir.join(BOOTSTRAP_FILE)
}

/// 读启动配置。文件不存在返回 `Ok(None)`；内容损坏返回 `Err`，由调用方决定是否回退默认值。
pub fn read_config(config_dir: &Path) -> Result<Option<BootstrapConfig>, String> {
    let path = bootstrap_file(config_dir);
    if !path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("读不到启动配置 {}：{e}", path.display()))?;
    let config: BootstrapConfig = serde_json::from_str(&text)
        .map_err(|e| format!("启动配置格式不对 {}：{e}", path.display()))?;
    Ok(Some(config))
}

/// 已经配置好的数据根；没配、空串或读失败都当作“没配”。
pub fn configured_root(config_dir: &Path) -> Option<PathBuf> {
    let config = read_config(config_dir).ok().flatten()?;
    let text = config.data_root?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

/// 写回数据根配置；返回写入的 `bootstrap.json` 路径。
pub fn write_root(config_dir: &Path, root: &Path) -> Result<PathBuf, String> {
    let config = BootstrapConfig {
        data_root: Some(root.display().to_string()),
    };
    let bytes =
        serde_json::to_vec_pretty(&config).map_err(|e| format!("序列化启动配置失败：{e}"))?;
    let path = bootstrap_file(config_dir);
    carre_core::catalog::write_atomic(&path, &bytes)?;
    Ok(path)
}

/// 校验并准备一个可写的数据根目录；只创建目录，不移动/删除已有数据。
pub fn validate_root(input: &str) -> Result<PathBuf, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("数据根目录不能为空".to_string());
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err("数据根目录必须是绝对路径".to_string());
    }
    if path.exists() && !path.is_dir() {
        return Err(format!("{} 不是目录", path.display()));
    }
    std::fs::create_dir_all(&path).map_err(|e| format!("建不了目录 {}：{e}", path.display()))?;
    // 试写一个隐藏探针文件，确认当前平台权限真的能写（Android 所有文件权限没给时这里会失败）。
    // 保留这个零字节探针，避免直接 remove_file 触碰用户目录里的文件。
    let probe = path.join(".autokit-write-test");
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&probe)
        .map_err(|e| format!("目录不可写 {}：{e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
#[path = "data_root_tests.rs"]
mod tests;
