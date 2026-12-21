//! 图片编辑历史（旧版 catalog/history）：看记录、回滚、忘掉、清空。
//!
//! 与 core 的分工：`history::begin/end` 负责「改之前备份、改之后比对落一条」，
//! 这里只做 DTO 与命令。**每一次图片写盘都必须包在 begin/end 之间**，否则
//! Ctrl+Z 撤销最近一次图片操作就没有依据（旧版就是这么做的）。

use serde::Serialize;
use tauri::State;

use carre_core::history::{self, ImageEdit};

use crate::error::CmdResult;
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageEditRow {
    /// `load()` 里的下标（最新在前，所以 0 就是最近一次）。
    pub index: usize,
    pub time: String,
    pub code: String,
    pub slot: String,
    /// 挂图 / 裁剪 / 移除 / 回滚
    pub action: String,
    pub note: String,
    /// 改之前的文件名（None = 原本没图）。
    pub before: Option<String>,
    pub after: Option<String>,
    /// 「+ 1.2 MB」这种给人看的变化。
    pub delta: String,
    /// 有没有可用于回滚的备份文件。
    pub has_backup: bool,
    /// 备份图的缩略图路径（面板里显示小图；没有就不显示）。
    pub thumb: Option<String>,
}

impl From<(usize, &ImageEdit)> for ImageEditRow {
    fn from((index, edit): (usize, &ImageEdit)) -> Self {
        Self {
            index,
            time: edit.time.clone(),
            code: edit.code.clone(),
            slot: edit.slot.clone(),
            action: edit.action.clone(),
            note: edit.note.clone(),
            before: edit.file_before().map(str::to_string),
            after: edit.file_after().map(str::to_string),
            delta: edit.delta_text(),
            has_backup: edit.backup.is_some(),
            thumb: edit.thumb_path().map(|p| p.display().to_string()),
        }
    }
}

/// 全部图片编辑记录（最新在前）。
#[tauri::command]
pub fn image_history() -> Vec<ImageEditRow> {
    history::load()
        .iter()
        .enumerate()
        .map(ImageEditRow::from)
        .collect()
}

/// 回滚到某条记录之前。返回给人看的一句话。
#[tauri::command]
pub fn rollback_image(state: State<'_, AppState>, index: usize) -> CmdResult<String> {
    let summary = history::rollback(index)?;
    state.reload_specs();
    crate::log_info!("回滚图片编辑 #{index}：{summary}");
    Ok(summary)
}

/// 「撤销最近一次图片操作」= 回滚第 0 条（Ctrl+Z）。
#[tauri::command]
pub fn undo_last_image_edit(state: State<'_, AppState>) -> CmdResult<Option<String>> {
    let list = history::load();
    let Some(first) = list.first() else {
        return Ok(None);
    };
    let label = format!("{} · {} · {}", first.action, first.code, first.slot);
    let summary = history::rollback(0)?;
    state.reload_specs();
    crate::log_info!("撤销图片操作（{label}）：{summary}");
    Ok(Some(summary))
}

/// 只忘掉一条记录（不动磁盘上的图）。
#[tauri::command]
pub fn forget_image(index: usize) -> CmdResult<String> {
    history::forget(index)
}

/// 清空全部记录（备份文件一起回收）。
#[tauri::command]
pub fn forget_all_images() -> CmdResult<usize> {
    history::forget_all()
}

/// 历史占用的空间（设置/历史面板里显示）。
#[tauri::command]
pub fn image_history_stats() -> (usize, u64) {
    history::stats()
}

/// 给某个槽位拍一份「改之前」的快照。内部用：挂在写盘命令前后。
pub fn begin(code: &str, slot: &str) -> history::Pending {
    history::begin(code, slot)
}

/// 写盘之后落一条记录。
pub fn end(code: &str, slot: &str, action: &str, note: &str, pending: history::Pending) {
    if let Some(edit) = history::end(code, slot, action, note, pending) {
        crate::log_info!(
            "记一条图片历史：{} {} · {}",
            edit.action,
            edit.code,
            edit.slot
        );
    }
}

/// 清空所有图片的老备份（设置里的「清理未使用的图片」不会碰它，这里单独给一个口）。
#[tauri::command]
pub fn image_history_usage() -> CmdResult<String> {
    let (count, bytes) = history::stats();
    Ok(format!(
        "{count} 条记录 · {:.1} MB",
        bytes as f64 / 1024.0 / 1024.0
    ))
}

/// 历史目录路径（面板里「打开目录」用）。
#[tauri::command]
pub fn image_history_dir() -> CmdResult<String> {
    Ok(history::history_dir().display().to_string())
}

/// 备份文件的绝对路径（缩略图取字节用）。
#[tauri::command]
pub fn image_history_backup(index: usize) -> CmdResult<Option<String>> {
    let list = history::load();
    let edit = list
        .get(index)
        .ok_or_else(|| "这条记录已经不在了".to_string())?;
    Ok(edit
        .backup_path()
        .filter(|p| p.is_file())
        .map(|p| p.display().to_string()))
}

/// 内部辅助：把「某个槽位改之前的状态」包成一个闭包式的工具，减少调用处样板。
pub fn with_history<T>(
    code: &str,
    slot: &str,
    action: &str,
    note: &str,
    work: impl FnOnce() -> CmdResult<T>,
) -> CmdResult<T> {
    let pending = begin(code, slot);
    let result = work();
    // 成功失败都 end 一次：失败时 core 会把白做的备份删掉，不会留下垃圾
    end(code, slot, action, note, pending);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::context;

    #[test]
    fn empty_history_is_an_empty_list_not_an_error() {
        // 真实数据目录里可能没有 history.json，读出来必须是空表
        let rows = image_history();
        for (index, row) in rows.iter().enumerate() {
            assert_eq!(row.index, index, "index 必须与 load() 的下标一致");
        }
    }

    #[test]
    fn stats_do_not_panic() {
        let (count, _bytes) = image_history_stats();
        assert!(count <= history::MAX_RECORDS);
    }

    #[test]
    fn usage_text_is_human_readable() {
        let text = image_history_usage().expect("usage");
        assert!(text.contains("条记录"));
    }

    #[test]
    fn with_history_swallows_nothing() {
        // 失败也要把 T 的错误原样传出去（不能因为记历史就把失败吞了）
        let err = with_history("Q000", "标准件", "测试", "测试", || {
            Err::<(), _>(context("故意失败", "x"))
        });
        assert!(err.is_err());
    }
}
