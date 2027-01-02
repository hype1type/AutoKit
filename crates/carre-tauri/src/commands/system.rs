//! 系统级 command：连通性探测、应用信息、打开数据目录。

use std::path::PathBuf;

use carre_core::platform::{PlatformCapabilities, PlatformKind};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_opener::OpenerExt;

use crate::error::CmdResult;
use crate::state::AppState;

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
pub async fn write_text_file<R: Runtime>(app: AppHandle<R>, path: String, text: String) -> CmdResult<()> {
    const LIMIT: usize = 64 * 1024 * 1024;
    if text.len() > LIMIT {
        return Err(format!("内容太大（{} 字节，上限 {LIMIT}）", text.len()));
    }
    if path.starts_with("content://") {
        #[cfg(target_os = "android")]
        {
            crate::mobile::write_content_uri(&app, &path, text.as_bytes()).await?;
            return Ok(());
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = &app;
            return Err(format!("当前平台不能直接写入 {path}"));
        }
    }
    std::fs::write(&path, text.as_bytes()).map_err(|e| format!("写不进 {path}：{e}"))?;
    Ok(())
}

/// Android：把系统文件选择器返回的 `content://` URI 复制到应用私有目录并返回真实路径。
#[tauri::command]
pub async fn stage_content_uri<R: Runtime>(app: AppHandle<R>, uri: String) -> CmdResult<String> {
    #[cfg(target_os = "android")]
    {
        crate::mobile::stage_content_uri(&app, &uri).await
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (&app, &uri);
        Ok(uri)
    }
}

/// 阶段 0 的验收标准：前端 `invoke("ping")` 必须拿到 `"pong"`。
#[tauri::command]
pub fn ping() -> String {
    "pong".to_string()
}

/// 后端状态（路径初始化 + `AppState` 注册）已经就绪。
///
/// Android 的 WebView 可能早于 `setup` 结束就开始加载界面；这时前端直接挂载解析页会
/// 调用 `parser_config` 等带 `State<AppState>` 的命令，拿到 `state not managed`。
/// 前端启动时先轮询这个命令，成功后再挂载工具页，避免冷启动竞态。
#[tauri::command]
pub fn app_ready(_state: State<'_, AppState>) -> bool {
    true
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
    pub platform: PlatformKind,
    pub capabilities: PlatformCapabilities,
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
        platform: PlatformKind::current(),
        capabilities: PlatformCapabilities::current(),
    }
}

/// 数据根目录设置页需要的状态。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataRootView {
    /// 当前进程实际使用的数据根。
    pub current_root: String,
    /// `bootstrap.json` 里保存的数据根；没配就是 `None`。
    pub configured_root: Option<String>,
    /// 启动配置文件路径，方便用户/诊断查看。
    pub bootstrap_file: String,
    /// 配置值和当前值不一致：需要重启才生效。
    pub restart_required: bool,
    pub customizable: bool,
    pub platform: PlatformKind,
}

fn app_config_dir<R: Runtime>(app: &AppHandle<R>) -> CmdResult<PathBuf> {
    app.path()
        .app_config_dir()
        .map_err(|e| crate::error::context("取不到应用配置目录", e))
}

fn read_data_root_view<R: Runtime>(app: &AppHandle<R>) -> CmdResult<DataRootView> {
    let config_dir = app_config_dir(app)?;
    let config = crate::data_root::read_config(&config_dir)?;
    let configured_root = config
        .and_then(|cfg| cfg.data_root)
        .filter(|s| !s.trim().is_empty());
    let current = carre_core::paths::base_dir();
    let restart_required = configured_root
        .as_deref()
        .is_some_and(|s| PathBuf::from(s) != current);
    Ok(DataRootView {
        current_root: current.display().to_string(),
        configured_root,
        bootstrap_file: crate::data_root::bootstrap_file(&config_dir)
            .display()
            .to_string(),
        restart_required,
        customizable: PlatformCapabilities::current().custom_data_root,
        platform: PlatformKind::current(),
    })
}

/// 读取数据根目录设置。
#[tauri::command]
pub fn data_root_view<R: Runtime>(app: AppHandle<R>) -> CmdResult<DataRootView> {
    read_data_root_view(&app)
}

/// 保存新的数据根目录。先校验目录可写，写 `bootstrap.json`，重启后生效。
#[tauri::command]
pub fn data_root_set<R: Runtime>(app: AppHandle<R>, path: String) -> CmdResult<DataRootView> {
    if !PlatformCapabilities::current().custom_data_root {
        return Err("当前平台不支持自定义数据根目录".to_string());
    }
    let config_dir = app_config_dir(&app)?;
    let root = crate::data_root::validate_root(&path)?;
    crate::data_root::write_root(&config_dir, &root)?;
    crate::log_info!("数据根目录配置改为：{}（重启后生效）", root.display());
    read_data_root_view(&app)
}

/// Android：是否已授予“所有文件访问权限”。桌面端固定返回错误（界面不会调用）。
#[tauri::command]
pub async fn android_all_files_granted<R: Runtime>(app: AppHandle<R>) -> CmdResult<bool> {
    #[cfg(target_os = "android")]
    {
        crate::mobile::all_files_granted(&app).await
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("只有 Android 版支持此操作".to_string())
    }
}

/// Android：打开系统“所有文件访问权限”页面。
#[tauri::command]
pub async fn android_request_all_files<R: Runtime>(app: AppHandle<R>) -> CmdResult<()> {
    #[cfg(target_os = "android")]
    {
        crate::mobile::request_all_files(&app).await
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("只有 Android 版支持此操作".to_string())
    }
}

/// Android：调用系统目录选择器并返回真实文件系统路径；取消返回 `null`。
#[tauri::command]
pub async fn android_pick_data_root<R: Runtime>(app: AppHandle<R>) -> CmdResult<Option<String>> {
    #[cfg(target_os = "android")]
    {
        crate::mobile::pick_directory(&app).await
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("只有 Android 版支持此操作".to_string())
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
