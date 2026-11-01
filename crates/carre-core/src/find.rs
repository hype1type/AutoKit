//! 全库搜索：目录条目、规格明细、工具页条目，一个框里都能搜到。
//!
//! ## 为什么要有索引
//!
//! 「哪个页面提过 M8×30」这种问题原来只能一个工具一个工具地翻：目录里搜一次、
//! 规格只能去命令行 grep、工具页得一页一页点。数据量其实很小（321 条目录 +
//! 321 份规格分片 + 若干页），完全够全量内存扫描 —— 但**不能每次按键都重新
//! 读盘 + JSON 解析**，那是几百毫秒的活儿，打字会一顿一顿的。
//!
//! 所以这里拆成两半：
//!
//! - [`Index::build`] 把「能搜的文本」一次性拍平成一组字段（打开面板时建一次）；
//! - [`Index::query`] 只做子串匹配，几百 KB 的扫描是毫秒级。
//!
//! ## 一条结果 = 一个条目，不是一处命中
//!
//! 同一个编号在目录里和规格里各有一份文本，但那对用户是**同一件事**：
//! 他要的是「点一下跳到 Q110」，而不是看两条一模一样的编号。所以按编号把
//! 目录字段和规格文本并进同一条，命中时告诉你**命中在哪个字段**（`备注` /
//! `规格·表`），而不是给出两个条目。

use serde_json::Value;

use crate::catalog::Catalog;
use crate::page;
use crate::specs::SpecBook;

/// 点一条结果要去哪。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// 标准件目录里的一条（规格也依附在这个编号上）。
    Catalog(String),
    /// 某个工具页里的某一条。
    Page { page: String, entry: String },
}

/// 一条搜索结果。
#[derive(Debug, Clone)]
pub struct Hit {
    pub target: Target,
    /// 主标题（产品名称 / 条目标题）。
    pub title: String,
    /// 命中在哪个字段：`编号` / `备注` / `规格·文本` / `页·尺寸表`……
    pub field: String,
    /// 命中的那一小段（已截断，带上文）。
    pub line: String,
}

struct Doc {
    target: Target,
    title: String,
    fields: Vec<Field>,
}

struct Field {
    /// 给人看的字段名。
    name: String,
    /// 原文（显示用）。
    original: String,
    /// 小写后的副本（匹配用；避免每帧重复 to_lowercase）。
    lower: String,
}

impl Field {
    fn new(name: impl Into<String>, value: impl Into<String>) -> Option<Self> {
        let original = value.into();
        let trimmed = original.trim();
        if trimmed.is_empty() {
            return None;
        }
        Some(Field {
            name: name.into(),
            lower: trimmed.to_lowercase(),
            original: trimmed.to_string(),
        })
    }
}

/// 建好索引的全库快照。
pub struct Index {
    docs: Vec<Doc>,
    /// 建索引时有多少个条目（状态栏显示「搜了 N 条」用）。
    pub doc_count: usize,
}

