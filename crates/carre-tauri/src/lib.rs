//! Tauri 后端：薄薄一层 command，业务逻辑一律来自 `carre-core`。
//!
//! 分层约定（见迁移文档 §1、§5.7）：
//!
//! ```text
//! ui/（Vue 3 + @virt-table/vanilla）
//!   ⇅ invoke() / 二进制 IPC
//! carre-tauri::commands（本 crate：参数校验 + 序列化边界，不放业务规则）
//!   ⇅ 直接调用
//! carre-core（唯一真源，零改动）
//! ```
//!
//! 铁律：本 crate 不实现业务规则，只做「取参数 → 调 core → 序列化」；
//! core 缺能力时在这里包一层，不进去改 core。

#![deny(clippy::too_many_lines, clippy::too_many_arguments)]

pub mod catalog_edits;
pub mod catia;
pub mod clipboard;
pub mod commands;
pub mod data_root;
pub mod error;
pub mod history_trash;
pub mod jobs;
pub mod logging;
pub mod mcp_watch;
pub mod mobile;
pub mod orphan_trash;
pub mod query;
pub mod state;
pub mod stitch;
/// 测试专用：把数据根指到临时目录（见文件头）。不参与 release 构建。
#[cfg(test)]
pub mod test_support;
pub mod xlsx;

use tauri::{AppHandle, Manager, Runtime};

use crate::state::AppState;

/// 启动 Tauri 应用（桌面从 `main` 调用，Android 由 Tauri 移动端入口调用）。
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logging::install_panic_logger();
    let builder = tauri::Builder::default();

    // 单实例：两个进程一起写 config / specs / history，后写的会把先写的盖掉。
    // 第二个实例负责把已经开着的窗口叫到前面，然后自己退出。Android 没有这个桌面概念，
    // 也不引桌面专属插件。
    #[cfg(not(target_os = "android"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }));

    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(mobile::init())
        .invoke_handler(commands::handler())
        .setup(move |app| {
            // Android 机器码依赖 Kotlin 在启动初期写进应用私有目录的 ANDROID_ID；
            // 必须在任何 license 判断之前设置好，否则已保存的注册码会被误判失效。
            #[cfg(target_os = "android")]
            if let Some(id) = mobile::read_device_id(app.handle()) {
                carre_core::license::set_platform_device_id(&id);
            }
            // 路径初始化必须在任何 paths::* 调用（迁移、日志、AppState）之前。
            let root_warning = init_data_root(app.handle());
            let moved = carre_core::paths::migrate_legacy();
            let layout_moved = carre_core::paths::migrate_storage_layout();
            logging::init();
            if let Some(warning) = root_warning {
                log_warn!("{warning}");
            }
            if !moved.is_empty() {
                log_info!("老布局已迁移：{}", moved.join("、"));
            }
            if !layout_moved.is_empty() {
                log_info!("数据目录已按 db/json/library 归档：{} 项", layout_moved.len());
            }
            log_info!(
                "启动 · 版本 {} · 数据目录 {}",
                env!("CARGO_PKG_VERSION"),
                carre_core::paths::base_dir().display()
            );
            // 线束项目化：老版本把线束直接摊在 harness/ 下，启动时收进 p-0001。
            // 幂等；只在第一次启动（或者刚从老版本升上来）会真的搬东西。
            if let Some(created) = carre_core::harness::migrate_legacy() {
                log_info!("线束已按项目归档：{}（{}）", created.label(), created.id);
            }
            // 数据库初始化必须在项目归档之后、AppState 读取数据之前：
            // 首次启动会把旧 JSON（标准件 / 接插件物料 / 线束项目）一次性导入 SQLite。
            match carre_core::db::init() {
                Ok(summary) => log_info!("{summary}"),
                Err(err) => {
                    log_error!("数据库初始化失败：{err}");
                    return Err(std::io::Error::other(err).into());
                }
            }
            // 状态在路径定下来之后再建：AppState::new 会读历史 / 标记 / 目录快照。
            app.manage(AppState::new());
            mcp_watch::start(app.handle().clone());
            #[cfg(not(target_os = "android"))]
            state::restore_window(app.handle())?;
            // 主窗口是无边框透明窗口：圆角由 CSS 外壳裁出；Win11 另把系统 1px
            // 深色边框去掉（Win10 不认识该属性，黑线靠关闭隐藏阴影框解决）。
            #[cfg(windows)]
            polish_window_frame(app.get_webview_window("main"));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                // 关窗前把窗口几何写回 core 的 UiState（数据目录兼容：还是 ui.json 里的 geometry）。
                // 只记主窗口：PDF 取图是临时窗口，它的尺寸不该覆盖主窗口的位置。
                if window.label() == "main" {
                    #[cfg(not(target_os = "android"))]
                    state::remember_geometry(window);
                    // 主窗口就是程序本体：连同 PDF 取图窗口一起退出，
                    // 否则会留下一个没有外壳的孤儿窗口（进程还在，却看不到主界面）。
                    window.app_handle().exit(0);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("汽车工具箱（AutoKit）启动失败");
}

/// 在首次读取 `carre_core::paths` 之前确定数据根。
///
/// 优先级：
/// 1. `bootstrap.json` 里配置的数据根（双端都支持，必须存在且是目录）；
/// 2. Android 默认：Tauri 的 `app_data_dir()`（其下仍是 `carre/` 布局）；
/// 3. 桌面默认：不设置 override，沿用 `CARRE_HOME` / 可执行文件目录探测。
fn init_data_root<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    let mut warning = None;
    if let Ok(config_dir) = app.path().app_config_dir() {
        match data_root::read_config(&config_dir) {
            Ok(Some(_)) => {
                if let Some(root) = data_root::configured_root(&config_dir) {
                    if root.is_dir() {
                        carre_core::paths::init_with(root);
                        return None;
                    }
                    warning = Some(format!(
                        "配置的数据根目录不存在：{}，已回退默认数据目录",
                        root.display()
                    ));
                }
            }
            Err(err) => warning = Some(format!("{err}，已回退默认数据目录")),
            Ok(None) => {}
        }
    } else {
        warning = Some("取不到应用配置目录，已回退默认数据目录".to_string());
    }

    #[cfg(target_os = "android")]
    {
        if !carre_core::paths::is_initialized() {
            match app.path().app_data_dir() {
                Ok(root) => {
                    let _ = std::fs::create_dir_all(&root);
                    carre_core::paths::init_with(root);
                }
                Err(err) => {
                    warning = Some(format!("取不到 Android 应用数据目录：{err}"));
                }
            }
        }
    }
    warning
}

/// 去掉 Win11 给无边框窗口补的 1px 深色系统边框（浅色外壳上像一条黑线）。
///
/// 窗口外轮廓的圆角在所有系统上统一由透明窗口 + `App.vue` 的 `.shell` 自己裁：
/// Win10 不认 `DWMWA_BORDER_COLOR` / `DWMWA_WINDOW_CORNER_PREFERENCE`（调用失败忽略），
/// 所以不能只靠 DWM 做圆角。
#[cfg(windows)]
fn polish_window_frame(window: Option<tauri::WebviewWindow>) {
    use std::ffi::c_void;

    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
    };

    let Some(window) = window else { return };
    let Ok(hwnd) = window.hwnd() else { return };
    let color = DWMWA_COLOR_NONE;
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &color as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        )
    };
}
