//! 电器库：护套 / 端子 / 防水栓 / 盲堵的增删改查与适配查询。
//!
//! 每个 `#[tauri::command]` 都只是「取 State → 调同名内部函数」的两行壳，
//! 内部函数吃 `&AppState`，这样单测不用构造 Tauri 的 `State`（与 `commands/catalog.rs` 一致）。
//!
//! **适配逻辑一条都不在这里**：`mates` / `pick` / `hosts_of` 全在
//! `carre_core::electric` 里，本文件只负责把参数翻译过去、把结果序列化。
//! 判据（系列相同、覆盖优先、最窄区间优先）属于业务规则，换一个入口（比如以后
//! 的批量导入）必须一模一样地跑一遍 —— 按 AGENTS §1 的分层标准，它就该在 core。

use serde::{Deserialize, Serialize};
use tauri::State;

use carre_core::electric::{guess_part, ElectricPart, Guess, PartKind};

use crate::error::{invalid, CmdResult};
use crate::state::AppState;

/// 一条电器件，序列化给界面。
///
/// 线径用 `mm² × 100` 的整数（跟 core 一致）：`75` = 0.75 mm²。
/// 换算和显示单位是前端的事，后端不传字符串形式的数值 —— 传字符串就一定有人
/// 拿它去比较大小。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartRow {
    pub code: String,
    pub name: String,
    /// 中文类别（护套 / 端子 / 防水栓 / 盲堵 / 其它）。
    pub kind: String,
    pub series: String,
    pub cavities: Option<u32>,
    pub gender: String,
    pub wire_lo: Option<u32>,
    pub wire_hi: Option<u32>,
    pub sealing: String,
    pub fits: Vec<String>,
    pub remark: String,
}

impl PartRow {
    fn of(part: &ElectricPart) -> Self {
        Self {
            code: part.code.clone(),
            name: part.name.clone(),
            kind: part.kind.as_str().to_string(),
            series: part.series.clone(),
            cavities: part.cavities,
            gender: part.gender.clone(),
            wire_lo: part.wire_lo,
            wire_hi: part.wire_hi,
            sealing: part.sealing.clone(),
            fits: part.fits.clone(),
            remark: part.remark.clone(),
        }
    }

    fn into_part(self) -> ElectricPart {
        ElectricPart {
            code: self.code.trim().to_string(),
            name: self.name.trim().to_string(),
            kind: PartKind::parse(&self.kind),
            series: self.series.trim().to_string(),
            cavities: self.cavities,
            gender: self.gender.trim().to_string(),
            wire_lo: self.wire_lo,
            wire_hi: self.wire_hi,
            sealing: self.sealing.trim().to_string(),
            fits: self.fits,
            remark: self.remark,
        }
    }
}

// ---------------------------------------------------------------------------
// 查询
// ---------------------------------------------------------------------------

/// 列表 / 搜索。`kind` 空串或 `None` = 不限类别。
pub fn list(state: &AppState, keyword: Option<&str>, kind: Option<&str>) -> CmdResult<Vec<PartRow>> {
    let library = state.electric();
    // 空串当「不限」，别当成「找其它」——前者是默认值，后者是用户真选了「其它」
    let want = kind
        .map(str::trim)
        .filter(|raw| !raw.is_empty())
        .map(PartKind::parse);
    let rows: Vec<PartRow> = library
        .search(keyword.unwrap_or(""))
        .into_iter()
        .filter(|part| want.is_none_or(|filter| part.kind == filter))
        .map(PartRow::of)
        .collect();
    Ok(rows)
}

/// 库里出现过的系列（下拉候选）。
pub fn series(state: &AppState) -> CmdResult<Vec<String>> {
    Ok(state.electric().series_list())
}

/// 给一个宿主件（护套）列能配的某一类件。**系列匹配 + 覆盖优先**都在 core 里。
pub fn mates(state: &AppState, code: &str, kind: &str) -> CmdResult<Vec<PartRow>> {
    let library = state.electric();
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
    let library = state.electric();
    let Some(host) = library.get(code) else {
        return Err(invalid(&format!("库里没有件号 {code}")));
    };
    let host = host.clone();
    Ok(library.pick(&host, PartKind::parse(kind), wire).map(PartRow::of))
}

