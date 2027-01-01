//! 接插件库：护套 / 端子 / 防水栓 / 盲堵的增删改查与适配查询。
//!
//! 每个 `#[tauri::command]` 都只是「取 State → 调同名内部函数」的两行壳，
//! 内部函数吃 `&AppState`，这样单测不用构造 Tauri 的 `State`（与 `commands/catalog.rs` 一致）。
//!
//! **适配逻辑一条都不在这里**：`mates` / `pick` / `hosts_of` 全在
//! `carre_core::connector_library` 里，本文件只负责把参数翻译过去、把结果序列化。
//! 判据（系列相同、覆盖优先、最窄区间优先）属于业务规则，换一个入口（比如以后
//! 的批量导入）必须一模一样地跑一遍 —— 按 AGENTS §1 的分层标准，它就该在 core。

use serde::{Deserialize, Serialize};
use tauri::State;

use std::collections::HashSet;

use carre_core::connector_library::{
    apply_guess, guess_lines, guess_part, validate_part, ConnectorPart, Guess, PartFields, PartKind,
};

use crate::error::{invalid, CmdResult};
use crate::state::AppState;

/// 一条接插件物料，序列化给界面。
///
/// 线径用 `mm² × 100` 的整数（跟 core 一致）：`75` = 0.75 mm²。
/// 换算和显示单位是前端的事，后端不传字符串形式的数值 —— 传字符串就一定有人
/// 拿它去比较大小。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartRow {
    pub code: String,
    pub name: String,
    /// 分组（DG / 安普 …）：区分不同厂家接插件体系。
    pub group: String,
    /// 中文类别（护套 / 端子 / 防水栓 / 盲堵 / 其它）。
    pub kind: String,
    pub series: String,
    pub cavities: Option<u32>,
    pub gender: String,
    pub wire_lo: Option<u32>,
    pub wire_hi: Option<u32>,
    /// 端子额定电流（mA）。空的 = 库里还没录。前端字段名与 MCP 统一为 currentMa。
    pub current_ma: Option<u32>,
    pub sealing: String,
    pub fits: Vec<String>,
    pub remark: String,
}

impl PartRow {
    fn of(part: &ConnectorPart) -> Self {
        Self {
            code: part.code.clone(),
            name: part.name.clone(),
            group: part.group.clone(),
            kind: part.kind().as_str().to_string(),
            series: part.series.clone(),
            cavities: part.cavities(),
            gender: part.gender().to_string(),
            wire_lo: part.wire_lo(),
            wire_hi: part.wire_hi(),
            current_ma: part.rated_current_ma(),
            sealing: part.sealing().to_string(),
            fits: part.fits().to_vec(),
            remark: part.remark.clone(),
        }
    }

    fn into_part(self) -> ConnectorPart {
        ConnectorPart::from_fields(PartFields {
            code: self.code.trim().to_string(),
            name: self.name.trim().to_string(),
            kind: PartKind::parse(&self.kind),
            group: self.group.trim().to_string(),
            series: self.series.trim().to_string(),
            cavities: self.cavities,
            gender: self.gender.trim().to_string(),
            wire_lo: self.wire_lo,
            wire_hi: self.wire_hi,
            rated_current_ma: self.current_ma,
            sealing: self.sealing.trim().to_string(),
            fits: self.fits,
            remark: self.remark,
        })
    }
}

// ---------------------------------------------------------------------------
// 查询
// ---------------------------------------------------------------------------

/// 列表 / 搜索。`kind` 空串或 `None` = 不限类别。
pub fn list(
    state: &AppState,
    keyword: Option<&str>,
    kind: Option<&str>,
) -> CmdResult<Vec<PartRow>> {
    let library = state.connector_library();
    // 空串当「不限」，别当成「找其它」——前者是默认值，后者是用户真选了「其它」
    let want = kind
        .map(str::trim)
        .filter(|raw| !raw.is_empty())
        .map(PartKind::parse);
    let rows: Vec<PartRow> = library
        .search(keyword.unwrap_or(""))
        .into_iter()
        .filter(|part| want.is_none_or(|filter| part.kind() == filter))
        .map(PartRow::of)
        .collect();
    Ok(rows)
}

