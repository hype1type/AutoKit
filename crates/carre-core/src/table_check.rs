//! 表格数据的**保存前校验**（纯规则，不碰 IO）。
//!
//! 以前这些错误会被静默存进去：行键列两条一样的「5」、数值列写进「未定」、
//! 行键空着 —— 等到导出或校核才发现，那时已经录了几十条。
//!
//! 只报**会让人误判数据**的三类问题，不做"格式洁癖"：
//!
//! 1. 行键列空了 —— 这一行在导出 / 对照时没有身份；
//! 2. 行键重复 —— 拿规格代号去对校核表会对错行；
//! 3. 数值列里放进了非数字 —— 排序、校核、导出都按数值用，混进文字就全错。
//!
//! 允许「数值 + 单位」的写法（`5mm`、`0.5~1`、`≥4.7`）：标准件表里本来就长这样。

use serde::Serialize;
use serde_json::Value;

use crate::template::ColumnDef;

/// 一处问题。`row` 是**从 0 开始**的行下标，界面显示时 +1。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowProblem {
    pub row: usize,
    pub column: String,
    /// `key-empty` / `key-duplicate` / `not-number`
    pub kind: String,
    pub message: String,
}

/// 文本里能不能取出一个数（`5`、`5.5`、`-3`、`5mm`、`≥4.7` 都算）。
pub fn looks_numeric(text: &str) -> bool {
    let mut digits = 0;
    let mut seen_number = false;
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            digits += 1;
            seen_number = true;
            continue;
        }
        if seen_number {
            // 数字之后出现什么都行（单位、比较符、区间），数字本身已经成立
            return digits > 0;
        }
        if matches!(ch, '.' | '-' | '+' | ' ' | '≥' | '≤' | '>' | '<' | '~' | '±') {
            continue;
        }
        return false;
    }
    digits > 0
}

fn cell_text(row: &Value, key: &str) -> String {
    match row.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

/// 表里的行（`{"行": [...]}`）；结构不对就当成没有行。
fn rows_of(table: &Value) -> &[Value] {
    table
        .get("行")
        .and_then(|value| value.as_array())
        .map(|rows| rows.as_slice())
        .unwrap_or(&[])
}

/// 校验这条条目的表。列定义决定「哪一列是数值列」，`key_column` 是行键列（空串 = 不查重复）。
pub fn check_table(key_column: &str, columns: &[ColumnDef], table: &Value) -> Vec<RowProblem> {
    let mut out: Vec<RowProblem> = Vec::new();
    let numeric: Vec<&str> = columns
        .iter()
        .filter(|column| column.kind == "数值")
        .map(|column| column.key.as_str())
        .collect();

    // 行键 → 第一次出现的行（报「和哪一行重复」比只说「重复了」有用）
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();

    for (index, row) in rows_of(table).iter().enumerate() {
        if !key_column.is_empty() {
            let key = cell_text(row, key_column).trim().to_string();
            if key.is_empty() {
                // 整行都空的行（表格末尾预留的空行）不算问题，跳过
                let blank = columns
                    .iter()
                    .all(|column| cell_text(row, &column.key).trim().is_empty());
                if !blank {
                    out.push(RowProblem {
                        row: index,
                        column: key_column.to_string(),
                        kind: "key-empty".to_string(),
                        message: "行键为空（这一行导出后没有身份）".to_string(),
                    });
                }
            } else if let Some(first) = seen.get(&key) {
                out.push(RowProblem {
                    row: index,
                    column: key_column.to_string(),
                    kind: "key-duplicate".to_string(),
                    message: format!("行键「{key}」与第 {} 行重复", first + 1),
                });
            } else {
                seen.insert(key, index);
            }
        }

        for column in &numeric {
            let text = cell_text(row, column).trim().to_string();
            if text.is_empty() {
                continue;
            }
            if !looks_numeric(&text) {
                out.push(RowProblem {
                    row: index,
                    column: column.to_string(),
                    kind: "not-number".to_string(),
                    message: format!("「{text}」不是数字（这一列标了数值）"),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn column(key: &str, kind: &str) -> ColumnDef {
        ColumnDef {
            key: key.to_string(),
            kind: kind.to_string(),
            ..ColumnDef::default()
        }
    }

    fn table(rows: Value) -> Value {
        json!({ "行": rows })
    }

    #[test]
    fn duplicate_key_is_reported_with_the_first_row() {
        let columns = vec![column("d", "文本"), column("S", "数值")];
        let data = table(json!([
            { "d": "5", "S": "8" },
            { "d": "6", "S": "10" },
            { "d": "5", "S": "9" }
        ]));
        let problems = check_table("d", &columns, &data);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].row, 2);
        assert_eq!(problems[0].kind, "key-duplicate");
        assert!(problems[0].message.contains("第 1 行"));
    }

    #[test]
    fn empty_key_is_reported_but_blank_rows_are_ignored() {
        let columns = vec![column("d", "文本"), column("S", "数值")];
        let blank = table(json!([{ "d": "", "S": "" }, { "d": "5", "S": "8" }]));
        assert!(check_table("d", &columns, &blank).is_empty());

        let only_s = table(json!([{ "d": "", "S": "8" }]));
        let problems = check_table("d", &columns, &only_s);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].kind, "key-empty");
    }

    #[test]
    fn numeric_column_rejects_text_but_accepts_units() {
        let columns = vec![column("d", "文本"), column("S", "数值")];
        let data = table(json!([
            { "d": "5", "S": "8mm" },
            { "d": "6", "S": "未定" }
        ]));
        let problems = check_table("", &columns, &data);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].row, 1);
        assert_eq!(problems[0].column, "S");
        assert_eq!(problems[0].kind, "not-number");
    }

    #[test]
    fn looks_numeric_accepts_typical_standard_part_values() {
        for text in ["5", "5.5", "-3", "5mm", "≥4.7", "0.5~1", "±0.1"] {
            assert!(looks_numeric(text), "{text} 应该算数字");
        }
        for text in ["M5", "未定", "x", ""] {
            assert!(!looks_numeric(text), "{text} 不该算数字");
        }
    }

    #[test]
    fn no_key_column_means_no_duplicate_check() {
        let columns = vec![column("d", "文本")];
        let data = table(json!([{ "d": "5" }, { "d": "5" }]));
        assert!(check_table("", &columns, &data).is_empty());
    }

    #[test]
    fn broken_table_shape_is_not_a_crash() {
        let columns = vec![column("d", "文本")];
        assert!(check_table("d", &columns, &json!(null)).is_empty());
        assert!(check_table("d", &columns, &json!({ "行": 3 })).is_empty());
    }
}
