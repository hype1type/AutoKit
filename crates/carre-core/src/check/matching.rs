//! 规格行匹配：拿知识工程读回来的参数，在表里找「这个零件属于哪一行」。
//!
//! 单拎出来一个文件的原因：`check/mod.rs` 已经贴着 800 行的线，
//! 而这条规则（指定参数 / 猜 / 文本与数值两种口径）以后还会长。

use std::collections::BTreeMap;

use super::{cell_text, CheckFile};

/// 没指定匹配参数时，按这几个名字猜（`D` 最常见，`d` 是螺纹规格，`da` 兜底）。
///
/// 猜是**兜底**不是主路：零件属性名各家模板不一样（`D` / `d` / `规格` / `公称直径`），
/// 猜错的代价是「找不到规格行」或者匹配到错的行，所以界面上允许**按编号指定**一个
/// 参数（见 `commands::checks_match`）。
pub const MATCH_GUESS: [&str; 3] = ["D", "d", "da"];

/// 一次「找规格行」的结果。
#[derive(Debug, Clone, Default)]
pub struct MatchOutcome {
    /// 命中的行下标（`rows[index]`）；没命中是 `None`。
    pub index: Option<usize>,
    /// 实际用来比的那个参数名。
    pub param: String,
    /// 参数值原文。
    pub value: String,
    /// 是不是「用户指定的参数」（false = 按 [`MATCH_GUESS`] 猜的）。
    pub designated: bool,
    /// 给人看的一句话（界面上「说明」/ 悬停提示直接用）。
    pub note: String,
}

impl CheckFile {
    /// 用一组参数在这张表里找规格行。
    ///
    /// 口径：
    /// 1. `designated` 非空且参数里真有它 → **只**用它；
    /// 2. 指定的那个参数没读回来（改名了 / 没这个属性）→ 退回 [`MATCH_GUESS`]，
    ///    `note` 里说清楚「指定的没用上」，不要静默换一个；
    /// 3. 都没命中 → `index = None`，`note` 里列出表里有哪些规格，方便用户判断是
    ///    「参数选错了」还是「表里本来就没这档」。
    pub fn match_row(&self, params: &BTreeMap<String, String>, designated: &str) -> MatchOutcome {
        let designated = designated.trim();
        let mut outcome = MatchOutcome::default();

        let candidates: Vec<String> = if !designated.is_empty() && params.contains_key(designated) {
            vec![designated.to_string()]
        } else {
            let mut names: Vec<String> = Vec::new();
            if !designated.is_empty() {
                outcome.note =
                    format!("指定的匹配参数「{designated}」这次没读回来，改按 D / d / da 猜");
            }
            for name in MATCH_GUESS {
                if params.contains_key(name) {
                    names.push(name.to_string());
                }
            }
            // 猜的都不在 → 拿全部参数当一个兜底候选（名字可能是「规格」这种）
            if names.is_empty() {
                names.extend(params.keys().cloned());
            }
            names
        };

        for name in candidates {
            let Some(raw) = params.get(&name) else {
                continue;
            };
            if let Some(index) = self.find_row(raw) {
                let designated = !designated.is_empty() && name.eq_ignore_ascii_case(designated);
                return MatchOutcome {
                    index: Some(index),
                    param: name,
                    value: raw.clone(),
                    designated,
                    // 指定参数没用上时的那句提醒要带出去，不然用户不知道「为什么换了参数」
                    note: std::mem::take(&mut outcome.note),
                };
            }
            // 记下最后一个试过的，用于「没找到」的说明
            outcome.param = name;
            outcome.value = raw.clone();
        }

        let specs = self.spec_list();
        let tried = if outcome.param.is_empty() {
            "没有可用的匹配参数".to_string()
        } else {
            format!("按参数 {} = {} 没找到规格行", outcome.param, outcome.value)
        };
        outcome.note = match (outcome.note.is_empty(), specs.is_empty()) {
            (true, true) => format!("{tried}（表里一行都没有）"),
            (true, false) => format!("{tried}；表里有的规格：{specs}"),
            (false, true) => format!("{}；{tried}", outcome.note),
            (false, false) => format!("{}；{tried}；表里有的规格：{specs}", outcome.note),
        };
        outcome
    }

    /// 某个参数值落在哪一行（数值比容差，文本比规范化后的串）。
    pub fn find_row(&self, actual: &str) -> Option<usize> {
        let key_column = self.key_column()?;
        let wanted = norm_text(actual);
        let wanted_number = number_in(actual);
        self.rows.iter().position(|row| {
            let Some(cell) = row.get(&key_column.key) else {
                return false;
            };
            // 数值口径优先：`6` 与 `6.00`、`M6` 里的 6 都要认
            if let (Some(left), Some(right)) = (
                wanted_number,
                number_in(&cell_text(cell).unwrap_or_default()),
            ) {
                if (left - right).abs() <= 0.011 {
                    return true;
                }
            }
            // 文本口径：去掉空格、括号、大小写差异（`(M14)` vs `M14`）
            let cell_norm = norm_text(&cell_text(cell).unwrap_or_default());
            !cell_norm.is_empty()
                && (cell_norm == wanted || strip_m(&cell_norm) == strip_m(&wanted))
        })
    }