/// 一个类别的条数（关键字过滤之后）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KindCount {
    pub kind: String,
    pub count: usize,
}

/// 各类别的条数：筛选段上的计数徽标用。
///
/// **从整库数，不是从当前列表数**：前端若拿 `list` 已经筛过的结果去数，
/// 筛了「护套」之后「端子」就会变成 0 —— 那不是计数，只是「当前筛选的条数」，
/// 人也就没法知道切过去还有几条。关键字仍走 `library.search`，与 `list` 同一处，
/// 两边的数字一定对得上。
///
/// 返回的是 `PartKind::ALL` 这份固定全集（含 0）：「盲堵 0」本身是信息。
pub fn counts(state: &AppState, keyword: Option<&str>) -> CmdResult<Vec<KindCount>> {
    let library = state.connector_library();
    let rows = library.search(keyword.unwrap_or(""));
    Ok(PartKind::ALL
        .iter()
        .map(|want| KindCount {
            kind: want.as_str().to_string(),
            count: rows.iter().filter(|part| part.kind() == *want).count(),
        })
        .collect())
}

/// 库里出现过的分组（下拉候选）。
pub fn groups(state: &AppState) -> CmdResult<Vec<String>> {
    Ok(state.connector_library().group_list())
}

/// 库里出现过的系列（下拉候选）。
pub fn series(state: &AppState) -> CmdResult<Vec<String>> {
    Ok(state.connector_library().series_list())
}

/// 给一个宿主件（护套）列能配的某一类件。**系列匹配 + 覆盖优先**都在 core 里。
pub fn mates(state: &AppState, code: &str, kind: &str) -> CmdResult<Vec<PartRow>> {
    let library = state.connector_library();
    let Some(host) = library.get(code) else {
        return Err(invalid(&format!("库里没有件号 {code}")));
    };
    let host = host.clone();
    Ok(library
        .mates(&host, PartKind::parse(kind))
        .into_iter()
        .map(PartRow::of)
        .collect())
}

/// 给一个孔（宿主 + 线径）直接判用哪个型号；判不出来返回 `null`。
///
/// 返回 `None` 是有意义的结果，不是错误：**宁可没有结论，也不能随便给一个**
/// —— 猜错一个防水栓，线束防水就废了。
pub fn pick(
    state: &AppState,
    code: &str,
    kind: &str,
    wire: Option<u32>,
) -> CmdResult<Option<PartRow>> {
    let library = state.connector_library();
    let Some(host) = library.get(code) else {
        return Err(invalid(&format!("库里没有件号 {code}")));
    };
    let host = host.clone();
    Ok(library
        .pick(&host, PartKind::parse(kind), wire)
        .map(PartRow::of))
}

/// 「按件号填一份草稿」的结果。
///
/// 把合并规则（哪几项归件号、哪几项归人）放在 core 的 `apply_guess` 里，
/// 这一层只做 `PartRow` ↔ `ConnectorPart` 的翻译 —— 否则界面上「解析」和批量导入
/// 会各有一份规则，迟早算出不同结果。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuessFill {
    pub guess: Guess,
    /// 合并后的那条（认不出时原样返回）。
    pub part: PartRow,
    /// 实际改动了哪几项（中文名，给提示行）。
    pub filled: Vec<String>,
}

/// 按件号把一份草稿补齐。**不读库、不落盘**：新增时库里还没有这条也能先填出来。
pub fn guess_fill(row: PartRow, code: &str) -> GuessFill {
    let guess = guess_part(code);
    let mut part = row.into_part();
    let filled = apply_guess(&mut part, &guess);
    GuessFill {
        guess,
        part: PartRow::of(&part),
        filled,
    }
}

/// 反向：这个件能装进哪些护套。
pub fn hosts(state: &AppState, code: &str) -> CmdResult<Vec<PartRow>> {
    let library = state.connector_library();
    let Some(part) = library.get(code) else {
        return Err(invalid(&format!("库里没有件号 {code}")));
    };
    let part = part.clone();
    Ok(library
        .hosts_of(&part)
        .into_iter()
        .map(PartRow::of)
        .collect())
}

