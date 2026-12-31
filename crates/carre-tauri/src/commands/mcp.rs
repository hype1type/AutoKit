//! MCP 接入设置页命令：状态、自检、应用内 HTTP 服务启停、固定地址与 Token 管理。
//!
//! Windows 端默认给客户端生成指向同目录 `autokit-mcp.exe` 的 stdio 配置，也可以
//! 在应用内额外开启局域网 HTTP 服务；Android 端用 `carre_mcp::http::Host` 在
//! `0.0.0.0:<固定端口>` 提供 Streamable HTTP（同一设备走 loopback，同网段设备走局域网地址）。
//! 端口与 Token 持久化在 `<数据根>/carre/config/mcp/settings.json`，重启应用或启停服务都保持不变，
//! 只有点击「重新生成」才会更换；服务生命周期仍只保存在当前进程内（重启后默认关闭）。
//! 受控写入默认关闭，可在设置页开启；开关与连接配置落在同一个 settings.json。

use carre_core::platform::{PlatformCapabilities, PlatformKind};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};

use crate::error::CmdResult;
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpToolGroupDto {
    pub id: String,
    pub label: String,
    pub available: bool,
    pub requires_data_tools: bool,
    pub requires_write: bool,
    pub tools: Vec<String>,
    /// 工具名 → 中文名称，供设置页能力清单展示。
    pub tool_labels: std::collections::BTreeMap<String, String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpStatus {
    pub platform: PlatformKind,
    pub read_only: bool,
    pub write_enabled: bool,
    pub version: String,
    pub tool_count: usize,
    pub groups: Vec<McpToolGroupDto>,
    pub binary_path: Option<String>,
    pub binary_exists: bool,
    pub data_root: String,
    pub db_file: String,
    pub bootstrap_file: Option<String>,
    pub schema_version: i32,
    pub db_ready: bool,
    pub db_message: Option<String>,
    pub running: bool,
    pub url: Option<String>,
    pub lan_url: Option<String>,
    pub token: Option<String>,
    pub port: Option<u16>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpCheckItem {
    pub id: String,
    pub label: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpCheckResult {
    pub ok: bool,
    pub items: Vec<McpCheckItem>,
}

fn standalone_binary_path<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    if PlatformKind::current() == PlatformKind::Android {
        return None;
    }
    let exe = if cfg!(windows) {
        "autokit-mcp.exe"
    } else {
        "autokit-mcp"
    };
    let _ = app;
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|dir| dir.join(exe)))
        .map(|path| path.display().to_string())
}

fn bootstrap_file<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(carre_mcp::workspace::BOOTSTRAP_FILE).display().to_string())
}

