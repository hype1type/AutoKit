//! 挂图进度看板：哪些编号缺图、缺哪一张。

use super::*;

use std::collections::HashMap;

// ---------------------------------------------------------------------------
// 挂图进度看板
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageBoard {
    pub total: usize,
    /// 三个槽位各挂了多少（顺序同 `specs::IMAGE_SLOTS`）。
    pub slot_names: Vec<String>,
    pub slot_have: Vec<usize>,
    /// 三个槽位里至少一个有图的条数。
    pub any: usize,
    /// 三个槽位都空着的条数。
    pub missing: usize,
    /// 完成度（0.0 ~ 1.0，按槽位计）。
    pub ratio: f32,
    /// 分组维度的进度（挂图看板的卡片）。
    pub groups: Vec<GroupCoverage>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupCoverage {
    pub key: String,
    pub title: String,
    pub page: i64,
    pub codes: Vec<String>,
    pub total: usize,
    pub slot_have: Vec<usize>,
    pub missing: usize,
    /// 这一组的图**实际存在哪个编号的目录里**（旧版卡片上写「图来自 X」）。
    pub source: Option<String>,
    /// 是不是手动并出来的组（不是按页次自动分的）。
    pub manual: bool,
}

#[tauri::command]
pub fn coverage_board(state: State<'_, AppState>) -> CoverageBoard {
    let catalog = state.catalog();
    let book = state.specs();
    let codes: Vec<String> = catalog.entries.keys().cloned().collect();
    // 全目录只算一次：每条编号的 effective_slots 只取决于它自己，与同批其它编号无关，
    // 分组统计直接从这份结果汇总，别再对每个分组重跑一遍全表借用。
    let slots = carre_core::standards::effective_slots_batch(&catalog, &book, &codes);
    let coverage = carre_core::standards::coverage_of_slots(slots.iter());
    let slot_of: HashMap<&str, [bool; 3]> = codes
        .iter()
        .zip(slots.iter())
        .map(|(code, slot)| (code.as_str(), *slot))
        .collect();

    let groups = carre_core::standards::groups(&catalog)
        .into_iter()
        .map(|group| {
            let cov = carre_core::standards::coverage_of_slots(
                group
                    .codes
                    .iter()
                    .filter_map(|code| slot_of.get(code.as_str())),
            );
            let title = group
                .codes
                .iter()
                .filter_map(|code| catalog.get(code))
                .map(|entry| entry.name.clone())
                .find(|name| !name.is_empty())
                .unwrap_or_else(|| group.key.clone());
            // 组里**真正存了图**的那个编号：旧版取「规格分片里声明了三张图中任意一张」
            // 的第一个，界面就写「图来自 X」（只有一个，不是一个列表）。
            let source = group
                .codes
                .iter()
                .find(|code| {
                    book.get(code.as_str()).is_some_and(|part| {
                        carre_core::specs::IMAGE_SLOTS
                            .iter()
                            .any(|slot| carre_core::specs::part_image_decl(part, slot).is_some())
                    })
                })
                .cloned();
            let manual = group
                .codes
                .first()
                .map(|code| catalog.is_manual_group(code))
                .unwrap_or(false);
            GroupCoverage {
                key: group.key,
                title,
                page: group.page,
                total: cov.total,
                slot_have: vec![cov.part, cov.tech, cov.spec],
                missing: cov.missing(),
                codes: group.codes,
                source,
                manual,
            }
        })
        .collect();

    CoverageBoard {
        total: coverage.total,
        slot_names: carre_core::specs::IMAGE_SLOTS
            .iter()
            .map(|s| s.to_string())
            .collect(),
        slot_have: vec![coverage.part, coverage.tech, coverage.spec],
        any: coverage.any,
        missing: coverage.missing(),
        ratio: coverage.ratio(),
        groups,
    }
}

/// 缺图清单（旧版 coverage.rs 的 `export_missing_list`）：一行一个「三个槽位都缺」的编号。
///
/// 格式与旧版一致：`编号\t产品名称\t页次\t缺什么`，Tab 分隔，粘进 Excel 正好四列。
#[tauri::command]
pub fn missing_list_text(state: State<'_, AppState>) -> String {
    let catalog = state.catalog();
    let book = state.specs();
    let codes: Vec<String> = catalog.entries.keys().cloned().collect();
    let slots = carre_core::standards::effective_slots_batch(&catalog, &book, &codes);
    let slot_of: HashMap<&str, [bool; 3]> = codes
        .iter()
        .zip(slots.iter())
        .map(|(code, slot)| (code.as_str(), *slot))
        .collect();
    let mut lines: Vec<String> = Vec::new();
    for group in carre_core::standards::groups(&catalog) {
        let page = if group.page > 0 {
            format!("P{}", group.page)
        } else {
            "无页次".to_string()
        };
        for code in &group.codes {
            let has_any = slot_of
                .get(code.as_str())
                .is_some_and(|slot| slot.iter().any(|on| *on));
            if has_any {
                continue;
            }
            let name = catalog
                .get(code)
                .map(|e| e.name.clone())
                .unwrap_or_default();
            lines.push(format!("{code}\t{name}\t{page}\t标准件/规格/技术条件 都缺"));
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    format!("编号\t产品名称\t页次\t缺什么\n{}\n", lines.join("\n"))
}

/// 把缺图清单写到文件（前端选路径）。
#[tauri::command]
pub fn export_missing_list(path: String, state: State<'_, AppState>) -> CmdResult<usize> {
    let text = missing_list_text(state);
    if text.trim().is_empty() {
        return Err(invalid("没有缺图的条目（每个组三个槽位至少都挂了一张）"));
    }
    std::fs::write(&path, &text).map_err(|e| context(&format!("写 {path} 失败"), e))?;
    let count = text.lines().count().saturating_sub(2);
    crate::log_info!("导出缺图清单：{count} 条 → {path}");
    Ok(count)
}