// ---------------------------------------------------------------------------
// 写入
// ---------------------------------------------------------------------------

/// 新增或覆盖一条，落盘后刷新快照。
pub fn save(state: &AppState, row: PartRow) -> CmdResult<PartRow> {
    let part = row.into_part();
    validate_part(&part).map_err(|message| invalid(&message))?;
    let mut library = (*state.connector_library()).clone();
    library.upsert(part.clone());
    library.save()?;
    state.reload_connector_library();
    Ok(PartRow::of(&part))
}

/// 删一条。返回「原来有没有」。
///
/// 删的是库条目，不是用户文件 —— 不涉及 AGENTS §0 的回收站红线。
pub fn remove(state: &AppState, code: &str) -> CmdResult<bool> {
    let mut library = (*state.connector_library()).clone();
    let existed = library.remove(code);
    if existed {
        library.save()?;
        state.reload_connector_library();
    }
    Ok(existed)
}

// ---------------------------------------------------------------------------
// 使用关系 / 变更影响预览
// ---------------------------------------------------------------------------

/// 一条物料在本项目全部线束里的使用关系（护套直接引用 + BOM 推导的配件）。
pub fn usage(
    state: &AppState,
    project: &str,
    code: &str,
) -> CmdResult<carre_core::harness::PartUsageDoc> {
    let code = code.trim();
    if code.is_empty() {
        return Err(invalid("件号为空，无法查询使用关系"));
    }
    let library = state.connector_library();
    let (harnesses, mut notes) = super::harness::load_all(project);
    let mut doc = carre_core::harness::part_usage(code, &harnesses, &library);
    doc.notes.append(&mut notes);
    Ok(doc)
}

/// 保存前预览：把草稿套进库里算一遍，各线束 BOM 会变什么、当前谁用着它。
pub fn change_preview(
    state: &AppState,
    project: &str,
    row: PartRow,
) -> CmdResult<carre_core::harness::PartChangePreview> {
    let code = row.code.trim().to_string();
    if code.is_empty() {
        return Err(invalid("件号为空，无法预览变更影响"));
    }
    let library = state.connector_library();
    let (harnesses, mut notes) = super::harness::load_all(project);
    let draft = row.into_part();
    let mut preview = carre_core::harness::preview_part_change(&draft, &harnesses, &library);
    preview.notes.append(&mut notes);
    Ok(preview)
}

#[tauri::command]
pub fn connector_library_usage(
    state: State<'_, AppState>,
    project: String,
    code: String,
) -> CmdResult<carre_core::harness::PartUsageDoc> {
    usage(&state, &project, &code)
}

#[tauri::command]
pub fn connector_library_change_preview(
    state: State<'_, AppState>,
    project: String,
    part: PartRow,
) -> CmdResult<carre_core::harness::PartChangePreview> {
    change_preview(&state, &project, part)
}

// ---------------------------------------------------------------------------
// 批量
// ---------------------------------------------------------------------------

/// 批量导入 / 批量补齐的一行结果。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRow {
    pub code: String,
    /// 处理完之后的类别（没处理时是原样）。
    pub kind: String,
    pub name: String,
    /// 改动了哪几项；跳过时说为什么跳过。
    pub note: String,
    /// `新增` / `覆盖` / `无变化` / `已存在` / `重复` / `未识别` / `无效`。
    pub status: String,
}

/// 一次批量的汇总。`rows` 与输入行一一对应（重复的除外），界面直接铺成一张表。
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub rows: Vec<ImportRow>,
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

