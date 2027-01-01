//! 局域网双端同步命令：本机共享（A 端）、扫描 / 预览、拉取同步（B 端）。
//!
//! 所有命令都是 core `carre_core::sync` 的薄包装；网络与磁盘遍历一律放进
//! `spawn_blocking`，不占主线程。同步命令**不在** Android 拦截清单里，双端都可用。

use carre_core::sync::{HostStatus, PeerInfo, PullSummary, SyncMode};
use tauri::{AppHandle, Manager, Runtime, State};

use crate::error::CmdResult;
use crate::jobs::Job;
use crate::state::AppState;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncDeviceInfo {
    pub platform: String,
    pub device_name: String,
    pub data_dir: String,
    pub default_port: u16,
}

/// 当前平台 / 数据目录信息（界面显示「共享的到底是哪个目录」）。
#[tauri::command]
pub fn sync_device_info() -> SyncDeviceInfo {
    SyncDeviceInfo {
        platform: if cfg!(target_os = "android") {
            "android".to_string()
        } else if cfg!(target_os = "windows") {
            "windows".to_string()
        } else if cfg!(target_os = "macos") {
            "macos".to_string()
        } else {
            "linux".to_string()
        },
        device_name: carre_core::sync::default_device_name(),
        data_dir: carre_core::paths::data_dir().display().to_string(),
        default_port: carre_core::sync::DEFAULT_PORT,
    }
}

/// 当前是否具备局域网访问权限。
///
/// Android 17（API 37）起，targetSdk 37 的应用默认被系统拦在局域网外：
/// UDP 广播返回 `EPERM`、TCP 连接直接超时。桌面端固定为已授权。
#[tauri::command]
pub async fn sync_local_network_granted<R: Runtime>(app: AppHandle<R>) -> CmdResult<bool> {
    #[cfg(target_os = "android")]
    {
        crate::mobile::local_network_granted(&app).await
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(true)
    }
}

/// 申请本地网络权限（Android 17+ 会弹出「附近的设备」授权框），返回最终是否已授权。
/// 桌面端无需授权，固定返回 `true`。
#[tauri::command]
pub async fn sync_request_local_network<R: Runtime>(app: AppHandle<R>) -> CmdResult<bool> {
    #[cfg(target_os = "android")]
    {
        crate::mobile::request_local_network(&app).await
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(true)
    }
}

/// 同步的网络动作前先确认本地网络权限；未授权时直接给出可操作的中文提示。
async fn ensure_local_network<R: Runtime>(app: &AppHandle<R>) -> CmdResult<()> {
    #[cfg(target_os = "android")]
    {
        if !crate::mobile::local_network_granted(app).await? {
            return Err(
                "Android 17 需要允许「附近的设备」权限才能访问局域网：请在双端同步页点「去授权」，或在系统设置 → 应用 → 汽车工具箱 → 权限 中开启"
                    .to_string(),
            );
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
    }
    Ok(())
}

/// 开启本机共享：生成不含 `data/library/` 的基础数据一致性快照并启动 HTTP + UDP 发现服务。
/// 资料库清单在对方选择「含 library」时按需生成，避免每次开始共享都复制 / 哈希整库图片。
#[tauri::command]
pub async fn sync_host_start<R: Runtime>(
    app: AppHandle<R>,
    device_name: Option<String>,
) -> CmdResult<HostStatus> {
    ensure_local_network(&app).await?;
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || -> CmdResult<HostStatus> {
        let state = handle.state::<AppState>();
        let base = carre_core::paths::base_dir();
        let old = state
            .sync_host
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(old) = old {
            old.stop();
        }
        let host = carre_core::sync::Host::start_named(&base, device_name.as_deref())?;
        let status = host.status();
        {
            let mut guard = state.sync_host.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(prev) = guard.replace(host) {
                prev.stop();
            }
        }
        crate::log_info!(
            "局域网同步共享已开启：{}（基础快照 {} 个文件，{} 字节；资料库按需同步：{}）",
            status.addresses.join(", "),
            status.files,
            status.bytes,
            if status.library_available { "有" } else { "无" }
        );
        Ok(status)
    })
    .await
    .map_err(|e| format!("开启共享线程异常：{e}"))?;
    result
}

