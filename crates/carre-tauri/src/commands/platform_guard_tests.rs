use super::*;

#[test]
fn android_blocks_desktop_only_commands() {
    for cmd in [
        "open_image_window",
        "page_print_pdf",
        "copy_image_to_clipboard",
        "catia_status",
        "kb_read",
        "run_script",
    ] {
        assert!(
            blocked_for(PlatformKind::Android, cmd),
            "{cmd} 应在 Android 被拦"
        );
    }
}

#[test]
fn android_allows_standard_part_and_electrical_edits() {
    for cmd in [
        // 标准件写操作：目录分组 / 编辑历史
        "merge_group",
        "split_group",
        "clear_group",
        "set_group_share",
        "clear_group_share",
        "group_dedupe_apply",
        "update_catalog_entry",
        "revert_catalog_edit",
        "clear_catalog_edits",
        // 标准件写操作：图片 / 附件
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
        "attach_add",
        "pdf_crop_to_slot",
        "pdf_attach_rects",
        "pdf_set_offset",
        // 标准件写操作：解析配置 / 标记 / 历史 / 录入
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
        // 标准件写操作：校核文件
        "check_import",
        "check_delete",
        "check_verify",
        "check_set_match_param",
        // 标准件写操作：代号册
        "terminal_book_save",
        "terminal_book_delete",
        "terminal_book_import",
        "connector_code_book_save",
        "connector_code_book_delete",
        "connector_code_book_import",
        "harness_code_book_save",
        "harness_code_book_delete",
        "harness_code_book_import",
        // 标准件查看 / 检索
        "list_catalog",
        "search_catalog",
        "get_catalog_detail",
        "parse_codes",
        "parser_batch",
        "quick_lookup",
        "parse_connectors",
        "terminal_books",
        "terminal_book",
        "check_list",
        "check_read",
        "coverage_board",
        "read_image",
        // 电气读写
        "harness_list",
        "harness_save",
        "harness_project_create",
        "harness_save_device",
        "connector_library_save",
        "symbols_save",
        // 设置 / 数据根目录
        "save_ui",
        "data_root_view",
        "data_root_set",
    ] {
        assert!(
            !blocked_for(PlatformKind::Android, cmd),
            "{cmd} 在 Android 应放行"
        );
    }
}

#[test]
fn windows_is_never_blocked_by_platform_guard() {
    for cmd in ANDROID_BLOCKED {
        assert!(
            !blocked_for(PlatformKind::Windows, cmd),
            "{cmd} 在 Windows 应放行"
        );
    }
}

#[test]
fn block_list_has_no_duplicates() {
    let mut seen = std::collections::BTreeSet::new();
    for cmd in ANDROID_BLOCKED {
        assert!(seen.insert(*cmd), "平台拦截清单重复：{cmd}");
    }
}
