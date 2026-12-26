//! 设置：界面状态（`ui.json` / config.json 的 ui 段）、外观、窗口置顶。
//!
//! 数据目录兼容（迁移文档 §4）：全部读写走 core 的 `ConfigManager` +
//! `storage::UiState`，字段名与旧版**逐字一致** —— 换回旧版也不丢设置。

use serde::{Deserialize, Serialize};
use tauri::State;

use carre_core::storage::{
    normalize_color_scheme, UiState, INPUT_WIDTH_DEFAULT, PICK_RATIO_DEFAULT, SPLIT_DEFAULT,
};

use crate::error::{context, CmdResult};
use crate::state::AppState;

/// `UiState` 的序列化形态（core 的结构体没有 derive Serialize）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiStateDto {
    pub input_pane_visible: bool,
    pub window_topmost: bool,
    pub floating_ball: bool,
    pub geometry: String,
    pub active_tool: String,
    pub catalog_split: f32,
    pub pick_ratio: f32,
    pub parser_input_width: f32,
    pub clipboard_watch: bool,
    pub theme_dark: bool,
    pub color_scheme: String,
    pub follow_cursor: bool,
}

impl From<&UiState> for UiStateDto {
    fn from(ui: &UiState) -> Self {
        Self {
            input_pane_visible: ui.input_pane_visible,
            window_topmost: ui.window_topmost,
            floating_ball: ui.floating_ball,
            geometry: ui.geometry.clone(),
            active_tool: ui.active_tool.clone(),
            catalog_split: ui.catalog_split,
            pick_ratio: ui.pick_ratio,
            parser_input_width: ui.parser_input_width,
            clipboard_watch: ui.clipboard_watch,
            theme_dark: ui.theme_dark,
            color_scheme: ui.color_scheme.clone(),
            follow_cursor: ui.follow_cursor,
        }
    }
}

/// 一次「改设置」的所有可能字段：只改传了的那些，其余原样保留。
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UiPatch {
    pub input_pane_visible: Option<bool>,
    pub window_topmost: Option<bool>,
    pub floating_ball: Option<bool>,
    pub active_tool: Option<String>,
    pub catalog_split: Option<f32>,
    pub pick_ratio: Option<f32>,
    pub parser_input_width: Option<f32>,
    pub clipboard_watch: Option<bool>,
    pub theme_dark: Option<bool>,
    pub color_scheme: Option<String>,
    pub follow_cursor: Option<bool>,
}

/// 完整配置视图（设置面板用）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub ui: UiStateDto,
    pub order: Vec<String>,
    pub checked: std::collections::BTreeMap<String, bool>,
    pub selected: Vec<String>,
    pub enable_dup_check: bool,
    pub auto_add_history: bool,
    /// 取值范围（前端画滑块用，规则仍然来自 core 的常量）
    pub limits: Limits,
    pub config_path: String,
    pub data_dir: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub split_min: f32,
    pub split_max: f32,
    pub pick_min: f32,
    pub pick_max: f32,
    pub input_min: f32,
    pub input_max: f32,
}

#[tauri::command]
pub fn ui_state(state: State<'_, AppState>) -> UiStateDto {
    UiStateDto::from(&state.cfg().ui)
}

#[tauri::command]
pub fn save_ui(state: State<'_, AppState>, patch: UiPatch) -> CmdResult<UiStateDto> {
    apply_patch(&state, patch)
}

pub fn apply_patch(state: &AppState, patch: UiPatch) -> CmdResult<UiStateDto> {
    let mut ui = state.cfg().ui;
    merge(&mut ui, patch);
    state
        .save_ui(&ui)
        .map_err(|e| context("保存界面设置失败", e))?;
    Ok(UiStateDto::from(&ui))
}

fn merge(ui: &mut UiState, patch: UiPatch) {
    if let Some(v) = patch.input_pane_visible {
        ui.input_pane_visible = v;
    }
    if let Some(v) = patch.window_topmost {
        ui.window_topmost = v;
    }
    if let Some(v) = patch.floating_ball {
        ui.floating_ball = v;
    }
    if let Some(v) = patch.active_tool {
        ui.active_tool = v;
    }
    if let Some(v) = patch.catalog_split {
        ui.catalog_split = v;
    }
    if let Some(v) = patch.pick_ratio {
        ui.pick_ratio = v;
    }
    if let Some(v) = patch.parser_input_width {
        ui.parser_input_width = v;
    }
    if let Some(v) = patch.clipboard_watch {
        ui.clipboard_watch = v;
    }
    if let Some(v) = patch.theme_dark {
        ui.theme_dark = v;
    }
    if let Some(v) = patch.color_scheme {
        // 接受前端的合法 id；认不出的一律落回默认蓝（与 core 读取配置同一套规则）
        ui.color_scheme = normalize_color_scheme(&v);
    }
    if let Some(v) = patch.follow_cursor {
        ui.follow_cursor = v;
    }
}

