//! 校核文件：按「品种」保存的一张标准尺寸表（JSON），用来校核知识工程读回来的参数。
//!
//! 校核文件的模型在 `carre_core::check`，这一层只做「读文件 → 算组键 → 落盘 → 回读」。
//!
//! ```json
//! { "meta": { "standard", "part_name", "table_title", "default_unit", "notes" },
//!   "columns": [ { "key": "d", "label": "螺纹规格", "kind": "key", "unit": "mm" } ],
//!   "rows":    [ { "d": "6", "da": { "max": 10.0 }, "dk": { "min": 5.3, "max": 5.6 } } ] }
//! ```
//!
//! 存放：`carre/data/checks/<组键>.json`（**同一组共用一份**，和挂图共用一套图的思路一致），
//! 文件里再记一份 `品种代号`，方便列表显示。

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;

/// 校核文件的模型在 core 里（手工导入、预览与校核共用同一份结构）。
pub use carre_core::check::{CheckColumn, CheckFile, CheckMeta};

use carre_core::check::verdict::{describe, number_of, verdict_of};

/// 单参数的校核结论。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamVerdict {
    pub name: String,
    /// 校核文件里这一项的**参数名**（`label`，例如「螺纹规格 d」）：
    /// 界面上悬停「范围」时要靠它跟 CATIA 参数名对照。
    pub label: String,
    /// `ok` / `bad` / `unknown`
    pub status: String,
    /// 期望值说明（`8~10` / `≤3.5` / `5.3~5.6`）
    pub expected: String,
    pub actual: String,
}

/// 一次校核的整体结论。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    /// 有没有找到校核文件
    pub found: bool,
    /// 命中的规格行（找不到行时为空）
    pub row: String,
    pub standard: String,
    pub part_name: String,
    pub verified: Vec<ParamVerdict>,
    /// 没参与校核的参数名（校核表里没有这一项）
    pub skipped: Vec<String>,
    /// 这次用哪个参数去对规格行（空 = 没有可比的值）
    pub match_param: String,
    /// 匹配说明：`按参数 D = 6 匹配` / `按参数 D = 7 没找到规格行；表里有的规格：…`
    pub match_note: String,
}

/// `carre/data/checks/`
pub fn checks_dir() -> PathBuf {
    carre_core::paths::data_dir().join("checks")
}

