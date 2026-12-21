//! 「一个参数对不对」的判定与显示（纯规则，不碰文件、不碰界面）。
//!
//! 从命令层下沉到这里的原因：`commands/checks.rs` 贴着 800 行的线，而这套口径
//! （数值容差 0.011、`min > max`、`—` 不判「不符合」）是**校核的定义**，
//! 换一个入口（CLI、预检）也得一模一样，按 AGENTS §1 就该在 core。
//!
//! 用 `Value` 而不是强类型：单元格可能是 `"6"`、`6.0`、`{"max":6.9}`、`{"text":"钢"}`，
//! 模型 / 手写 / 导入三种来源都长这样，判定必须能容忍。

use serde_json::Value;

use super::CheckColumn;

/// 从 `"5mm"` / `"5.3"` / `"ST2.9"` 里抠出数值。
pub fn number_of(text: &str) -> Option<f64> {
    let mut buf = String::new();
    let mut started = false;
    for ch in text.chars() {
        if ch.is_ascii_digit() || ch == '.' || ch == '-' {
            buf.push(ch);
            started = true;
        } else if started {
            break;
        }
    }
    buf.parse::<f64>().ok()
}

pub fn fmt(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// 一行里某一列的值说明（`8~10` / `≤3.5` / `5.3~5.6` / `10`）。
pub fn describe(value: &Value) -> String {
    if let Some(text) = value.as_str() {
        return text.to_string();
    }
    if let Some(object) = value.as_object() {
        let min = object.get("min").and_then(Value::as_f64);
        let max = object.get("max").and_then(Value::as_f64);
        let single = object.get("value").and_then(Value::as_f64);
        let text = object.get("text").and_then(Value::as_str);
        match (min, max, single, text) {
            (Some(min), Some(max), _, _) => format!("{}~{}", fmt(min), fmt(max)),
            (Some(min), None, _, _) => format!("≥{}", fmt(min)),
            (None, Some(max), _, _) => format!("≤{}", fmt(max)),
            (_, _, Some(value), _) => fmt(value),
            (_, _, _, Some(text)) => text.to_string(),
            _ => "—".to_string(),
        }
    } else if let Some(value) = value.as_f64() {
        fmt(value)
    } else {
        "—".to_string()
    }
}

/// 按校核表判一个参数：`ok` / `bad` / `unknown`（表里没有这一项）。
pub fn verdict_of(
    column: &CheckColumn,
    cell: Option<&Value>,
    actual: Option<f64>,
    raw: &str,
) -> String {
    let Some(cell) = cell else {
        return "unknown".to_string();
    };
    match column.kind.as_str() {
        "key" => "unknown".to_string(),
        "text" => {
            let expected = describe(cell);
            if expected == raw.trim() {
                "ok".to_string()
            } else {
                "bad".to_string()
            }
        }
        "value" => {
            let expected = cell
                .as_object()
                .and_then(|object| object.get("value"))
                .and_then(Value::as_f64)
                .or_else(|| cell.as_f64());
            match (expected, actual) {
                (Some(expected), Some(actual)) => {
                    if (expected - actual).abs() <= 0.011 {
                        "ok".to_string()
                    } else {
                        "bad".to_string()
                    }
                }
                _ => "unknown".to_string(),
            }
        }
        "range" => {
            let object = cell.as_object();
            let min = object
                .and_then(|object| object.get("min"))
                .and_then(Value::as_f64);
            let max = object
                .and_then(|object| object.get("max"))
                .and_then(Value::as_f64);
            let single = object
                .and_then(|object| object.get("value"))
                .and_then(Value::as_f64);
            // 上下限按「容差 0.011」判：标准件表里的值是理论区间，实测值常有 0.01 级误差
            let Some(actual) = actual.or(single).or(None) else {
                // 值不是数值（比如材料）就没法比大小
                return "unknown".to_string();
            };
            let ok_min = min.map(|min| actual >= min - 0.011).unwrap_or(true);
            let ok_max = max.map(|max| actual <= max + 0.011).unwrap_or(true);
            if let Some(single) = single {
                if (single - actual).abs() > 0.011 {
                    return "bad".to_string();
                }
            }
            if ok_min && ok_max {
                "ok".to_string()
            } else {
                "bad".to_string()
            }
        }
        _ => "unknown".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn column(kind: &str) -> CheckColumn {
        CheckColumn {
            key: "k".to_string(),
            label: "k".to_string(),
            kind: kind.to_string(),
            unit: "mm".to_string(),
        }
    }

    #[test]
    fn extracts_numbers_from_parameter_strings() {
        assert_eq!(number_of("5mm"), Some(5.0));
        assert_eq!(number_of("11.8mm"), Some(11.8));
        assert_eq!(number_of("ST2.9"), Some(2.9));
        assert_eq!(number_of("钢"), None);
    }

    #[test]
    fn value_kind_respects_tolerance() {
        let cell = json!({"value": 6.0});
        assert_eq!(
            verdict_of(&column("value"), Some(&cell), Some(6.0), "6mm"),
            "ok"
        );
        assert_eq!(
            verdict_of(&column("value"), Some(&cell), Some(6.4), "6.4mm"),
            "bad"
        );
    }

    #[test]
    fn range_kind_checks_both_bounds() {
        let cell = json!({"min": 9.64, "max": 10.0});
        assert_eq!(
            verdict_of(&column("range"), Some(&cell), Some(9.8), "9.8"),
            "ok"
        );
        assert_eq!(
            verdict_of(&column("range"), Some(&cell), Some(9.0), "9.0"),
            "bad"
        );
        assert_eq!(
            verdict_of(&column("range"), Some(&cell), Some(10.5), "10.5"),
            "bad"
        );
    }

    #[test]
    fn text_kind_compares_strings() {
        let cell = json!({"text": "钢"});
        assert_eq!(verdict_of(&column("text"), Some(&cell), None, "钢"), "ok");
        assert_eq!(verdict_of(&column("text"), Some(&cell), None, "铜"), "bad");
    }

    #[test]
    fn missing_cell_is_unknown_not_bad() {
        assert_eq!(
            verdict_of(&column("range"), None, Some(1.0), "1"),
            "unknown"
        );
    }
}