/// 按件号猜字段（DJ 接插件规则）。
///
/// 纯查询：**不读库、不落盘**。所以件号还是新的（库里没有）也能先填出系列 / 孔数 /
/// 公母，人再补防水等级和适配覆盖。认不出就返回 `kind: null`，界面一个字都不改。
///
/// 规则在 `carre_core::electric::guess_part` 里，这里不重写一遍 —— 以后批量导入
/// 走的是同一个函数，两边猜出来的东西必须一样。
pub fn guess(code: &str) -> Guess {
    guess_part(code)
}

/// 反向：这个件能装进哪些护套。
pub fn hosts(state: &AppState, code: &str) -> CmdResult<Vec<PartRow>> {
    let library = state.electric();
    let Some(part) = library.get(code) else {
        return Err(invalid(&format!("库里没有件号 {code}")));
    };
    let part = part.clone();
    Ok(library.hosts_of(&part).into_iter().map(PartRow::of).collect())
}

// ---------------------------------------------------------------------------
// 写入
// ---------------------------------------------------------------------------

/// 新增或覆盖一条，落盘后刷新快照。
pub fn save(state: &AppState, row: PartRow) -> CmdResult<PartRow> {
    let part = row.into_part();
    if part.code.is_empty() {
        return Err(invalid("件号不能为空"));
    }
    // 护套必须有孔数：孔位定义的行数是它生成的，「没有孔数的护套」到后面
    // 根本开不出孔位表来。这里挡住，比让它带着空值流到后面强。
    if part.kind == PartKind::Sheath && part.cavities.unwrap_or(0) == 0 {
        return Err(invalid("护套必须填孔数（孔位定义按它生成，不能空）"));
    }
    if let (Some(lo), Some(hi)) = (part.wire_lo, part.wire_hi) {
        if lo > hi {
            return Err(invalid("线径下限不能大于上限"));
        }
    }
    let mut library = (*state.electric()).clone();
    library.upsert(part.clone());
    library.save()?;
    state.reload_electric();
    Ok(PartRow::of(&part))
}

/// 删一条。返回「原来有没有」。
///
/// 删的是库条目，不是用户文件 —— 不涉及 AGENTS §0 的回收站红线。
pub fn remove(state: &AppState, code: &str) -> CmdResult<bool> {
    let mut library = (*state.electric()).clone();
    let existed = library.remove(code);
    if existed {
        library.save()?;
        state.reload_electric();
    }
    Ok(existed)
}

// ---------------------------------------------------------------------------
// 命令壳
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn electric_list(
    state: State<'_, AppState>,
    keyword: Option<String>,
    kind: Option<String>,
) -> CmdResult<Vec<PartRow>> {
    list(&state, keyword.as_deref(), kind.as_deref())
}

#[tauri::command]
pub fn electric_series(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    series(&state)
}

#[tauri::command]
pub fn electric_mates(
    state: State<'_, AppState>,
    code: String,
    kind: String,
) -> CmdResult<Vec<PartRow>> {
    mates(&state, &code, &kind)
}

#[tauri::command]
pub fn electric_pick(
    state: State<'_, AppState>,
    code: String,
    kind: String,
    wire: Option<u32>,
) -> CmdResult<Option<PartRow>> {
    pick(&state, &code, &kind, wire)
}

#[tauri::command]
pub fn electric_hosts(state: State<'_, AppState>, code: String) -> CmdResult<Vec<PartRow>> {
    hosts(&state, &code)
}

#[tauri::command]
pub fn electric_guess(code: String) -> Guess {
    guess(&code)
}

#[tauri::command]
pub fn electric_save(state: State<'_, AppState>, part: PartRow) -> CmdResult<PartRow> {
    save(&state, part)
}

#[tauri::command]
pub fn electric_remove(state: State<'_, AppState>, code: String) -> CmdResult<bool> {
    remove(&state, &code)
}

#[cfg(test)]
#[path = "electric_tests.rs"]
mod tests;
