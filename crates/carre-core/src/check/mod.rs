//! 校核文件的**模型与解析**（纯逻辑，不碰文件、不碰界面）。
//!
//! 一份校核文件 = 一张标准尺寸表：`meta` + `columns` + `rows`，行代表规格。
//! 格式约束来自多模态识别用的 prompt（本目录下的 `check_prompt.md`）。
//!
//! 这里做两件事：
//!
//! 1. [`parse_model_output`]：把模型写回来的文本变成 [`CheckFile`]。模型不会老老实实
//!    只吐 JSON —— 围栏、BOM、前后解释、尾逗号都出现过，所以先**截取**再**容错**再
//!    **结构校验**，把「能救的救回来，救不了的报清楚」。
//! 2. 结构校验的**唯一口径**：主键列唯一、`kind` 白名单、键名规范化、主键去重、
//!    `min > max` 纠正。命令层与测试都走这一份，不许各写一套。
//!
//! 读写文件、算组键、落盘都不在这里（那些需要 `paths` 与 `AppState`，属于命令层）。
//!
//! 子模块：
//! * [`matching`]：**拿参数找规格行**（指定 / 猜 / 数值与文本两种口径）——
//!   放在子模块里是因为它和「解析模型输出」是两件事，而且以后只会更长。

mod matching;

pub mod verdict;

pub use matching::{MatchOutcome, MATCH_GUESS};

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// 给模型看的 prompt。改内容必须同时改 [`CHECK_PROMPT_VERSION`]。
pub const CHECK_PROMPT: &str = include_str!("check_prompt.md");

/// prompt 版本号，随每次修改递增；会写进 `meta.识别.prompt版本`，便于回溯。
pub const CHECK_PROMPT_VERSION: &str = "2026-11-08.1";

/// `kind` 的白名单。
pub const KINDS: [&str; 4] = ["key", "value", "range", "text"];

/// 一次解析最多报这么多条告警（长图切片多，异常可能成百上千，界面上显示不完）。
const MAX_WARNINGS: usize = 40;