fn safe_name(text: &str) -> String {
    text.chars()
        .map(|ch| {
            if ch.is_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

/// 一个编号对应的「品种代号」（去掉规格/性能/表面处理那几段）。
pub fn variety_of(code: &str) -> String {
    let code = carre_core::normalize_code(code);
    // 目录里的品种编号最长 6 位（含变更代号），先按目录命中，再退回前 4 位
    match carre_core::parser::extract_variety(
        code.trim_start_matches(|ch: char| ch.is_ascii_alphabetic()),
        None,
    ) {
        (Some(variety), _) if !variety.is_empty() => {
            let feature: String = code
                .chars()
                .take_while(|ch| ch.is_ascii_alphabetic())
                .collect();
            format!("{feature}{variety}")
        }
        _ => code.chars().take(4).collect(),
    }
}

/// 组键（同一组共用一份校核文件）；拿不到就用品种代号。
pub fn group_of(state: &crate::state::AppState, code: &str) -> String {
    let catalog = state.catalog();
    let key = catalog.group_key(&carre_core::normalize_code(code));
    if key.trim().is_empty() {
        variety_of(code)
    } else {
        key
    }
}

/// 校核文件的**存盘键**：同一页（组）共用一份。
///
/// 目录里的编号能查到组就用组键（`P243`）；查不到（完整规格号常常不在目录里，
/// `group_key` 会给个 `P0`）就退到**品种所在页**的组键；再不行才用品种代号。
/// 这样「同一页的编号共用一份校核表」才成立 —— 以前按品种存，同页另一个品种就看不见。
pub fn key_of(state: &crate::state::AppState, code: &str) -> String {
    let catalog = state.catalog();
    let usable = |key: &str| !key.trim().is_empty() && key.trim() != "P0";
    let direct = catalog.group_key(&carre_core::normalize_code(code));
    if usable(&direct) {
        return direct;
    }
    let variety = variety_of(code);
    let via_variety = catalog.group_key(&variety);
    if usable(&via_variety) {
        return via_variety;
    }
    variety
}

/// 校核文件的落点：**一律按 `key_of`**（和 `check_import` 同一个口径）。
///
/// 以前这里用 `group_of`，而 `check_import` 用 `key_of` 拼文件名 —— 两者不等时
/// （完整规格号查不到组、`group_key` 给 `P0`），`find_for` 生成的候选路径永远不存在，
/// 于是「明明导入了却说没有」。口径统一到 `key_of`，顺带把这条隐患钉掉。
fn file_for(state: &crate::state::AppState, code: &str) -> PathBuf {
    checks_dir().join(format!("{}.json", safe_name(&key_of(state, code))))
}

/// 读一份校核文件（解析失败就返回错误文本，界面上直接显示）。
fn read_file(path: &PathBuf) -> Result<CheckFile, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("读不到 {}：{e}", path.display()))?;
    // 记事本 / PowerShell 写出来的 JSON 常带 BOM，serde 会当成非法字符
    let text = text.trim_start_matches('\u{feff}');
    serde_json::from_str(text).map_err(|e| {
        format!(
            "{} 不是合法的校核 JSON：{e}\n（格式为 meta / columns / rows 的校核表）",
            path.display()
        )
    })
}

/// 某个编号该用的校核文件：**多试几个落点**。
///
/// 同一个品种里，完整编号和品种代号的 `group_key` 可能不一样（实测 `Q32005 → P0`、
/// `Q320 → P243`），只认「这个编号的组」会明明有文件也说没有。顺序：
/// ① 这个编号的组 → ② 品种代号所在的组 → ③ 直接按品种代号命名。
pub fn find_for(state: &crate::state::AppState, code: &str) -> Option<(PathBuf, CheckFile)> {
    let variety = variety_of(code);
    let mut candidates: Vec<PathBuf> =
        vec![checks_dir().join(format!("{}.json", safe_name(&key_of(state, code))))];
    let by_variety_group = file_for(state, &variety);
    if !candidates.contains(&by_variety_group) {
        candidates.push(by_variety_group);
    }
    let by_variety = checks_dir().join(format!("{}.json", safe_name(&variety)));
    if !candidates.contains(&by_variety) {
        candidates.push(by_variety);
    }
    for path in candidates {
        if path.is_file() {
            if let Ok(file) = read_file(&path) {
                return Some((path, file));
            }
        }
    }
    None
}

/// 列表里的一行。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckRow {
    pub file: String,
    pub variety: String,
    pub group: String,
    pub part_name: String,
    pub standard: String,
    pub columns: usize,
    pub rows: usize,
    pub ok: bool,
    pub error: String,
}

/// 命令：列出所有校核文件。
#[tauri::command]
pub fn check_list() -> Vec<CheckRow> {
    let dir = checks_dir();
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_string();
        match read_file(&path) {
            Ok(file) => out.push(CheckRow {
                file: name,
                variety: file.meta.variety.clone(),
                group: file.meta.group.clone(),
                part_name: file.meta.part_name.clone(),
                standard: file.meta.standard.clone(),
                columns: file.columns.len(),
                rows: file.rows.len(),
                ok: true,
                error: String::new(),
            }),
            Err(err) => out.push(CheckRow {
                file: name,
                variety: String::new(),
                group: String::new(),
                part_name: String::new(),
                standard: String::new(),
                columns: 0,
                rows: 0,
                ok: false,
                error: err,
            }),
        }
    }
    out.sort_by(|a, b| a.variety.cmp(&b.variety).then(a.file.cmp(&b.file)));
    out
}

/// 覆盖已有校核文件时，前端要在报错前缀里看到这个标记，才会弹「确认覆盖」。
pub const OVERWRITE_FLAG: &str = "NEED_OVERWRITE";

/// 覆盖前留几份旧文件（`checks/_history/`）。
const KEEP_HISTORY: usize = 5;

/// 校验一份校核表能不能用。
fn validate_check(file: &CheckFile) -> Result<(), String> {
    if file.columns.is_empty() {
        return Err("这份 JSON 里没有 columns（列定义），不能当校核表用".to_string());
    }
    if !file.columns.iter().any(|column| column.kind == "key") {
        return Err("columns 里没有 kind = \"key\" 的主键列（一般是螺纹规格 d）".to_string());
    }
    if file.rows.is_empty() {
        return Err("这份 JSON 里没有 rows（数据行），不能当校核表用".to_string());
    }
    Ok(())
}

