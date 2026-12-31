//! 线束主记录（meta / 接插件 / 节点 / 分支段 / 工艺附件 / 线组）与清单。

use rusqlite::{params, Connection, OptionalExtension};

use crate::harness::*;

#[derive(Default)]
struct HarnessRow {
    project_id: String,
    code: String,
    name: String,
    remark: String,
    drawings_json: String,
    drawing_props_json: String,
    node_seq: u32,
    segment_seq: u32,
}

fn read_harness_row(
    conn: &Connection,
    id: &str,
    project: Option<&str>,
) -> Result<Option<HarnessRow>, String> {
    let row = conn
        .query_row(
            "SELECT project_id, code, name, remark, drawings_json, drawing_props_json,
                    node_seq, segment_seq
             FROM harness WHERE id = ?1",
            params![id],
            |row| {
                Ok(HarnessRow {
                    project_id: row.get(0)?,
                    code: row.get(1)?,
                    name: row.get(2)?,
                    remark: row.get(3)?,
                    drawings_json: row.get(4)?,
                    drawing_props_json: row.get(5)?,
                    node_seq: row.get(6)?,
                    segment_seq: row.get(7)?,
                })
            },
        )
        .optional()
        .map_err(|e| crate::db::db_err("读取线束失败", e))?;
    if let Some(project) = project {
        if let Some(row) = row.as_ref() {
            if row.project_id != project {
                return Ok(None);
            }
        }
    }
    Ok(row)
}

pub(crate) fn load_harness_in(project: &str, id: &str) -> Result<Harness, String> {
    crate::db::with_conn(|conn| load_harness_conn(conn, id, Some(project)))
}

pub(crate) fn load_harness_any(id: &str) -> Result<Harness, String> {
    crate::db::with_conn(|conn| load_harness_conn(conn, id, None))
}