/// 一张校核表。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheckFile {
    #[serde(default)]
    pub meta: CheckMeta,
    #[serde(default)]
    pub columns: Vec<CheckColumn>,
    #[serde(default)]
    pub rows: Vec<BTreeMap<String, Value>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheckMeta {
    #[serde(default)]
    pub standard: String,
    #[serde(default)]
    pub part_name: String,
    #[serde(default)]
    pub table_title: String,
    #[serde(default)]
    pub default_unit: String,
    #[serde(default)]
    pub notes: String,
    /// 这份表属于哪个品种（`Q320` 这种）。
    #[serde(default, rename = "品种代号")]
    pub variety: String,
    /// 属于哪个组（同一组共用一份）。
    #[serde(default, rename = "组")]
    pub group: String,
    /// AI 识别留痕：模型 / prompt 版本 / 时间 / 图片数。手写或导入的文件没有这一段。
    #[serde(default, rename = "识别", skip_serializing_if = "Option::is_none")]
    pub ai: Option<AiTrace>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiTrace {
    #[serde(default)]
    pub model: String,
    #[serde(default, rename = "prompt版本")]
    pub prompt_version: String,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub images: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheckColumn {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub label: String,
    /// `key` / `value` / `range` / `text`
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub unit: String,
}

/// 解析结果：文件本体 + 给人看的告警（不算失败，但要在预览里标出来）。
#[derive(Debug, Clone, Default)]
pub struct ParsedCheck {
    pub file: CheckFile,
    pub warnings: Vec<String>,
}

impl CheckFile {
    /// 主键列（`kind == "key"`）。
    pub fn key_column(&self) -> Option<&CheckColumn> {
        self.columns.iter().find(|column| column.kind == "key")
    }
}

/// 把模型输出解析成一份校核表。
///
/// 失败只有四种：没有内容、找不到 JSON、JSON 不合法、结构不能当校核表用。
/// 其余问题（键名不规范、某行缺主键、`min > max`…）都**修好并记告警** ——
/// 识别一次要花钱和时间，不能因为一个格子写歪就整份丢掉。
pub fn parse_model_output(raw: &str) -> Result<ParsedCheck, String> {
    let text = raw.trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Err("模型没有返回内容".to_string());
    }
    let slice = extract_json(text).ok_or_else(|| {
        format!("在模型输出里找不到 JSON 对象。开头是：{}", brief(text))
    })?;

    let file = match serde_json::from_str::<CheckFile>(slice) {
        Ok(file) => file,
        Err(first) => {
            // 尾逗号是最常见的语法错：清一次再试，别急着让用户重来
            let cleaned = strip_trailing_commas(slice);
            if cleaned == slice {
                return Err(format!("模型输出的 JSON 不合法：{first}"));
            }
            serde_json::from_str::<CheckFile>(&cleaned)
                .map_err(|second| format!("模型输出的 JSON 不合法：{second}"))?
        }
    };

    normalize(file)
}

/// 取前 120 个字符用于报错（不要整段贴进界面）。
fn brief(text: &str) -> String {
    let head: String = text.chars().take(120).collect();
    if text.chars().count() > 120 {
        format!("{head}…")
    } else {
        head
    }
}

/// 从一段文本里截出 JSON：优先取围栏内的内容，没有围栏就取第一个 `{` 到最后一个 `}`。
fn extract_json(text: &str) -> Option<&str> {
    let fence = text
        .find("```json")
        .map(|i| (i, 7))
        .or_else(|| text.find("```JSON").map(|i| (i, 7)))
        .or_else(|| text.find("```").map(|i| (i, 3)));

    if let Some((start, skip)) = fence {
        let after = &text[start + skip..];
        let body_start = after.find('\n').map(|i| i + 1).unwrap_or(0);
        let body = &after[body_start..];
        // 结尾的 ``` 之前就是正文；没有结尾围栏（被截断）就退回「首尾花括号」
        if let Some(end) = body.find("```") {
            let inner = body[..end].trim();
            if inner.starts_with('{') && inner.ends_with('}') {
                return Some(inner);
            }
        }
    }

    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end <= start {
        return None;
    }
    Some(&text[start..=end])
}

/// 去掉 `}` / `]` 前的尾逗号（字符串里的逗号不动）。
fn strip_trailing_commas(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut in_string = false;
    let mut escaped = false;
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
        } else if ch == '"' {
            in_string = true;
            out.push(ch);
        } else if ch == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let closing = matches!(chars.get(j), Some('}') | Some(']'));
            if !closing {
                out.push(ch);
            }
        } else {
            out.push(ch);
        }
        i += 1;
    }
    out
}

/// 列键规范化：小写英文 + 下划线，首字符不能是数字。
fn sanitize_key(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() || lower == '_' {
            out.push(lower);
        } else {
            out.push('_');
        }
    }
    while out.contains("__") {
        out = out.replace("__", "_");
    }
    let out = out.trim_matches('_').to_string();
    if out.is_empty() {
        return String::new();
    }
    // 首字符是数字时加 `c_` 前缀（`3d` → `c_3d`）
    if out.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        format!("c_{out}")
    } else {
        out
    }
}

fn as_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        // 模型常把数值写成字符串（"5.30"）
        Value::String(text) => text.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// 单元格里能当「规格」用的文本（主键去重、行识别都靠它）。
fn cell_text(value: &Value) -> Option<String> {
    let text = match value {
        Value::String(text) => text.trim().to_string(),
        Value::Number(number) => number.to_string(),
        Value::Object(object) => {
            let inner = object
                .get("text")
                .and_then(Value::as_str)
                .map(|t| t.to_string())
                .or_else(|| object.get("value").map(|v| v.to_string()))
                .unwrap_or_default();
            inner.trim().to_string()
        }
        _ => String::new(),
    };
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn is_blank(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        Value::Object(object) => object.values().all(is_blank),
        _ => false,
    }
}

