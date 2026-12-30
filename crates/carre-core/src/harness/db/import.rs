//! 首次启动：把旧 JSON 文件里的数据一次性导入 SQLite。

use std::path::Path;

use rusqlite::{params, Connection};
use serde_json::Value;

use crate::catalog::Catalog;
use crate::connector_library::ConnectorLibrary;
use crate::harness::*;
use super::{
    insert_devices_conn, insert_logical_wires_conn, insert_power_conn, insert_project_conn,
    save_harness_conn, save_layout_value_conn, save_pins_conn, save_wires_conn,
};

fn read_json(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn import_devices(
    conn: &Connection,
    project: &str,
    dir: &Path,
) -> Result<(), String> {
    let Some(doc) = read_json(&dir.join("devices.json")) else {
        return Ok(());
    };
    let devices: Vec<Device> = list_at(&doc, "器件")
        .iter()
        .filter_map(Device::from_json)
        .collect();
    insert_devices_conn(conn, project, &devices)?;
    let logical: Vec<LogicalWire> = list_at(&doc, "逻辑导线")
        .iter()
        .filter_map(|raw| serde_json::from_value::<LogicalWire>(raw.clone()).ok())
        .map(|mut item| {
            item.normalize();
            item
        })
        .filter(|item| !item.id.is_empty())
        .collect();
    insert_logical_wires_conn(conn, project, &logical)?;
    Ok(())
}

fn import_power(conn: &Connection, project: &str, dir: &Path) -> Result<(), String> {
    let Some(doc) = read_json(&dir.join("power.json")) else {
        return Ok(());
    };
    let mut power = PowerSet {
        fuses: list_at(&doc, "保险丝")
            .iter()
            .filter_map(Fuse::from_json)
            .collect(),
        grounds: list_at(&doc, "接地点")
            .iter()
            .filter_map(GroundPoint::from_json)
            .collect(),
        boxes: list_at(&doc, "配电盒")
            .iter()
            .filter_map(|raw| serde_json::from_value::<DistributionBox>(raw.clone()).ok())
            .map(|mut item| {
                item.normalize();
                item
            })
            .filter(|item| !item.id.trim().is_empty())
            .collect(),
    };
    power
        .fuses
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    power
        .grounds
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    power
        .boxes
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    insert_power_conn(conn, project, &power)
}

fn import_harness_dir(
    conn: &Connection,
    project: &str,
    dir: &Path,
    fallback_id: &str,
) -> Result<bool, String> {
    let Some(doc) = read_json(&dir.join("meta.json")) else {
        return Ok(false);
    };
    let mut harness = Harness::from_meta_json(&doc, Some(dir.to_path_buf()), fallback_id)?;
    harness.id = fallback_id.to_string();
    if harness_exists_in_conn(conn, &harness.id)? {
        return Ok(false);
    }
    save_harness_conn(conn, project, &harness)?;
    for connector in &harness.connectors {
        let pins = harness.load_pins(&connector.id);
        if !pins.configs.is_empty() {
            save_pins_conn(conn, &harness.id, &pins)?;
        }
    }
    let wires = harness.load_wires();
    save_wires_conn(conn, &harness.id, &wires)?;
    if let Some(layout) = read_json(&dir.join("schematic-layout.json")) {
        let doc = schematic_layout::normalize(&layout);
        save_layout_value_conn(conn, &harness.id, &doc)?;
    }
    Ok(true)
}

fn harness_exists_in_conn(conn: &Connection, id: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare("SELECT 1 FROM harness WHERE id = ?1")
        .map_err(|e| crate::db::db_err("查询线束失败", e))?;
    let exists = stmt
        .query_map(params![id], |_| Ok(()))
        .map_err(|e| crate::db::db_err("查询线束失败", e))?
        .next()
        .transpose()
        .map_err(|e| crate::db::db_err("查询线束失败", e))?
        .is_some();
    Ok(exists)
}

/// 回收站还原项目：把快照目录里的内容导入数据库（项目行 + 器件/电源/线束）。
pub(crate) fn restore_project_snapshot(project: &Project, dir: &Path) -> Result<usize, String> {
    let count = crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始还原项目事务失败", e))?;
        let count = import_project(&tx, project, dir)?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交还原项目失败", e))?;
        Ok(count)
    })?;
    crate::schematic_editor::store::import_project_pages(&project.id, &dir.join("schematic"))?;
    Ok(count)
}

