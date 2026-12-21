//! 校核文件的**模型与匹配**（纯逻辑，不碰文件、不碰界面）。
//!
//! 一份校核文件 = 一张标准尺寸表：`meta` + `columns` + `rows`，行代表规格。
//! 命令层导入时校验结构，这里只保留类型、主键列读取和「拿参数找规格行」的规则。
//!
//! 子模块：
//! * [`matching`]：**拿参数找规格行**（指定 / 猜 / 数值与文本两种口径）。
//! * [`verdict`]：把规格行里的期望值与实际值比出结论。

mod matching;

pub mod verdict;

pub use matching::{MatchOutcome, MATCH_GUESS};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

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

impl CheckFile {
    /// 主键列（`kind == "key"`）。
    pub fn key_column(&self) -> Option<&CheckColumn> {
        self.columns.iter().find(|column| column.kind == "key")
    }
}

/// 单元格里能当「规格」用的文本（主键匹配、行识别都靠它）。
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