fn push_warning(warnings: &mut Vec<String>, text: String) {
    if warnings.len() < MAX_WARNINGS {
        warnings.push(text);
    }
}

/// 结构校验 + 容错。见 [`parse_model_output`] 的说明。
fn normalize(mut file: CheckFile) -> Result<ParsedCheck, String> {
    let mut warnings = Vec::new();

    if file.columns.is_empty() {
        return Err("这份 JSON 里没有 columns（列定义），不能当校核表用".to_string());
    }

    let renames = fix_columns(&mut file.columns, &mut warnings);
    let key_name = pick_key_column(&mut file.columns, &mut warnings)?;

    if file.rows.is_empty() {
        return Err("rows 是空的，没识别出任何规格行".to_string());
    }

    // 键名改过之后，行里的旧键要换成新键（主键列也可能被改名）
    remap_row_keys(&mut file.rows, &renames);

    let rows = std::mem::take(&mut file.rows);
    file.rows = clean_rows(rows, &file.columns, &key_name, &mut warnings)?;

    Ok(ParsedCheck {
        file,
        warnings,
    })
}

/// 列定义规整：`kind` 白名单 + 键名规范化 + 补 label。
///
/// 返回**改名表**（旧键 → 新键），行里的旧键靠它跟着换。
fn fix_columns(columns: &mut [CheckColumn], warnings: &mut Vec<String>) -> BTreeMap<String, String> {
    // 键名改了以后行里的键也要跟着改，否则整行都找不到主键（这里记下改名表）
    let mut renames: BTreeMap<String, String> = BTreeMap::new();
    for (index, column) in columns.iter_mut().enumerate() {
        let kind = column.kind.trim().to_ascii_lowercase();
        if kind.is_empty() {
            push_warning(
                warnings,
                format!("第 {} 列没写 kind，已按 text 处理", index + 1),
            );
            column.kind = "text".to_string();
        } else if !KINDS.contains(&kind.as_str()) {
            push_warning(
                warnings,
                format!(
                    "第 {} 列的 kind「{}」不认识，已按 text 处理",
                    index + 1,
                    column.kind
                ),
            );
            column.kind = "text".to_string();
        } else {
            column.kind = kind;
        }

        let sane = sanitize_key(&column.key);
        if sane.is_empty() {
            let fallback = format!("col_{}", index + 1);
            push_warning(
                warnings,
                format!("第 {} 列没有可用的键名，已命名为 {fallback}", index + 1),
            );
            column.key = fallback;
        } else if sane != column.key {
            push_warning(
                warnings,
                format!("列键「{}」不合规，已改成「{sane}」", column.key),
            );
            renames.insert(column.key.clone(), sane.clone());
            column.key = sane;
        }
        if column.label.trim().is_empty() {
            column.label = column.key.clone();
        }
    }

    renames
}

/// 挑主键列：**必须恰好一列** `kind == "key"`；多的降级成 text 并告警。
fn pick_key_column(columns: &mut [CheckColumn], warnings: &mut Vec<String>) -> Result<String, String> {
    // ---- 键名必须唯一（重复会让行数据串在一起，救不了） ----
    let mut seen_keys: BTreeMap<String, usize> = BTreeMap::new();
    for (index, column) in columns.iter().enumerate() {
        if let Some(prev) = seen_keys.insert(column.key.clone(), index) {
            return Err(format!(
                "有两列都叫 `{}`（第 {} 列与第 {} 列），行数据会串，请重新识别",
                column.key,
                prev + 1,
                index + 1
            ));
        }
    }

    let key_indexes: Vec<usize> = columns
        .iter()
        .enumerate()
        .filter(|(_, column)| column.kind == "key")
        .map(|(index, _)| index)
        .collect();
    let Some(&first_key) = key_indexes.first() else {
        return Err(
            "columns 里没有 kind = \"key\" 的主键列（一般是螺纹规格 d）".to_string(),
        );
    };
    if key_indexes.len() > 1 {
        let extra: Vec<String> = key_indexes[1..]
            .iter()
            .map(|index| columns[*index].key.clone())
            .collect();
        push_warning(
            warnings,
            format!(
                "有 {} 个主键列，只把 `{}` 当主键，其余按 text 处理：{}",
                key_indexes.len(),
                columns[first_key].key,
                extra.join("、")
            ),
        );
        for index in &key_indexes[1..] {
            columns[*index].kind = "text".to_string();
        }
    }
    Ok(columns[first_key].key.clone())
}

