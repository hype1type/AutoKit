//! 孔位表、导线表与原理图版面的 SQLite 读写。

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use crate::harness::*;

pub(crate) fn load_pins_conn(
    conn: &Connection,
    harness_id: &str,
    connector: &str,
) -> Result<PinSet, String> {
    let mut set = PinSet {
        connector: connector.to_string(),
        configs: std::collections::BTreeMap::new(),
    };
    let mut configs = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT config FROM connector_pin_config
                 WHERE harness_id = ?1 AND connector_id = ?2 ORDER BY ord, config",
            )
            .map_err(|e| crate::db::db_err("读取孔位配置失败", e))?;
        let rows = stmt
            .query_map(params![harness_id, connector], |r| r.get::<_, String>(0))
            .map_err(|e| crate::db::db_err("读取孔位配置失败", e))?;
        for row in rows {
            configs.push(row.map_err(|e| crate::db::db_err("读取孔位配置失败", e))?);
        }
    }
    for config in configs {
        let mut pins = Vec::new();
        let mut stmt = conn
            .prepare(
                "SELECT no, state, signal, code, description, desc_src, kind, direction,
                        current_ma, wire, terminal, fuse, fuse_terminal, ground,
                        device_id, device_port, remark
                 FROM connector_pin
                 WHERE harness_id = ?1 AND connector_id = ?2 AND config = ?3
                 ORDER BY ord, no",
            )
            .map_err(|e| crate::db::db_err("读取孔位失败", e))?;
        let rows = stmt
            .query_map(params![harness_id, connector, &config], |r| {
                let state: String = r.get(1)?;
                let fuse_terminal: String = r.get(12)?;
                Ok(Pin {
                    no: r.get(0)?,
                    state: PinState::parse(&state).as_str().to_string(),
                    signal: r.get(2)?,
                    code: r.get(3)?,
                    desc: r.get(4)?,
                    desc_src: r.get(5)?,
                    kind: r.get(6)?,
                    dir: r.get(7)?,
                    current_ma: r.get(8)?,
                    wire: r.get(9)?,
                    terminal: r.get(10)?,
                    fuse: r.get(11)?,
                    fuse_terminal: Pin::normalize_fuse_terminal(&fuse_terminal),
                    ground: r.get(13)?,
                    device_id: r.get(14)?,
                    device_port: r.get(15)?,
                    remark: r.get(16)?,
                })
            })
            .map_err(|e| crate::db::db_err("读取孔位失败", e))?;
        for row in rows {
            pins.push(row.map_err(|e| crate::db::db_err("读取孔位失败", e))?);
        }
        set.configs.insert(config, pins);
    }
    Ok(set)
}

pub(crate) fn save_pins_conn(
    conn: &Connection,
    harness_id: &str,
    set: &PinSet,
) -> Result<(), String> {
    if set.connector.trim().is_empty() {
        return Err("孔位表没有接插件 id".to_string());
    }
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM connector WHERE harness_id = ?1 AND id = ?2",
            params![harness_id, set.connector],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| crate::db::db_err("查询接插件失败", e))?;
    if exists.is_none() {
        return Err(format!(
            "线束 {harness_id} 里没有接插件 {}，不能保存孔位",
            set.connector
        ));
    }
    conn.execute(
        "DELETE FROM connector_pin_config WHERE harness_id = ?1 AND connector_id = ?2",
        params![harness_id, set.connector],
    )
    .map_err(|e| crate::db::db_err("清理孔位配置失败", e))?;
    for (config_ord, (config, pins)) in set.configs.iter().enumerate() {
        conn.execute(
            "INSERT INTO connector_pin_config(harness_id, connector_id, config, ord)
             VALUES (?1, ?2, ?3, ?4)",
            params![harness_id, set.connector, config, config_ord as i64],
        )
        .map_err(|e| crate::db::db_err("写入孔位配置失败", e))?;
        for (ord, pin) in pins.iter().enumerate() {
            conn.execute(
                "INSERT INTO connector_pin(
                    harness_id, connector_id, config, no, state, signal, code, description,
                    desc_src, kind, direction, current_ma, wire, terminal, fuse,
                    fuse_terminal, ground, device_id, device_port, remark, ord
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                           ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
                params![
                    harness_id,
                    set.connector,
                    config,
                    pin.no,
                    pin.state,
                    pin.signal,
                    pin.code,
                    pin.desc,
                    pin.desc_src,
                    pin.kind,
                    pin.dir,
                    pin.current_ma,
                    pin.wire,
                    pin.terminal,
                    pin.fuse,
                    pin.fuse_terminal,
                    pin.ground,
                    pin.device_id,
                    pin.device_port,
                    pin.remark,
                    ord as i64
                ],
            )
            .map_err(|e| crate::db::db_err("写入孔位失败", e))?;
        }
    }
    Ok(())
}

