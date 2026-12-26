//! 标准件库的 SQLite 读写（`catalog_part` / `catalog_group_*`）。

use rusqlite::{params, Connection};

use super::*;

pub(super) fn load_default() -> Catalog {
    match crate::db::with_conn(load_from_conn) {
        Ok(mut catalog) => {
            catalog.db_backed = true;
            catalog
        }
        Err(_) => Catalog::load(paths::catalog_file()),
    }
}

fn load_from_conn(conn: &mut Connection) -> Result<Catalog, String> {
    let mut catalog = Catalog {
        path: paths::catalog_file(),
        entries: std::collections::BTreeMap::new(),
        codes_by_len: Vec::new(),
        meta: serde_json::Value::Null,
        groups: GroupOverrides::default(),
        groups_path: paths::page_groups_file(),
        db_backed: true,
    };
    if let Some(text) = crate::db::meta_get(conn, "catalog_meta")? {
        catalog.meta = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    }
    {
        let mut stmt = conn
            .prepare(
                "SELECT code, name, standard, remark, page
                 FROM catalog_part ORDER BY code",
            )
            .map_err(|e| crate::db::db_err("读取标准件库失败", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(CatalogEntry {
                    code: row.get(0)?,
                    name: row.get(1)?,
                    standard: row.get(2)?,
                    remark: row.get(3)?,
                    page: row.get(4)?,
                })
            })
            .map_err(|e| crate::db::db_err("读取标准件库失败", e))?;
        for row in rows {
            let entry = row.map_err(|e| crate::db::db_err("读取标准件条目失败", e))?;
            catalog.entries.insert(entry.code.clone(), entry);
        }
    }
    catalog.rebuild_index();
    {
        let mut stmt = conn
            .prepare("SELECT code, group_key FROM catalog_group_member")
            .map_err(|e| crate::db::db_err("读取标准件分组失败", e))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|e| crate::db::db_err("读取标准件分组失败", e))?;
        for row in rows {
            let (code, group) = row.map_err(|e| crate::db::db_err("读取标准件分组失败", e))?;
            catalog.groups.by_code.insert(code, group);
        }
    }
    {
        let mut stmt = conn
            .prepare("SELECT group_key, purpose, code FROM catalog_group_share")
            .map_err(|e| crate::db::db_err("读取组共用失败", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| crate::db::db_err("读取组共用失败", e))?;
        for row in rows {
            let (group, purpose, code) =
                row.map_err(|e| crate::db::db_err("读取组共用失败", e))?;
            catalog
                .groups
                .share
                .entry(group)
                .or_default()
                .insert(purpose, code);
        }
    }
    Ok(catalog)
}

/// 用一份完整目录覆盖数据库内容（首次导入 / 全量重建用）。
pub(crate) fn replace_catalog(conn: &Connection, catalog: &Catalog) -> Result<(), String> {
    conn.execute("DELETE FROM catalog_group_share", [])
        .map_err(|e| crate::db::db_err("清空组共用失败", e))?;
    conn.execute("DELETE FROM catalog_group_member", [])
        .map_err(|e| crate::db::db_err("清空标准件分组失败", e))?;
    conn.execute("DELETE FROM catalog_part", [])
        .map_err(|e| crate::db::db_err("清空标准件库失败", e))?;
    let now = crate::db::now_ts();
    for entry in catalog.entries.values() {
        conn.execute(
            "INSERT INTO catalog_part(code, name, standard, remark, page, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                entry.code,
                entry.name,
                entry.standard,
                entry.remark,
                entry.page,
                now
            ],
        )
        .map_err(|e| crate::db::db_err("写入标准件条目失败", e))?;
    }
    for (code, group) in &catalog.groups.by_code {
        conn.execute(
            "INSERT INTO catalog_group_member(code, group_key) VALUES (?1, ?2)",
            params![code, group],
        )
        .map_err(|e| crate::db::db_err("写入标准件分组失败", e))?;
    }
    for (group, purposes) in &catalog.groups.share {
        for (purpose, code) in purposes {
            conn.execute(
                "INSERT INTO catalog_group_share(group_key, purpose, code) VALUES (?1, ?2, ?3)",
                params![group, purpose, code],
            )
            .map_err(|e| crate::db::db_err("写入组共用失败", e))?;
        }
    }
    let meta_text = serde_json::to_string(&catalog.meta)
        .map_err(|e| format!("序列化目录元信息失败：{e}"))?;
    crate::db::meta_set(conn, "catalog_meta", &meta_text)?;
    Ok(())
}

pub(super) fn update_entry(
    catalog: &mut Catalog,
    code: &str,
    name: &str,
    standard: &str,
    remark: &str,
    page: i64,
) -> Result<(), String> {
    let key = code.trim().to_uppercase();
    let loaded = crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始更新标准件事务失败", e))?;
        let changed = tx
            .execute(
                "UPDATE catalog_part
                 SET name = ?2, standard = ?3, remark = ?4, page = ?5, updated_at = ?6
                 WHERE code = ?1",
                params![key, name, standard, remark, page.max(0), crate::db::now_ts()],
            )
            .map_err(|e| crate::db::db_err("更新标准件条目失败", e))?;
        if changed == 0 {
            return Err(format!("标准件库里没有「{code}」"));
        }
        tx.commit()
            .map_err(|e| crate::db::db_err("提交标准件更新失败", e))?;
        load_from_conn(conn)
    })?;
    *catalog = loaded;
    catalog.db_backed = true;
    Ok(())
}

pub(super) fn save_groups(catalog: &Catalog) -> Result<(), String> {
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始保存分组事务失败", e))?;
        tx.execute("DELETE FROM catalog_group_share", [])
            .map_err(|e| crate::db::db_err("清空组共用失败", e))?;
        tx.execute("DELETE FROM catalog_group_member", [])
            .map_err(|e| crate::db::db_err("清空标准件分组失败", e))?;
        for (code, group) in &catalog.groups.by_code {
            tx.execute(
                "INSERT INTO catalog_group_member(code, group_key) VALUES (?1, ?2)",
                params![code, group],
            )
            .map_err(|e| crate::db::db_err("写入标准件分组失败", e))?;
        }
        for (group, purposes) in &catalog.groups.share {
            for (purpose, code) in purposes {
                tx.execute(
                    "INSERT INTO catalog_group_share(group_key, purpose, code) VALUES (?1, ?2, ?3)",
                    params![group, purpose, code],
                )
                .map_err(|e| crate::db::db_err("写入组共用失败", e))?;
            }
        }
        tx.commit()
            .map_err(|e| crate::db::db_err("提交分组保存失败", e))?;
        Ok(())
    })
}