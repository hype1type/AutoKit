//! 平台能力模型（纯数据，不依赖任何 UI / 系统 API）。
//!
//! 范围约定见 `docs/platform-scope.md`：
//! - 汽车标准件：双端可编辑；
//! - 电气：双端可编辑；
//! - 数据工具：仅 Windows；
//! - 独立窗口：仅 Windows；
//! - 数据根目录：双端都可自定义（默认值由平台启动层决定）。
//!
//! 这里只描述“允许做什么”，具体能不能调用由 `carre-tauri` 的命令闸门再兜一层，
//! 前端也用它决定显示哪些入口，不靠散落的 `target_os` 判断。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlatformKind {
    Windows,
    Android,
    Other,
}

impl PlatformKind {
    /// 当前编译目标属于哪一类平台。
    pub fn current() -> Self {
        if cfg!(target_os = "android") {
            Self::Android
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Other
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccessMode {
    ReadOnly,
    ReadWrite,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformCapabilities {
    pub platform: PlatformKind,
    pub standard_parts: AccessMode,
    pub electrical: AccessMode,
    pub data_tools: bool,
    pub multi_window: bool,
    pub custom_data_root: bool,
    pub catia: bool,
    pub python_kb: bool,
    pub native_print: bool,
    pub folder_reveal: bool,
    pub clipboard_image: bool,
    pub image_crop: bool,
    pub desktop_window: bool,
}

impl PlatformCapabilities {
    pub fn for_platform(platform: PlatformKind) -> Self {
        match platform {
            PlatformKind::Android => Self {
                platform,
                standard_parts: AccessMode::ReadWrite,
                electrical: AccessMode::ReadWrite,
                data_tools: false,
                multi_window: false,
                custom_data_root: true,
                catia: false,
                python_kb: false,
                native_print: false,
                folder_reveal: false,
                clipboard_image: false,
                image_crop: false,
                desktop_window: false,
            },
            PlatformKind::Windows => Self {
                platform,
                standard_parts: AccessMode::ReadWrite,
                electrical: AccessMode::ReadWrite,
                data_tools: true,
                multi_window: true,
                custom_data_root: true,
                catia: true,
                python_kb: true,
                native_print: true,
                folder_reveal: true,
                clipboard_image: true,
                image_crop: true,
                desktop_window: true,
            },
            // 其他桌面平台暂按“没有 Windows 外部集成的桌面端”处理，后续真要支持时再细化。
            PlatformKind::Other => Self {
                platform,
                standard_parts: AccessMode::ReadWrite,
                electrical: AccessMode::ReadWrite,
                data_tools: true,
                multi_window: true,
                custom_data_root: true,
                catia: false,
                python_kb: false,
                native_print: false,
                folder_reveal: false,
                clipboard_image: false,
                image_crop: true,
                desktop_window: true,
            },
        }
    }

    pub fn current() -> Self {
        Self::for_platform(PlatformKind::current())
    }

    pub fn standard_parts_readonly(&self) -> bool {
        self.standard_parts == AccessMode::ReadOnly
    }

    pub fn electrical_editable(&self) -> bool {
        self.electrical == AccessMode::ReadWrite
    }
}

#[cfg(test)]
#[path = "platform_tests.rs"]
mod tests;