pub(crate) fn load_pins_by_id(harness_id: &str, connector: &str) -> Result<PinSet, String> {
    crate::db::with_conn(|conn| load_pins_conn(conn, harness_id, connector))
}

/// 一条线束的全部孔位表：在同一个连接里逐个接插件读，避免每个接插件重开数据库。
pub(crate) fn load_pins_conn_all(
    conn: &Connection,
    harness_id: &str,
    connectors: &[String],
) -> Result<std::collections::BTreeMap<String, PinSet>, String> {
    let mut sets = std::collections::BTreeMap::new();
    for connector in connectors {
        sets.insert(
            connector.clone(),
            load_pins_conn(conn, harness_id, connector)?,
        );
    }
    Ok(sets)
}

pub(crate) fn load_all_pins_by_id(
    harness_id: &str,
    connectors: &[String],
) -> Result<std::collections::BTreeMap<String, PinSet>, String> {
    crate::db::with_conn(|conn| load_pins_conn_all(conn, harness_id, connectors))
}

/// 孔位表 + 导线表一次读完（器件页 / 配对索引 / 电源汇总都吃这一份）。
pub(crate) fn load_tables_by_id(
    harness_id: &str,
    connectors: &[String],
) -> Result<(std::collections::BTreeMap<String, PinSet>, Vec<Wire>), String> {
    crate::db::with_conn(|conn| {
        let pins = load_pins_conn_all(conn, harness_id, connectors)?;
        let wires = load_wires_conn(conn, harness_id)?;
        Ok((pins, wires))
    })
}

pub(crate) fn save_pins(harness_id: &str, set: &PinSet) -> Result<(), String> {
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始保存孔位事务失败", e))?;
        save_pins_conn(&tx, harness_id, set)?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交孔位保存失败", e))?;
        Ok(())
    })
}

pub(crate) fn clear_pins(harness_id: &str) -> Result<(), String> {
    crate::db::with_conn(|conn| {
        conn.execute(
            "DELETE FROM connector_pin_config WHERE harness_id = ?1",
            params![harness_id],
        )
        .map_err(|e| crate::db::db_err("清理线束孔位失败", e))?;
        Ok(())
    })
}

pub(crate) fn load_wires_conn(conn: &Connection, harness_id: &str) -> Result<Vec<Wire>, String> {
    let mut wires = Vec::new();
    let mut stmt = conn
        .prepare(
            "SELECT id, no, from_connector, from_pin, from_node, to_connector, to_pin,
                    to_node, wire, color, color2, length_mm, length_src, group_id, remark
             FROM wire WHERE harness_id = ?1 ORDER BY ord, id",
        )
        .map_err(|e| crate::db::db_err("读取导线失败", e))?;
    let rows = stmt
        .query_map(params![harness_id], |r| {
            Ok(Wire {
                id: r.get(0)?,
                no: r.get(1)?,
                from_connector: r.get(2)?,
                from_pin: r.get(3)?,
                from_node: r.get(4)?,
                to_connector: r.get(5)?,
                to_pin: r.get(6)?,
                to_node: r.get(7)?,
                wire: r.get(8)?,
                color: r.get(9)?,
                color2: r.get(10)?,
                length_mm: r.get(11)?,
                length_src: r.get(12)?,
                group: r.get(13)?,
                segments: Vec::new(),
                remark: r.get(14)?,
            })
        })
        .map_err(|e| crate::db::db_err("读取导线失败", e))?;
    for row in rows {
        let mut wire = row.map_err(|e| crate::db::db_err("读取导线失败", e))?;
        let mut seg_stmt = conn
            .prepare(
                "SELECT segment_id FROM wire_segment
                 WHERE harness_id = ?1 AND wire_id = ?2 ORDER BY ord",
            )
            .map_err(|e| crate::db::db_err("读取导线路径失败", e))?;
        let seg_rows = seg_stmt
            .query_map(params![harness_id, &wire.id], |r| r.get::<_, String>(0))
            .map_err(|e| crate::db::db_err("读取导线路径失败", e))?;
        for seg in seg_rows {
            wire.segments
                .push(seg.map_err(|e| crate::db::db_err("读取导线路径失败", e))?);
        }
        wires.push(wire);
    }
    Ok(wires)
}