fn row_of(path: &PathBuf, file: &CheckFile) -> CheckRow {
    CheckRow {
        file: path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_string(),
        variety: file.meta.variety.clone(),
        group: file.meta.group.clone(),
        part_name: file.meta.part_name.clone(),
        standard: file.meta.standard.clone(),
        columns: file.columns.len(),
        rows: file.rows.len(),
        ok: true,
        error: String::new(),
    }
}

/// 落盘一份校核表：**校验 → 补 meta → 留历史 → 原子写**。
///
/// `check_import` 只做「取参 → 调它」，规则只写一遍。
/// `overwrite == false` 且目标已存在时返回带 [`OVERWRITE_FLAG`] 的错误。
pub fn save_check_file(
    state: &crate::state::AppState,
    code: &str,
    mut file: CheckFile,
    overwrite: bool,
) -> Result<CheckRow, String> {
    validate_check(&file)?;
    file.meta.variety = variety_of(code);
    // 组键按 `key_of` 算（和落盘文件名一致）：同一页共用一份，元数据也写这一页的键
    file.meta.group = key_of(state, code);
    let target = file_for(state, code);
    if target.is_file() {
        if !overwrite {
            return Err(format!(
                "{OVERWRITE_FLAG}|{} 已经有校核文件了",
                file.meta.group
            ));
        }
        backup_existing(&target, &file.meta.group)?;
    }
    let text = serde_json::to_string_pretty(&file).map_err(|e| format!("序列化失败：{e}"))?;
    carre_core::catalog::write_atomic(&target, format!("{text}\n").as_bytes())?;
    Ok(row_of(&target, &file))
}

/// 覆盖前把旧文件复制到 `checks/_history/<组键>-<时间戳>.json`，只留最近 [`KEEP_HISTORY`] 份。
fn backup_existing(target: &PathBuf, group: &str) -> Result<(), String> {
    let dir = checks_dir().join("_history");
    std::fs::create_dir_all(&dir).map_err(|e| format!("建历史目录失败：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let name = format!("{}-{stamp}.json", safe_name(group));
    std::fs::copy(target, dir.join(name)).map_err(|e| format!("覆盖前备份旧校核文件失败：{e}"))?;
    prune_history(&dir, &safe_name(group), KEEP_HISTORY);
    Ok(())
}

/// 只留这个组最近 `keep` 份历史（文件名里带时间戳，字典序就是时间序）。
fn prune_history(dir: &std::path::Path, group: &str, keep: usize) {
    let prefix = format!("{group}-");
    let mut items: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.starts_with(&prefix) && name.ends_with(".json"))
                .unwrap_or(false)
        })
        .collect();
    if items.len() <= keep {
        return;
    }
    items.sort();
    let extra = items.len() - keep;
    for path in items.into_iter().take(extra) {
        let _ = std::fs::remove_file(path);
    }
}

/// 命令：导入一份校核文件（按这个编号的**组**存，整组共用）。
///
/// 会先校验 JSON 结构（`columns` 里至少要有一个 `kind: key`），再补上 `品种代号` / `组`。
/// 导入是用户明确点了「导入」才发生的，沿用旧行为直接覆盖（旧的会进 `_history`）。
#[tauri::command]
pub fn check_import(
    state: tauri::State<'_, crate::state::AppState>,
    code: String,
    path: String,
) -> Result<CheckRow, String> {
    let from = PathBuf::from(&path);
    if !from.is_file() {
        return Err(format!("文件不存在：{path}"));
    }
    let file = read_file(&from)?;
    save_check_file(state.inner(), &code, file, true)
}

