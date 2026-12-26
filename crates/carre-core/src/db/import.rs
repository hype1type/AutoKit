//! 旧 JSON 数据的一次性导入编排。
//!
//! `import_legacy` 负责最早那批（标准件 / 电器件 / 线束项目）；`import_extended`
//! 负责后续补迁进 SQLite 的数据（三类代号册、目录编辑历史、`ui_extra` 业务键）。
//! 两者都按各自标记只跑一次，且兼容「旧库已迁移过、程序升级后才多出新表」的场景。

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde_json::Value;

use super::meta_get;

pub(super) fn import_legacy(conn: &mut Connection) -> Result<String, String> {
    crate::harness::db::import_legacy(conn)
}

/// 给旧库补跑后续新增的导入项；没有待迁移内容时返回空串。
pub(super) fn import_extended(conn: &mut Connection) -> Result<String, String> {
    let mut parts: Vec<String> = Vec::new();

    if meta_get(conn, "codebooks_imported")?.as_deref() != Some("1") {
        let terminal = crate::terminal::import_legacy(conn, &crate::paths::terminal_dir())?;
        let harness =
            crate::harness_code::import_legacy(conn, &crate::paths::harness_code_dir())?;
        let connector =
            crate::connector_code::import_legacy(conn, &crate::paths::connector_code_dir())?;
        let total = terminal + harness + connector;
        if total > 0 {
            parts.push(format!("代号册 {total} 册"));
        }
        super::meta_set(conn, "codebooks_imported", "1")?;
    }

    if meta_get(conn, "catalog_edits_imported")?.as_deref() != Some("1") {
        let path = crate::catalog_edit::file_path();
        let count = crate::catalog_edit::import_legacy(conn, &path)?;
        if count > 0 {
            parts.push(format!("目录编辑历史 {count} 条"));
        }
        super::meta_set(conn, "catalog_edits_imported", "1")?;
    }

    if meta_get(conn, "ui_extra_split_imported")?.as_deref() != Some("1") {
        let count = import_ui_extra(conn)?;
        if count > 0 {
            parts.push(format!("ui_extra 业务键 {count} 项"));
        }
        super::meta_set(conn, "ui_extra_split_imported", "1")?;
    }

    Ok(parts.join("、"))
}

/// 把 `ui_extra.json` 里的业务键搬进 `ui_kv`，本机界面偏好留在原 JSON。
fn import_ui_extra(conn: &mut Connection) -> Result<usize, String> {
    let path = crate::paths::data_dir().join("ui_extra.json");
    let Ok(original) = std::fs::read_to_string(&path) else {
        return Ok(0);
    };
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&original) else {
        return Ok(0);
    };
    let mut local: BTreeMap<String, Value> = BTreeMap::new();
    let mut moved: Vec<(String, Value)> = Vec::new();
    for (key, value) in map {
        if super::ui_extra_key_is_db(&key) {
            moved.push((key, value));
        } else {
            local.insert(key, value);
        }
    }
    if moved.is_empty() {
        return Ok(0);
    }
    let count = moved.len();
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| super::db_err("开始导入 ui_extra 事务失败", e))?;
    for (key, value) in &moved {
        super::ui_kv_set_conn(&tx, key, value)?;
    }
    tx.commit()
        .map_err(|e| super::db_err("提交 ui_extra 导入失败", e))?;

    // 迁移前留一份原文件备份，再把本机偏好写回原 JSON（业务键不再留在文件里）。
    let backup = crate::paths::data_dir().join(".migrate_backup");
    std::fs::create_dir_all(&backup).map_err(|e| format!("建迁移备份目录失败：{e}"))?;
    let backup_file = backup.join("ui_extra.json");
    if !backup_file.exists() {
        crate::catalog::write_atomic(&backup_file, original.as_bytes())?;
    }
    let text = serde_json::to_string_pretty(&local).map_err(|e| format!("序列化失败：{e}"))?;
    crate::catalog::write_atomic(&path, text.as_bytes())?;
    Ok(count)
}