/// 停止本机共享并释放监听端口。
#[tauri::command]
pub async fn sync_host_stop<R: Runtime>(app: AppHandle<R>) -> CmdResult<HostStatus> {
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || -> CmdResult<HostStatus> {
        let state = handle.state::<AppState>();
        let old = state
            .sync_host
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(old) = old {
            old.stop();
            crate::log_info!("局域网同步共享已停止");
        }
        Ok(HostStatus::inactive())
    })
    .await
    .map_err(|e| format!("停止共享线程异常：{e}"))?;
    result
}

/// 把文本（共享端 `IP:端口`）编码成二维码模块矩阵，供界面画成 SVG。
/// 纯内存计算、很小，保持同步命令。
#[tauri::command]
pub fn sync_qr_matrix(text: String) -> CmdResult<Vec<Vec<bool>>> {
    carre_core::sync::qr::encode_matrix(&text)
}

/// 安卓端扫码添加设备：调起实时扫码页，识别出二维码里的地址文本。
/// 用户取消或未识别返回 `None`；桌面端不支持，返回中文提示。
#[tauri::command]
pub async fn sync_scan_qr<R: Runtime>(app: AppHandle<R>) -> CmdResult<Option<String>> {
    #[cfg(target_os = "android")]
    {
        crate::mobile::live_scan_qr(&app).await
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("扫码添加仅在安卓端可用；Windows 端请点「扫描设备」或输入地址".into())
    }
}

/// 当前共享状态（界面轮询 / 初始化时调用；不碰磁盘）。
#[tauri::command]
pub fn sync_host_status(state: State<'_, AppState>) -> HostStatus {
    let guard = state.sync_host.lock().unwrap_or_else(|e| e.into_inner());
    guard
        .as_ref()
        .map(|host| host.status())
        .unwrap_or_else(HostStatus::inactive)
}

/// 扫描同一局域网内正在共享的设备（UDP 广播，等不到响应就返回空列表）。
#[tauri::command]
pub async fn sync_discover<R: Runtime>(
    app: AppHandle<R>,
    timeout_ms: Option<u64>,
) -> CmdResult<Vec<PeerInfo>> {
    ensure_local_network(&app).await?;
    let timeout = timeout_ms.unwrap_or(2500);
    let result = tauri::async_runtime::spawn_blocking(move || carre_core::sync::discover(timeout))
        .await
        .map_err(|e| format!("扫描局域网线程异常：{e}"))?;
    result
}

/// 只读取共享端摘要，不写入本机任何数据（用户确认同步前的预览）。
/// `include_library` 为真时按需合并 `data/library/` 清单，预览文件数与大小会包含资料库。
#[tauri::command]
pub async fn sync_preview<R: Runtime>(
    app: AppHandle<R>,
    address: String,
    include_library: Option<bool>,
) -> CmdResult<PeerInfo> {
    ensure_local_network(&app).await?;
    let include_library = include_library.unwrap_or(false);
    let result = tauri::async_runtime::spawn_blocking(move || {
        carre_core::sync::preview_with_library(&address, include_library)
    })
    .await
    .map_err(|e| format!("读取共享端信息线程异常：{e}"))?;
    result
}

/// 从共享端拉取并应用数据：`mode` 为 `incremental`（增量）或 `overwrite`（覆盖）；
/// `include_library` 决定是否同步 `data/library/`（不含时本机资料库原样保留）。
///
/// 无论成功失败都不会跳过备份：core 在真正写入本地前调用 `backup::make(base, "同步前")`。
/// 成功后重读内存快照（目录 / 规格 / 接插件库），并通知前端刷新。
#[tauri::command]
pub async fn sync_pull<R: Runtime>(
    app: AppHandle<R>,
    address: String,
    mode: String,
    include_library: Option<bool>,
    job_id: Option<String>,
) -> CmdResult<PullSummary> {
    ensure_local_network(&app).await?;
    let job = Job::attach("sync", job_id);
    let include_library = include_library.unwrap_or(false);
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || -> CmdResult<PullSummary> {
        let mode = SyncMode::parse(&mode)?;
        let base = carre_core::paths::base_dir();
        let mut on = |done: u64, total: u64, text: &str| {
            job.progress(&handle, done, total, text);
            !job.cancelled()
        };
        let summary = carre_core::sync::pull_with_library(
            &base,
            &address,
            mode,
            include_library,
            &mut on,
        )?;
        let state = handle.state::<AppState>();
        state.reload();
        state.reload_connector_library();
        crate::log_info!(
            "局域网同步完成：{}；同步前备份：{}",
            summary.message,
            summary.backup_name
        );
        Ok(summary)
    })
    .await
    .map_err(|e| format!("同步线程异常：{e}"))?;
    result
}