/// 批量导入：一段多行文本 → 一条条写进库。
///
/// - 一行一个件号（Excel 粘过来带名称也行，只认第一列）；
/// - `overwrite = false`：库里已有的**跳过**（导入新件用）；
/// - `overwrite = true`：已有条目按件号重算那几项（批量补齐用）；
/// - `dry_run = true`：只算不写，给界面先看一眼再决定 —— 批量写入不该是「点了才知道」。
///
/// 认不出的件号（DJ 以外的厂家件）**不写库**，只报一句为什么。空白会提醒人补，
/// 编一个值不会。
pub fn import(
    state: &AppState,
    text: &str,
    overwrite: bool,
    dry_run: bool,
    group: &str,
) -> CmdResult<ImportResult> {
    let group = group.trim();
    if group.is_empty() {
        return Err(invalid(
            "批量导入前先填写分组（用来区分 DG / 安普等接插件体系）",
        ));
    }
    let mut library = (*state.connector_library()).clone();
    let mut result = ImportResult::default();
    // 同一批里重复出现时只认第一条：后出现的若也写，等于让人对着两行一样的记录猜哪条生效
    let mut seen: HashSet<String> = HashSet::new();

    for guess in guess_lines(text) {
        let code = guess.code.trim().to_string();
        let key = code.to_uppercase();
        if !guess.is_known() {
            result.skipped += 1;
            result.rows.push(ImportRow {
                code,
                kind: String::new(),
                name: String::new(),
                note: guess.notes.join("；"),
                status: "未识别".to_string(),
            });
            continue;
        }
        if !seen.insert(key) {
            result.skipped += 1;
            result.rows.push(ImportRow {
                code,
                kind: guess
                    .kind
                    .map(|kind| kind.as_str().to_string())
                    .unwrap_or_default(),
                name: guess.name.clone(),
                note: "同一批里出现了两次，只写第一条".to_string(),
                status: "重复".to_string(),
            });
            continue;
        }

        let existing = library.get(&code).cloned();
        if existing.is_some() && !overwrite {
            result.skipped += 1;
            result.rows.push(ImportRow {
                code,
                kind: guess
                    .kind
                    .map(|kind| kind.as_str().to_string())
                    .unwrap_or_default(),
                name: guess.name.clone(),
                note: "库里已有这一条：要按件号重算就勾「覆盖已存在的条目」".to_string(),
                status: "已存在".to_string(),
            });
            continue;
        }

        let had = existing.is_some();
        let mut part = existing.unwrap_or_else(|| {
            let mut fresh = ConnectorPart::new(code.clone(), PartKind::Other);
            fresh.group = group.to_string();
            fresh
        });
        // 覆盖老条目时保留它原来的分组（那是人工归的类）；只有原来空着才补上本次分组
        if part.group.trim().is_empty() {
            part.group = group.to_string();
        }
        let filled = apply_guess(&mut part, &guess);
        if let Err(problem) = validate_part(&part) {
            // 按当前类别必填的字段（护套孔数 / 端子与防水栓线径下限）读不出来时
            // 不入库，避免产生看似成功、选型却永远配不上的记录。
            result.skipped += 1;
            result.rows.push(ImportRow {
                code,
                kind: part.kind().as_str().to_string(),
                name: part.name.clone(),
                note: problem,
                status: "无效".to_string(),
            });
            continue;
        }

        let status = if had { "覆盖" } else { "新增" };
        if had {
            result.updated += 1;
        } else {
            result.added += 1;
        }
        result.rows.push(ImportRow {
            code: part.code.clone(),
            kind: part.kind().as_str().to_string(),
            name: part.name.clone(),
            note: if filled.is_empty() {
                "没有要改的字段（已经和件号一致）".to_string()
            } else {
                filled.join("、")
            },
            status: status.to_string(),
        });
        if !dry_run {
            library.upsert(part);
        }
    }

    if !dry_run && result.added + result.updated > 0 {
        library.save()?;
        state.reload_connector_library();
    }
    Ok(result)
}

