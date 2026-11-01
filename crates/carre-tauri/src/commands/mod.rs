//! command 层：每个文件对应 carre-core 的一个领域。
//!
//! 这一层只做三件事：收参数、调 core、序列化。**不写业务规则**。

pub mod catalog;
pub mod image;
pub mod pages;
pub mod parser;
pub mod settings;
pub mod system;

/// 全部 command 的注册表。
///
/// `generate_handler!` 只能写在一个地方，但它会把 lib.rs 变成一个每次加
/// command 都要改的文件 —— 收敛到这里，lib.rs 就再也不用动了。
pub fn handler<R: tauri::Runtime>() -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static
{
    tauri::generate_handler![
        system::ping,
        system::app_info,
        system::open_data_dir,
        catalog::list_catalog,
        catalog::search_catalog,
        catalog::get_catalog_detail,
        catalog::catalog_audit,
        image::read_image,
        image::thumb_image,
        image::crop_to_slot,
        image::slot_images,
        image::get_rotation,
        image::set_rotation,
        image::attach_image_file,
        image::attach_image_data,
        image::detach_image,
        image::swap_image_slots,
        image::image_trash,
        image::restore_trashed_image,
        image::purge_trashed_image,
        image::copy_image_to_clipboard,
        parser::parse_codes,
        parser::parser_batch,
        parser::parser_clear,
        parser::parser_config,
        parser::save_parser_config,
        parser::parser_history,
        parser::remove_history,
        parser::clear_history,
        parser::marked_codes,
        parser::set_marked,
        parser::undo_marks,
        parser::clear_marks,
        parser::filter_records,
        parser::export_text,
        parser::export_text_file,
        parser::export_csv,
        parser::quick_lookup,
        pages::list_pages,
        pages::get_page,
        pages::create_page,
        pages::create_tool_page,
        pages::rename_page,
        pages::delete_page,
        pages::save_page_meta,
        pages::new_entry,
        pages::save_entry,
        pages::remove_entry,
        pages::move_entry,
        pages::list_templates,
        pages::get_template,
        pages::save_template,
        pages::new_template,
        pages::rename_template,
        pages::delete_template,
        pages::validate_template,
        pages::pages_using_template,
        pages::export_page_markdown,
        pages::export_page_json,
        pages::export_page_markdown_file,
        pages::export_page_json_file,
        pages::import_page_file,
        pages::import_media,
        pages::page_media,
        pages::resolve_media,
        pages::entry_trash,
        pages::restore_entry,
        pages::purge_entry_trash,
        pages::page_titles,
        pages::block_kinds,
        parser::import_entries,
        parser::coverage_board,
        settings::ui_state,
        settings::save_ui,
        settings::settings_view,
        settings::reset_ui,
        settings::set_topmost,
        settings::config_text,
        settings::backup_config,
    ]
}