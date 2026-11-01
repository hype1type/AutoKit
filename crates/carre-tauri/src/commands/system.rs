//! 系统级 command：连通性探测、应用信息、打开数据目录。

use serde::Serialize;
use tauri::{AppHandle, Runtime};
use tauri_plugin_opener::OpenerExt;

use crate::error::CmdResult;

/// 阶段 0 的验收标准：前端 `invoke("ping")` 必须拿到 `"pong"`。
#[tauri::command]
pub fn ping() -> String {
    "pong".to_string()
}

/// 前端启动时拿一次的基础信息（标题、版本、数据目录都在 core 里定义）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    /// 窗口/关于框标题，来自 core 的 `constants::APP_TITLE`。
    pub title: String,
    pub version: String,
    /// 数据目录的绝对路径，来自 core 的 `paths::base_dir()`（§4：前端不许硬编码）。
    pub base_dir: String,
    pub data_dir: String,
    pub logs_dir: String,
    pub backups_dir: String,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        title: carre_core::constants::APP_TITLE.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        base_dir: carre_core::paths::base_dir().display().to_string(),
        data_dir: carre_core::paths::data_dir().display().to_string(),
        logs_dir: carre_core::paths::logs_dir().display().to_string(),
        backups_dir: carre_core::paths::backups_dir().display().to_string(),
    }
}

/// 在资源管理器里打开数据目录（旧版 Win32 的 `open_dir` 补丁，现在走 opener 插件）。
#[tauri::command]
pub fn open_data_dir<R: Runtime>(app: AppHandle<R>) -> CmdResult<()> {
    let dir = carre_core::paths::data_dir();
    crate::log_info!("打开数据目录：{}", dir.display());
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| crate::error::context("打开数据目录失败", e))
}