/// 批量补齐：库里每一条都按件号重算那几项（**覆盖已有值**）。
///
/// 人填的那几项（防护等级 / 适配覆盖 / 备注）不动 —— 件号里没写，就不该被批量改。
/// 认不出的条目原样留着并在结果里列出来，不静默跳过。
pub fn fill_all(state: &AppState, dry_run: bool) -> CmdResult<ImportResult> {
    let mut library = (*state.connector_library()).clone();
    let parts: Vec<ConnectorPart> = library.iter().cloned().collect();
    let mut result = ImportResult::default();

    for mut part in parts {
        let code = part.code.clone();
        let guess = guess_part(&code);
        if !guess.is_known() {
            result.skipped += 1;
            result.rows.push(ImportRow {
                code,
                kind: part.kind().as_str().to_string(),
                name: part.name.clone(),
                note: guess.notes.join("；"),
                status: "未识别".to_string(),
            });
            continue;
        }
        let changed = apply_guess(&mut part, &guess);
        if let Err(problem) = validate_part(&part) {
            result.skipped += 1;
            result.rows.push(ImportRow {
                code,
                kind: part.kind().as_str().to_string(),
                name: part.name.clone(),
                note: problem,
                status: "无效".to_string(),
            });
            continue;
        }
        let status = if changed.is_empty() {
            "无变化"
        } else {
            "覆盖"
        };
        if changed.is_empty() {
            result.skipped += 1;
        } else {
            result.updated += 1;
        }
        result.rows.push(ImportRow {
            code,
            kind: part.kind().as_str().to_string(),
            name: part.name.clone(),
            note: if changed.is_empty() {
                "字段已经和件号一致".to_string()
            } else {
                changed.join("、")
            },
            status: status.to_string(),
        });
        if !dry_run && !changed.is_empty() {
            library.upsert(part);
        }
    }

    if !dry_run && result.updated > 0 {
        library.save()?;
        state.reload_connector_library();
    }
    Ok(result)
}

// ---------------------------------------------------------------------------
// 命令壳
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn connector_library_list(
    state: State<'_, AppState>,
    keyword: Option<String>,
    kind: Option<String>,
) -> CmdResult<Vec<PartRow>> {
    list(&state, keyword.as_deref(), kind.as_deref())
}

#[tauri::command]
pub fn connector_library_counts(
    state: State<'_, AppState>,
    keyword: Option<String>,
) -> CmdResult<Vec<KindCount>> {
    counts(&state, keyword.as_deref())
}

#[tauri::command]
pub fn connector_library_groups(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    groups(&state)
}

#[tauri::command]
pub fn connector_library_series(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    series(&state)
}

#[tauri::command]
pub fn connector_library_mates(
    state: State<'_, AppState>,
    code: String,
    kind: String,
) -> CmdResult<Vec<PartRow>> {
    mates(&state, &code, &kind)
}

#[tauri::command]
pub fn connector_library_pick(
    state: State<'_, AppState>,
    code: String,
    kind: String,
    wire: Option<u32>,
) -> CmdResult<Option<PartRow>> {
    pick(&state, &code, &kind, wire)
}

#[tauri::command]
pub fn connector_library_hosts(state: State<'_, AppState>, code: String) -> CmdResult<Vec<PartRow>> {
    hosts(&state, &code)
}

#[tauri::command]
pub fn connector_library_guess_fill(part: PartRow, code: String) -> GuessFill {
    guess_fill(part, &code)
}

#[tauri::command]
pub fn connector_library_save(state: State<'_, AppState>, part: PartRow) -> CmdResult<PartRow> {
    save(&state, part)
}

#[tauri::command]
pub fn connector_library_remove(state: State<'_, AppState>, code: String) -> CmdResult<bool> {
    remove(&state, &code)
}

#[tauri::command]
pub fn connector_library_import(
    state: State<'_, AppState>,
    text: String,
    overwrite: bool,
    dry_run: bool,
    group: Option<String>,
) -> CmdResult<ImportResult> {
    import(
        &state,
        &text,
        overwrite,
        dry_run,
        group.as_deref().unwrap_or(""),
    )
}

#[tauri::command]
pub fn connector_library_fill_all(state: State<'_, AppState>, dry_run: bool) -> CmdResult<ImportResult> {
    fill_all(&state, dry_run)
}

#[cfg(test)]
#[path = "connector_library_tests.rs"]
mod tests;
