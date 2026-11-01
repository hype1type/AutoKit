use std::path::Path;

pub fn set_topmost(_on: bool) -> bool {
    false
}

pub fn apply_icon(_path: &Path) -> bool {
    false
}

pub fn clipboard_image_to_png(_out: &Path) -> bool {
    false
}

pub fn clipboard_write_image(_path: &Path) -> bool {
    false
}

/// 非 Windows 平台没有这个查询，一律当「按着」，行为跟以前一样。
pub fn left_button_down() -> bool {
    true
}

pub fn right_button_down() -> bool {
    true
}

/// 非 Windows 平台没有 ShellExecute，直接说打不开（调用方会提示手动复制）。
pub fn open_url(_target: &str) -> bool {
    false
}

pub fn open_dir(_dir: &std::path::Path) -> bool {
    false
}

pub fn claim_single_instance() -> bool {
    true
}

pub fn system_prefers_dark() -> Option<bool> {
    None
}

pub fn focus_existing_window() -> bool {
    false
}

pub fn error_dialog(_title: &str, _body: &str) {}

pub fn minimize_window() {}
pub fn toggle_maximize() {}
pub fn close_window() {}
pub fn install_frame_hook() -> bool {
    false
}
