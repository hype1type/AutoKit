//! 条目历史：每次**保存之前**把旧的那一份留档，能看、能还原。
//!
//! ## 为什么按条目、不按整页
//!
//! 一页里几十条条目，改一条就留一份整页副本，历史目录很快就成垃圾场；
//! 而人真正想追的是「我这一条上次填的什么」。所以一条条目一个目录：
//!
//! ```text
//! carre/data/pages/.history/<页名>/<条目 id>/
//!   20261109-181500123.json     ← 每次保存前的那一份
//! ```
//!
//! ## 满了怎么办（不删文件）
//!
//! 保留 [`MAX_PER_ENTRY`] 条；满了就把**最旧那一格**覆盖成最新的一份，
//! 而不是 `remove_file` 删掉 —— 数据目录里的东西一律不许直接删（AGENTS §0.3），
//! 复用文件名同样能把「历史目录无限长大」按住。所以列表按**内容里的时间**排，
//! 不按文件名排。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::page::Entry;
use crate::paths;

/// 每条条目留多少个版本。
pub const MAX_PER_ENTRY: usize = 30;

/// 一份留档。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    #[serde(rename = "时间", default)]
    pub time: String,
    #[serde(rename = "标题", default)]
    pub title: String,
    #[serde(rename = "条目", default)]
    pub entry: Entry,
}

/// 列表里的一行。
#[derive(Clone, Debug, Serialize)]
pub struct Item {
    /// 取内容用的文件名（不含目录）。
    pub file: String,
    /// 这份留档对应的时间（旧版本被保存下来的时刻）。
    pub time: String,
    pub title: String,
    /// 有几个块有值。
    pub blocks: usize,
    pub bytes: u64,
}

/// 历史目录：`pages/.history/`。
pub fn history_dir() -> PathBuf {
    paths::pages_dir().join(".history")
}

/// 一条条目的留档目录。
fn dir_of(page: &str, entry_id: &str) -> Result<PathBuf, String> {
    Ok(history_dir()
        .join(component(page, "页名")?)
        .join(component(entry_id, "条目 id")?))
}

/// 只许单层名字：带 `/`、`\`、`..` 的一律拒绝（挡住路径穿越）。
fn component(text: &str, what: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("{what}是空的，没法记历史"));
    }
    if text.contains(['/', '\\']) || text == "." || text == ".." || text.contains(':') {
        return Err(format!("{what}「{text}」不能当目录名"));
    }
    Ok(text.to_string())
}

fn now_text() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// 留一份档（**旧的那一份**传进来）。同内容不重复记。
pub fn record(page: &str, entry: &Entry) -> Result<(), String> {
    if entry.id.trim().is_empty() {
        return Ok(());
    }
    let dir = dir_of(page, &entry.id)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("历史目录建不出来：{e}"))?;
    let items = list(page, &entry.id);
    // 和最新一份一模一样就不记：保存两次同样的内容（拨回查看、再保存）不该刷两条
    if let Some(latest) = items.first() {
        if read(page, &entry.id, &latest.file)
            .map(|prev| same_content(&prev, entry))
            .unwrap_or(false)
        {
            return Ok(());
        }
    }
    let snapshot = Snapshot {
        time: now_text(),
        title: entry.title.clone(),
        entry: entry.clone(),
    };
    let target = match items.len() {
        // 满了：复用最旧那一格（不删文件，见模块注释）
        n if n >= MAX_PER_ENTRY => {
            dir.join(items.last().map(|i| i.file.clone()).unwrap_or_default())
        }
        _ => dir.join(next_name(&dir)),
    };
    let text =
        serde_json::to_string_pretty(&snapshot).map_err(|e| format!("条目序列化失败：{e}"))?;
    crate::catalog::write_atomic(&target, format!("{text}\n").as_bytes())
}

/// 两份条目「内容」是否一样。
///
/// 比的是数据本身（标题 / 块 / 表 / 列定义），**不比 `更新时间`** —— 那是每次
/// `upsert` 都会刷新的东西，带上它比，内容没变的保存也会判成「变了」，
/// 历史里就会攒一串一模一样的版本（打开看差异一片空白）。
pub fn same_content(a: &Entry, b: &Entry) -> bool {
    let key = |entry: &Entry| {
        let mut copy = entry.clone();
        copy.updated = String::new();
        serde_json::to_string(&copy).unwrap_or_default()
    };
    key(a) == key(b)
}

/// 没用过的文件名：`20261109-181500123.json`，撞了就加序号。
fn next_name(dir: &Path) -> String {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%3f").to_string();
    let mut name = format!("{stamp}.json");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{stamp}-{n}.json");
        n += 1;
    }
    name
}

/// 这条条目的历史（新的在前）。
pub fn list(page: &str, entry_id: &str) -> Vec<Item> {
    let Ok(dir) = dir_of(page, entry_id) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Some(file) = path
            .file_name()
            .and_then(|s| s.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(snapshot) = serde_json::from_str::<Snapshot>(text.trim_start_matches('\u{feff}'))
        else {
            continue;
        };
        out.push(Item {
            file,
            time: snapshot.time,
            title: snapshot.title,
            blocks: snapshot.entry.blocks.len(),
            bytes: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
        });
    }
    // 按内容里的时间排（满了会复用时，文件名跟内容时间对不上）
    out.sort_by(|a, b| b.time.cmp(&a.time));
    out
}

/// 读一份留档（还原 / 预览用）。
pub fn read(page: &str, entry_id: &str, file: &str) -> Result<Entry, String> {
    let name = component(file, "历史文件名")?;
    let path = dir_of(page, entry_id)?.join(name);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("这份历史读不出来：{e}"))?;
    let snapshot: Snapshot = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("历史格式不对：{e}"))?;
    Ok(snapshot.entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, value: &str) -> Entry {
        let mut entry = Entry::new(title);
        entry.id = "e-test".to_string();
        entry
            .blocks
            .insert("名称".to_string(), serde_json::Value::String(value.into()));
        entry
    }

    /// 目录名只许一层：带分隔符 / `..` 的一律拒绝（挡住路径穿越）。
    #[test]
    fn components_must_be_single_segments() {
        assert!(component("a/b", "页名").is_err());
        assert!(component("..", "页名").is_err());
        assert!(component("  ", "页名").is_err());
        assert_eq!(component("正常页", "页名").unwrap(), "正常页");
    }

    /// 只比内容：同一份数据不算新版本（保存两次不该刷两条历史）。
    #[test]
    fn same_content_ignores_updated_at() {
        let a = entry("标题", "甲");
        let mut b = a.clone();
        assert!(same_content(&a, &b));
        // 只是「更新时间」变了（每次 upsert 都会刷新）不算内容变了
        b.updated = "2099-01-01 00:00:00".to_string();
        assert!(same_content(&a, &b));
        b.blocks
            .insert("名称".to_string(), serde_json::Value::String("乙".into()));
        assert!(!same_content(&a, &b));
    }

    /// 文件名按时间戳起，撞了就加序号（同一秒内连存两次也不会互相覆盖）。
    #[test]
    fn next_name_avoids_collisions() {
        let dir = std::env::temp_dir().join(format!(
            "carre-eh-name-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let first = next_name(&dir);
        assert!(first.ends_with(".json"));
        std::fs::write(dir.join(&first), "{}").unwrap();
        let second = next_name(&dir);
        assert_ne!(first, second);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
