//! 系统级 command：连通性探测、应用信息、打开数据目录。

use serde::Serialize;
use tauri::{AppHandle, Runtime};
use tauri_plugin_opener::OpenerExt;

use crate::error::CmdResult;

/// 读一个**文本文件**（CSV 导入用：前端拿不到文件系统，只能借后端读）。
///
/// 只收文本、限个大小：这不是通用文件读取，别让它变成「随便读盘上任何文件」的口子。
#[tauri::command]
pub fn read_text_file(path: String, max_bytes: Option<u64>) -> CmdResult<String> {
    let limit = max_bytes.unwrap_or(16 * 1024 * 1024);
    let meta = std::fs::metadata(&path).map_err(|e| format!("读不到 {path}：{e}"))?;
    if meta.len() > limit {
        return Err(format!(
            "文件太大（{} 字节，上限 {limit}）—— CSV 不该有这么大",
            meta.len()
        ));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("读不到 {path}：{e}"))?;
    // 去 BOM（Excel 导出的 CSV 常带 BOM）。不是合法 UTF-8 时按「有损」解 ——
    // 宁可让少数字符变成 �，也不因为编码问题整份导不进来（GBK 的 CSV 会更明显，
    // 用 Excel 时选「CSV UTF-8」即可）。
    let text = String::from_utf8_lossy(&bytes).to_string();
    Ok(text.trim_start_matches('\u{feff}').to_string())
}


/// 把一个**文本文件**写到用户刚在「另存为」里选好的位置（表格块导出 CSV 用）。
///
/// 和读一样收紧：只收文本、限个大小。路径由对话框给，后端不自己拼路径 ——
/// 这样「写到哪儿」永远是用户的动作，不是程序的决定。
#[tauri::command]
pub fn write_text_file(path: String, text: String) -> CmdResult<()> {
    const LIMIT: usize = 64 * 1024 * 1024;
    if text.len() > LIMIT {
        return Err(format!("内容太大（{} 字节，上限 {LIMIT}）", text.len()));
    }
    std::fs::write(&path, text.as_bytes()).map_err(|e| format!("写不进 {path}：{e}"))?;
    Ok(())
}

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
