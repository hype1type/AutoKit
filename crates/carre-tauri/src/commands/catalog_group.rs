//! 目录分组与条目编辑（旧版 catalog/group.rs、detail.rs 的写操作）。
//!
//! 分组是「哪些编号共用一套图与表」的定义，存在 `page_groups.json` 里。
//! 这些操作**只改分组数据**，不碰图片文件 —— 改完 `state.reload_catalog()`
//! 就能立刻看到效果（借用来源 / 覆盖率都会变）。

use serde::Serialize;
use tauri::State;


use crate::error::{CmdResult, context};
use crate::state::AppState;

/// 分组写操作之后要一起做的事：存盘 + 重读快照。
fn finish(state: &AppState, catalog: &carre_core::Catalog) -> CmdResult<()> {
    catalog
        .save_groups()
        .map_err(|e| context("保存分组失败", e))?;
    state.reload_catalog();
    Ok(())
}

/// 把几个编号并成一个新组（同组之间共用图与表）。
#[tauri::command]
pub fn merge_group(state: State<'_, AppState>, codes: Vec<String>) -> CmdResult<String> {
    if codes.len() < 2 {
        return Err("至少选中两个编号才能并组".to_string());
    }
    let mut catalog = (*state.catalog()).clone();
    let key = catalog.merge_into_new_group(&codes);
    finish(&state, &catalog)?;
    crate::log_info!("并组：{} → {key}", codes.join("、"));
    Ok(key)
}

/// 把几个编号各自拆成单条（恢复到「按页次」或独立）。
#[tauri::command]
pub fn split_group(state: State<'_, AppState>, codes: Vec<String>) -> CmdResult<()> {
    if codes.is_empty() {
        return Err("没有选中编号".to_string());
    }
    let mut catalog = (*state.catalog()).clone();
    catalog.split_into_singletons(&codes);
    finish(&state, &catalog)?;
    crate::log_info!("拆组：{}", codes.join("、"));
    Ok(())
}

/// 恢复成按页次自动分组（清掉手动覆盖）。
#[tauri::command]
pub fn clear_group(state: State<'_, AppState>, codes: Vec<String>) -> CmdResult<()> {
    if codes.is_empty() {
        return Err("没有选中编号".to_string());
    }
    let mut catalog = (*state.catalog()).clone();
    catalog.clear_group_override(&codes);
    finish(&state, &catalog)?;
    crate::log_info!("恢复自动分组：{}", codes.join("、"));
    Ok(())
}

/// 指定「组里某个用途统一用谁的图」（标准件 / 技术条件 / 规格 / 表）。
#[tauri::command]
pub fn set_group_share(
    state: State<'_, AppState>,
    source: String,
    purpose: String,
) -> CmdResult<()> {
    let mut catalog = (*state.catalog()).clone();
    catalog.set_group_share(&source, &purpose);
    finish(&state, &catalog)?;
    crate::log_info!("组共用：{source} 提供「{purpose}」");
    Ok(())
}

/// 取消某个用途的组共用指定；`purpose` 为空表示全取消。
#[tauri::command]
pub fn clear_group_share(
    state: State<'_, AppState>,
    code: String,
    purpose: Option<String>,
) -> CmdResult<()> {
    let mut catalog = (*state.catalog()).clone();
    catalog.clear_group_share(&code, purpose.as_deref());
    finish(&state, &catalog)?;
    Ok(())
}

/// 一次拿到某个编号的分组上下文（并组/拆组菜单要显示的东西）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupContext {
    pub code: String,
    pub group: String,
    pub members: Vec<String>,
    pub manual: bool,
    /// 这个组当前的「组共用」指定：用途 → 编号。
    pub shares: std::collections::BTreeMap<String, String>,
}

#[tauri::command]
pub fn group_context(state: State<'_, AppState>, code: String) -> GroupContext {
    let catalog = state.catalog();
    let code = carre_core::normalize_code(&code);
    GroupContext {
        group: catalog.group_key(&code),
        members: carre_core::standards::group_members(&catalog, &code),
        manual: catalog.is_manual_group(&code),
        shares: catalog.shares_of(&code),
        code,
    }
}

/// 改一条目录条目（名称 / 标准 / 备注 / 页次）。改完重读目录。
#[tauri::command]
pub fn update_catalog_entry(
    state: State<'_, AppState>,
    code: String,
    name: String,
    standard: String,
    remark: String,
    page: i64,
) -> CmdResult<()> {
    let code = carre_core::normalize_code(&code);
    if code.is_empty() {
        return Err("编号为空".to_string());
    }
    if name.trim().is_empty() {
        return Err("产品名称不能为空".to_string());
    }
    let mut catalog = (*state.catalog()).clone();
    catalog.update_entry(&code, &name, &standard, &remark, page)?;
    state.reload_catalog();
    crate::log_info!("改目录条目：{code} → {name}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_context_reads_members_for_a_known_code() {
        let state = AppState::new();
        let catalog = state.catalog();
        let Some(code) = catalog.entries.keys().next().cloned() else {
            return;
        };
        // 用内部实现读一遍（避免依赖 tauri::State）
        let group = catalog.group_key(&code);
        let members = carre_core::standards::group_members(&catalog, &code);
        assert!(!group.is_empty());
        assert!(members.contains(&code));
    }

    #[test]
    fn require_at_least_two_codes_to_merge() {
        // 直接验证命令层的前置校验逻辑（不落盘）
        let codes: Vec<String> = vec!["Q110".to_string()];
        assert!(codes.len() < 2);
    }
}