/// 命令：删掉一份校核文件。
///
/// **进回收站，不真删**（红线 3）：挪到 `checks/.trash/<组键>-<时间戳>.json`，
/// 需要时手工挪回来即可。
#[tauri::command]
pub fn check_delete(file: String) -> Result<(), String> {
    let path = checks_dir().join(safe_name(&file.replace(".json", "")) + ".json");
    if !path.is_file() {
        return Err(format!("没有这份校核文件：{file}"));
    }
    let trash = checks_dir().join(".trash");
    std::fs::create_dir_all(&trash).map_err(|e| format!("建回收目录失败：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("checks");
    let target = trash.join(format!("{stem}-{stamp}.json"));
    std::fs::rename(&path, &target).map_err(|e| format!("挪进回收目录失败：{e}"))
}

/// 命令：拿一组参数去校核（参数名 → 实际值字符串）。
#[tauri::command]
pub fn check_verify(
    state: tauri::State<'_, crate::state::AppState>,
    code: String,
    params: BTreeMap<String, String>,
) -> CheckResult {
    verify(state.inner(), &code, params)
}

/// 校核本体（命令与集成测试共用；命令层只做一次 `State` 解包）。
pub fn verify(
    state: &crate::state::AppState,
    code: &str,
    params: BTreeMap<String, String>,
) -> CheckResult {
    let Some((_, file)) = find_for(state, code) else {
        return CheckResult {
            found: false,
            row: String::new(),
            standard: String::new(),
            part_name: String::new(),
            verified: Vec::new(),
            skipped: params.keys().cloned().collect(),
            match_param: String::new(),
            match_note: String::new(),
        };
    };

    let key_column = file
        .columns
        .iter()
        .find(|column| column.kind == "key")
        .cloned()
        .unwrap_or_default();
    // 「用哪个参数找规格行」按**编号**记（见 `checks_match`）；没指定就按 D/d/da 猜
    let designated = crate::commands::checks_match::designated(code);
    let outcome = file.match_row(&params, &designated);
    let matched = outcome.index.map(|index| &file.rows[index]);
    let match_note = match outcome.index {
        Some(index) if !outcome.param.is_empty() => {
            let head = if outcome.designated {
                "按指定参数"
            } else {
                "按参数"
            };
            let base = format!(
                "{head} {} = {} 匹配第 {} 行",
                outcome.param,
                outcome.value,
                index + 1
            );
            if outcome.note.is_empty() {
                base
            } else {
                // 「指定的参数没用上」这类提醒不能因为匹配成功就吞掉
                format!("{base}；{}", outcome.note)
            }
        }
        _ => outcome.note.clone(),
    };

    let mut verified = Vec::new();
    let mut skipped = Vec::new();
    for (name, raw) in &params {
        // 这几项是描述性的，不参与尺寸校核
        if matches!(name.as_str(), "零件编号" | "产品描述" | "Material" | "材料") {
            continue;
        }
        // 先按「非主键列」的 key 精确匹配（主键列 `d` 和参数 `D` 只差大小写，
        // 先到先得会把 D 当成主键列，结果永远是 unknown），再退回表头文字。
        let by_key = file
            .columns
            .iter()
            .filter(|column| column.kind != "key")
            .find(|column| column.key == *name || column.key.eq_ignore_ascii_case(name));
        let by_label = file
            .columns
            .iter()
            .filter(|column| column.kind != "key")
            .find(|column| column.label == *name);
        let Some(column) = by_key.or(by_label) else {
            skipped.push(name.clone());
            continue;
        };
        let Some(row) = matched else {
            verified.push(ParamVerdict {
                name: name.clone(),
                label: column.label.clone(),
                status: "unknown".to_string(),
                expected: "找不到对应规格行".to_string(),
                actual: raw.clone(),
            });
            continue;
        };
        let cell = row.get(&column.key);
        let expected = cell.map(describe).unwrap_or_else(|| "—".to_string());
        // 表里这一格没有可用的期望值（`—`）就别判「不符合」——那是误伤，标成 unknown
        let status = if expected == "—" {
            "unknown".to_string()
        } else {
            verdict_of(column, cell, number_of(raw), raw)
        };
        verified.push(ParamVerdict {
            name: name.clone(),
            label: column.label.clone(),
            status,
            expected: cell.map(describe).unwrap_or_else(|| "—".to_string()),
            actual: raw.clone(),
        });
    }

    CheckResult {
        found: true,
        row: matched
            .and_then(|row| row.get(&key_column.key))
            .map(describe)
            .unwrap_or_default(),
        standard: file.meta.standard.clone(),
        part_name: file.meta.part_name.clone(),
        verified,
        skipped,
        match_param: outcome.param,
        match_note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> CheckFile {
        let text = r#"{
          "meta": {"standard": "GB/T 5782-2016", "part_name": "六角头螺栓"},
          "columns": [
            {"key": "d", "label": "螺纹规格", "kind": "key", "unit": "mm"},
            {"key": "D", "label": "D", "kind": "value", "unit": "mm"},
            {"key": "da", "label": "da", "kind": "range", "unit": "mm"},
            {"key": "s", "label": "s", "kind": "range", "unit": "mm"},
            {"key": "材料", "label": "材料", "kind": "text", "unit": ""}
          ],
          "rows": [
            {"d": "6", "D": {"value": 6.0}, "da": {"max": 6.9}, "s": {"min": 9.64, "max": 10.0}, "材料": {"text": "钢"}},
            {"d": "8", "D": {"value": 8.0}, "da": {"max": 8.9}, "s": {"min": 12.57, "max": 13.0}, "材料": {"text": "钢"}}
          ]
        }"#;
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn variety_drops_spec_suffix() {
        assert_eq!(variety_of("Q1201016TF61"), "Q120");
        assert_eq!(variety_of("Q32005"), "Q320");
    }

    /// 落盘路径必须和 `find_for` 的**第一候选**一致（这条以前是断的：
    /// `file_for` 用 `group_of`、`check_import` 用 `key_of`，导入完查不到）。
    #[test]
    fn file_for_matches_the_key_used_by_save() {
        let state = crate::test_support::state();
        for code in ["Q32005", "Q320", "Q1201016TF61"] {
            let expected = checks_dir().join(format!("{}.json", safe_name(&key_of(&state, code))));
            assert_eq!(file_for(&state, code), expected, "{code}");
        }
    }

    #[test]
    fn save_check_file_writes_by_key_and_keeps_five_history_copies() {
        let state = crate::test_support::state();
        // 用一个 fixture 里不会出现的编号，避免和其它用例抢同一个文件
        let code = "Q77701";
        let history = checks_dir().join("_history");
        let _ = std::fs::remove_dir_all(&history);
        let _ = std::fs::remove_file(file_for(&state, code));

        let row = save_check_file(&state, code, sample(), false).unwrap();
        assert_eq!(row.group, key_of(&state, code));
        assert_eq!(
            row.file,
            format!("{}.json", safe_name(&key_of(&state, code)))
        );
        assert!(file_for(&state, code).is_file());
        assert!(row.rows > 0 && row.ok);

        // 已存在 + 不许覆盖：报错带标记，且文件内容没被改
        let err = save_check_file(&state, code, sample(), false).unwrap_err();
        assert!(err.starts_with(OVERWRITE_FLAG), "{err}");
        assert!(!history.is_dir(), "拒绝覆盖时不该留下历史");

        for _ in 0..7 {
            save_check_file(&state, code, sample(), true).unwrap();
        }
        let kept = std::fs::read_dir(&history).unwrap().flatten().count();
        assert_eq!(kept, KEEP_HISTORY, "历史只留最近 {KEEP_HISTORY} 份");

        // 收尾：把这条用例造出来的东西清掉，别影响别的用例数文件
        let _ = std::fs::remove_file(file_for(&state, code));
        let _ = std::fs::remove_dir_all(&history);
    }

    #[test]
    fn designated_match_param_decides_which_row_is_used() {
        let state = crate::test_support::state();
        let code = "Q77801";
        let _ = std::fs::remove_file(file_for(&state, code));
        save_check_file(&state, code, sample(), true).unwrap();

        let mut params = BTreeMap::new();
        params.insert("D".to_string(), "6".to_string());
        params.insert("规格".to_string(), "8".to_string());

        // 没指定：按 D 猜 → 第 1 行（d=6）
        let guessed = verify(&state, code, params.clone());
        assert_eq!(guessed.row, "6");
        assert_eq!(guessed.match_param, "D");
        assert!(guessed.match_note.contains("D"), "{}", guessed.match_note);

        // 指定「规格」→ 第 2 行（d=8），说明里要写明用的哪个参数
        crate::commands::checks_match::set_designated(code, "规格").unwrap();
        let pinned = verify(&state, code, params);
        assert_eq!(pinned.row, "8");
        assert_eq!(pinned.match_param, "规格");
        assert!(pinned.match_note.contains("规格"), "{}", pinned.match_note);

        // 指定了一个没读回来的参数：退回猜，但说明里要说清楚
        crate::commands::checks_match::set_designated(code, "不存在的").unwrap();
        let fallback = verify(
            &state,
            code,
            BTreeMap::from([("D".to_string(), "6".to_string())]),
        );
        assert_eq!(fallback.row, "6");
        assert!(
            fallback.match_note.contains("指定的匹配参数"),
            "{}",
            fallback.match_note
        );

        let _ = crate::commands::checks_match::set_designated(code, "");
        let _ = std::fs::remove_file(file_for(&state, code));
    }

    #[test]
    fn rejects_a_table_without_key_column() {
        let state = crate::test_support::state();
        let only_text = CheckFile {
            columns: vec![CheckColumn {
                key: "s".to_string(),
                label: "s".to_string(),
                kind: "text".to_string(),
                unit: String::new(),
            }],
            rows: vec![BTreeMap::new()],
            ..CheckFile::default()
        };
        let err = save_check_file(&state, "Q77702", only_text, true).unwrap_err();
        assert!(err.contains("主键列"), "{err}");
    }
}

/// 资料进度里「校核文件总览」的一行：按**品种**聚合。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckOverview {
    pub variety: String,
    pub group: String,
    /// 品种名（取该品种第一条目录条目的名称）
    pub name: String,
    /// 这个品种下有多少个目录编号
    pub codes: usize,
    pub has_file: bool,
    /// 已有文件名（没有则空）
    pub file: String,
}

/// 命令：按品种列出「有没有校核文件」，缺的可以在这里直接导入。
#[tauri::command]
pub fn check_overview(state: tauri::State<'_, crate::state::AppState>) -> Vec<CheckOverview> {
    let catalog = state.catalog();
    // **按组（= 一页）聚合**：校核文件是「同一页共用一份」，所以列表也按组出一行，
    // 否则同页的十几个品种会各自显示「缺」，导入一次却全都变成「有」，看着很奇怪。
    let mut map: BTreeMap<String, CheckOverview> = BTreeMap::new();
    for entry in catalog.search("", None) {
        let code = entry.code.clone();
        let variety = variety_of(&code);
        let group = key_of(state.inner(), &code);
        let row = map.entry(group.clone()).or_insert_with(|| CheckOverview {
            variety: variety.clone(),
            group: group.clone(),
            name: entry.name.clone(),
            codes: 0,
            has_file: false,
            file: String::new(),
        });
        row.codes += 1;
    }
    // 目录只列一次：总览有几百个品种，逐个 `is_file()` 在 Android 共享存储上
    // 就是几百次 FUSE stat，打开页面会明显卡一下。
    let files: HashSet<String> = std::fs::read_dir(checks_dir())
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.file_type().map(|t| t.is_file()).unwrap_or(false))
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| name.ends_with(".json"))
                .collect()
        })
        .unwrap_or_default();
    for row in map.values_mut() {
        // 和 `find_for` 同一个口径：组文件 → 品种文件（哪个在就算有）
        let group_file = format!("{}.json", safe_name(&row.group));
        let variety_file = format!("{}.json", safe_name(&row.variety));
        if let Some(name) = [group_file, variety_file]
            .into_iter()
            .find(|name| files.contains(name))
        {
            row.has_file = true;
            row.file = name;
        }
    }
    map.into_values().collect()
}
#[cfg(test)]
mod find_tests {
    use super::*;

    #[test]
    fn candidate_names_are_derived_from_variety() {
        // `Q32005` 的品种代号是 `Q320`：用它当文件名，同品种的编号就能共用一份
        assert_eq!(variety_of("Q32005"), "Q320");
        assert_eq!(safe_name(&variety_of("Q32005")), "Q320");
        // 文件名带下划线/横线的也能安全落盘
        assert_eq!(safe_name("Q320/05"), "Q320_05");
    }
}
/// 读一份校核文件（给目录页的「校核文件」预览用）；没有就返回 `null`。
#[tauri::command]
pub fn check_read(
    state: tauri::State<'_, crate::state::AppState>,
    code: String,
) -> Option<serde_json::Value> {
    let (path, file) = find_for(&state, &code)?;
    let mut value = serde_json::to_value(file).ok()?;
    if let Some(map) = value.as_object_mut() {
        map.insert(
            "file".to_string(),
            Value::String(
                path.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("")
                    .to_string(),
            ),
        );
    }
    Some(value)
}
