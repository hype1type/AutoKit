//! 项目清单、器件（含逻辑导线）的项目级持久化。

use rusqlite::{params, Connection};

use crate::harness::*;

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub(crate) fn file_projects() -> Vec<Project> {
    let Ok(text) = std::fs::read_to_string(projects_path()) else {
        return Vec::new();
    };
    let Ok(doc) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    list_at(&doc, "项目")
        .iter()
        .filter_map(Project::from_json)
        .collect()
}

pub(crate) fn load_projects() -> Vec<Project> {
    match crate::db::with_conn(|conn| {
        let mut stmt = conn
            .prepare("SELECT id, code, name, note, created FROM harness_project")
            .map_err(|e| crate::db::db_err("读取项目清单失败", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Project {
                    id: row.get(0)?,
                    code: row.get(1)?,
                    name: row.get(2)?,
                    note: row.get(3)?,
                    created: row.get(4)?,
                })
            })
            .map_err(|e| crate::db::db_err("读取项目清单失败", e))?;
        let mut list = Vec::new();
        for row in rows {
            list.push(row.map_err(|e| crate::db::db_err("读取项目失败", e))?);
        }
        list.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
        Ok(list)
    }) {
        Ok(list) => list,
        Err(_) => file_projects(),
    }
}

pub(crate) fn insert_project_conn(conn: &Connection, project: &Project) -> Result<(), String> {
    conn.execute(
        "INSERT INTO harness_project(id, code, name, note, created)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET
            code = excluded.code, name = excluded.name,
            note = excluded.note, created = excluded.created",
        params![project.id, project.code, project.name, project.note, project.created],
    )
    .map_err(|e| crate::db::db_err("写入项目失败", e))?;
    Ok(())
}

pub(crate) fn save_projects(projects: &mut [Project]) -> Result<(), String> {
    projects.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始保存项目清单事务失败", e))?;
        let keep: Vec<String> = projects.iter().map(|p| p.id.clone()).collect();
        {
            let mut stmt = tx
                .prepare("SELECT id FROM harness_project")
                .map_err(|e| crate::db::db_err("读取项目清单失败", e))?;
            let ids: Vec<String> = stmt
                .query_map([], |row| row.get(0))
                .map_err(|e| crate::db::db_err("读取项目清单失败", e))?
                .filter_map(Result::ok)
                .collect();
            for id in ids {
                if !keep.contains(&id) {
                    tx.execute("DELETE FROM harness_project WHERE id = ?1", params![id])
                        .map_err(|e| crate::db::db_err("删除移出的项目失败", e))?;
                }
            }
        }
        for project in projects.iter() {
            insert_project_conn(&tx, project)?;
        }
        tx.commit()
            .map_err(|e| crate::db::db_err("提交项目清单失败", e))?;
        Ok(())
    })
}

pub(crate) fn create_project(code: &str, name: &str, note: &str) -> Result<Project, String> {
    let code = code.trim();
    if code.is_empty() {
        return Err("项目代号不能空（P01 / X01）".to_string());
    }
    if name.trim().is_empty() {
        return Err("项目名称不能空：写车型或阶段，方便以后认（P01 是谁）".to_string());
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
        note: note.trim().to_string(),
        created: today(),
    };
    crate::db::with_conn(|conn| insert_project_conn(conn, &project))?;
    Ok(project)
}

pub(crate) fn update_project(row: Project) -> Result<Project, String> {
    let all = load_projects();
    if !all.iter().any(|item| item.id == row.id) {
        return Err(format!("项目 {} 不在清单里", row.id));
    }
    let code = row.code.trim();
    if code.is_empty() {
        return Err("项目代号不能空".to_string());
    }
    if all
        .iter()
        .any(|item| item.id != row.id && item.code.eq_ignore_ascii_case(code))
    {
        return Err(format!("代号 {code} 已经有一个项目了"));
    }
    if row.name.trim().is_empty() {
        return Err("项目名称不能空".to_string());
    }
    let saved = Project {
        code: code.to_string(),
        name: row.name.trim().to_string(),
        note: row.note.trim().to_string(),
        ..row
    };
    crate::db::with_conn(|conn| {
        conn.execute(
            "UPDATE harness_project SET code = ?2, name = ?3, note = ?4 WHERE id = ?1",
            params![saved.id, saved.code, saved.name, saved.note],
        )
        .map_err(|e| crate::db::db_err("更新项目失败", e))?;
        Ok(())
    })?;
    Ok(saved)
}

pub(crate) fn delete_project_row(id: &str) -> Result<(), String> {
    crate::db::with_conn(|conn| {
        conn.execute("DELETE FROM harness_project WHERE id = ?1", params![id])
            .map_err(|e| crate::db::db_err("删除项目失败", e))?;
        Ok(())
    })
}

pub(crate) fn load_devices(project: &str) -> Vec<Device> {
    crate::db::with_conn(|conn| load_devices_conn(conn, project)).unwrap_or_default()
}

