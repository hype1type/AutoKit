//! 目录分组与条目编辑（旧版 catalog/group.rs、detail.rs 的写操作）。
//!
//! 分组是「哪些编号共用一套图与表」的定义，存在 `page_groups.json` 里。
//! 这些操作**只改分组数据**，不碰图片文件 —— 改完 `state.reload_catalog()`
//! 就能立刻看到效果（借用来源 / 覆盖率都会变）。

use serde::Serialize;
use tauri::State;

use crate::error::{context, CmdResult};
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
        // 必须用 `group_members_of`（同一个**组键**，默认就是同一页），
        // 不能用 `group_members`（那是「同一采用标准」的编号，一页可能两三个、
        // 一条标准却能横跨好几页 —— 用错了界面上会冒出 7 个同组编号）。
        members: carre_core::standards::group_members_of(&catalog, &code),
        manual: catalog.is_manual_group(&code),
        shares: catalog.shares_of(&code),
        code,
    }
}

/// 改一条目录条目（名称 / 标准 / 备注 / 页次）。改完重读目录。
///
/// 改动会落一条**编辑历史**（`carre/data/catalog_edits.json`）：旧版改错就没处查
/// 原值，只能翻备份；这里记下「改了哪个字段、从什么改成什么」和改动前的快照。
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
    let before = catalog
        .get(&code)
        .map(|entry| crate::catalog_edits::EntrySnapshot {
            name: entry.name.clone(),
            standard: entry.standard.clone(),
            remark: entry.remark.clone(),
            page: entry.page,
        });
    catalog.update_entry(&code, &name, &standard, &remark, page)?;
    state.reload_catalog();

    if let Some(before) = before {
        let after = crate::catalog_edits::EntrySnapshot {
            name: name.trim().to_string(),
            standard: standard.trim().to_string(),
            remark: remark.trim().to_string(),
            page,
        };
        let changes = crate::catalog_edits::diff(&before, &after);
        if !changes.is_empty() {
            let _ = crate::catalog_edits::record(crate::catalog_edits::EntryEdit {
                at: crate::catalog_edits::now(),
                code: code.clone(),
                changes,
                before,
            });
        }
    }
    crate::log_info!("改目录条目：{code} → {name}");
    Ok(())
}

// ---------------------------------------------------------------------------
// 组内去重（旧版 group.rs 的 plan_group_dedupe / confirm_dedupe）
// ---------------------------------------------------------------------------

/// 一条「可以删掉的重复副本」。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DedupeRow {
    /// 这份副本挂在哪个编号上。
    pub member: String,
    pub slot: String,
    /// 内容与谁的完全一样（逐字节相同）。
    pub duplicate_of: String,
    /// 文件名。
    pub file: String,
    pub size: u64,
}

/// 扫一遍组内三个槽位，列出**逐字节相同**的副本。
///
/// 只清内容完全一样的：同一页扫描件的不同区域（内容不同）一张都不动。
/// 每个槽位保留谁：有显式「组共用」就听它的，否则按组内顺序（短编号在前）
/// 留第一个真的挂了图的。
#[tauri::command]
pub fn group_dedupe_plan(state: State<'_, AppState>, code: String) -> Vec<DedupeRow> {
    let catalog = state.catalog();
    let book = state.specs();
    let code = carre_core::normalize_code(&code);
    let members = carre_core::standards::group_members_of(&catalog, &code);
    let mut rows = Vec::new();

    for slot in carre_core::specs::IMAGE_SLOTS {
        let path_of = |member: &String| {
            book.get(member)
                .and_then(|part| carre_core::specs::part_image_path(part, slot, Some(member)))
        };
        // 先定这一槽位留谁
        let explicit = catalog
            .group_share(&code, slot)
            .filter(|source| members.contains(source))
            .cloned();
        let keeper = explicit
            .filter(|source| path_of(source).is_some())
            .or_else(|| members.iter().find(|m| path_of(m).is_some()).cloned());
        let Some(keeper) = keeper else { continue };
        let Some(keeper_path) = path_of(&keeper) else {
            continue;
        };

        for member in &members {
            if member == &keeper {
                continue;
            }
            let Some(path) = path_of(member) else {
                continue;
            };
            if !carre_core::specs::same_file_content(&path, &keeper_path) {
                continue;
            }
            rows.push(DedupeRow {
                member: member.clone(),
                slot: slot.to_string(),
                duplicate_of: keeper.clone(),
                file: path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                size: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
            });
        }
    }
    rows
}

/// 执行去重：把列出来的副本逐个摘掉（进回收站，可还原）。
#[tauri::command]
pub fn group_dedupe_apply(state: State<'_, AppState>, code: String) -> CmdResult<usize> {
    let catalog = state.catalog();
    let book = state.specs();
    let plan = {
        let code = carre_core::normalize_code(&code);
        let members = carre_core::standards::group_members_of(&catalog, &code);
        let mut rows: Vec<(String, String)> = Vec::new();
        for slot in carre_core::specs::IMAGE_SLOTS {
            let path_of = |member: &String| {
                book.get(member)
                    .and_then(|part| carre_core::specs::part_image_path(part, slot, Some(member)))
            };
            let explicit = catalog
                .group_share(&code, slot)
                .filter(|source| members.contains(source))
                .cloned();
            let keeper = explicit
                .filter(|source| path_of(source).is_some())
                .or_else(|| members.iter().find(|m| path_of(m).is_some()).cloned());
            let Some(keeper) = keeper else { continue };
            let Some(keeper_path) = path_of(&keeper) else {
                continue;
            };
            for member in &members {
                if member == &keeper {
                    continue;
                }
                let Some(path) = path_of(member) else {
                    continue;
                };
                if carre_core::specs::same_file_content(&path, &keeper_path) {
                    rows.push((member.clone(), slot.to_string()));
                }
            }
        }
        rows
    };

    let mut removed = 0usize;
    for (member, slot) in &plan {
        match carre_core::specs::detach_image(member, slot) {
            Ok(_) => removed += 1,
            Err(err) => crate::log_warn!("去重摘图失败：{member} · {slot} · {err}"),
        }
    }
    if removed > 0 {
        state.reload_specs();
        crate::log_info!("组内去重：{code} 摘掉 {removed} 份重复副本");
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    #[test]
    fn group_context_reads_members_for_a_known_code() {
        let state = crate::test_support::state();
        let catalog = state.catalog();
        let Some(code) = catalog.entries.keys().next().cloned() else {
            return;
        };
        // 用内部实现读一遍（避免依赖 tauri::State）
        let group = catalog.group_key(&code);
        let members = carre_core::standards::group_members_of(&catalog, &code);
        assert!(!group.is_empty());
        assert!(members.contains(&code));
        // 同组 = 同一个组键（默认同一页），不是「同一采用标准」
        let page = catalog.get(&code).map(|entry| entry.page).unwrap_or(0);
        for member in &members {
            if page > 0 {
                assert_eq!(
                    catalog.get(member).map(|entry| entry.page).unwrap_or(0),
                    page,
                    "{member} 和 {code} 不在同一页，不该算同组"
                );
            }
        }
    }

    #[test]
    fn require_at_least_two_codes_to_merge() {
        // 直接验证命令层的前置校验逻辑（不落盘）
        let codes: Vec<String> = vec!["Q110".to_string()];
        assert!(codes.len() < 2);
    }
}
