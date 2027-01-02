//! 离线注册的只读闸门。
//!
//! 注册码校验不通过时，**业务数据一律只读**：
//! - 读 / 列表 / 查询 / 导出 / 打开目录这些命令照常放行；
//! - 所有会改数据、改配置的命令在进入 command 之前就被拦下，返回统一的只读提示；
//! - 唯一例外是 `save_license`（不然用户没法在设置页填注册码解锁）。
//!
//! 这里用**白名单**而不是黑名单：以后新增 command 若忘了分类，默认就是只读拦截，
//! 不会因为漏写一条规则就悄悄放开写操作。新增只读命令时把它加进 `ALLOWED`。
//!
//! 闸门挂在 `commands::handler()` 的派发入口，所有窗口（主窗 / 图纸 / 取图）共用。

/// 只读模式下被拦住时返回给前端的提示。
pub const MESSAGE: &str =
    "未注册或注册码无效：软件当前为只读模式，不能修改内容。请到「设置 → 注册」填写有效注册码。";

/// 注册码未通过时仍允许调用的命令（只读 / 查询 / 导出 / 界面偏好 / 注册）。
const ALLOWED: &[&str] = &[
    // ---- 系统 / 打开目录 / 剪贴板复制 ----
    "ping",
    "app_ready",
    "app_info",
    "data_root_view",
    "data_root_set",
    "android_all_files_granted",
    "android_request_all_files",
    "android_pick_data_root",
    "stage_content_uri",
    "open_data_dir",
    "open_dir",
    "read_text_file",
    // 导出文件（CSV / JSON / SVG / 图纸 HTML / 代号书）走这个出口，不改业务数据
    "write_text_file",
    "read_clipboard_text",
    "copy_text",
    "copy_image_to_clipboard",
    "log_ui",
    "cancel_job",
    // ---- 注册与界面偏好 ----
    "license_status",
    "save_license",
    "paths_view",
    "ui_state",
    "settings_view",
    "config_text",
    "save_ui",
    "reset_ui",
    "set_topmost",
    "ui_extra_get",
    "ui_extra_set",
    "script_dir_get",
    "script_list",
    "catia_macro_dir_get",
    "catia_macro_list",
    "harness_code_books",
    "harness_code_book",
    "harness_code_current",
    "connector_code_books",
    "connector_code_book",
    "connector_code_current",
    "terminal_books",
    "terminal_book",
    "terminal_current",
    // ---- 备份 / 回收站 / 日志（只读查看）----
    "mcp_status",
    "mcp_check",
    "mcp_start",
    "mcp_stop",
    "mcp_regenerate_address",
    "mcp_regenerate_token",
    "list_backups",
    "recent_logs",
    "scan_orphans",
    "orphan_trash",
    "page_trash",
    "template_trash",
    "image_trash",
    "harness_trash_list",
    "entry_trash",
    "codebook_trash_list",
    "check_trash_list",
    "record_trash_list",
    "image_history",
    "image_history_stats",
    "image_history_usage",
    "image_history_dir",
    // ---- 目录 / 器件 / 查询 ----
    "list_catalog",
    "search_catalog",
    "get_catalog_detail",
    "catalog_audit",
    "catalog_entry",
    "catalog_categories",
    "pick_options",
    "group_context",
    "group_dedupe_plan",
    "catalog_edits",
    "list_pages",
    "page_titles",
    "get_page",
    "entry_widths",
    "entry_history",
    "entry_history_read",
    "new_entry",
    "list_templates",
    "get_template",
    "validate_template",
    "pages_using_template",
    "block_kinds",
    "block_presets",
    "find_all",
    "quick_lookup",
    "page_media",
    "resolve_media",
    // ---- 解析 / 零件 / 接插件计算（纯计算，不落盘）----
    "parse_codes",
    "parser_batch",
    "parser_config",
    "parser_history",
    "filter_records",
    "export_text_columns",
    "marked_codes",
    "history_trash",
    "parse_connectors",
    "part_assist",
    "part_infos",
    "parse_parts_text",
    "parts_join_line",
    "parts_split_line",
    "thread_pitches",
    "thread_part_name",
    "thread_diameter_label",
    "thread_known",
    "thread_diameter_fix",
    "coverage_board",
    "missing_list_text",
    "bom_read",
    "bom_open_dir",
    // ---- 电气：线束 / 接插件库 / 器件 / 电源 / 图纸（只读查询）----
    "harness_list",
    "harness_load",
    "harness_history",
    "harness_compare",
    "harness_pins",
    "harness_wires",
    "harness_bom",
    "harness_bom_csv",
    "harness_catalog",
    "harness_connections",
    "harness_trace",
    "harness_index",
    "harness_impact",
    "harness_numbering_preview",
    "harness_groups",
    "harness_power",
    "harness_power_calc",
    "harness_power_calc_preview",
    "harness_schematic",
    "harness_schematic_layout",
    "harness_get_board_layout",
    "harness_tree",
    "harness_segment_table_csv",
    "harness_projects",
    "harness_devices",
    "harness_device_doc",
    "harness_logical_wires",
    "schematic_editor_list",
    "schematic_editor_load",
    "schematic_editor_preview_writeback",
    "schematic_editor_trash_list",
    "connector_library_list",
    "connector_library_counts",
    "connector_library_groups",
    "connector_library_series",
    "connector_library_mates",
    "connector_library_pick",
    "connector_library_hosts",
    "connector_library_guess_fill",
    "connector_library_usage",
    "connector_library_change_preview",
    "symbols_list",
    // ---- 图片 / PDF 查看 ----
    "read_image",
    "thumb_image",
    "slot_images",
    "part_images",
    "open_image_folder",
    "get_rotation",
    "default_image_name",
    "image_window_context",
    "open_image_window",
    "board_window_context",
    "open_board_window",
    "schematic_window_context",
    "open_schematic_window",
    "tree_window_context",
    "open_tree_window",
    "pdf_open",
    "pdf_last",
    "pdf_render",
    "pdf_page_index",
    "pdf_reader_open",
    "pdf_reader_page",
    "pdf_reader_render",
    "pdf_window_context",
    "pdf_sync_window",
    "open_pdf_window",
    // ---- 附件 / 文件打开（只读动作）----
    "attach_open",
    "attach_reveal",
    "attach_check",
    // ---- 校核 / 知识工程读取 ----
    "check_list",
    "check_match_param",
    "check_verify",
    "check_overview",
    "check_read",
    "kb_status",
    "kb_read",
    "python_env_scan",
    // ---- CATIA 状态读取 ----
    "catia_status",
    "catia_macro_schema",
    // ---- 导出（不包含导入）----
    "export_text_file",
    "export_csv",
    "export_xlsx",
    "export_missing_list",
    "export_page_markdown",
    "export_page_json",
    "export_page_markdown_file",
    "export_page_json_file",
    "export_page_fill",
    "export_single_entry",
    "export_png_file",
    "page_print_pdf",
];