pub(crate) fn save_wires_conn(
    conn: &Connection,
    harness_id: &str,
    wires: &[Wire],
) -> Result<(), String> {
    conn.execute("DELETE FROM wire WHERE harness_id = ?1", params![harness_id])
        .map_err(|e| crate::db::db_err("清空导线失败", e))?;
    for (ord, wire) in wires.iter().enumerate() {
        conn.execute(
            "INSERT INTO wire(
                harness_id, id, no, from_connector, from_pin, from_node, to_connector,
                to_pin, to_node, wire, color, color2, length_mm, length_src, group_id,
                remark, ord
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                       ?15, ?16, ?17)",
            params![
                harness_id,
                wire.id,
                wire.no,
                wire.from_connector,
                wire.from_pin,
                wire.from_node,
                wire.to_connector,
                wire.to_pin,
                wire.to_node,
                wire.wire,
                wire.color,
                wire.color2,
                wire.length_mm,
                wire.length_src,
                wire.group,
                wire.remark,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入导线失败", e))?;
        for (seg_ord, seg) in wire.segments.iter().enumerate() {
            conn.execute(
                "INSERT INTO wire_segment(harness_id, wire_id, ord, segment_id)
                 VALUES (?1, ?2, ?3, ?4)",
                params![harness_id, wire.id, seg_ord as i64, seg],
            )
            .map_err(|e| crate::db::db_err("写入导线路径失败", e))?;
        }
    }
    Ok(())
}

pub(crate) fn load_wires_by_id(harness_id: &str) -> Result<Vec<Wire>, String> {
    crate::db::with_conn(|conn| load_wires_conn(conn, harness_id))
}

pub(crate) fn save_wires(harness_id: &str, wires: &[Wire]) -> Result<(), String> {
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始保存导线事务失败", e))?;
        save_wires_conn(&tx, harness_id, wires)?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交导线保存失败", e))?;
        Ok(())
    })
}

pub(crate) fn load_layout(project: &str, harness_id: &str) -> Option<Value> {
    crate::db::with_conn(|conn| {
        let text: Option<String> = conn
            .query_row(
                "SELECT l.layout_json FROM harness_layout l
                 JOIN harness h ON h.id = l.harness_id
                 WHERE h.id = ?1 AND h.project_id = ?2",
                params![harness_id, project],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| crate::db::db_err("读取原理图版面失败", e))?;
        Ok(text.and_then(|raw| serde_json::from_str::<Value>(&raw).ok()))
    })
    .ok()
    .flatten()
}

pub(crate) fn save_layout_value_conn(
    conn: &Connection,
    harness_id: &str,
    layout: &Value,
) -> Result<(), String> {
    let text =
        serde_json::to_string(layout).map_err(|e| format!("序列化原理图版面失败：{e}"))?;
    conn.execute(
        "INSERT INTO harness_layout(harness_id, layout_json, updated_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(harness_id) DO UPDATE SET
            layout_json = excluded.layout_json, updated_at = excluded.updated_at",
        params![harness_id, text, crate::db::now_ts()],
    )
    .map_err(|e| crate::db::db_err("写入原理图版面失败", e))?;
    Ok(())
}

pub(crate) fn save_layout(
    project: &str,
    harness_id: &str,
    layout: &Value,
) -> Result<Value, String> {
    let mut doc = crate::harness::schematic_layout::normalize(layout);
    // 只写 A3 坐标时不要冲掉同记录里的线束图版面（反之亦然）。
    if doc.get("harnessBoard").is_none() {
        if let Some(board) = load_layout(project, harness_id)
            .and_then(|old| old.get("harnessBoard").cloned())
            .filter(|item| item.is_object())
        {
            doc["harnessBoard"] = board;
        }
    }
    write_layout_doc(project, harness_id, &doc)?;
    Ok(doc)
}

/// 直接覆盖整份版面文档（不做字段合并，调用方负责保留需要的字段）。
pub(crate) fn write_layout_doc(project: &str, harness_id: &str, doc: &Value) -> Result<(), String> {
    let _ = project;
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始保存原理图版面事务失败", e))?;
        save_layout_value_conn(&tx, harness_id, doc)?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交原理图版面失败", e))?;
        Ok(())
    })
}