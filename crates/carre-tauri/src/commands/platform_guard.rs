//! 平台能力闸门。
//!
//! 当前只拦 Android 端的两类命令：
//! 1. 汽车标准件域的所有写操作（Android 只读查看 / 检索）；
//! 2. 桌面专属能力（CATIA、Python 知识工程、多窗口、资源管理器、原生打印等）。
//!
//! 电气的写操作全部放行；Windows 上 `blocked_for` 永远返回 false。
//! 这里用显式清单而不是 `cfg!(windows)` 模块裁剪：先保证命令在两端都能编译，
//! 由这层统一给出可读的拒绝原因；后续再把 Windows-only 模块移到 `cfg(windows)`。

use carre_core::platform::{PlatformCapabilities, PlatformKind};

pub const MESSAGE: &str = "Android 端汽车标准件仅支持查看和检索，且不支持桌面专属功能。";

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
    // ---- 汽车标准件写操作：目录分组 / 编辑历史 ----
    "merge_group",
    "split_group",
    "clear_group",
    "set_group_share",
    "clear_group_share",
    "group_dedupe_apply",
    "update_catalog_entry",
    "revert_catalog_edit",
    "clear_catalog_edits",
    // ---- 汽车标准件写操作：图片 / 附件 ----
    "crop_to_slot",
    "crop_rects_to_slot",
    "set_rotation",
    "attach_image_file",
    "attach_image_data",
    "detach_image",
    "swap_image_slots",
    "image_trash",
    "restore_trashed_image",
    "purge_trashed_image",
    "copy_image_to_clipboard",
    "attach_add",
    "pdf_crop_to_slot",
    "pdf_attach_rects",
    "pdf_set_offset",
    // ---- 汽车标准件写操作：解析配置 / 标记 / 历史 / 录入 ----
    "save_parser_config",
    "set_marked",
    "undo_marks",
    "clear_marks",
    "remove_history",
    "clear_history",
    "restore_history_trash",
    "purge_history_trash",
    "purge_all_history_trash",
    "import_entries",
    // ---- 汽车标准件写操作：校核文件 ----
    "check_import",
    "check_delete",
    "check_verify",
    "check_set_match_param",
    // ---- 汽车标准件写操作：代号册 ----
    "terminal_book_save",
    "terminal_book_delete",
    "terminal_book_import",
    "connector_code_book_save",
    "connector_code_book_delete",
    "connector_code_book_import",
    "harness_code_book_save",
    "harness_code_book_delete",
    "harness_code_book_import",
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
