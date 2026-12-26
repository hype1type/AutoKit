//! 平台能力闸门。
//!
//! 当前只拦 Android 端的桌面专属命令：CATIA、Python 知识工程、多窗口、
//! 资源管理器和原生打印等；汽车标准件与电气的写操作全部放行。
//! Windows 上 `blocked_for` 永远返回 false。
//! 这里用显式清单而不是 `cfg!(windows)` 模块裁剪：先保证命令在两端都能编译，
//! 由这层统一给出可读的拒绝原因；后续再把 Windows-only 模块移到 `cfg(windows)`。

use carre_core::platform::{PlatformCapabilities, PlatformKind};

pub const MESSAGE: &str = "Android 端暂不支持桌面专属功能。";

/// Android 上被禁止的命令清单。
const ANDROID_BLOCKED: &[&str] = &[
    // ---- 桌面专属：资源管理器 / 多窗口 / 系统集成 ----
    "open_data_dir",
    "open_dir",
    "open_image_folder",
    "attach_open",
    "attach_reveal",
    "bom_open_dir",
    "set_topmost",
    "image_window_context",
    "open_image_window",
    "board_window_context",
    "open_board_window",
    "schematic_window_context",
    "open_schematic_window",
    "tree_window_context",
    "open_tree_window",
    "open_pdf_window",
    "pdf_window_context",
    "pdf_sync_window",
    "page_print_pdf",
    // ---- Windows 专属：Win32 剪贴板图片 ----
    "copy_image_to_clipboard",
    // ---- Windows 专属：CATIA / 知识工程 Python ----
    "catia_status",
    "catia_center",
    "catia_macro_schema",
    "catia_macro_dir_get",
    "catia_macro_dir_set",
    "catia_macro_list",
    "kb_status",
    "kb_set_python",
    "kb_read",
    "run_script",
    "python_env_scan",
    "script_dir_get",
    "script_dir_set",
    "script_list",
];

pub fn blocked_for(platform: PlatformKind, command: &str) -> bool {
    platform == PlatformKind::Android && ANDROID_BLOCKED.contains(&command)
}

/// 当前平台是否拦截这个命令。
pub fn blocked_on_android(command: &str) -> bool {
    blocked_for(PlatformCapabilities::current().platform, command)
}

#[cfg(test)]
#[path = "platform_guard_tests.rs"]
mod tests;