pub(crate) fn load_devices_conn(conn: &Connection, project: &str) -> Result<Vec<Device>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, tag, name, category, system_tag, location, coord,
                    functional_json, symbol_id, remark
             FROM project_device WHERE project_id = ?1 ORDER BY ord, tag, id",
        )
        .map_err(|e| crate::db::db_err("读取器件失败", e))?;
    let rows = stmt
        .query_map(params![project], |row| {
            let functional_json: String = row.get(7)?;
            Ok(Device {
                id: row.get(0)?,
                tag: row.get(1)?,
                name: row.get(2)?,
                category: row.get(3)?,
                system_tag: row.get(4)?,
                location: row.get(5)?,
                coord: row.get(6)?,
                functional: serde_json::from_str(&functional_json).unwrap_or_default(),
                symbol_id: row.get(8)?,
                remark: row.get(9)?,
            })
        })
        .map_err(|e| crate::db::db_err("读取器件失败", e))?;
    let mut list = Vec::new();
    for row in rows {
        list.push(row.map_err(|e| crate::db::db_err("读取器件失败", e))?);
    }
    Ok(list)
}

pub(crate) fn insert_devices_conn(
    conn: &Connection,
    project: &str,
    devices: &[Device],
) -> Result<(), String> {
    conn.execute(
        "DELETE FROM project_device WHERE project_id = ?1",
        params![project],
    )
    .map_err(|e| crate::db::db_err("清空项目器件失败", e))?;
    for (ord, device) in devices.iter().enumerate() {
        let functional = serde_json::to_string(&device.functional)
            .map_err(|e| format!("序列化器件功能定义失败：{e}"))?;
        conn.execute(
            "INSERT INTO project_device(
                project_id, id, tag, name, category, system_tag, location, coord,
                functional_json, symbol_id, remark, ord
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                project,
                device.id,
                device.tag,
                device.name,
                device.category,
                device.system_tag,
                device.location,
                device.coord,
                functional,
                device.symbol_id,
                device.remark,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入器件失败", e))?;
    }
    Ok(())
}

pub(crate) fn save_devices(project: &str, devices: &mut [Device]) -> Result<(), String> {
    devices.sort_by(|a, b| a.tag.cmp(&b.tag).then(a.id.cmp(&b.id)));
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始保存器件事务失败", e))?;
        insert_devices_conn(&tx, project, devices)?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交器件保存失败", e))?;
        Ok(())
    })
}

pub(crate) fn load_logical_wires(project: &str) -> Vec<LogicalWire> {
    crate::db::with_conn(|conn| load_logical_wires_conn(conn, project)).unwrap_or_default()
}

pub(crate) fn load_logical_wires_conn(
    conn: &Connection,
    project: &str,
) -> Result<Vec<LogicalWire>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, code, from_device, from_port, to_device, to_port, remark
             FROM logical_wire WHERE project_id = ?1 ORDER BY ord, code, id",
        )
        .map_err(|e| crate::db::db_err("读取逻辑导线失败", e))?;
    let rows = stmt
        .query_map(params![project], |row| {
            Ok(LogicalWire {
                id: row.get(0)?,
                code: row.get(1)?,
                from_device: row.get(2)?,
                from_port: row.get(3)?,
                to_device: row.get(4)?,
                to_port: row.get(5)?,
                remark: row.get(6)?,
            })
        })
        .map_err(|e| crate::db::db_err("读取逻辑导线失败", e))?;
    let mut list = Vec::new();
    for row in rows {
        let mut wire = row.map_err(|e| crate::db::db_err("读取逻辑导线失败", e))?;
        wire.normalize();
        if !wire.id.is_empty() {
            list.push(wire);
        }
    }
    Ok(list)
}

pub(crate) fn insert_logical_wires_conn(
    conn: &Connection,
    project: &str,
    wires: &[LogicalWire],
) -> Result<(), String> {
    conn.execute(
        "DELETE FROM logical_wire WHERE project_id = ?1",
        params![project],
    )
    .map_err(|e| crate::db::db_err("清空逻辑导线失败", e))?;
    for (ord, wire) in wires.iter().enumerate() {
        conn.execute(
            "INSERT INTO logical_wire(
                project_id, id, code, from_device, from_port, to_device, to_port, remark, ord
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                project,
                wire.id,
                wire.code,
                wire.from_device,
                wire.from_port,
                wire.to_device,
                wire.to_port,
                wire.remark,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入逻辑导线失败", e))?;
    }
    Ok(())
}

pub(crate) fn save_logical_wires(project: &str, wires: &mut [LogicalWire]) -> Result<(), String> {
    wires.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始保存逻辑导线事务失败", e))?;
        insert_logical_wires_conn(&tx, project, wires)?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交逻辑导线保存失败", e))?;
        Ok(())
    })
}

/// 器件与逻辑导线同事务落盘：绘制模式回写失败时两边一起回滚。
pub(crate) fn save_devices_and_logical_wires(
    project: &str,
    devices: &mut [Device],
    wires: &mut [LogicalWire],
) -> Result<(), String> {
    devices.sort_by(|a, b| a.tag.cmp(&b.tag).then(a.id.cmp(&b.id)));
    wires.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始回写事务失败", e))?;
        insert_devices_conn(&tx, project, devices)?;
        insert_logical_wires_conn(&tx, project, wires)?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交回写事务失败", e))?;
        Ok(())
    })
}

pub(crate) fn write_projects_file(projects: &mut [Project]) -> Result<(), String> {
    projects.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    let doc = serde_json::json!({
        "项目": projects.iter().map(Project::to_json).collect::<Vec<_>>(),
    });
    let text =
        serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化项目清单失败：{e}"))?;
    std::fs::create_dir_all(harness_root()).map_err(|e| format!("线束根目录建不出来：{e}"))?;
    crate::catalog::write_atomic(&projects_path(), text.as_bytes())
}