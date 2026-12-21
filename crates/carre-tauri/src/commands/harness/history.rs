//! 整束版本历史：清单、对比、恢复。
//!
//! 快照的写入不在这里 —— 它挂在各个「会改线束数据」的命令入口上
//!（线束信息 / 孔位 / 走向 / 线组 / 导线 / 并接点），保证任何一次真实修改之前
//! 都先留一份改前状态；这里只负责读清单、算差异、恢复。

use carre_core::harness;

use tauri::State;

use crate::error::CmdResult;
use crate::state::AppState;

use super::{invalid_owned, HarnessDoc};

/// 整束历史清单（当前摘要 + 历史快照，新到旧）。
pub fn history(project: &str, harness_id: &str) -> CmdResult<harness::HarnessHistory> {
    let item = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    Ok(item.harness_history())
}

/// 比较两份整束快照。`right_stamp` 为空 = 和当前磁盘状态比。
pub fn compare(
    project: &str,
    harness_id: &str,
    left_stamp: &str,
    right_stamp: &str,
) -> CmdResult<harness::HarnessDiff> {
    let item = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let left = item.harness_version(left_stamp).map_err(invalid_owned)?;
    let right = if right_stamp.trim().is_empty() {
        item.current_version()
    } else {
        item.harness_version(right_stamp).map_err(invalid_owned)?
    };
    Ok(left.diff(&right))
}

/// 恢复到某份整束历史。恢复前当前状态会先留一份快照；项目清单随后刷新。
pub fn restore_version(project: &str, harness_id: &str, stamp: &str) -> CmdResult<HarnessDoc> {
    let item = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let restored = item.restore_harness_version(stamp).map_err(invalid_owned)?;
    harness::save(project.trim(), &restored).map_err(invalid_owned)?;
    super::load(project.trim(), harness_id.trim())
}

#[tauri::command]
pub fn harness_history(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
) -> CmdResult<harness::HarnessHistory> {
    history(&project, &harness_id)
}

#[tauri::command]
pub fn harness_compare(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    left_stamp: String,
    right_stamp: String,
) -> CmdResult<harness::HarnessDiff> {
    compare(&project, &harness_id, &left_stamp, &right_stamp)
}

#[tauri::command]
pub fn harness_restore_version(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    stamp: String,
) -> CmdResult<HarnessDoc> {
    restore_version(&project, &harness_id, &stamp)
}
