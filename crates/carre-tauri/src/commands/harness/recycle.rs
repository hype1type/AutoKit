//! 线束 / 项目的回收站：列、还原、彻底删、清空。
//!
//! 和 `core/trash.rs` 那套「一份 json 文件」的回收站不同，这里回收的是**整个目录**
//! （`harness/.trash/p-0002-…/`、`p-0002/.trash/h-0002-…/`）。规则全在
//! `carre_core::harness::recycle`：怎么切目录名、还原时撞号怎么换、`..` 怎么挡。
//! 这一层只是把四个动作照原样递过去，不加任何判断。

use serde::{Deserialize, Serialize};
use tauri::State;

use carre_core::harness::{self, TrashEntry};

use crate::error::CmdResult;
use crate::state::AppState;

/// 清空一栏的结果：删掉几条、腾出多少字节。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmptyResult {
    pub count: usize,
    pub bytes: u64,
}

#[tauri::command]
pub fn harness_trash_list(_state: State<'_, AppState>) -> CmdResult<Vec<TrashEntry>> {
    Ok(harness::list())
}

#[tauri::command]
pub fn harness_trash_restore(
    _state: State<'_, AppState>,
    kind: String,
    project: String,
    dir: String,
) -> CmdResult<String> {
    harness::restore(&kind, &project, &dir)
}

#[tauri::command]
pub fn harness_trash_purge(
    _state: State<'_, AppState>,
    kind: String,
    project: String,
    dir: String,
) -> CmdResult<bool> {
    harness::purge(&kind, &project, &dir).map(|()| true)
}

#[tauri::command]
pub fn harness_trash_empty(
    _state: State<'_, AppState>,
    kind: String,
    project: String,
) -> CmdResult<EmptyResult> {
    harness::empty(&kind, &project).map(|(count, bytes)| EmptyResult { count, bytes })
}
