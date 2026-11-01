//! 目录条目编辑历史的 command 层。
//!
//! 记录逻辑在 [`crate::catalog_edits`]，这里只做「取参数 → 调它 → 序列化」。
//! 还原本身也是一次「编辑」，所以会再记一条（和图片历史里「回滚也记一条」一致）。

use serde::Serialize;
use tauri::State;

use crate::catalog_edits::{self, EntryEdit, EntrySnapshot, FieldChange};
use crate::error::{CmdResult, context};
use crate::state::AppState;

/// 给界面看的一条记录（带下标，还原时用它）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryEditRow {
    /// 0 = 最新。记录会被后续编辑顶下去，所以界面每次重读都拿新的下标。
    pub index: usize,
    pub at: String,
    pub code: String,
    pub name: String,
    pub changes: Vec<FieldChange>,
    pub before: EntrySnapshot,
    /// 这条编号现在还在目录里吗（不在就还原不了）。
    pub exists: bool,
}

/// 读编辑历史；`code` 给定时只看这一条编号。
#[tauri::command]
pub fn catalog_edits(state: State<'_, AppState>, code: Option<String>) -> Vec<EntryEditRow> {
    let catalog = state.catalog();
    let only = code
        .as_deref()
        .map(carre_core::normalize_code)
        .filter(|value| !value.is_empty());
    catalog_edits::load()
        .into_iter()
        .enumerate()
        .filter(|(_, edit)| match &only {
            Some(code) => &edit.code == code,
            None => true,
        })
        .map(|(index, edit)| {
            let name = catalog
                .get(&edit.code)
                .map(|entry| entry.name.clone())
                .unwrap_or_default();
            EntryEditRow {
                index,
                at: edit.at,
                code: edit.code.clone(),
                name,
                changes: edit.changes,
                before: edit.before,
                exists: catalog.get(&edit.code).is_some(),
            }
        })
        .collect()
}

/// 还原到某条记录「改动前」的样子（本身也是一次编辑，会再记一条）。
#[tauri::command]
pub fn revert_catalog_edit(state: State<'_, AppState>, index: usize) -> CmdResult<String> {
    let list = catalog_edits::load();
    let Some(edit) = list.get(index) else {
        return Err("这条历史记录已经不在了（可能被新的编辑顶掉）".to_string());
    };
    let mut catalog = (*state.catalog()).clone();
    let Some(entry) = catalog.get(&edit.code).cloned() else {
        return Err(format!("目录里已经没有「{}」了，还原不了", edit.code));
    };
    let current = EntrySnapshot {
        name: entry.name.clone(),
        standard: entry.standard.clone(),
        remark: entry.remark.clone(),
        page: entry.page,
    };
    let target = edit.before.clone();
    catalog
        .update_entry(
            &edit.code,
            &target.name,
            &target.standard,
            &target.remark,
            target.page,
        )
        .map_err(|e| context("还原目录条目失败", e))?;
    state.reload_catalog();

    let changes = catalog_edits::diff(&current, &target);
    if !changes.is_empty() {
        let _ = catalog_edits::record(EntryEdit {
            at: catalog_edits::now(),
            code: edit.code.clone(),
            changes,
            before: current,
        });
    }
    crate::log_info!("还原目录条目：{} → {}", edit.code, edit.at);
    Ok(edit.code.clone())
}

/// 清空编辑历史。
#[tauri::command]
pub fn clear_catalog_edits() -> CmdResult<usize> {
    catalog_edits::clear()
}
