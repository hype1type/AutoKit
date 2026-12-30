//! 接插件库的 SQLite 读写（`electric_part`）。

use rusqlite::{params, Connection};

use super::*;

pub(super) fn load_default() -> Electric {
    match crate::db::with_conn(load_from_conn) {
        Ok(mut electric) => {
            electric.db_backed = true;
            electric
        }
        Err(_) => Electric::load(paths::electric_file()),
    }
}

fn load_from_conn(conn: &mut Connection) -> Result<Electric, String> {
    let mut electric = Electric {
        path: paths::electric_file(),
        parts: std::collections::BTreeMap::new(),
        meta: serde_json::Value::Null,
        db_backed: true,
    };
    if let Some(text) = crate::db::meta_get(conn, "electric_meta")? {
        electric.meta = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    }
    let mut stmt = conn
        .prepare(
            "SELECT code, name, kind, group_name, series, cavities, gender,
                    wire_lo, wire_hi, rated_current_ma, sealing, fits_json, remark
             FROM electric_part ORDER BY code",
        )
        .map_err(|e| crate::db::db_err("读取接插件库失败", e))?;
    let rows = stmt
        .query_map([], |row| {
            let kind: String = row.get(2)?;
            let fits_json: String = row.get(11)?;
            Ok(ElectricPart {
                code: row.get(0)?,
                name: row.get(1)?,
                kind: PartKind::parse(&kind),
                group: row.get(3)?,
                series: row.get(4)?,
                cavities: row.get(5)?,
                gender: row.get(6)?,
                wire_lo: row.get(7)?,
                wire_hi: row.get(8)?,
                rated_current_ma: row.get(9)?,
                sealing: row.get(10)?,
                fits: serde_json::from_str(&fits_json).unwrap_or_default(),
                remark: row.get(12)?,
            })
        })
        .map_err(|e| crate::db::db_err("读取接插件库失败", e))?;
    for row in rows {
        let part = row.map_err(|e| crate::db::db_err("读取接插件物料失败", e))?;
        electric.parts.insert(norm_key(&part.code), part);
    }
    Ok(electric)
}

/// 用一份完整接插件库覆盖数据库内容。
pub(crate) fn replace_electric(conn: &Connection, electric: &Electric) -> Result<(), String> {
    conn.execute("DELETE FROM electric_part", [])
        .map_err(|e| crate::db::db_err("清空接插件库失败", e))?;
    let now = crate::db::now_ts();
    for part in electric.parts.values() {
        let fits = serde_json::to_string(&part.fits)
            .map_err(|e| format!("序列化适配列表失败：{e}"))?;
        conn.execute(
            "INSERT INTO electric_part(
                code, name, kind, group_name, series, cavities, gender,
                wire_lo, wire_hi, rated_current_ma, sealing, fits_json, remark, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                part.code,
                part.name,
                part.kind.as_str(),
                part.group,
                part.series,
                part.cavities,
                part.gender,
                part.wire_lo,
                part.wire_hi,
                part.rated_current_ma,
                part.sealing,
                fits,
                part.remark,
                now
            ],
        )
        .map_err(|e| crate::db::db_err("写入接插件物料失败", e))?;
    }
    let meta_text = serde_json::to_string(&electric.meta)
        .map_err(|e| format!("序列化接插件库元信息失败：{e}"))?;
    crate::db::meta_set(conn, "electric_meta", &meta_text)?;
    Ok(())
}

pub(super) fn save_default(electric: &Electric) -> Result<(), String> {
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始保存接插件库事务失败", e))?;
        // 覆盖式保存：接插件物料数量少，整体替换避免增删改逐条分支不一致。
        tx.execute("DELETE FROM electric_part", [])
            .map_err(|e| crate::db::db_err("清空接插件库失败", e))?;
        let now = crate::db::now_ts();
        for part in electric.parts.values() {
            let fits = serde_json::to_string(&part.fits)
                .map_err(|e| format!("序列化适配列表失败：{e}"))?;
            tx.execute(
                "INSERT INTO electric_part(
                    code, name, kind, group_name, series, cavities, gender,
                    wire_lo, wire_hi, rated_current_ma, sealing, fits_json, remark, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    part.code,
                    part.name,
                    part.kind.as_str(),
                    part.group,
                    part.series,
                    part.cavities,
                    part.gender,
                    part.wire_lo,
                    part.wire_hi,
                    part.rated_current_ma,
                    part.sealing,
                    fits,
                    part.remark,
                    now
                ],
            )
            .map_err(|e| crate::db::db_err("写入接插件物料失败", e))?;
        }
        let meta_text = serde_json::to_string(&electric.meta)
            .map_err(|e| format!("序列化接插件库元信息失败：{e}"))?;
        crate::db::meta_set(&tx, "electric_meta", &meta_text)?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交接插件库保存失败", e))?;
        Ok(())
    })
}