fn status_for<R: Runtime>(app: &AppHandle<R>, state: &AppState) -> McpStatus {
    let caps = PlatformCapabilities::current();
    let service = carre_mcp::Service::new(caps.clone());
    let info = service.server_info();
    let groups: Vec<McpToolGroupDto> = info
        .get("groups")
        .and_then(serde_json::Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|row| McpToolGroupDto {
                    id: row["id"].as_str().unwrap_or_default().to_string(),
                    label: row["label"].as_str().unwrap_or_default().to_string(),
                    available: row["available"].as_bool().unwrap_or(false),
                    requires_data_tools: row["requiresDataTools"].as_bool().unwrap_or(false),
                    requires_write: row["requiresWrite"].as_bool().unwrap_or(false),
                    tools: row["tools"]
                        .as_array()
                        .map(|items| {
                            items
                                .iter()
                                .filter_map(|item| item.as_str().map(str::to_string))
                                .collect()
                        })
                        .unwrap_or_default(),
                    tool_labels: row["toolLabels"]
                        .as_object()
                        .map(|labels| {
                            labels
                                .iter()
                                .filter_map(|(name, label)| {
                                    label.as_str().map(|text| (name.clone(), text.to_string()))
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default();
    let binary_path = standalone_binary_path(app);
    let binary_exists = binary_path
        .as_deref()
        .map(|path| std::path::Path::new(path).is_file())
        .unwrap_or(false);
    let configured_port = carre_mcp::settings::configured_port();
    let stored_token = carre_mcp::settings::stored_token();
    let (running, url, lan_url, token, port) = {
        let guard = state.mcp_host.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_ref() {
            Some(host) => {
                let info = host.info();
                (
                    true,
                    Some(info.url),
                    info.lan_url,
                    Some(info.token),
                    Some(info.port),
                )
            }
            None => {
                let url = format!("http://127.0.0.1:{configured_port}/mcp");
                let lan_url = carre_core::sync::local_ip()
                    .map(|ip| format!("http://{ip}:{configured_port}/mcp"));
                (false, Some(url), lan_url, stored_token, Some(configured_port))
            }
        }
    };
    let db_check = carre_core::db::check_ready_readonly();
    let write_enabled = info["writeEnabled"].as_bool().unwrap_or(false);
    McpStatus {
        platform: caps.platform,
        read_only: !write_enabled,
        write_enabled,
        version: env!("CARGO_PKG_VERSION").to_string(),
        tool_count: info["toolCount"].as_u64().unwrap_or(0) as usize,
        groups,
        binary_path,
        binary_exists,
        data_root: carre_core::paths::base_dir().display().to_string(),
        db_file: info["database"]["path"].as_str().unwrap_or_default().to_string(),
        bootstrap_file: bootstrap_file(app),
        schema_version: carre_core::db::SCHEMA_VERSION,
        db_ready: db_check.is_ok(),
        db_message: db_check.err(),
        running,
        url,
        lan_url,
        token,
        port,
    }
}

fn service_detail(status: &McpStatus) -> String {
    if !status.running {
        return "未启用".to_string();
    }
    match status.lan_url.as_deref() {
        Some(lan) => format!(
            "运行中：{}（本机） / {}（局域网）",
            status.url.as_deref().unwrap_or("—"),
            lan
        ),
        None => format!(
            "运行中：{}（未检测到局域网 IPv4 地址）",
            status.url.as_deref().unwrap_or("—")
        ),
    }
}

#[tauri::command]
pub fn mcp_status<R: Runtime>(app: AppHandle<R>, state: tauri::State<'_, AppState>) -> McpStatus {
    status_for(&app, &state)
}

#[tauri::command]
pub fn mcp_check<R: Runtime>(app: AppHandle<R>, state: tauri::State<'_, AppState>) -> McpCheckResult {
    let status = status_for(&app, &state);
    let mut items = Vec::new();
    let data_root = std::path::Path::new(&status.data_root);
    items.push(McpCheckItem {
        id: "dataRoot".to_string(),
        label: "数据根目录".to_string(),
        ok: data_root.is_dir(),
        detail: if data_root.is_dir() {
            status.data_root.clone()
        } else {
            format!("{} 不存在", status.data_root)
        },
    });
    items.push(McpCheckItem {
        id: "database".to_string(),
        label: "数据库只读状态".to_string(),
        ok: status.db_ready,
        detail: status.db_message.clone().unwrap_or_else(|| {
            format!("只读检查通过（schema v{}）", status.schema_version)
        }),
    });
    items.push(McpCheckItem {
        id: "readonly".to_string(),
        label: "访问模式".to_string(),
        ok: true,
        detail: if status.write_enabled {
            "受控写入已开启：写入需先生成计划再提交，可撤销；不提供 SQL 或脚本执行".to_string()
        } else {
            "只读模式：不提供写入、删除、SQL 或脚本执行工具".to_string()
        },
    });
    match status.platform {
        PlatformKind::Android => {
            items.push(McpCheckItem {
                id: "service".to_string(),
                label: "MCP HTTP 服务".to_string(),
                ok: true,
                detail: if status.running {
                    service_detail(&status)
                } else {
                    "未启用（需要在下方开启 MCP 服务）".to_string()
                },
            });
        }
        _ => {
            let detail = match status.binary_path.as_deref() {
                Some(path) if status.binary_exists => format!("已找到：{path}"),
                Some(path) => format!("未找到 {path}，请先执行构建/打包生成 autokit-mcp"),
                None => "未找到独立的 autokit-mcp 程序".to_string(),
            };
            items.push(McpCheckItem {
                id: "binary".to_string(),
                label: "MCP 程序".to_string(),
                ok: status.binary_exists,
                detail,
            });
            items.push(McpCheckItem {
                id: "service".to_string(),
                label: "局域网 MCP 服务".to_string(),
                ok: true,
                detail: if status.running {
                    service_detail(&status)
                } else {
                    "未启用（stdio 客户端可直接启动程序；需要局域网调用时再开启）".to_string()
                },
            });
        }
    }
    items.push(McpCheckItem {
        id: "tools".to_string(),
        label: "可用工具".to_string(),
        ok: status.tool_count > 0,
        detail: if status.write_enabled {
            format!("当前平台暴露 {} 个工具（含受控写入）", status.tool_count)
        } else {
            format!("当前平台暴露 {} 个只读工具", status.tool_count)
        },
    });
    let ok = items
        .iter()
        .filter(|item| item.id != "service")
        .all(|item| item.ok);
    McpCheckResult { ok, items }
}

#[tauri::command]
pub async fn mcp_start<R: Runtime>(app: AppHandle<R>) -> CmdResult<McpStatus> {
    #[cfg(target_os = "android")]
    {
        if !crate::mobile::local_network_granted(&app).await? {
            let granted = crate::mobile::request_local_network(&app).await?;
            if !granted {
                return Err(
                    "Android 17 需要允许「附近的设备」权限才能开放局域网 MCP：请在系统设置 → 应用 → 汽车工具箱 → 权限 中开启"
                        .to_string(),
                );
            }
        }
    }
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || -> CmdResult<()> {
        let state = handle.state::<AppState>();
        let mut guard = state.mcp_host.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_some() {
            return Ok(());
        }
        let caps = PlatformCapabilities::current();
        let (port, token) = carre_mcp::settings::ensure_connection()?;
        let host = carre_mcp::http::Host::start_on(caps, port, token).map_err(|e| {
            format!("{e}；如果该端口已被占用，可在设置页点击「重新生成」更换端口")
        })?;
        let info = host.info();
        *guard = Some(host);
        crate::log_info!(
            "MCP 服务已开启：{}（本机） / {}（局域网）",
            info.url,
            info.lan_url.as_deref().unwrap_or("未检测到局域网地址")
        );
        Ok(())
    })
    .await
    .map_err(|e| format!("开启 MCP 服务线程异常：{e}"))?;
    result?;
    let state = app.state::<AppState>();
    Ok(status_for(&app, &state))
}

#[tauri::command]
pub async fn mcp_stop<R: Runtime>(app: AppHandle<R>) -> CmdResult<McpStatus> {
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || -> CmdResult<()> {
        let state = handle.state::<AppState>();
        let old = state
            .mcp_host
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(host) = old {
            host.stop();
            crate::log_info!("MCP 服务已停止");
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("停止 MCP 服务线程异常：{e}"))?;
    result?;
    let state = app.state::<AppState>();
    Ok(status_for(&app, &state))
}

#[tauri::command]
pub fn mcp_set_write_enabled<R: Runtime>(
    app: AppHandle<R>,
    enabled: bool,
) -> CmdResult<McpStatus> {
    carre_mcp::settings::set_writes_enabled(enabled)?;
    crate::log_info!(
        "MCP 受控写入已{}",
        if enabled { "开启" } else { "关闭" }
    );
    let state = app.state::<AppState>();
    Ok(status_for(&app, &state))
}

#[tauri::command]
pub fn mcp_regenerate_token<R: Runtime>(app: AppHandle<R>) -> CmdResult<McpStatus> {
    let next = carre_mcp::settings::rotate_token()?;
    {
        let state = app.state::<AppState>();
        let guard = state.mcp_host.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(host) = guard.as_ref() {
            host.set_token(next);
        }
        crate::log_info!("MCP 服务 Token 已重新生成");
    }
    let state = app.state::<AppState>();
    Ok(status_for(&app, &state))
}

/// 显式更换固定端口：运行中则在新端口重新监听后再停旧监听，未运行则只更新保存的端口。
#[tauri::command]
pub async fn mcp_regenerate_address<R: Runtime>(app: AppHandle<R>) -> CmdResult<McpStatus> {
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || -> CmdResult<()> {
        let state = handle.state::<AppState>();
        let mut guard = state.mcp_host.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_some() {
            let caps = PlatformCapabilities::current();
            let token = guard
                .as_ref()
                .map(|host| host.info().token)
                .unwrap_or_default();
            let old_port = guard.as_ref().map(|host| host.info().port).unwrap_or(0);
            let mut last_error = String::new();
            for _ in 0..8 {
                let port = carre_mcp::http::pick_available_port(Some(old_port))?;
                match carre_mcp::http::Host::start_on(caps.clone(), port, token.clone()) {
                    Ok(new_host) => {
                        if let Err(err) = carre_mcp::settings::save_port(port) {
                            new_host.stop();
                            return Err(err);
                        }
                        let old_host = guard.take();
                        if let Some(old) = old_host {
                            old.stop();
                        }
                        *guard = Some(new_host);
                        crate::log_info!("MCP 服务地址已重新生成：端口 {port}");
                        return Ok(());
                    }
                    Err(err) => last_error = err,
                }
            }
            return Err(format!("重新生成 MCP 端口失败：{last_error}"));
        }
        let port = carre_mcp::http::pick_available_port(Some(
            carre_mcp::settings::configured_port(),
        ))?;
        carre_mcp::settings::save_port(port)?;
        crate::log_info!("MCP 固定端口已重新生成：{port}（服务未启用）");
        Ok(())
    })
    .await
    .map_err(|e| format!("重新生成 MCP 地址线程异常：{e}"))?;
    result?;
    let state = app.state::<AppState>();
    Ok(status_for(&app, &state))
}