pub(crate) fn load_harness_conn(
    conn: &Connection,
    id: &str,
    project: Option<&str>,
) -> Result<Harness, String> {
    let Some(row) = read_harness_row(conn, id, project)? else {
        return Err(match project {
            Some(project) => format!("项目 {project} 里没有线束 {id}"),
            None => format!("没有线束 {id}：任何项目里都找不到它"),
        });
    };
    let drawings: Vec<String> =
        serde_json::from_str(&row.drawings_json).unwrap_or_default();
    let props_value: serde_json::Value =
        serde_json::from_str(&row.drawing_props_json).unwrap_or(serde_json::Value::Null);
    let drawing_props = DrawingProps::from_json(Some(&props_value));

    let mut revisions = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT version, date, description, by_name FROM harness_revision
                 WHERE harness_id = ?1 ORDER BY ord",
            )
            .map_err(|e| crate::db::db_err("读取修订记录失败", e))?;
        let rows = stmt
            .query_map(params![id], |r| {
                Ok(RevisionEntry {
                    version: r.get(0)?,
                    date: r.get(1)?,
                    description: r.get(2)?,
                    by: r.get(3)?,
                })
            })
            .map_err(|e| crate::db::db_err("读取修订记录失败", e))?;
        for r in rows {
            let entry = r.map_err(|e| crate::db::db_err("读取修订记录失败", e))?;
            if !entry.is_blank() {
                revisions.push(entry);
            }
        }
    }

    let mut connectors = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, code, name, device_id, role, model, cavities, mate, pin_map,
                        remark, view_side, pin_start, latch
                 FROM connector WHERE harness_id = ?1 ORDER BY ord, id",
            )
            .map_err(|e| crate::db::db_err("读取接插件失败", e))?;
        let rows = stmt
            .query_map(params![id], |r| {
                Ok(Connector {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    name: r.get(2)?,
                    device_id: r.get(3)?,
                    role: r.get(4)?,
                    model: r.get(5)?,
                    cavities: r.get(6)?,
                    mate: r.get(7)?,
                    pin_map: r.get(8)?,
                    sheets: Vec::new(),
                    remark: r.get(9)?,
                    view_side: r.get(10)?,
                    pin_start: r.get(11)?,
                    latch: r.get(12)?,
                })
            })
            .map_err(|e| crate::db::db_err("读取接插件失败", e))?;
        for r in rows {
            let mut item = r.map_err(|e| crate::db::db_err("读取接插件失败", e))?;
            item.sheets = load_connector_sheets(conn, id, &item.id)?;
            connectors.push(item);
        }
    }

    let mut nodes = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, kind, connector, name, remark, coord FROM node
                 WHERE harness_id = ?1 ORDER BY ord, id",
            )
            .map_err(|e| crate::db::db_err("读取节点失败", e))?;
        let rows = stmt
            .query_map(params![id], |r| {
                Ok(Node {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    connector: r.get(2)?,
                    name: r.get(3)?,
                    remark: r.get(4)?,
                    coord: r.get(5)?,
                })
            })
            .map_err(|e| crate::db::db_err("读取节点失败", e))?;
        for r in rows {
            nodes.push(r.map_err(|e| crate::db::db_err("读取节点失败", e))?);
        }
    }

    let mut segments = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, from_node, to_node, length_mm, length_src, wrap, direction
                 FROM segment WHERE harness_id = ?1 ORDER BY ord, id",
            )
            .map_err(|e| crate::db::db_err("读取分支段失败", e))?;
        let rows = stmt
            .query_map(params![id], |r| {
                Ok(Segment {
                    id: r.get(0)?,
                    from: r.get(1)?,
                    to: r.get(2)?,
                    length_mm: r.get(3)?,
                    length_src: r.get(4)?,
                    wrap: r.get(5)?,
                    dir: r.get(6)?,
                })
            })
            .map_err(|e| crate::db::db_err("读取分支段失败", e))?;
        for r in rows {
            segments.push(r.map_err(|e| crate::db::db_err("读取分支段失败", e))?);
        }
    }

    let fixed_points = load_fixed_points(conn, id)?;
    let protections = load_protections(conn, id)?;
    let attachments = load_attachments(conn, id)?;
    let groups = load_wire_groups(conn, id)?;

    let mut harness = Harness {
        id: id.to_string(),
        code: row.code,
        name: row.name,
        remark: row.remark,
        drawings,
        drawing_props,
        revisions,
        connectors,
        nodes,
        segments,
        fixed_points,
        protections,
        attachments,
        groups,
        node_seq: row.node_seq,
        segment_seq: row.segment_seq,
        path: Some(project_dir(&row.project_id).join(id)),
        db_backed: true,
    };
    harness.ensure_connector_nodes();
    Ok(harness)
}

fn load_connector_sheets(conn: &Connection, harness_id: &str, id: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT sheet FROM connector_sheet
             WHERE harness_id = ?1 AND connector_id = ?2 ORDER BY ord",
        )
        .map_err(|e| crate::db::db_err("读取图页标注失败", e))?;
    let rows = stmt
        .query_map(params![harness_id, id], |r| r.get::<_, String>(0))
        .map_err(|e| crate::db::db_err("读取图页标注失败", e))?;
    let mut list = Vec::new();
    for r in rows {
        list.push(r.map_err(|e| crate::db::db_err("读取图页标注失败", e))?);
    }
    Ok(list)
}

fn load_fixed_points(conn: &Connection, harness_id: &str) -> Result<Vec<FixedPoint>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, segment_id, position_mm, kind, code, name, orientation, remark
             FROM fixed_point WHERE harness_id = ?1 ORDER BY ord, id",
        )
        .map_err(|e| crate::db::db_err("读取固定点失败", e))?;
    let rows = stmt
        .query_map(params![harness_id], |r| {
            Ok(FixedPoint {
                id: r.get(0)?,
                segment_id: r.get(1)?,
                position_mm: r.get(2)?,
                kind: r.get(3)?,
                code: r.get(4)?,
                name: r.get(5)?,
                orientation: r.get(6)?,
                remark: r.get(7)?,
            })
        })
        .map_err(|e| crate::db::db_err("读取固定点失败", e))?;
    let mut list = Vec::new();
    for r in rows {
        list.push(r.map_err(|e| crate::db::db_err("读取固定点失败", e))?);
    }
    Ok(list)
}