impl Index {
    pub fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }

    /// 从目录 + 规格 + 工具页建索引。
    ///
    /// 工具页要读盘，条目多时会有几十毫秒 —— 只在打开搜索面板 / 数据变化时调，
    /// 别放进渲染循环。
    pub fn build(catalog: &Catalog, specs: &SpecBook) -> Self {
        let mut docs = Vec::with_capacity(catalog.entries.len());

        for (code, entry) in &catalog.entries {
            let mut fields = Vec::new();
            fields.extend(Field::new("编号", entry.code.clone()));
            fields.extend(Field::new("产品名称", entry.name.clone()));
            fields.extend(Field::new("采用标准", entry.standard.clone()));
            fields.extend(Field::new("备注", entry.remark.clone()));

            // 规格文本并进同一条：同一个编号对用户是同一件事
            if let Some(part) = specs.get(code) {
                collect_part_fields(part, &mut fields);
            }

            docs.push(Doc {
                target: Target::Catalog(entry.code.clone()),
                title: if entry.name.trim().is_empty() {
                    entry.code.clone()
                } else {
                    entry.name.clone()
                },
                fields,
            });
        }

        // 工具页：每页读一次，条目逐个拍平
        for meta in page::list_pages() {
            let Ok(doc) = page::load_page(&meta.name) else {
                continue;
            };
            for entry in &doc.entries {
                let mut fields = Vec::new();
                fields.extend(Field::new("标题", entry.title.clone()));
                collect_values("页", &Value::Object(entry.blocks.clone()), &mut fields, 0);
                if let Some(table) = entry.table.as_ref() {
                    collect_rows("页·表", table, &mut fields);
                }
                docs.push(Doc {
                    target: Target::Page {
                        page: doc.name.clone(),
                        entry: entry.id.clone(),
                    },
                    title: if entry.title.trim().is_empty() {
                        "(无标题)".to_string()
                    } else {
                        entry.title.clone()
                    },
                    fields,
                });
            }
        }

        let doc_count = docs.len();
        Index { docs, doc_count }
    }

    /// 查。多个关键词用空格分开，**全部命中**才算（AND）。
    ///
    /// 编号命中排在最前面（用户多半是在找某个编号），其余按条目顺序。
    pub fn query(&self, needle: &str, limit: usize) -> Vec<Hit> {
        let tokens: Vec<String> = needle
            .split_whitespace()
            .map(|t| t.to_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        if tokens.is_empty() {
            return Vec::new();
        }

        let mut code_hits: Vec<Hit> = Vec::new();
        let mut other_hits: Vec<Hit> = Vec::new();

        for doc in &self.docs {
            // 每个文档只出一条结果：报「命中的第一个字段」，
            // 同一条目命中三处时报三遍只会把列表撑满
            let mut best: Option<&Field> = None;
            for field in &doc.fields {
                if tokens.iter().all(|t| field.lower.contains(t.as_str())) {
                    best = Some(field);
                    break;
                }
            }
            let Some(field) = best else { continue };

            let hit = Hit {
                target: doc.target.clone(),
                title: doc.title.clone(),
                field: field.name.clone(),
                line: excerpt(&field.original, &tokens),
            };
            if field.name == "编号" {
                code_hits.push(hit);
            } else {
                other_hits.push(hit);
            }
        }

        // 编号结果里再分一层：前缀命中的比子串命中的更像目标
        let needle_lower = needle.trim().to_lowercase();
        code_hits.sort_by_key(|hit| {
            let code = match &hit.target {
                Target::Catalog(code) => code.to_lowercase(),
                Target::Page { .. } => String::new(),
            };
            !code.starts_with(&needle_lower)
        });

        code_hits.extend(other_hits);
        code_hits.truncate(limit);
        code_hits
    }
}

/// 规格分片里值得搜的字段。
///
/// `图` 整个跳过：里面是文件名（`Q110-技术条件-裁剪.png`），
/// 搜「裁剪」会把 321 条全命中，纯噪音。
fn collect_part_fields(part: &Value, out: &mut Vec<Field>) {
    if let Some(text) = part.get("产品名称") {
        if let Some(s) = text.as_str() {
            out.extend(Field::new("规格·产品名称", s.to_string()));
        }
    }
    if let Some(text) = part.get("文本").or_else(|| part.get("技术条件")) {
        collect_values("规格·文本", text, out, 0);
    }
    if let Some(table) = part.get("表") {
        collect_rows("规格·表", table, out);
    }
    if let Some(items) = part.get("待核对") {
        collect_values("规格·待核对", items, out, 0);
    }
}

/// 递归收集字符串值。深度有上限：数据再怪也不至于套七层。
fn collect_values(prefix: &str, value: &Value, out: &mut Vec<Field>, depth: usize) {
    if depth > 5 {
        return;
    }
    match value {
        Value::String(s) => {
            out.extend(Field::new(prefix, s.clone()));
        }
        Value::Array(items) => {
            for item in items {
                collect_values(prefix, item, out, depth + 1);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                // 图片槽位、内部元数据不参与搜索
                if matches!(key.as_str(), "图" | "文件" | "_meta" | "格式版本") {
                    continue;
                }
                collect_values(prefix, item, out, depth + 1);
            }
        }
        _ => {}
    }
}

/// 表类数据：**一行拍成一条**，不是一格一条。
///
/// 一张尺寸表 50 行 × 6 列，按格存就是 300 个字段，321 个编号加起来十几万，
/// 索引会膨胀到几十 MB 且匹配变慢；存成行既省内存，搜「M8 30」这种组合
/// 也确实是在同一行里命中，语义反而更准。
fn collect_rows(prefix: &str, value: &Value, out: &mut Vec<Field>) {
    let Some(rows) = value.as_array() else {
        return;
    };
    for row in rows {
        let mut cells: Vec<String> = Vec::new();
        match row {
            Value::Object(map) => {
                for (_, cell) in map {
                    push_cell(cell, &mut cells);
                }
            }
            Value::Array(items) => {
                for cell in items {
                    push_cell(cell, &mut cells);
                }
            }
            other => push_cell(other, &mut cells),
        }
        let joined = cells.join(" ");
        out.extend(Field::new(prefix, joined));
    }
}

fn push_cell(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) if !s.trim().is_empty() => out.push(s.trim().to_string()),
        Value::Number(n) => out.push(n.to_string()),
        _ => {}
    }
}