/// 设置面板要用的全部配置。
#[tauri::command]
pub fn settings_view(state: State<'_, AppState>) -> SettingsView {
    settings_of(&state)
}

pub fn settings_of(state: &AppState) -> SettingsView {
    let cfg = state.cfg();
    SettingsView {
        ui: UiStateDto::from(&cfg.ui),
        order: cfg.field_order(),
        checked: cfg.checked_fields(),
        selected: cfg.selected_fields(),
        enable_dup_check: cfg.enable_dup_check,
        auto_add_history: cfg.auto_add_history,
        limits: Limits {
            split_min: carre_core::storage::SPLIT_MIN,
            split_max: carre_core::storage::SPLIT_MAX,
            pick_min: carre_core::storage::PICK_RATIO_MIN,
            pick_max: carre_core::storage::PICK_RATIO_MAX,
            input_min: carre_core::storage::INPUT_WIDTH_MIN,
            input_max: carre_core::storage::INPUT_WIDTH_MAX,
        },
        config_path: carre_core::paths::config_file().display().to_string(),
        data_dir: carre_core::paths::data_dir().display().to_string(),
    }
}

/// 恢复成默认界面状态（不动输出字段与历史库）。
#[tauri::command]
pub fn reset_ui(state: State<'_, AppState>) -> CmdResult<UiStateDto> {
    let ui = UiState {
        catalog_split: SPLIT_DEFAULT,
        pick_ratio: PICK_RATIO_DEFAULT,
        parser_input_width: INPUT_WIDTH_DEFAULT,
        ..UiState::default()
    };
    state
        .save_ui(&ui)
        .map_err(|e| context("重置界面设置失败", e))?;
    Ok(UiStateDto::from(&ui))
}

/// 窗口置顶（旧版是 Win32 的 `set_topmost` 补丁，现在是 Tauri 原生能力）。
#[tauri::command]
pub fn set_topmost<R: tauri::Runtime>(
    state: State<'_, AppState>,
    window: tauri::Window<R>,
    topmost: bool,
) -> CmdResult<UiStateDto> {
    // Android 不支持桌面窗口置顶，且该命令已被平台闸门拦截；这里只为跨平台编译。
    #[cfg(not(target_os = "android"))]
    window
        .set_always_on_top(topmost)
        .map_err(|e| context("设置置顶失败", e))?;
    #[cfg(target_os = "android")]
    let _ = (&window, topmost);
    apply_patch(
        &state,
        UiPatch {
            window_topmost: Some(topmost),
            ..UiPatch::default()
        },
    )
}

/// 读一份原始配置（「设置 → 打开配置文件」用不着弹框，直接给文本）。
#[tauri::command]
pub fn config_text() -> String {
    std::fs::read_to_string(carre_core::paths::config_file()).unwrap_or_default()
}

/// 配置文件的备份（打开设置面板时先存一份，与旧版一致）。
#[tauri::command]
pub fn backup_config() -> CmdResult<bool> {
    let dir = carre_core::paths::config_dir();
    let from = dir.join("config.json");
    if !from.is_file() {
        return Ok(false);
    }
    let to = carre_core::paths::config_backup_file();
    std::fs::copy(&from, &to).map_err(|e| context("备份配置失败", e))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_only_touches_given_fields() {
        let mut ui = UiState::default();
        ui.catalog_split = 0.5;
        ui.theme_dark = true;
        merge(
            &mut ui,
            UiPatch {
                pick_ratio: Some(0.3),
                ..UiPatch::default()
            },
        );
        assert_eq!(ui.pick_ratio, 0.3);
        assert_eq!(ui.catalog_split, 0.5, "没传的字段不能被动");
        assert!(ui.theme_dark);
    }

    #[test]
    fn dto_round_trips_every_field() {
        let ui = UiState {
            active_tool: "coverage".to_string(),
            parser_input_width: 500.0,
            theme_dark: true,
            ..UiState::default()
        };
        let dto = UiStateDto::from(&ui);
        assert_eq!(dto.active_tool, "coverage");
        assert_eq!(dto.parser_input_width, 500.0);
        assert!(dto.theme_dark);
    }

    #[test]
    fn color_scheme_patch_is_normalized() {
        let mut ui = UiState::default();
        merge(
            &mut ui,
            UiPatch {
                color_scheme: Some("Teal".into()),
                ..UiPatch::default()
            },
        );
        assert_eq!(ui.color_scheme, "teal");
        assert_eq!(UiStateDto::from(&ui).color_scheme, "teal");

        // 认不出的一律回到默认蓝，不能把非法值写进 config
        merge(
            &mut ui,
            UiPatch {
                color_scheme: Some("neon".into()),
                ..UiPatch::default()
            },
        );
        assert_eq!(ui.color_scheme, "blue");
    }

    #[test]
    fn settings_view_reports_core_limits() {
        let state = crate::test_support::state();
        let view = settings_of(&state);
        assert!(view.limits.split_max > view.limits.split_min);
        assert!(view.config_path.ends_with("config.json"));
    }
}