fn load_protections(conn: &Connection, harness_id: &str) -> Result<Vec<Protection>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, segment_id, start_mm, end_mm, material, spec, color, overlap_pct, remark
             FROM protection WHERE harness_id = ?1 ORDER BY ord, id",
        )
        .map_err(|e| crate::db::db_err("读取包覆失败", e))?;
    let rows = stmt
        .query_map(params![harness_id], |r| {
            Ok(Protection {
                id: r.get(0)?,
                segment_id: r.get(1)?,
                start_mm: r.get(2)?,
                end_mm: r.get(3)?,
                material: r.get(4)?,
                spec: r.get(5)?,
                color: r.get(6)?,
                overlap_pct: r.get(7)?,
                remark: r.get(8)?,
            })
        })
        .map_err(|e| crate::db::db_err("读取包覆失败", e))?;
    let mut list = Vec::new();
    for r in rows {
        list.push(r.map_err(|e| crate::db::db_err("读取包覆失败", e))?);
    }
    Ok(list)
}

fn load_attachments(conn: &Connection, harness_id: &str) -> Result<Vec<Attachment>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, kind, code, name, qty, unit, remark FROM attachment
             WHERE harness_id = ?1 ORDER BY ord, id",
        )
        .map_err(|e| crate::db::db_err("读取附件失败", e))?;
    let rows = stmt
        .query_map(params![harness_id], |r| {
            Ok(Attachment {
                id: r.get(0)?,
                kind: r.get(1)?,
                code: r.get(2)?,
                name: r.get(3)?,
                qty: r.get(4)?,
                unit: r.get(5)?,
                remark: r.get(6)?,
            })
        })
        .map_err(|e| crate::db::db_err("读取附件失败", e))?;
    let mut list = Vec::new();
    for r in rows {
        list.push(r.map_err(|e| crate::db::db_err("读取附件失败", e))?);
    }
    Ok(list)
}

fn load_wire_groups(conn: &Connection, harness_id: &str) -> Result<Vec<WireGroup>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, code, name, kind, pitch_mm, shield, drain, remark FROM wire_group
             WHERE harness_id = ?1 ORDER BY ord, id",
        )
        .map_err(|e| crate::db::db_err("读取线组失败", e))?;
    let rows = stmt
        .query_map(params![harness_id], |r| {
            Ok(WireGroup {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                kind: r.get(3)?,
                pitch_mm: r.get(4)?,
                shield: r.get(5)?,
                drain: r.get(6)?,
                remark: r.get(7)?,
            })
        })
        .map_err(|e| crate::db::db_err("读取线组失败", e))?;
    let mut list = Vec::new();
    for r in rows {
        list.push(r.map_err(|e| crate::db::db_err("读取线组失败", e))?);
    }
    Ok(list)
}