    /// 表里有哪些规格（最多 8 个，缺失说明用）。
    fn spec_list(&self) -> String {
        let Some(key_column) = self.key_column() else {
            return String::new();
        };
        let mut out: Vec<String> = Vec::new();
        for row in &self.rows {
            let Some(cell) = row.get(&key_column.key) else {
                continue;
            };
            if let Some(text) = cell_text(cell) {
                if !out.contains(&text) {
                    out.push(text);
                }
            }
            if out.len() >= 8 {
                break;
            }
        }
        out.join("、")
    }
}

/// 比较规格用的规范化：去空白、去首尾括号、统一大小写。
fn norm_text(text: &str) -> String {
    text.chars()
        .filter(|ch| !ch.is_whitespace())
        .collect::<String>()
        .trim_matches(|ch| matches!(ch, '(' | ')' | '（' | '）' | '【' | '】'))
        .to_uppercase()
}

/// `M14` → `14`：标准件表里主键有时写成 `M14`、有时只写 `14`。
fn strip_m(text: &str) -> &str {
    let rest = text.strip_prefix('M').unwrap_or(text);
    if !rest.is_empty() && rest.chars().all(|ch| ch.is_ascii_digit() || ch == '.') {
        rest
    } else {
        text
    }
}

/// 从一段文字里抠出第一个数（`ST2.9` → 2.9，`M6` → 6）。
fn number_in(text: &str) -> Option<f64> {
    let mut best: Option<String> = None;
    let mut current = String::new();
    let mut seen_dot = false;
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            current.push(ch);
        } else if ch == '.' && !seen_dot && !current.is_empty() {
            current.push(ch);
            seen_dot = true;
        } else if !current.is_empty() {
            break;
        }
    }
    if !current.is_empty() {
        best = Some(current);
    }
    best.and_then(|text| text.trim_end_matches('.').parse::<f64>().ok())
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

    // ---- 规格行匹配 ----

    fn params(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    #[test]
    fn matches_by_guess_when_nothing_is_designated() {
        let file: CheckFile = serde_json::from_str(SAMPLE).unwrap();
        let outcome = file.match_row(&params(&[("D", "8")]), "");
        assert_eq!(outcome.index, Some(1));
        assert_eq!(outcome.param, "D");
        assert!(!outcome.designated);
        assert!(outcome.note.is_empty());
    }

    #[test]
    fn designated_param_wins_over_the_guess() {
        let file: CheckFile = serde_json::from_str(SAMPLE).unwrap();
        // `D` 也在参数里，但用户指定用 `规格` —— 必须听指定的那个
        let outcome = file.match_row(&params(&[("D", "6"), ("规格", "8")]), "规格");
        assert_eq!(outcome.index, Some(1));
        assert_eq!(outcome.param, "规格");
        assert!(outcome.designated);
    }

    #[test]
    fn missing_designated_param_falls_back_and_says_so() {
        let file: CheckFile = serde_json::from_str(SAMPLE).unwrap();
        let outcome = file.match_row(&params(&[("D", "6")]), "不存在");
        assert_eq!(outcome.index, Some(0));
        assert_eq!(outcome.param, "D");
        assert!(!outcome.designated);
        assert!(outcome.note.contains("指定的匹配参数"), "{}", outcome.note);
    }

    #[test]
    fn no_row_lists_what_the_table_has() {
        let file: CheckFile = serde_json::from_str(SAMPLE).unwrap();
        let outcome = file.match_row(&params(&[("D", "7")]), "");
        assert_eq!(outcome.index, None);
        assert!(outcome.note.contains("没找到规格行"), "{}", outcome.note);
        assert!(outcome.note.contains("6、8"), "{}", outcome.note);
    }

    #[test]
    fn text_keys_with_prefix_and_brackets_match() {
        let raw = r#"{"columns":[{"key":"d","kind":"key"}],
          "rows":[{"d":"(M14)"},{"d":"M20"},{"d":"ST2.9"}]}"#;
        let file: CheckFile = serde_json::from_str(raw).unwrap();
        assert_eq!(file.find_row("M14"), Some(0));
        assert_eq!(file.find_row("14"), Some(0));
        assert_eq!(file.find_row("m20"), Some(1));
        assert_eq!(file.find_row("ST2.9"), Some(2));
        assert_eq!(file.find_row("M8"), None);
    }

    #[test]
    fn numeric_tolerance_is_the_same_as_verdicts() {
        let file: CheckFile = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(file.find_row("6.00"), Some(0));
        assert_eq!(file.find_row("6.01"), Some(0));
        assert_eq!(file.find_row("6.5"), None);
    }
}