/// 行按改名表换键（只在列键被规范化过时才需要）。
fn remap_row_keys(rows: &mut [BTreeMap<String, Value>], renames: &BTreeMap<String, String>) {
    if renames.is_empty() {
        return;
    }
    for row in rows.iter_mut() {
        for (old, new) in renames {
            if let Some(value) = row.remove(old) {
                row.insert(new.clone(), value);
            }
        }
    }
}

/// 行清洗：主键补齐 / 去重 / 全空行丢弃 / 数值规整。全丢光算失败。
fn clean_rows(
    rows: Vec<BTreeMap<String, Value>>,
    columns: &[CheckColumn],
    key_name: &str,
    warnings: &mut Vec<String>,
) -> Result<Vec<BTreeMap<String, Value>>, String> {
    let declared: BTreeSet<String> = columns.iter().map(|c| c.key.clone()).collect();
    let kinds: BTreeMap<String, String> = columns
        .iter()
        .map(|c| (c.key.clone(), c.kind.clone()))
        .collect();
    let mut unknown_reported = false;
    let mut seen_rows: BTreeMap<String, usize> = BTreeMap::new();
    let mut kept: Vec<BTreeMap<String, Value>> = Vec::with_capacity(rows.len());

    for (index, mut row) in rows.into_iter().enumerate() {
        let line = index + 1;

        let Some(key_text) = row.get(key_name).and_then(cell_text) else {
            push_warning(
                warnings,
                format!("第 {line} 行没有主键（{key_name}），已跳过"),
            );
            continue;
        };
        if let Some(prev) = seen_rows.get(&key_text) {
            push_warning(
                warnings,
                format!("第 {line} 行主键 `{key_text}` 与第 {prev} 行重复，已跳过"),
            );
            continue;
        }

        // 主键统一成字符串：`6` 和 `"6"` 在 JSON 里是两种值，后面按文本比对更省事
        row.insert(key_name.to_string(), Value::String(key_text.clone()));

        // 除主键外全是空 → 空壳行，丢掉
        let other_blank = row
            .iter()
            .filter(|(key, _)| key.as_str() != key_name)
            .all(|(_, value)| is_blank(value));
        if other_blank {
            push_warning(
                warnings,
                format!("第 {line} 行（`{key_text}`）除了主键全是空的，已跳过"),
            );
            continue;
        }

        for (key, value) in row.iter_mut() {
            if key == key_name {
                continue;
            }
            if !declared.contains(key) {
                if !unknown_reported {
                    unknown_reported = true;
                    push_warning(
                        warnings,
                        format!("行里出现了 columns 没声明的键：`{key}`（已保留，校核时不会用）"),
                    );
                }
                continue;
            }
            match kinds.get(key).map(String::as_str) {
                Some("value") => {
                    if let Some(number) = as_number(value) {
                        *value = json!({ "value": number });
                    }
                }
                Some("range") => coerce_range(value, line, key, warnings),
                _ => {}
            }
        }

        seen_rows.insert(key_text, line);
        kept.push(row);
    }

    if kept.is_empty() {
        return Err("所有行都缺主键或为空，没有可用数据。请检查图片是否清晰、表格方向是否识别正确".to_string());
    }
    Ok(kept)
}

