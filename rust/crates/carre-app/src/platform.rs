//! 平台相关的小补丁：**窗口置顶**、**窗口图标**与**剪贴板位图**。
//!
//! 为什么需要这一层：gpui 0.2 的 `Window` 没有公开「置顶」与「图标」的接口
//! （`WindowOptions` 里也没有对应字段），而这两项在早期的 Tk 实现里是
//! 一行 `attributes("-topmost", ...)` / `iconbitmap(...)` 就能做到的日常能力。
//! 界面层不该为这两个开关去改框架，所以这里用最小的 Win32 调用补齐。
//! 剪贴板同理：gpui 的 `ClipboardItem` 只有文本（Tk 的
//! `clipboard_get(type="image")` 能拿到位图），所以「粘贴图片」也走 Win32。
//!
//! 拿窗口句柄的办法：gpui 不暴露 HWND，这里按**当前进程 id** 枚举顶层窗口，
//! 取第一个可见、有标题的那个 —— 单进程单窗口的程序里这个判定是稳的，
//! 也避免了「按标题找」在标题被改动时失效。
//!
//! 非 Windows 平台上这些函数都是空操作，调用方不必写 cfg。

#[cfg(windows)]
#[path = "platform/imp_windows.rs"]
mod imp;

#[cfg(not(windows))]
#[path = "platform/imp_other.rs"]
mod imp;

pub use imp::{
    apply_icon, claim_single_instance, clipboard_image_to_png, clipboard_write_image, close_window,
    error_dialog, focus_existing_window, install_frame_hook, left_button_down, minimize_window,
    open_dir, open_url, right_button_down, set_topmost, system_prefers_dark, toggle_maximize,
};

#[cfg(all(test, windows))]
mod tests {
    /// Windows 10/11 一定有 `AppsUseLightTheme` 这个键。读不到只可能是
    /// 我们的注册表调用写错了（路径、类型、缓冲大小），不是机器问题。
    #[test]
    fn system_theme_preference_is_readable() {
        assert!(
            super::system_prefers_dark().is_some(),
            "读不到系统深浅色：检查注册表路径与 REG_DWORD 解析"
        );
    }
}
