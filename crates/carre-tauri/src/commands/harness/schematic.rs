//! 回路图（线维图）：以某个接插件为中心，把导线表画成一张图（§22）。
//!
//! 这一层只做三件事：读线束、挑要画哪个接插件、把结果转成传输结构。
//! **一条业务规则都没有** —— 谁连到哪、哪些孔是备用、哪些数据有毛病，全在
//! `carre_core::harness::schematic` 里（换一个入口还得一模一样地跑一遍）。
//!
//! 不指定接插件时**挑一个「有线的」**，而不是第一个：一条线束里排在最前面的
//! 常常是电源入口那种只有两三个孔的件，一打开是空图，人第一反应是「坏了」。

use serde_json::Value;
use tauri::State;

use carre_core::harness;

use crate::error::{invalid, CmdResult};
use crate::state::AppState;

use super::{invalid_owned, ConnectorOutlineRow, SchematicDocRow};

/// 画一张回路图。`connector` 空 = 让后端挑一个。
pub fn schematic_doc(
    project: &str,
    harness_id: &str,
    connector: &str,
) -> CmdResult<SchematicDocRow> {
    let item = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let outline: Vec<ConnectorOutlineRow> = harness::outline(&item)
        .iter()
        .map(ConnectorOutlineRow::of)
        .collect();

    let target = if connector.trim().is_empty() {
        // 先挑有线的，都没有线就退回第一个（空图也比报错好 —— 新人第一次点进来
        // 看到的应该是「这条接插件还没接线」，而不是一个红框）
        outline
            .iter()
            .find(|row| row.wired > 0)
            .or_else(|| outline.first())
            .map(|row| row.id.clone())
            .unwrap_or_default()
    } else {
        connector.trim().to_string()
    };

    if target.is_empty() {
        return Err(invalid("这条线束还没有接插件，先加一个再画回路图"));
    }

    let doc = harness::schematic(&item, &target).map_err(invalid_owned)?;
    let devices = harness::load_devices(project.trim());
    Ok(SchematicDocRow::of(&doc, outline, &devices))
}

#[tauri::command]
pub fn harness_schematic(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    connector: String,
) -> CmdResult<SchematicDocRow> {
    schematic_doc(&project, &harness_id, &connector)
}

/// 读一条线束的原理图版面（图纸 / 泳道各一份坐标）。
pub fn schematic_layout(project: &str, harness_id: &str) -> CmdResult<Value> {
    Ok(harness::load_schematic_layout(
        project.trim(),
        harness_id.trim(),
    ))
}

#[tauri::command]
pub fn harness_schematic_layout(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
) -> CmdResult<Value> {
    schematic_layout(&project, &harness_id)
}

/// 保存原理图版面；返回值是清洗后的版面（非法坐标会被丢掉）。
#[tauri::command]
pub fn harness_save_schematic_layout(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    layout: Value,
) -> CmdResult<Value> {
    harness::save_schematic_layout(project.trim(), harness_id.trim(), &layout)
        .map_err(invalid_owned)
}

/// 读线束图版面（与 A3 原理图版面同记录，存于 `harness_layout.harnessBoard`）。
pub fn harness_board_layout(project: &str, harness_id: &str) -> CmdResult<Value> {
    Ok(harness::load_harness_board_layout(
        project.trim(),
        harness_id.trim(),
    ))
}

#[tauri::command]
pub fn harness_get_board_layout(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
) -> CmdResult<Value> {
    harness_board_layout(&project, &harness_id)
}

/// 保存线束图版面；传 null 清空。返回清洗后的版面。
#[tauri::command]
pub fn harness_save_board_layout(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    layout: Value,
) -> CmdResult<Value> {
    harness::save_harness_board_layout(project.trim(), harness_id.trim(), &layout)
        .map_err(invalid_owned)
}
