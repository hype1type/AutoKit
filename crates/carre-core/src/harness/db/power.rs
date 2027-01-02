//! 电源分配（配电盒 / 保险丝 / 接地点）的项目级持久化。

use rusqlite::{params, Connection};

use crate::harness::*;

pub(crate) fn load_power(project: &str) -> PowerSet {
    crate::db::with_conn(|conn| load_power_conn(conn, project)).unwrap_or_default()
}

pub(crate) fn load_power_conn(conn: &Connection, project: &str) -> Result<PowerSet, String> {
    let mut power = PowerSet::default();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, code, name, supply, slot_count, remark
                 FROM distribution_box WHERE project_id = ?1 ORDER BY ord, code, id",
            )
            .map_err(|e| crate::db::db_err("读取配电盒失败", e))?;
        let rows = stmt
            .query_map(params![project], |row| {
                Ok(DistributionBox {
                    id: row.get(0)?,
                    code: row.get(1)?,
                    name: row.get(2)?,
                    supply: row.get(3)?,
                    feeds: Vec::new(),
                    slot_count: row.get(4)?,
                    remark: row.get(5)?,
                })
            })
            .map_err(|e| crate::db::db_err("读取配电盒失败", e))?;
        for row in rows {
            let mut item = row.map_err(|e| crate::db::db_err("读取配电盒失败", e))?;
            item.feeds = load_box_feeds(conn, project, &item.id)?;
            item.normalize();
            if !item.id.trim().is_empty() {
                power.boxes.push(item);
            }
        }
    }
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, code, rating_ma, kind, upstream, upstream_port,
                        place, box_id, feed, slot, remark
                 FROM fuse WHERE project_id = ?1 ORDER BY ord, code, id",
            )
            .map_err(|e| crate::db::db_err("读取保险丝失败", e))?;
        let rows = stmt
            .query_map(params![project], |row| {
                Ok(Fuse {
                    id: row.get(0)?,
                    code: row.get(1)?,
                    rating_ma: row.get(2)?,
                    kind: row.get(3)?,
                    upstream: row.get(4)?,
                    upstream_port: row.get(5)?,
                    place: row.get(6)?,
                    box_id: row.get(7)?,
                    feed: row.get(8)?,
                    slot: row.get(9)?,
                    remark: row.get(10)?,
                })
            })
            .map_err(|e| crate::db::db_err("读取保险丝失败", e))?;
        for row in rows {
            power
                .fuses
                .push(row.map_err(|e| crate::db::db_err("读取保险丝失败", e))?);
        }
    }
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, code, place, kind, mount, remark
                 FROM ground_point WHERE project_id = ?1 ORDER BY ord, code, id",
            )
            .map_err(|e| crate::db::db_err("读取接地点失败", e))?;
        let rows = stmt
            .query_map(params![project], |row| {
                Ok(GroundPoint {
                    id: row.get(0)?,
                    code: row.get(1)?,
                    place: row.get(2)?,
                    kind: row.get(3)?,
                    mount: row.get(4)?,
                    remark: row.get(5)?,
                })
            })
            .map_err(|e| crate::db::db_err("读取接地点失败", e))?;
        for row in rows {
            power
                .grounds
                .push(row.map_err(|e| crate::db::db_err("读取接地点失败", e))?);
        }
    }
    Ok(power)
}

pub(crate) fn load_power_profile_conn(conn: &Connection, project: &str) -> Result<u32, String> {
    let key = format!("power_load_factor:{}", project.trim());
    let Some(raw) = crate::db::meta_get(conn, &key)? else {
        return Ok(crate::harness::DEFAULT_LOAD_FACTOR_PCT);
    };
    Ok(raw
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|pct| {
            (crate::harness::PowerCalcProfile::MIN_LOAD_FACTOR_PCT
                ..=crate::harness::PowerCalcProfile::MAX_LOAD_FACTOR_PCT)
                .contains(pct)
        })
        .unwrap_or(crate::harness::DEFAULT_LOAD_FACTOR_PCT))
}

pub(crate) fn load_box_feeds(
    conn: &Connection,
    project: &str,
    box_id: &str,
) -> Result<Vec<BoxFeed>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT code, upstream, upstream_port, rating_ma FROM box_feed
             WHERE project_id = ?1 AND box_id = ?2 ORDER BY ord",
        )
        .map_err(|e| crate::db::db_err("读取配电盒馈电失败", e))?;
    let rows = stmt
        .query_map(params![project, box_id], |row| {
            Ok(BoxFeed {
                code: row.get(0)?,
                upstream: row.get(1)?,
                upstream_port: row.get(2)?,
                rating_ma: row.get(3)?,
            })
        })
        .map_err(|e| crate::db::db_err("读取配电盒馈电失败", e))?;
    let mut feeds = Vec::new();
    for row in rows {
        feeds.push(row.map_err(|e| crate::db::db_err("读取配电盒馈电失败", e))?);
    }
    Ok(feeds)
}

pub(crate) fn insert_power_conn(
    conn: &Connection,
    project: &str,
    power: &PowerSet,
) -> Result<(), String> {
    for table in ["box_feed", "distribution_box", "fuse", "ground_point"] {
        conn.execute(
            &format!("DELETE FROM {table} WHERE project_id = ?1"),
            params![project],
        )
        .map_err(|e| crate::db::db_err("清空项目电源数据失败", e))?;
    }
    for (ord, bx) in power.boxes.iter().enumerate() {
        conn.execute(
            "INSERT INTO distribution_box(
                project_id, id, code, name, supply, slot_count, remark, ord
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                project,
                bx.id,
                bx.code,
                bx.name,
                bx.supply,
                bx.slot_count,
                bx.remark,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入配电盒失败", e))?;
        for (feed_ord, feed) in bx.feeds.iter().enumerate() {
            conn.execute(
                "INSERT INTO box_feed(project_id, box_id, ord, code, upstream, upstream_port, rating_ma)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    project,
                    bx.id,
                    feed_ord as i64,
                    feed.code,
                    feed.upstream,
                    feed.upstream_port,
                    feed.rating_ma
                ],
            )
            .map_err(|e| crate::db::db_err("写入配电盒馈电失败", e))?;
        }
    }
    for (ord, fuse) in power.fuses.iter().enumerate() {
        conn.execute(
            "INSERT INTO fuse(
                project_id, id, code, rating_ma, kind, upstream, upstream_port,
                place, box_id, feed, slot, remark, ord
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                project,
                fuse.id,
                fuse.code,
                fuse.rating_ma,
                fuse.kind,
                fuse.upstream,
                fuse.upstream_port,
                fuse.place,
                fuse.box_id,
                fuse.feed,
                fuse.slot,
                fuse.remark,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入保险丝失败", e))?;
    }
    for (ord, ground) in power.grounds.iter().enumerate() {
        conn.execute(
            "INSERT INTO ground_point(
                project_id, id, code, place, kind, mount, remark, ord
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                project,
                ground.id,
                ground.code,
                ground.place,
                ground.kind,
                ground.mount,
                ground.remark,
                ord as i64
            ],
        )
        .map_err(|e| crate::db::db_err("写入接地点失败", e))?;
    }
    Ok(())
}

pub(crate) fn save_power(project: &str, power: &mut PowerSet) -> Result<(), String> {
    power
        .fuses
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    power
        .grounds
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    power
        .boxes
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    crate::db::with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| crate::db::db_err("开始保存电源数据事务失败", e))?;
        insert_power_conn(&tx, project, power)?;
        tx.commit()
            .map_err(|e| crate::db::db_err("提交电源数据保存失败", e))?;
        Ok(())
    })
}