//! 电源分配计算命令：只读，派生结果不落盘。
//!
//! 扫描全部线束 + 接插件库属于重活，必须 async + `spawn_blocking`，不占主线程。
//! 草稿预览只覆盖电源数据（保险丝 / 接地点 / 配电盒），孔位与导线仍读已保存数据。

use tauri::{AppHandle, Manager, Runtime};

use carre_core::connector_library::ConnectorLibrary;
use carre_core::harness;

use crate::error::CmdResult;
use crate::state::AppState;

use super::{load_all, PowerCalcDocRow, PowerCalcDraft};

/// 只读计算当前项目（已保存数据）。
pub fn calc_doc(project: &str, library: &ConnectorLibrary) -> CmdResult<PowerCalcDocRow> {
    let (list, unreadable) = load_all(project);
    let saved = harness::load_power(project.trim());
    let profile = harness::load_power_profile(project.trim());
    let doc = harness::calculate_power_with_profile(
        &list,
        &saved.fuses,
        &saved.grounds,
        &saved.boxes,
        library,
        unreadable,
        profile,
    );
    Ok(PowerCalcDocRow::of(&doc))
}

/// 草稿预览：用界面当前电源草稿覆盖已保存的保险丝 / 接地点 / 配电盒；
/// 草稿可带一个临时负载率覆盖（不落盘，保存项目默认走单独命令）。
pub fn preview_doc(
    project: &str,
    draft: PowerCalcDraft,
    library: &ConnectorLibrary,
) -> CmdResult<PowerCalcDocRow> {
    let (list, unreadable) = load_all(project);
    let saved = harness::load_power(project.trim());
    let profile = match draft.load_factor_pct {
        Some(pct) => harness::PowerCalcProfile {
            load_factor_pct: pct,
        },
        None => harness::load_power_profile(project.trim()),
    };
    let merged = super::merge_draft(&saved, draft);
    let doc = harness::calculate_power_with_profile(
        &list,
        &merged.fuses,
        &merged.grounds,
        &merged.boxes,
        library,
        unreadable,
        profile,
    );
    Ok(PowerCalcDocRow::of(&doc))
}

#[tauri::command]
pub async fn harness_power_calc<R: Runtime>(
    app: AppHandle<R>,
    project: String,
) -> CmdResult<PowerCalcDocRow> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let library = state.connector_library();
        calc_doc(&project, &library)
    })
    .await
    .map_err(|e| format!("电源分配计算线程异常：{e}"))?
}

#[tauri::command]
pub async fn harness_power_calc_preview<R: Runtime>(
    app: AppHandle<R>,
    project: String,
    draft: PowerCalcDraft,
) -> CmdResult<PowerCalcDocRow> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let library = state.connector_library();
        preview_doc(&project, draft, &library)
    })
    .await
    .map_err(|e| format!("电源分配计算预览线程异常：{e}"))?
}

/// 保存项目级负载率并立即返回按新口径重算的核算结果。
#[tauri::command]
pub async fn harness_power_profile_set<R: Runtime>(
    app: AppHandle<R>,
    project: String,
    load_factor_pct: u32,
) -> CmdResult<PowerCalcDocRow> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let library = state.connector_library();
        harness::save_power_profile(project.trim(), load_factor_pct)?;
        calc_doc(&project, &library)
    })
    .await
    .map_err(|e| format!("电源分配口径保存线程异常：{e}"))?
}
