//! MCP 写入开关：默认只读，只有用户在 AutoKit 设置页明确开启后才暴露写入工具。
//!
//! 配置文件放在 `<数据根>/carre/config/mcp/settings.json`，应用内服务与 Windows 独立
//! `autokit-mcp.exe` 进程读同一个文件，避免两端状态不一致。读取失败一律按关闭处理。
//! 只有本机注册状态有效且 `allowWrites=true` 时写入才生效，与业务命令的只读闸门一致。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct McpSettings {
    allow_writes: bool,
}

fn settings_dir() -> PathBuf {
    carre_core::paths::config_dir().join("mcp")
}

pub fn settings_path() -> PathBuf {
    settings_dir().join("settings.json")
}

pub fn changes_path() -> PathBuf {
    settings_dir().join("changes.json")
}

/// 成功写入 / 撤销后落一份「变更通知」文件（内容为最近一次变更的摘要）。
///
/// 应用内 HTTP 服务与 Windows 独立 `autokit-mcp.exe` 都可能写数据，单靠进程内事件
/// 覆盖不了独立进程；桌面 / 平板宿主统一轮询这个文件，看到内容变化就刷新缓存并
/// 通知前端页面重读。文件很小，原子替换写入。
pub fn notice_path() -> PathBuf {
    settings_dir().join("last_change.json")
}

pub fn writes_enabled() -> bool {
    if !carre_core::license::status().ok {
        return false;
    }
    let Ok(text) = std::fs::read_to_string(settings_path()) else {
        return false;
    };
    serde_json::from_str::<McpSettings>(&text)
        .map(|s| s.allow_writes)
        .unwrap_or(false)
}

pub fn set_writes_enabled(enabled: bool) -> Result<(), String> {
    let dir = settings_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建 MCP 配置目录失败：{e}"))?;
    let doc = McpSettings {
        allow_writes: enabled,
    };
    let text = serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化 MCP 配置失败：{e}"))?;
    carre_core::catalog::write_atomic(&settings_path(), format!("{text}\n").as_bytes())
}