pub(crate) fn save_harness_conn(
    conn: &Connection,
    project: &str,
    harness: &Harness,
) -> Result<(), String> {
    let drawings = serde_json::to_string(&harness.drawings)
        .map_err(|e| format!("序列化图号失败：{e}"))?;
    let props = serde_json::to_string(&harness.drawing_props.to_json())
        .map_err(|e| format!("序列化图纸属性失败：{e}"))?;
    conn.execute(
        "INSERT INTO harness(
            id, project_id, code, name, remark, drawings_json, drawing_props_json,
            node_seq, segment_seq, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(id) DO UPDATE SET
            project_id = excluded.project_id,
            code = excluded.code,
            name = excluded.name,
            remark = excluded.remark,
            drawings_json = excluded.drawings_json,
            drawing_props_json = excluded.drawing_props_json,
            node_seq = excluded.node_seq,
            segment_seq = excluded.segment_seq,
            updated_at = excluded.updated_at",
        params![
            harness.id,
            project,
            harness.code,
            harness.name,
            harness.remark,
            drawings,
            props,
            harness.node_seq,
            harness.segment_seq,
            crate::db::now_ts()
        ],
    )
    .map_err(|e| crate::db::db_err("写入线束失败", e))?;

    for table in [
        "harness_drawing",
        "harness_revision",
        "node",
        "segment",
        "fixed_point",
        "protection",
        "attachment",
        "wire_group",
    ] {
        conn.execute(
            &format!("DELETE FROM {table} WHERE harness_id = ?1"),
            params![harness.id],
        )
        .map_err(|e| crate::db::db_err("清理线束子表失败", e))?;
    }

    for (ord, drawing) in harness.drawings.iter().enumerate() {
        conn.execute(
            "INSERT INTO harness_drawing(harness_id, ord, drawing_no) VALUES (?1, ?2, ?3)",
            params![harness.id, ord as i64, drawing],
        )
        .map_err(|e| crate::db::db_err("写入图号失败", e))?;
    }
    for (ord, rev) in harness.revisions.iter().enumerate() {
        conn.execute(
            "INSERT INTO harness_revision(harness_id, ord, version, date, description, by_name)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                harness.id,
                ord as i64,
                rev.version,
                rev.date,
                rev.description,
                rev.by
            ],
        )
        .map_err(|e| crate::db::db_err("写入修订记录失败", e))?;
    }

    // 接插件逐条 upsert；只有被删掉的接插件才会级联删掉它的孔位。
    let keep_ids: Vec<&str> = harness.connectors.iter().map(|c| c.id.as_str()).collect();
    {
        let mut stmt = conn
            .prepare("SELECT id FROM connector WHERE harness_id = ?1")
            .map_err(|e| crate::db::db_err("读取接插件失败", e))?;
        let existing: Vec<String> = stmt
            .query_map(params![harness.id], |r| r.get(0))
            .map_err(|e| crate::db::db_err("读取接插件失败", e))?
            .filter_map(Result::ok)
            .collect();
        for id in existing {
            if !keep_ids.contains(&id.as_str()) {
                conn.execute(
                    "DELETE FROM connector WHERE harness_id = ?1 AND id = ?2",
                    params![harness.id, id],
                )
                .map_err(|e| crate::db::db_err("删除接插件失败", e))?;
            }
        }
    }
    for (ord, conn_item) in harness.connectors.iter().enumerate() {
        conn.execute(
            "INSERT INTO connector(
                harness_id, id, code, name, device_id, role, model, cavities, mate,
                pin_map, remark, view_side, pin_start, latch, ord
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
             ON CONFLICT(harness_id, id) DO UPDATE SET
                code = excluded.code, name = excluded.name, device_id = excluded.device_id,
                role = excluded.role, model = excluded.model, cavities = excluded.cavities,
                mate = excluded.mate, pin_map = excluded.pin_map, remark = excluded.remark,
                view_side = excluded.view_side, pin_start = excluded.pin_start,
                latch = excluded.latch, ord = excluded.ord",
            params![
                harness.id,
                conn_item.id,
                conn_item.code,
                conn_item.name,
                conn_item.device_id,
                conn_item.role,
                conn_item.model,
                conn_item.cavities,
                conn_item.mate,
                conn_item.pin_map,
                conn_item.remark,
                conn_item.view_side,
                conn_item.pin_start,
                conn_item.latch,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入接插件失败", e))?;
        conn.execute(
            "DELETE FROM connector_sheet WHERE harness_id = ?1 AND connector_id = ?2",
            params![harness.id, conn_item.id],
        )
        .map_err(|e| crate::db::db_err("清理图页标注失败", e))?;
        for (sheet_ord, sheet) in conn_item.sheets.iter().enumerate() {
            conn.execute(
                "INSERT INTO connector_sheet(harness_id, connector_id, ord, sheet)
                 VALUES (?1, ?2, ?3, ?4)",
                params![harness.id, conn_item.id, sheet_ord as i64, sheet],
            )
            .map_err(|e| crate::db::db_err("写入图页标注失败", e))?;
        }
    }

    for (ord, node) in harness.nodes.iter().enumerate() {
        conn.execute(
            "INSERT INTO node(harness_id, id, kind, connector, name, remark, coord, ord)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                harness.id,
                node.id,
                node.kind,
                node.connector,
                node.name,
                node.remark,
                node.coord,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入节点失败", e))?;
    }
    for (ord, segment) in harness.segments.iter().enumerate() {
        conn.execute(
            "INSERT INTO segment(harness_id, id, from_node, to_node, length_mm, length_src,
                                 wrap, direction, ord)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                harness.id,
                segment.id,
                segment.from,
                segment.to,
                segment.length_mm,
                segment.length_src,
                segment.wrap,
                segment.dir,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入分支段失败", e))?;
    }
    for (ord, item) in harness.fixed_points.iter().enumerate() {
        conn.execute(
            "INSERT INTO fixed_point(harness_id, id, segment_id, position_mm, kind, code,
                                     name, orientation, remark, ord)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                harness.id,
                item.id,
                item.segment_id,
                item.position_mm,
                item.kind,
                item.code,
                item.name,
                item.orientation,
                item.remark,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入固定点失败", e))?;
    }
    for (ord, item) in harness.protections.iter().enumerate() {
        conn.execute(
            "INSERT INTO protection(harness_id, id, segment_id, start_mm, end_mm, material,
                                    spec, color, overlap_pct, remark, ord)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                harness.id,
                item.id,
                item.segment_id,
                item.start_mm,
                item.end_mm,
                item.material,
                item.spec,
                item.color,
                item.overlap_pct,
                item.remark,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入包覆失败", e))?;
    }
    for (ord, item) in harness.attachments.iter().enumerate() {
        conn.execute(
            "INSERT INTO attachment(harness_id, id, kind, code, name, qty, unit, remark, ord)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                harness.id,
                item.id,
                item.kind,
                item.code,
                item.name,
                item.qty,
                item.unit,
                item.remark,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入附件失败", e))?;
    }
    for (ord, item) in harness.groups.iter().enumerate() {
        conn.execute(
            "INSERT INTO wire_group(harness_id, id, code, name, kind, pitch_mm, shield,
                                    drain, remark, ord)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                harness.id,
                item.id,
                item.code,
                item.name,
                item.kind,
                item.pitch_mm,
                item.shield,
                item.drain,
                item.remark,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入线组失败", e))?;
    }
    Ok(())
}

pub(crate) fn save_harness(project: &str, harness: &Harness) -> Result<HarnessHead, String> {
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始保存线束事务失败", e))?;
        save_harness_conn(&tx, project, harness)?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交线束保存失败", e))?;
        Ok(harness.head())
    })
}

pub(crate) fn save_harness_self(harness: &Harness) -> Result<(), String> {
    crate::db::with_conn(|conn| {
        let project: Option<String> = conn
            .query_row(
                "SELECT project_id FROM harness WHERE id = ?1",
                params![harness.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| crate::db::db_err("查询线束归属失败", e))?;
        let Some(project) = project else {
            return Err(format!("线束 {} 不存在，无法保存", harness.id));
        };
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始保存线束事务失败", e))?;
        save_harness_conn(&tx, &project, harness)?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交线束保存失败", e))?;
        Ok(())
    })
}

pub(crate) fn create_harness(project: &str, code: &str, name: &str) -> Result<Harness, String> {
    create_harness_with_remark(project, code, name, "")
}

pub(crate) fn create_harness_with_remark(
    project: &str,
    code: &str,
    name: &str,
    remark: &str,
) -> Result<Harness, String> {
    require_project(project)?;
    let code = code.trim().to_string();
    if code.is_empty() {
        return Err("线束号不能空".to_string());
    }
    let id = next_id(all_harness_ids().iter().map(String::as_str), "h-");
    let mut harness = Harness::new(&id, &code);
    harness.name = name.trim().to_string();
    harness.remark = remark.trim().to_string();
    harness.place_at(project_dir(project).join(&id));
    harness.db_backed = true;
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始新建线束事务失败", e))?;
        save_harness_conn(&tx, project, &harness)?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交新建线束失败", e))?;
        Ok(())
    })?;
    Ok(harness)
}