/// `range` 列的单元格规整：字符串数字、裸数值、`min > max` 都在这儿处理。
fn coerce_range(value: &mut Value, line: usize, key: &str, warnings: &mut Vec<String>) {
    // 裸数值 / 数字字符串 → 单值区间
    if let Some(number) = as_number(value) {
        *value = json!({ "value": number });
        return;
    }
    let Value::Object(object) = value else {
        return;
    };

    let mut min = object.get("min").and_then(as_number);
    let mut max = object.get("max").and_then(as_number);
    let single = object.get("value").and_then(as_number);
    let text = object.get("text").and_then(Value::as_str).map(|t| t.to_string());

    if let (Some(low), Some(high)) = (min, max) {
        if low > high {
            push_warning(
                warnings,
                format!("第 {line} 行 `{key}` 的下限大于上限（{low} > {high}），已按大小交换"),
            );
            min = Some(high);
            max = Some(low);
        }
    }

    let mut next = serde_json::Map::new();
    if let Some(min) = min {
        next.insert("min".to_string(), json!(min));
    }
    if let Some(max) = max {
        next.insert("max".to_string(), json!(max));
    }
    if let Some(single) = single {
        next.insert("value".to_string(), json!(single));
    }
    if let Some(text) = text {
        next.insert("text".to_string(), Value::String(text));
    }
    *value = Value::Object(next);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "meta": {"standard": "GB/T 5782-2016", "part_name": "六角头螺栓", "default_unit": "mm"},
      "columns": [
        {"key": "d", "label": "螺纹规格", "kind": "key", "unit": "mm"},
        {"key": "da", "label": "da", "kind": "range", "unit": "mm"},
        {"key": "s", "label": "s", "kind": "value", "unit": "mm"}
      ],
      "rows": [
        {"d": "6", "da": {"max": 6.9}, "s": {"value": 10}},
        {"d": "8", "da": {"min": 8.0, "max": 8.9}, "s": {"value": 13}}
      ]
    }"#;

    #[test]
    fn prompt_is_trimmed_and_versioned() {
        // 这份 prompt 是给模型看的：不能夹带给程序员的建议
        assert!(!CHECK_PROMPT.contains("给 Rust 端的解析建议"));
        assert!(!CHECK_PROMPT.contains("可以直接复制"));
        // 关键约束必须都在，防止有人只改一边的 prompt
        for needle in ["kind", "转置", "null", "columns", "rows"] {
            assert!(CHECK_PROMPT.contains(needle), "prompt 缺少关键约束：{needle}");
        }
        assert!(!CHECK_PROMPT_VERSION.trim().is_empty());
    }

    #[test]
    fn parses_clean_json() {
        let parsed = parse_model_output(SAMPLE).unwrap();
        assert_eq!(parsed.file.columns.len(), 3);
        assert_eq!(parsed.file.rows.len(), 2);
        assert_eq!(parsed.file.key_column().unwrap().key, "d");
        assert_eq!(parsed.file.meta.part_name, "六角头螺栓");
        assert!(parsed.warnings.is_empty(), "干净输入不该有告警：{:?}", parsed.warnings);
    }

    #[test]
    fn strips_fence_and_chatter() {
        let raw = format!("好的，识别结果如下：\n```json\n{SAMPLE}\n```\n以上。");
        let parsed = parse_model_output(&raw).unwrap();
        assert_eq!(parsed.file.rows.len(), 2);
    }

    #[test]
    fn survives_bom_and_surrounding_text() {
        let raw = format!("\u{feff}  结果：\n{SAMPLE}\n（完）");
        assert_eq!(parse_model_output(&raw).unwrap().file.rows.len(), 2);
    }

    #[test]
    fn repairs_trailing_commas() {
        let raw = r#"{"meta":{},"columns":[{"key":"d","kind":"key"},],
            "rows":[{"d":"6","s":{"value":10}},]}"#;
        let parsed = parse_model_output(raw).unwrap();
        assert_eq!(parsed.file.rows.len(), 1);
    }

    #[test]
    fn rejects_empty_and_non_json_output() {
        assert!(parse_model_output("   ").is_err());
        assert!(parse_model_output("抱歉，我看不清这张图").is_err());
        assert!(parse_model_output("{ 半截").is_err());
    }

    #[test]
    fn rejects_missing_key_column() {
        let raw = r#"{"columns":[{"key":"d","kind":"value"}],"rows":[{"d":"6"}]}"#;
        let err = parse_model_output(raw).unwrap_err();
        assert!(err.contains("主键"), "错误要说清缺什么：{err}");
    }

    #[test]
    fn rejects_duplicate_column_keys() {
        let raw = r#"{"columns":[{"key":"d","kind":"key"},{"key":"d","kind":"value"}],
                      "rows":[{"d":"6"}]}"#;
        let err = parse_model_output(raw).unwrap_err();
        assert!(err.contains("两列"), "{err}");
    }

    #[test]
    fn rejects_empty_rows() {
        let raw = r#"{"columns":[{"key":"d","kind":"key"}],"rows":[]}"#;
        assert!(parse_model_output(raw).unwrap_err().contains("rows"));
    }

    #[test]
    fn sanitizes_column_keys_and_kinds() {
        // 列键里的中文/空格/数字开头都会被改写，行里的同名键跟着改（否则整行找不到主键）
        let raw = r#"{"columns":[
            {"key":"螺纹规格 D","label":"螺纹规格","kind":"KEY"},
            {"key":"3d","label":"3d","kind":"尺寸"}
          ],"rows":[{"螺纹规格 D":"6","3d":"5"}]}"#;
        let parsed = parse_model_output(raw).unwrap();
        assert_eq!(parsed.file.columns[0].key, "d");
        assert_eq!(parsed.file.columns[0].kind, "key");
        assert_eq!(parsed.file.columns[1].key, "c_3d");
        // 不认识的 kind 降级成 text，并留告警
        assert_eq!(parsed.file.columns[1].kind, "text");
        assert!(parsed.warnings.iter().any(|w| w.contains("不合规")));
        assert!(parsed.warnings.iter().any(|w| w.contains("不认识")));
        // 改名之后这一行仍然认得出来
        assert_eq!(parsed.file.rows.len(), 1);
        assert_eq!(parsed.file.rows[0]["d"], json!("6"));
        assert_eq!(parsed.file.rows[0]["c_3d"], json!("5"));
    }

    #[test]
    fn extra_key_columns_are_demoted() {
        let raw = r#"{"columns":[
            {"key":"d","kind":"key"},{"key":"e","kind":"key"}
          ],"rows":[{"d":"6","e":{"text":"x"}}]}"#;
        let parsed = parse_model_output(raw).unwrap();
        assert_eq!(parsed.file.columns[1].kind, "text");
        assert!(parsed.warnings.iter().any(|w| w.contains("主键列")));
    }

    #[test]
    fn drops_rows_without_key_and_duplicate_specs() {
        let raw = r#"{"columns":[{"key":"d","kind":"key"},{"key":"s","kind":"value"}],
          "rows":[
            {"s":{"value":1}},
            {"d":"6","s":{"value":10}},
            {"d":"6","s":{"value":11}},
            {"d":"8","s":{"value":13}}
          ]}"#;
        let parsed = parse_model_output(raw).unwrap();
        assert_eq!(parsed.file.rows.len(), 2);
        assert!(parsed.warnings.iter().any(|w| w.contains("没有主键")));
        assert!(parsed.warnings.iter().any(|w| w.contains("重复")));
    }

    #[test]
    fn drops_shell_rows() {
        let raw = r#"{"columns":[{"key":"d","kind":"key"},{"key":"s","kind":"value"}],
          "rows":[{"d":"6","s":null},{"d":"8","s":{"value":13}}]}"#;
        let parsed = parse_model_output(raw).unwrap();
        assert_eq!(parsed.file.rows.len(), 1);
        assert!(parsed.warnings.iter().any(|w| w.contains("全是空")));
    }

    #[test]
    fn coerces_string_numbers_and_bare_values() {
        let raw = r#"{"columns":[
            {"key":"d","kind":"key"},
            {"key":"a","kind":"value"},{"key":"b","kind":"range"}
          ],"rows":[{"d":"6","a":"1.10","b":5}]}"#;
        let parsed = parse_model_output(raw).unwrap();
        let row = &parsed.file.rows[0];
        assert_eq!(row["a"], json!({"value": 1.1}));
        assert_eq!(row["b"], json!({"value": 5.0}));
    }

    #[test]
    fn swaps_inverted_range() {
        let raw = r#"{"columns":[{"key":"d","kind":"key"},{"key":"s","kind":"range"}],
          "rows":[{"d":"6","s":{"min":13.0,"max":9.64}}]}"#;
        let parsed = parse_model_output(raw).unwrap();
        let cell = &parsed.file.rows[0]["s"];
        assert_eq!(cell["min"], json!(9.64));
        assert_eq!(cell["max"], json!(13.0));
        assert!(parsed.warnings.iter().any(|w| w.contains("交换")));
    }

    #[test]
    fn key_value_becomes_string() {
        let raw = r#"{"columns":[{"key":"d","kind":"key"},{"key":"s","kind":"value"}],
          "rows":[{"d":6,"s":{"value":10}}]}"#;
        let parsed = parse_model_output(raw).unwrap();
        assert_eq!(parsed.file.rows[0]["d"], json!("6"));
    }

    #[test]
    fn unknown_row_keys_are_reported_once() {
        let raw = r#"{"columns":[{"key":"d","kind":"key"},{"key":"s","kind":"value"}],
          "rows":[{"d":"6","s":{"value":10},"x":1},{"d":"8","s":{"value":13},"x":2}]}"#;
        let parsed = parse_model_output(raw).unwrap();
        assert_eq!(
            parsed.warnings.iter().filter(|w| w.contains("没声明的键")).count(),
            1
        );
    }

    #[test]
    fn warning_list_is_capped() {
        // 60 行都写反了上下限 → 60 条告警，但只留 MAX_WARNINGS 条（界面显示不完）
        let rows: Vec<String> = (0..60)
            .map(|i| format!(r#"{{"d":"{i}","s":{{"min":9.0,"max":1.0}}}}"#))
            .collect();
        let raw = format!(
            r#"{{"columns":[{{"key":"d","kind":"key"}},{{"key":"s","kind":"range"}}],"rows":[{}]}}"#,
            rows.join(",")
        );
        let parsed = parse_model_output(&raw).unwrap();
        assert_eq!(parsed.file.rows.len(), 60);
        assert_eq!(parsed.warnings.len(), MAX_WARNINGS);
    }

    #[test]
    fn ai_trace_round_trips_and_stays_optional() {
        let mut file: CheckFile = serde_json::from_str(SAMPLE).unwrap();
        file.meta.ai = Some(AiTrace {
            model: "m".into(),
            prompt_version: CHECK_PROMPT_VERSION.into(),
            at: "2026-11-08T10:00:00".into(),
            images: 2,
        });
        let text = serde_json::to_string(&file).unwrap();
        assert!(text.contains("识别"));
        let back: CheckFile = serde_json::from_str(&text).unwrap();
        assert_eq!(back.meta.ai.unwrap().images, 2);

        // 没有 识别 字段的老文件照常读
        let plain: CheckFile = serde_json::from_str(SAMPLE).unwrap();
        assert!(plain.meta.ai.is_none());
        assert!(!serde_json::to_string(&plain).unwrap().contains("识别"));
    }
}
