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
pub mod error;
pub mod history_trash;
pub mod jobs;
pub mod logging;
pub mod orphan_trash;
pub mod query;
pub mod state;
pub mod stitch;
/// 测试专用：把数据根指到临时目录（见文件头）。不参与 release 构建。
#[cfg(test)]
pub mod test_support;
pub mod xlsx;

use tauri::Manager;

use crate::state::AppState;

/// 启动 Tauri 应用。
///
/// `moved` 是 `paths::migrate_legacy()` 的返回值，只在启动日志里用。
pub fn run(moved: Vec<String>) {
    let builder = tauri::Builder::default();

    // 单实例：两个进程一起写 config / specs / history，后写的会把先写的盖掉。
    // 第二个实例负责把已经开着的窗口叫到前面，然后自己退出。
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
        .manage(AppState::new())
        .invoke_handler(commands::handler())
        .setup(move |app| {
            log_info!(
                "启动 · 版本 {} · 数据目录 {}",
                env!("CARGO_PKG_VERSION"),
                carre_core::paths::base_dir().display()
            );
            if !moved.is_empty() {
                log_info!("老布局已迁移：{}", moved.join("、"));
            }
            // 线束项目化：老版本把线束直接摊在 harness/ 下，启动时收进 p-0001。
            // 幂等；只在第一次启动（或者刚从老版本升上来）会真的搬东西。
            if let Some(created) = carre_core::harness::migrate_legacy() {
                log_info!(
                    "线束已按项目归档：{}（{}）",
                    created.label(),
                    created.id
                );
            }
            state::restore_window(app.handle())?;
            // 主窗口是无边框自绘外壳：Win11 会给顶层窗口补 1px 深色边框，
            // 在浅色外壳底色上看起来像一条黑线；这里让 DWM 不画边框并启用圆角（保留窗口阴影）。
            #[cfg(windows)]
            polish_window_frame(app.get_webview_window("main"));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                // 关窗前把窗口几何写回 core 的 UiState（数据目录兼容：还是 ui.json 里的 geometry）。
                // 只记主窗口：PDF 取图是临时窗口，它的尺寸不该覆盖主窗口的位置。
                if window.label() == "main" {
                    state::remember_geometry(window);
                    // 主窗口就是程序本体：连同 PDF 取图窗口一起退出，
                    // 否则会留下一个没有外壳的孤儿窗口（进程还在，却看不到主界面）。
                    window.app_handle().exit(0);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("CarRe 启动失败");
}

/// 修整 Win11 无边框窗口的系统外框：去掉 1px 深色边框，并强制窗口四角为圆角。
///
/// 旧版 Win10 不认识 `DWMWA_BORDER_COLOR` / `DWMWA_WINDOW_CORNER_PREFERENCE`，
/// 调用失败直接忽略即可。
#[cfg(windows)]
fn polish_window_frame(window: Option<tauri::WebviewWindow>) {
    use std::ffi::c_void;

    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };

    let Some(window) = window else { return };
    let Ok(hwnd) = window.hwnd() else { return };
    let color = DWMWA_COLOR_NONE;
    let corner = DWMWCP_ROUND;
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &color as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        )
    };
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const c_void,
            std::mem::size_of_val(&corner) as u32,
        )
    };
}