pub(crate) fn load_index(project: &str) -> Vec<HarnessHead> {
    crate::db::with_conn(|conn| {
        let mut stmt = conn
            .prepare(
                "SELECT h.id, h.code, h.name,
                        (SELECT COUNT(*) FROM connector c WHERE c.harness_id = h.id),
                        h.remark
                 FROM harness h WHERE h.project_id = ?1",
            )
            .map_err(|e| crate::db::db_err("读取线束清单失败", e))?;
        let rows = stmt
            .query_map(params![project], |row| {
                Ok(HarnessHead {
                    id: row.get(0)?,
                    code: row.get(1)?,
                    name: row.get(2)?,
                    connector_count: row.get::<_, i64>(3)? as usize,
                    remark: row.get(4)?,
                })
            })
            .map_err(|e| crate::db::db_err("读取线束清单失败", e))?;
        let mut heads = Vec::new();
        for row in rows {
            heads.push(row.map_err(|e| crate::db::db_err("读取线束清单失败", e))?);
        }
        heads.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
        Ok(heads)
    })
    .unwrap_or_default()
}

pub(crate) fn save_index(project: &str, heads: &mut [HarnessHead]) -> Result<(), String> {
    heads.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始保存线束清单事务失败", e))?;
        for head in heads.iter() {
            let changed = tx
                .execute(
                    "UPDATE harness SET project_id = ?2, code = ?3, name = ?4, remark = ?5
                     WHERE id = ?1",
                    params![head.id, project, head.code, head.name, head.remark],
                )
                .map_err(|e| crate::db::db_err("更新线束清单失败", e))?;
            if changed == 0 {
                tx.execute(
                    "INSERT INTO harness(id, project_id, code, name, remark)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![head.id, project, head.code, head.name, head.remark],
                )
                .map_err(|e| crate::db::db_err("写入线束清单失败", e))?;
            }
        }
        tx.commit()
            .map_err(|e| crate::db::db_err("提交线束清单失败", e))?;
        Ok(())
    })
}

