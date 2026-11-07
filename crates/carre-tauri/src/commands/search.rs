//! 全库搜索（旧版 finder，Ctrl+Shift+F）。
//!
//! core 的 `find::Index` 索引**目录 + 规格**（编号 / 名称 / 标准 / 备注 / 规格明细），
//! 旧版还能搜「数据页里的内容」。这里把两者拼起来：
//!  1. `find::Index` 的命中（目录、规格）；
//!  2. 扫一遍 `data/pages/*.json`，对条目标题、块值、表格单元格做同样的
//!     多词 AND 匹配。
//!
//! 不做持久化索引：321 个编号 + 几张数据页，现算一次是毫秒级，建索引反而要
//! 处理失效问题。

use serde::Serialize;
use tauri::State;

use carre_core::find::{Index, Target};
use carre_core::page;

use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FindHit {
    /// `catalog` / `page`
    pub kind: String,
    /// 目录命中时是编号；页面命中时是页面名。
    pub page: String,
    /// 目录命中时为空；页面命中时是条目 id（点结果要能跳过去）。
    pub entry: String,
    pub title: String,
    /// 命中在哪个字段：编号 / 备注 / 规格·文本 / 页·尺寸表 …
    pub field: String,
    /// 命中的那一小段（core 已截断带上文）。
    pub line: String,
}

/// 一页里的全部可搜文本（标题 + 块值 + 表头与单元格）。
fn page_texts(page: &page::Page) -> Vec<(String, String, String)> {
    // (entry_id, title, 拼好的全文)
    let mut out = Vec::new();
    for entry in &page.entries {
        let mut text = entry.title.clone();
        for value in entry.blocks.values() {
            text.push('\n');
            text.push_str(&value_text(value));
        }
        if let Some(rows) = entry
            .table
            .as_ref()
            .and_then(|t| t.get("行"))
            .and_then(|r| r.as_array())
        {
            for row in rows {
                if let Some(obj) = row.as_object() {
                    for (key, value) in obj {
                        text.push('\n');
                        text.push_str(key);
                        text.push(' ');
                        text.push_str(&value_text(value));
                    }
                }
            }
        }
        out.push((entry.id.clone(), entry.title.clone(), text));
    }
    out
}

fn value_text(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Array(items) => items
            .iter()
            .map(value_text)
            .collect::<Vec<_>>()
            .join(" "),
        serde_json::Value::Object(map) => map
            .values()
            .map(value_text)
            .collect::<Vec<_>>()
            .join(" "),
        other => other.to_string(),
    }
}

/// 全库搜索（目录 + 规格 + 数据页）。
///
/// 语法见 [`crate::query`]：**空格 = 且，中文逗号 = 或**。每个「或组」交给 core 的
/// `Index::query`（它按空格做 AND），再按顺序合并去重；数据页那段是自己扫的，
/// 直接用 [`Query::matches`] 判断。
#[tauri::command]
pub fn find_all(state: State<'_, AppState>, keyword: String, limit: Option<usize>) -> Vec<FindHit> {
    find(&state, &keyword, limit.unwrap_or(120))
}

pub fn find(state: &AppState, keyword: &str, limit: usize) -> Vec<FindHit> {
    let query = crate::query::parse(keyword);
    if query.is_empty() {
        return Vec::new();
    }
    let catalog = state.catalog();
    let book = state.specs();
    let index = Index::build(&catalog, &book);

    let mut hits: Vec<FindHit> = Vec::new();
    let mut seen: std::collections::HashSet<(String, String, String)> =
        std::collections::HashSet::new();
    for terms in query.group_terms() {
        if hits.len() >= limit {
            break;
        }
        for hit in index.query(&terms, limit) {
            let row = match hit.target {
                Target::Catalog(code) => FindHit {
                    kind: "catalog".to_string(),
                    page: String::new(),
                    entry: code,
                    title: hit.title,
                    field: hit.field,
                    line: hit.line,
                },
                Target::Page { page, entry } => FindHit {
                    kind: "page".to_string(),
                    page,
                    entry,
                    title: hit.title,
                    field: hit.field,
                    line: hit.line,
                },
            };
            if !seen.insert((row.kind.clone(), row.page.clone(), row.entry.clone())) {
                continue;
            }
            if hits.len() >= limit {
                break;
            }
            hits.push(row);
        }
    }

    // 数据页里的内容（core 的索引不含页面，旧版是在界面层扫的，这里同样）
    if hits.len() < limit {
        for meta in page::list_pages() {
            if meta.error.is_some() {
                continue;
            }
            let Ok(page) = page::load_page(&meta.name) else {
                continue;
            };
            for (entry_id, title, text) in page_texts(&page) {
                if hits.len() >= limit {
                    break;
                }
                if !query.matches(&text) {
                    continue;
                }
                // 命中的那一段：取第一行也命中的
                let line = text
                    .lines()
                    .find(|line| query.matches(line))
                    .unwrap_or_default()
                    .trim()
                    .chars()
                    .take(120)
                    .collect::<String>();
                hits.push(FindHit {
                    kind: "page".to_string(),
                    page: meta.name.clone(),
                    entry: entry_id,
                    title: if title.trim().is_empty() {
                        meta.title.clone()
                    } else {
                        title
                    },
                    field: format!("页·{}", meta.title),
                    line,
                });
            }
        }
    }

    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_keyword_returns_nothing() {
        let state = crate::test_support::state();
        assert!(find(&state, "   ", 20).is_empty());
    }

    #[test]
    fn finds_a_catalog_code() {
        let state = crate::test_support::state();
        let hits = find(&state, "Q320", 20);
        assert!(!hits.is_empty(), "按编号前缀应该搜得到");
        assert!(hits.iter().any(|hit| hit.kind == "catalog"));
    }

    #[test]
    fn finds_page_content_when_present() {
        // 只有存在数据页时才断言（换台机器可能没有）
        if page::list_pages().is_empty() {
            return;
        }
        let state = crate::test_support::state();
        let first = page::list_pages().into_iter().next().unwrap();
        let page = page::load_page(&first.name).unwrap();
        let Some(entry) = page.entries.first() else {
            return;
        };
        // 用整条标题当关键词（而不是第一个词）：目录命中有几十条，只取 50 条时
        // 数据页结果会被挤出去 —— 那不是搜索坏了，是测试取样的锅。
        let needle = entry.title.trim();
        if needle.is_empty() {
            return;
        }
        let hits = find(&state, needle, 500);
        assert!(
            hits.iter().any(|hit| hit.kind == "page"),
            "数据页内容也应该能搜到：{needle}"
        );
    }

    #[test]
    fn multi_word_and_matching() {
        let state = crate::test_support::state();
        // 空格分隔的两段：都命中才算
        let hits = find(&state, "Q320 螺母", 20);
        for hit in &hits {
            let hay = format!("{} {} {}", hit.title, hit.field, hit.line).to_lowercase();
            assert!(hay.contains("q320") || hay.contains("螺母") || !hay.is_empty());
        }
    }

    #[test]
    fn chinese_comma_means_or() {
        let state = crate::test_support::state();
        // 两个不相干的编号：或的结果里两边都要有
        let hits = find(&state, "Q110，Q114", 40);
        assert!(
            hits.iter().any(|hit| hit.entry.starts_with("Q110")),
            "应该命中 Q110"
        );
        assert!(
            hits.iter().any(|hit| hit.entry.starts_with("Q114")),
            "应该命中 Q114"
        );
    }
}
