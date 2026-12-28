//! 项目派生：在数据库里复制当前设计，并重新分配线束 id / 配对件前缀。

use rusqlite::{params, Connection, OptionalExtension};

use crate::harness::*;
use super::{
    insert_devices_conn, insert_logical_wires_conn, insert_power_conn, insert_project_conn,
    load_devices_conn, load_harness_conn, load_logical_wires_conn, load_pins_conn,
    load_power_conn, load_wires_conn, save_harness_conn, save_layout_value_conn,
    save_pins_conn, save_wires_conn,
};

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub(crate) fn clone_project(
    from: &str,
    code: &str,
    name: &str,
) -> Result<(Project, usize), String> {
    require_project(from)?;
    let code = code.trim();
    if code.is_empty() {
        return Err("项目代号不能空（P01 / X01）".to_string());
    }
    if name.trim().is_empty() {
        return Err("项目名称不能空".to_string());
    }
    let all = load_projects();
    if all.iter().any(|item| item.code.eq_ignore_ascii_case(code)) {
        return Err(format!("代号 {code} 已经有一个项目了"));
    }
    let id = next_id(all.iter().map(|item| item.id.as_str()), "p-");
    let project = Project {
        id,
        code: code.to_string(),
        name: name.trim().to_string(),
        note: format!("派生自 {from}"),
        created: today(),
    };
    let (count, harness_map) = crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始派生项目事务失败", e))?;
        insert_project_conn(&tx, &project)?;

        let devices = load_devices_conn(&tx, from)?;
        insert_devices_conn(&tx, &project.id, &devices)?;
        let wires = load_logical_wires_conn(&tx, from)?;
        insert_logical_wires_conn(&tx, &project.id, &wires)?;
        let power = load_power_conn(&tx, from)?;
        insert_power_conn(&tx, &project.id, &power)?;

        let mut old_ids = Vec::new();
        {
            let mut stmt = tx
                .prepare("SELECT id FROM harness WHERE project_id = ?1 ORDER BY code, id")
                .map_err(|e| crate::db::db_err("读取项目线束失败", e))?;
            let rows = stmt
                .query_map(params![from], |r| r.get::<_, String>(0))
                .map_err(|e| crate::db::db_err("读取项目线束失败", e))?;
            for row in rows {
                old_ids.push(row.map_err(|e| crate::db::db_err("读取项目线束失败", e))?);
            }
        }
        let mut taken = query_all_harness_ids(&tx)?;
        let mut map = std::collections::BTreeMap::new();
        for old in &old_ids {
            let new_id = next_id(taken.iter().map(String::as_str), "h-");
            taken.push(new_id.clone());
            map.insert(old.clone(), new_id);
        }

        for old_id in &old_ids {
            let Some(new_id) = map.get(old_id) else {
                continue;
            };
            let original = load_harness_conn(&tx, old_id, Some(from))?;
            let mut cloned = original.clone();
            cloned.id = new_id.clone();
            cloned.path = Some(project_dir(&project.id).join(new_id));
            cloned.db_backed = true;
            for connector in &mut cloned.connectors {
                let Some((head, tail)) = connector.mate.split_once('/') else {
                    continue;
                };
                if let Some(renamed) = map.get(head) {
                    connector.mate = format!("{renamed}/{tail}");
                }
            }
            save_harness_conn(&tx, &project.id, &cloned)?;

            for connector in &original.connectors {
                let pins = load_pins_conn(&tx, old_id, &connector.id)?;
                if !pins.configs.is_empty() {
                    save_pins_conn(&tx, new_id, &pins)?;
                }
            }
            let wires = load_wires_conn(&tx, old_id)?;
            save_wires_conn(&tx, new_id, &wires)?;
            if let Some(layout) = load_layout_json_conn(&tx, old_id)? {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(&layout) {
                    save_layout_value_conn(&tx, new_id, &value)?;
                }
            }
        }
        tx.commit()
            .map_err(|e| crate::db::db_err("提交派生项目失败", e))?;
        Ok((old_ids.len(), map))
    })?;
    crate::schematic_editor::store::copy_project_pages(from, &project.id, &harness_map)?;
    Ok((project, count))
}

fn query_all_harness_ids(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare("SELECT id FROM harness")
        .map_err(|e| crate::db::db_err("读取全部线束 id 失败", e))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| crate::db::db_err("读取全部线束 id 失败", e))?;
    let mut ids = Vec::new();
    for row in rows {
        ids.push(row.map_err(|e| crate::db::db_err("读取线束 id 失败", e))?);
    }
    Ok(ids)
}

fn load_layout_json_conn(conn: &Connection, harness_id: &str) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT layout_json FROM harness_layout WHERE harness_id = ?1",
        params![harness_id],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map_err(|e| crate::db::db_err("读取原理图版面失败", e))
}