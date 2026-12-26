//! 目录条目的编辑历史（SQLite `catalog_edit_log`）。
//!
//! 旧版把流水写在 `carre/data/catalog_edits.json`；现在运行期直接读写数据库，
//! 旧 JSON 在首次升级时一次性导入并继续留在数据目录当备份。

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::Value;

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

/// 最多留多少条：目录条目改动很轻，留够翻就行，别把库撑大。
const MAX_EDITS: usize = 500;

/// 旧版 JSON 文件位置（导入迁移用；运行期不再写它）。
pub fn file_path() -> PathBuf {
    crate::paths::data_dir().join("catalog_edits.json")
}

/// 读出最近的记录（新的在前）。
pub fn load() -> Vec<EntryEdit> {
    crate::db::with_conn(load_conn).unwrap_or_default()
}

fn load_conn(conn: &mut Connection) -> Result<Vec<EntryEdit>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT detail_json FROM catalog_edit_log
             ORDER BY id DESC LIMIT ?1",
        )
        .map_err(|e| crate::db::db_err("查询目录编辑历史失败", e))?;
    let rows = stmt
        .query_map([MAX_EDITS as i64], |row| row.get::<_, String>(0))
        .map_err(|e| crate::db::db_err("查询目录编辑历史失败", e))?;
    let mut out = Vec::new();
    for row in rows {
        let text = row.map_err(|e| crate::db::db_err("读取目录编辑历史失败", e))?;
        if let Ok(edit) = serde_json::from_str::<EntryEdit>(&text) {
            out.push(edit);
        }
    }
    Ok(out)
}

/// 记一条：只留最近的 [`MAX_EDITS`] 条。
pub fn record(edit: EntryEdit) -> Result<(), String> {
    let detail = serde_json::to_string(&edit).map_err(|e| format!("序列化失败：{e}"))?;
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始记录目录编辑失败", e))?;
        tx.execute(
            "INSERT INTO catalog_edit_log(at, code, action, detail_json)
             VALUES (?1, ?2, 'edit', ?3)",
            params![edit.at, edit.code, detail],
        )
        .map_err(|e| crate::db::db_err("记录目录编辑失败", e))?;
        tx.execute(
            "DELETE FROM catalog_edit_log WHERE id NOT IN (
                SELECT id FROM catalog_edit_log ORDER BY id DESC LIMIT ?1
             )",
            [MAX_EDITS as i64],
        )
        .map_err(|e| crate::db::db_err("清理旧目录编辑记录失败", e))?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交目录编辑记录失败", e))
    })
}

/// 清空全部记录。
pub fn clear() -> Result<usize, String> {
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始清空目录编辑历史失败", e))?;
        let count: i64 = tx
            .query_row("SELECT COUNT(*) FROM catalog_edit_log", [], |row| row.get(0))
            .map_err(|e| crate::db::db_err("统计目录编辑历史失败", e))?;
        tx.execute("DELETE FROM catalog_edit_log", [])
            .map_err(|e| crate::db::db_err("清空目录编辑历史失败", e))?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交清空目录编辑历史失败", e))?;
        Ok(count.max(0) as usize)
    })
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
    push("页次", &before.page.to_string(), &after.page.to_string());
    out
}

/// 现在的时间戳（本地时间，`YYYY-MM-DD HH:MM:SS`）。
pub fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// 首次升级时把旧 `catalog_edits.json` 导进 `catalog_edit_log`（表非空就跳过）。
pub(crate) fn import_legacy(conn: &mut Connection, path: &Path) -> Result<usize, String> {
    let existing: i64 = conn
        .query_row("SELECT COUNT(*) FROM catalog_edit_log", [], |row| row.get(0))
        .map_err(|e| crate::db::db_err("统计目录编辑历史失败", e))?;
    if existing > 0 {
        return Ok(0);
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(0);
    };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&text) else {
        return Ok(0);
    };
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| crate::db::db_err("开始导入目录编辑历史事务失败", e))?;
    let mut count = 0usize;
    for item in items {
        let at = item.get("at").and_then(Value::as_str).unwrap_or_default();
        let code = item.get("code").and_then(Value::as_str).unwrap_or_default();
        let detail = item.to_string();
        tx.execute(
            "INSERT INTO catalog_edit_log(at, code, action, detail_json)
             VALUES (?1, ?2, 'edit', ?3)",
            params![at, code, detail],
        )
        .map_err(|e| crate::db::db_err("导入目录编辑历史失败", e))?;
        count += 1;
    }
    tx.commit()
        .map_err(|e| crate::db::db_err("提交目录编辑历史导入失败", e))?;
    Ok(count)
}