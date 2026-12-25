use super::*;

#[test]
fn android_blocks_standard_part_writes_and_desktop_only_commands() {
    for cmd in [
        "merge_group",
        "update_catalog_entry",
        "crop_to_slot",
        "attach_image_file",
        "set_marked",
        "clear_history",
        "check_import",
        "terminal_book_save",
        "catia_status",
        "kb_read",
        "open_image_window",
        "page_print_pdf",
    ] {
        assert!(
            blocked_for(PlatformKind::Android, cmd),
            "{cmd} 应在 Android 被拦"
        );
    }
}

#[test]
fn android_keeps_read_only_search_and_all_electrical_edits() {
    for cmd in [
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
        "electric_save",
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