/// 回收站还原线束：把快照目录里的线束导入数据库。
pub(crate) fn restore_harness_snapshot(
    project: &str,
    harness: &Harness,
    dir: &Path,
) -> Result<(), String> {
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始还原线束事务失败", e))?;
        save_harness_conn(&tx, project, harness)?;
        for connector in &harness.connectors {
            let pins = harness.load_pins(&connector.id);
            if !pins.configs.is_empty() {
                save_pins_conn(&tx, &harness.id, &pins)?;
            }
        }
        let wires = harness.load_wires();
        save_wires_conn(&tx, &harness.id, &wires)?;
        if let Some(layout) = read_json(&dir.join("schematic-layout.json")) {
            let doc = schematic_layout::normalize(&layout);
            save_layout_value_conn(&tx, &harness.id, &doc)?;
        }
        tx.commit()
            .map_err(|e| crate::db::db_err("提交还原线束失败", e))?;
        Ok(())
    })
}

fn import_project(conn: &Connection, project: &Project, dir: &Path) -> Result<usize, String> {
    insert_project_conn(conn, project)?;
    import_devices(conn, &project.id, dir)?;
    import_power(conn, &project.id, dir)?;
    let mut ids: Vec<String> = Vec::new();
    if let Some(index) = read_json(&dir.join("index.json")) {
        for head in list_at(&index, "线束").iter().filter_map(HarnessHead::from_json) {
            if !head.id.trim().is_empty() {
                ids.push(head.id);
            }
        }
    }
    // 兜底：清单里漏掉但目录里实际存在的线束也一并导入。
    if let Ok(entries) = std::fs::read_dir(&dir) {
        let mut extra: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
            .filter(|name| name.starts_with("h-"))
            .collect();
        extra.sort();
        for id in extra {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    let mut count = 0usize;
    for id in ids {
        let harness_dir = dir.join(&id);
        if import_harness_dir(conn, &project.id, &harness_dir, &id)? {
            count += 1;
        }
    }
    Ok(count)
}

/// 执行一次性旧数据导入，返回给启动日志看的简短摘要。
pub(crate) fn import_legacy(conn: &mut Connection) -> Result<String, String> {
    let catalog = Catalog::load(crate::paths::catalog_file());
    let catalog_count = catalog.len();
    crate::catalog::db::replace_catalog(conn, &catalog)?;

    let connector_library = ConnectorLibrary::load(crate::paths::connector_library_file());
    let connector_library_count = connector_library.len();
    crate::connector_library::db::replace_connector_library(conn, &connector_library)?;

    let mut projects = 0usize;
    let mut harnesses = 0usize;
    let projects_file = read_json(&projects_path());
    if let Some(doc) = projects_file {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始导入项目事务失败", e))?;
        for project in list_at(&doc, "项目").iter().filter_map(Project::from_json) {
            let dir = project_dir(&project.id);
            if dir.is_dir() {
                harnesses += import_project(&tx, &project, &dir)?;
            } else {
                insert_project_conn(&tx, &project)?;
            }
            projects += 1;
        }
        tx.commit()
            .map_err(|e| crate::db::db_err("提交项目导入失败", e))?;
    }
    Ok(format!(
        "标准件 {catalog_count} 条、接插件物料 {connector_library_count} 条、项目 {projects} 个、线束 {harnesses} 条"
    ))
}
