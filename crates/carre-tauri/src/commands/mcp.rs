//! MCP 接入设置页命令：状态、自检、Android 应用内本机服务启停与 token 轮换。
//!
//! Windows 端不启动进程内 HTTP 服务，而是给客户端生成指向同目录 `autokit-mcp.exe`
//! 的 stdio 配置；Android 端用 `carre_mcp::http::Host` 在 `127.0.0.1` 随机端口
//! 提供 Streamable HTTP，token 与生命周期只保存在当前进程内（重启后默认关闭）。
//! 受控写入默认关闭，可在设置页开启；开关落在 `<数据根>/carre/config/mcp/settings.json`。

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
                })
                .collect()
        })
        .unwrap_or_default();
    let binary_path = standalone_binary_path(app);
    let binary_exists = binary_path
        .as_deref()
        .map(|path| std::path::Path::new(path).is_file())
        .unwrap_or(false);
    let (running, url, token, port) = {
        let guard = state.mcp_host.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_ref() {
            Some(host) => {
                let info = host.info();
                (
                    true,
                    Some(info.url),
                    Some(info.token),
                    Some(info.port),
                )
            }
            None => (false, None, None, None),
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
        token,
        port,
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
            let detail = if status.running {
                status
                    .url
                    .clone()
                    .map(|url| format!("运行中：{url}"))
                    .unwrap_or_else(|| "运行中".to_string())
            } else {
                "未启用（需要在下方开启本机 MCP 服务）".to_string()
            };
            items.push(McpCheckItem {
                id: "service".to_string(),
                label: "本机 MCP 服务".to_string(),
                ok: true,
                detail,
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
    if PlatformKind::current() == PlatformKind::Windows {
        return Err(
            "Windows 端请让 MCP 客户端直接启动同目录的 autokit-mcp.exe（stdio），不需要开启进程内 HTTP 服务"
                .to_string(),
        );
    }
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || -> CmdResult<()> {
        let state = handle.state::<AppState>();
        let mut guard = state.mcp_host.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_some() {
            return Ok(());
        }
        let caps = PlatformCapabilities::current();
        let host = carre_mcp::http::Host::start(caps)?;
        let info = host.info();
        *guard = Some(host);
        crate::log_info!("本机 MCP 服务已开启：{}", info.url);
        Ok(())
    })
    .await
    .map_err(|e| format!("开启本机 MCP 服务线程异常：{e}"))?;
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
            crate::log_info!("本机 MCP 服务已停止");
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("停止本机 MCP 服务线程异常：{e}"))?;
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
    {
        let state = app.state::<AppState>();
        let guard = state.mcp_host.lock().unwrap_or_else(|e| e.into_inner());
        let Some(host) = guard.as_ref() else {
            return Err("本机 MCP 服务尚未启用，先开启服务再重新生成 Token".to_string());
        };
        host.rotate_token();
        crate::log_info!("本机 MCP 服务 Token 已重新生成");
    }
    let state = app.state::<AppState>();
    Ok(status_for(&app, &state))
}