/// 当前处于只读模式（未注册 / 注册码跟机器对不上）吗。
pub fn license_readonly() -> bool {
    !carre_core::license::status().ok
}

/// 这个命令在只读模式下放不放行。
pub fn allowed_when_readonly(command: &str) -> bool {
    ALLOWED.contains(&command)
}

/// 真正生效的拦截判断：未注册且命令不在只读白名单里 → 拦。
pub fn blocked_when_readonly(command: &str) -> bool {
    !allowed_when_readonly(command) && license_readonly()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_commands_survive_readonly() {
        for cmd in [
            "ping",
            "app_ready",
            "app_info",
            "license_status",
            "harness_list",
            "harness_load",
            "get_page",
            "list_pages",
            "connector_library_list",
            "get_template",
            "read_image",
            "pdf_render",
            "pdf_reader_open",
            "pdf_reader_page",
            "pdf_reader_render",
            "stage_content_uri",
            "ui_extra_get",
            "export_csv",
            "check_read",
            "schematic_editor_list",
            "schematic_editor_load",
            "schematic_editor_preview_writeback",
            "schematic_editor_trash_list",
        ] {
            assert!(allowed_when_readonly(cmd), "{cmd} 应该放行");
        }
    }

    #[test]
    fn write_commands_are_blocked() {
        for cmd in [
            "harness_save",
            "harness_save_pins",
            "harness_save_power",
            "harness_save_device",
            "harness_save_logical_wires",
            "harness_remove_device",
            "harness_create",
            "harness_project_create",
            "connector_library_save",
            "connector_library_remove",
            "symbols_save",
            "save_entry",
            "save_template",
            "create_page",
            "delete_page",
            "import_page_file",
            "save_ui_extra_unknown",
            "terminal_book_save",
            "connector_code_book_save",
            "harness_code_book_save",
            "make_backup",
            "restore_backup",
            "delete_backup",
            "trash_orphan",
            "crop_to_slot",
            "pdf_attach_rects",
            "kb_set_python",
            "run_script",
            "set_marked",
            "schematic_editor_save",
            "schematic_editor_delete",
            "schematic_editor_apply_writeback",
            "schematic_editor_trash_restore",
            "schematic_editor_trash_purge",
            "schematic_editor_trash_empty",
            "mcp_set_write_enabled",
        ] {
            assert!(!allowed_when_readonly(cmd), "{cmd} 应该被拦");
        }
    }

    #[test]
    fn registration_can_always_be_saved() {
        assert!(allowed_when_readonly("save_license"));
        assert!(allowed_when_readonly("license_status"));
    }

    #[test]
    fn unknown_commands_default_to_blocked() {
        assert!(!allowed_when_readonly("some_future_write_command"));
        assert!(ALLOWED.iter().all(|cmd| !cmd.trim().is_empty()));
    }

    #[test]
    fn allow_list_has_no_duplicates() {
        let mut seen = std::collections::BTreeSet::new();
        for cmd in ALLOWED {
            assert!(seen.insert(*cmd), "白名单重复：{cmd}");
        }
    }
}
