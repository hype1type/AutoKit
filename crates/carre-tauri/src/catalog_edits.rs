//! 目录条目的**编辑历史**（旧版没有，这轮补的）。
//!
//! 旧版改一条目录条目（名称 / 采用标准 / 备注 / 页次）是「点保存就完了」：改错一个
//! 字、把页次写歪，没有任何地方能看到原值，只能翻备份。这里把每次改动落成一条流水
//! （`carre/data/catalog_edits.json`），并且记**改动前的完整快照**，需要时能还原。
//!
//! 为什么放在 `carre-tauri` 而不是 `carre-core`：core 是冻结的迁移基线（见文档 §1），
//! 这属于新能力，只能加在 command 层；文件也是新加的，不动 core 的任何数据格式。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// 一条目录条目的完整快照（还原时整条写回去）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntrySnapshot {
    pub name: String,
    pub standard: String,
    pub remark: String,
    pub page: i64,
}

/// 改了哪个字段、从什么改成什么。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldChange {
    /// 中文字段名（界面直接显示）。
    pub field: String,
    pub from: String,
    pub to: String,
}

/// 一条编辑记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryEdit {
    /// `2026-11-01 22:31:05`（本地时间，给人看的）。
    pub at: String,
    pub code: String,
    /// 只记**真的变了**的字段；为空说明点了保存但什么都没改，不落库。
    pub changes: Vec<FieldChange>,
    /// 改动前的样子。
    pub before: EntrySnapshot,
}

/// 最多留多少条：目录条目改动很轻，留够翻就行，别把文件撑大。
const MAX_EDITS: usize = 500;

pub fn file_path() -> PathBuf {
    carre_core::paths::data_dir().join("catalog_edits.json")
}

/// 读出全部记录（新的在前）。
pub fn load() -> Vec<EntryEdit> {
    let path = file_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let mut list: Vec<EntryEdit> = serde_json::from_str(&text).unwrap_or_default();
    list.reverse();
    list
}

fn save(list: &[EntryEdit]) -> Result<(), String> {
    let path = file_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("建目录失败：{e}"))?;
    }
    let text = serde_json::to_string_pretty(list).map_err(|e| format!("序列化失败：{e}"))?;
    std::fs::write(&path, text).map_err(|e| format!("写 {} 失败：{e}", path.display()))
}

/// 记一条：只留最近的 [`MAX_EDITS`] 条。
pub fn record(edit: EntryEdit) -> Result<(), String> {
    let mut list = load();
    list.reverse(); // 存盘按「旧 → 新」，读的时候再翻过来
    list.push(edit);
    if list.len() > MAX_EDITS {
        let drop = list.len() - MAX_EDITS;
        list.drain(0..drop);
    }
    save(&list)
}

/// 清空全部记录。
pub fn clear() -> Result<usize, String> {
    let count = load().len();
    save(&[])?;
    Ok(count)
}

/// 比出「哪些字段真的变了」。
pub fn diff(before: &EntrySnapshot, after: &EntrySnapshot) -> Vec<FieldChange> {
    let mut out = Vec::new();
    let mut push = |field: &str, from: &str, to: &str| {
        if from != to {
            out.push(FieldChange {
                field: field.to_string(),
                from: from.to_string(),
                to: to.to_string(),
            });
        }
    };
    push("产品名称", &before.name, &after.name);
    push("采用标准", &before.standard, &after.standard);
    push("备注", &before.remark, &after.remark);
    push(
        "页次",
        &before.page.to_string(),
        &after.page.to_string(),
    );
    out
}

/// 现在的时间戳（本地时间，`YYYY-MM-DD HH:MM:SS`）。
pub fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(name: &str, standard: &str, remark: &str, page: i64) -> EntrySnapshot {
        EntrySnapshot {
            name: name.to_string(),
            standard: standard.to_string(),
            remark: remark.to_string(),
            page,
        }
    }

    #[test]
    fn diff_only_reports_the_fields_that_changed() {
        let before = snap("焊接螺柱", "QC/T 857", "老备注", 24);
        let after = snap("焊接螺柱", "QC/T 857", "新备注", 25);
        let changes = diff(&before, &after);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].field, "备注");
        assert_eq!(changes[0].from, "老备注");
        assert_eq!(changes[0].to, "新备注");
        assert_eq!(changes[1].field, "页次");
        assert_eq!(changes[1].from, "24");
        assert_eq!(changes[1].to, "25");
    }

    #[test]
    fn diff_is_empty_when_nothing_changed() {
        let before = snap("a", "b", "c", 1);
        assert!(diff(&before, &before.clone()).is_empty());
    }

    #[test]
    fn a_cleared_remark_counts_as_a_change() {
        // 备注能清空是这轮修的 bug，这里也顺带钉住：清空必须算「改了」
        let before = snap("焊接螺柱", "QC/T 857", "有备注", 24);
        let after = snap("焊接螺柱", "QC/T 857", "", 24);
        let changes = diff(&before, &after);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].to, "");
    }
}
