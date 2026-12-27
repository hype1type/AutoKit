//! 增量同步时合并两份 SQLite 数据库。
//!
//! 不复制整份 `.db`，而是逐表按主键 upsert：
//! - 共享端有的行：本机没有就插入，主键相同就用共享端的值更新（`A` 为准）；
//! - 本机独有的行：保留（这正是「增量」和「覆盖」的区别）；
//! - 外键暂时关掉再逐表 upsert，避免 `INSERT OR REPLACE` 的删除语义触发级联删掉
//!   本机独有子行；提交前用 `foreign_key_check` 兜底，有问题整笔回滚。

use std::path::Path;

use rusqlite::{params, Connection};

fn db_err(context: &str, err: rusqlite::Error) -> String {
    format!("{context}：{err}")
}

fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// 读 `PRAGMA <schema>.table_info(<table>)`：返回 `(列名, 是否属于主键及顺序)`。
fn table_columns(
    conn: &Connection,
    schema: &str,
    table: &str,
) -> Result<Vec<(String, i64)>, String> {
    let sql = format!("PRAGMA {schema}.table_info({})", quote_ident(table));
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| db_err(&format!("读取表 {table} 结构失败"), e))?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(1)?, row.get::<_, i64>(5)?))
        })
        .map_err(|e| db_err(&format!("读取表 {table} 结构失败"), e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| db_err(&format!("读取表 {table} 结构失败"), e))
}

fn table_exists(conn: &Connection, schema: &str, table: &str) -> Result<bool, String> {
    let sql = format!("SELECT 1 FROM {schema}.sqlite_master WHERE type = 'table' AND name = ?1");
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| db_err("查询数据表清单失败", e))?;
    let exists = stmt
        .exists(params![table])
        .map_err(|e| db_err("查询数据表清单失败", e))?;
    Ok(exists)
}

/// 合并前先确认两份库的格式版本一致（schema 不同的库不能逐表 upsert）。
///
/// `pull` 在备份 / 写任何本机文件之前调用它：版本不对时本机一个字节都不动。
pub(crate) fn check_compatible(local: &Path, incoming: &Path) -> Result<(), String> {
    if !incoming.is_file() {
        return Err("共享端的数据库文件不存在".into());
    }
    let src_version = {
        let src = Connection::open(incoming).map_err(|e| db_err("打开共享端数据库失败", e))?;
        src.query_row("PRAGMA user_version", [], |row| row.get::<_, i32>(0))
            .map_err(|e| db_err("读取共享端数据库版本失败", e))?
    };
    let dst_version = if local.is_file() {
        let dst = Connection::open(local).map_err(|e| db_err("打开本机数据库失败", e))?;
        dst.query_row("PRAGMA user_version", [], |row| row.get::<_, i32>(0))
            .map_err(|e| db_err("读取本机数据库版本失败", e))?
    } else {
        0
    };
    if src_version != dst_version {
        return Err(format!(
            "双端数据库版本不一致（本机 v{dst_version}，共享端 v{src_version}），请先把两端升级到同一版本再同步"
        ));
    }
    Ok(())
}

