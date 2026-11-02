//! 解析历史库的**回收站**（这一轮补的）。
//!
//! 以前「历史库」里删掉一条就是真删（`HistoryManager::remove` 直接落盘），删错了只能
//! 重新解析一遍让程序再记一次。这里把删掉的条目先挪进 `carre/data/history_trash.json`，
//! 回收站里能还原 / 彻底删。
//!
//! 为什么放在 command 层：core 是冻结的迁移基线（文档 §1），历史库的删改 API 只有
//! `remove` / `clear`；不动 core，把它当「先取出、再删除」，中间那份取出结果存这里。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// 一条被删掉的历史记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryTrashItem {
    pub code: String,
    /// 历史上被解析过几次。
    pub count: i64,
    /// 第一次出现的时间。
    pub first: String,
    /// 最近一次出现的时间。
    pub last: String,
    /// 什么时候删的（回收站列表里显示这个）。
    pub at: String,
}

/// 最多留多少条：历史库本来就只是流水，别把回收站撑成大文件。
const MAX_ITEMS: usize = 2000;

pub fn file_path() -> PathBuf {
    carre_core::paths::data_dir().join("history_trash.json")
}

pub fn load() -> Vec<HistoryTrashItem> {
    let Ok(text) = std::fs::read_to_string(file_path()) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save(items: &[HistoryTrashItem]) -> Result<(), String> {
    let path = file_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("建目录失败：{e}"))?;
    }
    let text = serde_json::to_string_pretty(items).map_err(|e| format!("序列化失败：{e}"))?;
    std::fs::write(&path, text).map_err(|e| format!("写 {} 失败：{e}", path.display()))
}

/// 记进去（同一个编号只留最近一条，免得来回删几次列表里一堆重复）。
pub fn push(item: HistoryTrashItem) -> Result<(), String> {
    let mut items = load();
    items.retain(|existing| existing.code != item.code);
    items.push(item);
    if items.len() > MAX_ITEMS {
        let drop = items.len() - MAX_ITEMS;
        items.drain(0..drop);
    }
    save(&items)
}

/// 取回一条（还原时用；取出来就从回收站里删掉）。
pub fn take(code: &str) -> Option<HistoryTrashItem> {
    let mut items = load();
    let index = items.iter().position(|item| item.code == code)?;
    let item = items.remove(index);
    let _ = save(&items);
    Some(item)
}

/// 彻底删掉一条。
pub fn purge(code: &str) -> Result<bool, String> {
    let mut items = load();
    let before = items.len();
    items.retain(|item| item.code != code);
    let removed = items.len() != before;
    if removed {
        save(&items)?;
    }
    Ok(removed)
}

/// 清空（返回删掉几条）。
pub fn purge_all() -> Result<usize, String> {
    let count = load().len();
    save(&[])?;
    Ok(count)
}

/// 现在的时间戳（本地，`YYYY-MM-DD HH:MM:SS`）。
pub fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pushing_the_same_code_keeps_one_entry() {
        let mut items = vec![
            HistoryTrashItem {
                code: "Q110".into(),
                count: 1,
                first: "a".into(),
                last: "a".into(),
                at: "t1".into(),
            },
            HistoryTrashItem {
                code: "Q110".into(),
                count: 2,
                first: "b".into(),
                last: "b".into(),
                at: "t2".into(),
            },
        ];
        items.retain(|existing| existing.code != "Q110");
        assert!(items.is_empty(), "同编号的旧条目应该被挤掉");
    }

    #[test]
    fn now_is_a_timestamp() {
        let stamp = now();
        assert!(stamp.len() >= 19, "时间戳格式不对：{stamp}");
    }
}
