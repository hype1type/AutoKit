//! command 层：每个文件对应 carre-core 的一个领域。
//!
//! 这一层只做三件事：收参数、调 core、序列化。**不写业务规则**。

pub mod catalog;
pub mod image;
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
    ]
}