/// 把 `incoming` 库合并进 `local` 库；返回实际插入 / 更新的行数（按 SQLite changes 统计）。
///
/// 两个库的 `PRAGMA user_version` 必须一致：schema 不同的库互相合并会把数据写坏，
/// 宁可报错让用户先把双端升级到同一版本。
pub fn merge_database(local: &Path, incoming: &Path) -> Result<usize, String> {
    check_compatible(local, incoming)?;
    let mut conn = Connection::open(local).map_err(|e| db_err("打开本机数据库失败", e))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| db_err("设置数据库等待超时失败", e))?;
    conn.execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(|e| db_err("关闭外键检查失败", e))?;
    conn.execute(
        "ATTACH DATABASE ?1 AS src",
        params![incoming.to_string_lossy().to_string()],
    )
    .map_err(|e| db_err("挂载共享端数据库失败", e))?;

    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| db_err("开始数据库合并事务失败", e))?;
    let table_names: Vec<String> = {
        let mut stmt = tx
            .prepare("SELECT name FROM main.sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY rowid")
            .map_err(|e| db_err("读取本机数据表清单失败", e))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| db_err("读取本机数据表清单失败", e))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| db_err("读取本机数据表清单失败", e))?
    };

    let mut changed = 0usize;
    for table in &table_names {
        if !table_exists(&tx, "src", table)? {
            continue;
        }
        let main_cols = table_columns(&tx, "main", table)?;
        let src_cols = table_columns(&tx, "src", table)?;
        let main_names: Vec<&str> = main_cols.iter().map(|(name, _)| name.as_str()).collect();
        let src_names: Vec<&str> = src_cols.iter().map(|(name, _)| name.as_str()).collect();
        if main_names != src_names {
            return Err(format!(
                "共享端数据库表 {table} 的结构与本机不一致，已取消合并"
            ));
        }
        let mut pk: Vec<(i64, &str)> = main_cols
            .iter()
            .filter(|(_, order)| *order > 0)
            .map(|(name, order)| (*order, name.as_str()))
            .collect();
        if pk.is_empty() {
            // 没有主键的表无法判断「同一行」，不猜；现有 schema 里所有业务表都有主键。
            continue;
        }
        pk.sort_by_key(|(order, _)| *order);
        let pk_set: std::collections::HashSet<&str> = pk.iter().map(|(_, name)| *name).collect();
        let all_cols = main_names
            .iter()
            .map(|name| quote_ident(name))
            .collect::<Vec<_>>()
            .join(", ");
        let pk_cols = pk
            .iter()
            .map(|(_, name)| quote_ident(name))
            .collect::<Vec<_>>()
            .join(", ");
        let non_pk: Vec<&str> = main_names
            .iter()
            .copied()
            .filter(|name| !pk_set.contains(name))
            .collect();
        let table_q = quote_ident(table);
        let mut sql = format!(
            // `WHERE 1` 不能省：SQLite 在 `SELECT ... FROM ... ON CONFLICT` 上存在解析歧义，
            // 需要 WHERE 明确结束 SELECT 子句，后面的 ON CONFLICT 才是 upsert 从句。
            "INSERT INTO main.{table_q} ({all_cols}) SELECT {all_cols} FROM src.{table_q} WHERE 1"
        );
        if non_pk.is_empty() {
            sql.push_str(&format!(" ON CONFLICT({pk_cols}) DO NOTHING"));
        } else {
            let sets = non_pk
                .iter()
                .map(|name| {
                    let q = quote_ident(name);
                    format!("{q} = excluded.{q}")
                })
                .collect::<Vec<_>>()
                .join(", ");
            sql.push_str(&format!(" ON CONFLICT({pk_cols}) DO UPDATE SET {sets}"));
        }
        tx.execute(&sql, [])
            .map_err(|e| db_err(&format!("合并表 {table} 失败"), e))?;
        changed += tx.changes() as usize;
    }

    // 提交前兜底：任一外键指向不存在的父行就整笔回滚，不把坏库留下来。
    {
        let mut stmt = tx
            .prepare("PRAGMA main.foreign_key_check")
            .map_err(|e| db_err("校验合并结果失败", e))?;
        let mut rows = stmt.query([]).map_err(|e| db_err("校验合并结果失败", e))?;
        if rows
            .next()
            .map_err(|e| db_err("校验合并结果失败", e))?
            .is_some()
        {
            return Err("合并后的数据没有通过外键校验，已回滚（本机数据未改动）".into());
        }
    }
    tx.commit().map_err(|e| db_err("提交数据库合并失败", e))?;
    let _ = conn.execute_batch("DETACH DATABASE src;");
    Ok(changed)
}