pub(crate) fn harness_exists(project: &str, id: &str) -> bool {
    crate::db::with_conn(|conn| {
        let found: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM harness WHERE id = ?1 AND project_id = ?2",
                params![id, project],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| crate::db::db_err("查询线束失败", e))?;
        Ok(found.is_some())
    })
    .unwrap_or(false)
}

pub(crate) fn harness_dir(id: &str) -> Option<PathBuf> {
    if let Ok(Some(project)) = crate::db::with_conn(|conn| {
        conn.query_row(
            "SELECT project_id FROM harness WHERE id = ?1",
            params![id],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| crate::db::db_err("查询线束归属失败", e))
    }) {
        return Some(project_dir(&project).join(id));
    }
    None
}

pub(crate) fn delete_harness_row(project: &str, id: &str) -> Result<(), String> {
    crate::db::with_conn(|conn| {
        conn.execute(
            "DELETE FROM harness WHERE id = ?1 AND project_id = ?2",
            params![id, project],
        )
        .map_err(|e| crate::db::db_err("删除线束失败", e))?;
        Ok(())
    })
}

pub(crate) fn all_harness_ids() -> Vec<String> {
    crate::db::with_conn(|conn| {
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
    })
    .unwrap_or_default()
}

pub(crate) fn duplicate_harness_ids() -> Vec<String> {
    // 数据库主键 id 已经保证全局唯一；这里保留接口给界面/测试调用。
    Vec::new()
}