/// 取命中位置附近的一小段，两头截断。
///
/// 直接把整段（可能上千字的技术条件）塞进列表会让结果行高参差，
/// 也给不了「命中在哪」的线索。
fn excerpt(text: &str, tokens: &[String]) -> String {
    const WINDOW: usize = 34;
    let lower = text.to_lowercase();

    // 取第一个能定位到的关键词作为中心
    let center = tokens
        .iter()
        .filter_map(|t| lower.find(t.as_str()))
        .min()
        .unwrap_or(0);

    // 按字符截，别把 UTF-8 切开
    let chars: Vec<char> = text.chars().collect();
    let total = chars.len();
    if total <= WINDOW * 2 {
        return chars.iter().collect::<String>().replace('\n', " ");
    }

    // `center` 是字节下标，换成字符下标（前 center 个字节里的字符数）
    let center_char = text[..center.min(text.len())].chars().count();
    let start = center_char.saturating_sub(WINDOW / 2);
    let end = (start + WINDOW).min(total);
    let start = end.saturating_sub(WINDOW).min(start);

    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.extend(chars[start..end].iter());
    if end < total {
        out.push('…');
    }
    out.replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn field_values(fields: &[Field]) -> Vec<(&str, &str)> {
        fields
            .iter()
            .map(|f| (f.name.as_str(), f.original.as_str()))
            .collect()
    }

    #[test]
    fn rows_are_indexed_one_field_per_row() {
        let table = json!([
            {"规格": "M6", "长度": 16},
            {"规格": "M8", "长度": 30}
        ]);
        let mut out = Vec::new();
        collect_rows("规格·表", &table, &mut out);
        assert_eq!(out.len(), 2, "两行应该只有两条字段，不是每格一条");
        assert!(
            out[1].lower.contains("m8") && out[1].lower.contains("30"),
            "同一行的值要能一起命中，实际 {:?}",
            field_values(&out)
        );
    }

    #[test]
    fn images_are_not_searchable() {
        // 图槽位里是文件名，搜「裁剪」不该命中几百条
        let part = json!({
            "产品名称": "六角螺栓",
            "图": {"规格": {"文件": "Q110-规格-裁剪.png"}},
            "文本": {}
        });
        let mut out = Vec::new();
        collect_part_fields(&part, &mut out);
        let has_image = out.iter().any(|f| f.lower.contains("裁剪"));
        assert!(!has_image, "图片文件名不该进索引");
    }

    #[test]
    fn excerpt_keeps_around_the_hit_and_is_short() {
        let text = "一二三四五六七八九十".repeat(20) + "M8×30" + &"甲乙丙丁".repeat(20);
        let got = excerpt(&text, &["m8×30".to_string()]);
        assert!(got.contains("M8×30"), "命中点必须留在摘录里：{got}");
        assert!(
            got.chars().count() < 90,
            "摘录要短，实际 {} 字",
            got.chars().count()
        );
        assert!(got.contains('…'), "两头截断要有省略号");
    }

    #[test]
    fn excerpt_handles_short_text() {
        assert_eq!(excerpt("备注A", &["a".to_string()]), "备注A");
    }

    #[test]
    fn multiple_tokens_must_all_match() {
        let index = Index {
            docs: vec![Doc {
                target: Target::Catalog("Q110".into()),
                title: "焊接螺柱".into(),
                fields: vec![
                    Field::new("编号", "Q110").unwrap(),
                    Field::new("备注", "六角 螺栓 M8").unwrap(),
                ],
            }],
            doc_count: 1,
        };
        assert_eq!(index.query("六角 m8", 10).len(), 1, "两个词都在同一字段里");
        assert!(
            index.query("六角 m10", 10).is_empty(),
            "有一个词不中就不该出现"
        );
        assert!(index.query("   ", 10).is_empty(), "空白输入返回空");
    }

    #[test]
    fn code_hits_come_before_text_hits() {
        let index = Index {
            docs: vec![
                Doc {
                    target: Target::Catalog("Q999".into()),
                    title: "别的".into(),
                    fields: vec![Field::new("备注", "含 Q110 字样").unwrap()],
                },
                Doc {
                    target: Target::Catalog("Q110".into()),
                    title: "自己".into(),
                    fields: vec![Field::new("编号", "Q110").unwrap()],
                },
            ],
            doc_count: 2,
        };
        let hits = index.query("q110", 10);
        assert_eq!(hits.len(), 2);
        assert_eq!(
            hits[0].target,
            Target::Catalog("Q110".into()),
            "编号命中的要排在文本命中前面"
        );
    }

    #[test]
    fn limit_is_respected() {
        let docs = (0..50)
            .map(|i| Doc {
                target: Target::Catalog(format!("Q{i}")),
                title: "x".into(),
                fields: vec![Field::new("备注", "共同词").unwrap()],
            })
            .collect();
        let index = Index {
            docs,
            doc_count: 50,
        };
        assert_eq!(index.query("共同词", 10).len(), 10);
    }
}
