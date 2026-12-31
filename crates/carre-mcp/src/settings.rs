//! MCP 配置：受控写入开关，以及应用内 HTTP 服务的固定端口与访问 Token。
//!
//! 配置文件放在 `<数据根>/carre/config/mcp/settings.json`，应用内服务与 Windows 独立
//! `autokit-mcp.exe` 进程读同一个文件，避免两端状态不一致。读取失败一律按默认值处理。
//! 端口和 Token 一旦生成就持久保存，只有用户在设置页明确点击「重新生成」才会改变；
//! 只有本机注册状态有效且 `allowWrites=true` 时写入才生效，与业务命令的只读闸门一致。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// 应用内 HTTP MCP 服务的默认固定端口。
///
/// 选一个不常见的端口，减少和其它本机服务冲突的概率；端口被占用时不会自动漂移，
/// 由用户在设置页点击「重新生成」显式更换。
pub const DEFAULT_PORT: u16 = 17890;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct McpSettings {
    allow_writes: bool,
    /// 固定监听端口；空值或非法值回退到 `DEFAULT_PORT`。
    port: Option<u16>,
    /// 固定访问 Token；首次启用服务或点击重新生成时写入。
    token: Option<String>,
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

fn load() -> McpSettings {
    let Ok(text) = std::fs::read_to_string(settings_path()) else {
        return McpSettings::default();
    };
    serde_json::from_str::<McpSettings>(&text).unwrap_or_default()
}

fn save(settings: &McpSettings) -> Result<(), String> {
    let dir = settings_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建 MCP 配置目录失败：{e}"))?;
    let text = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("序列化 MCP 配置失败：{e}"))?;
    carre_core::catalog::write_atomic(&settings_path(), format!("{text}\n").as_bytes())
}

fn valid_port(port: Option<u16>) -> Option<u16> {
    port.filter(|value| *value >= 1024)
}

fn valid_token(token: Option<&str>) -> Option<String> {
    token
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

pub fn writes_enabled() -> bool {
    if !carre_core::license::status().ok {
        return false;
    }
    load().allow_writes
}

pub fn set_writes_enabled(enabled: bool) -> Result<(), String> {
    let mut settings = load();
    settings.allow_writes = enabled;
    save(&settings)
}

/// 当前生效的固定端口：已保存的合法端口优先，否则使用默认端口。
pub fn configured_port() -> u16 {
    valid_port(load().port).unwrap_or(DEFAULT_PORT)
}

/// 已保存的访问 Token；从未启用过服务时返回 `None`。
pub fn stored_token() -> Option<String> {
    valid_token(load().token.as_deref())
}

/// 读取固定端口与 Token；第一次调用时生成 Token 和默认端口并写盘。
///
/// 后续启动只要配置文件仍在，就会得到完全相同的端口和 Token。
pub fn ensure_connection() -> Result<(u16, String), String> {
    let mut settings = load();
    let port = valid_port(settings.port).unwrap_or(DEFAULT_PORT);
    let token = match valid_token(settings.token.as_deref()) {
        Some(token) => token,
        None => crate::http::generate_token(),
    };
    if settings.port != Some(port) || settings.token.as_deref() != Some(token.as_str()) {
        settings.port = Some(port);
        settings.token = Some(token.clone());
        save(&settings)?;
    }
    Ok((port, token))
}

/// 保存新的固定端口；保留原有 Token 与写入开关。
pub fn save_port(port: u16) -> Result<(), String> {
    if port < 1024 {
        return Err(format!("MCP 端口 {port} 不合法，需在 1024～65535 之间"));
    }
    let mut settings = load();
    settings.port = Some(port);
    save(&settings)
}

/// 重新生成 Token 并持久化；保留端口与写入开关。
pub fn rotate_token() -> Result<String, String> {
    let mut settings = load();
    let next = crate::http::generate_token();
    settings.token = Some(next.clone());
    save(&settings)?;
    Ok(next)
}
