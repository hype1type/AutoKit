//! 三类代号册（端子 / 线束 / 接插件）共用的 SQLite 表访问。
//!
//! 三类册子的字段不完全一样，但落到库里的形状是一致的：一册一条 `code_book`，
//! 条目按 `ord` 存在 `code_book_entry`。各领域模块只负责把自己的 `CodeEntry`
//! 转成 [`StoredEntry`]，SQL 与事务都收在这里，避免三份实现慢慢跑偏。

use rusqlite::{params, Connection, OptionalExtension};

use crate::db::db_err;

pub(crate) const KIND_TERMINAL: &str = "terminal";
pub(crate) const KIND_HARNESS: &str = "harness";
pub(crate) const KIND_CONNECTOR: &str = "connector";

#[derive(Debug, Clone)]
pub(crate) struct StoredBook {
    pub id: String,
    pub version: u32,
    pub name: String,
    pub source: String,
    pub note: String,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct StoredEntry {
    pub code: String,
    pub name: String,
    pub group: String,
    pub kind: String,
    pub dir: String,
    pub wire: Option<f64>,
    pub note: String,
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct BookMeta {
    pub id: String,
    pub name: String,
    pub source: String,
    pub count: usize,
}

pub(crate) fn count_conn(conn: &Connection, kind: &str) -> Result<usize, String> {
    conn.query_row(
        "SELECT COUNT(*) FROM code_book WHERE kind = ?1",
        [kind],
        |row| row.get::<_, i64>(0),
    )
    .map(|n| n as usize)
    .map_err(|e| db_err("查代号册数量失败", e))
}

pub(crate) fn ids_conn(conn: &Connection, kind: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare("SELECT id FROM code_book WHERE kind = ?1 ORDER BY id")
        .map_err(|e| db_err("查代号册清单失败", e))?;
    let rows = stmt
        .query_map([kind], |row| row.get::<_, String>(0))
        .map_err(|e| db_err("查代号册清单失败", e))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| db_err("读代号册 id 失败", e))?);
    }
    Ok(out)
}

pub(crate) fn exists_conn(conn: &Connection, kind: &str, id: &str) -> Result<bool, String> {
    let found: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM code_book WHERE kind = ?1 AND id = ?2",
            params![kind, id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| db_err("查代号册失败", e))?;
    Ok(found.is_some())
}

pub(crate) fn list_conn(conn: &Connection, kind: &str) -> Result<Vec<BookMeta>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT b.id, b.name, b.source,
                    (SELECT COUNT(*) FROM code_book_entry e
                     WHERE e.kind = b.kind AND e.book_id = b.id)
             FROM code_book b
             WHERE b.kind = ?1
             ORDER BY b.name, b.id",
        )
        .map_err(|e| db_err("列代号册失败", e))?;
    let rows = stmt
        .query_map([kind], |row| {
            Ok(BookMeta {
                id: row.get(0)?,
                name: row.get(1)?,
                source: row.get(2)?,
                count: row.get::<_, i64>(3)?.max(0) as usize,
            })
        })
        .map_err(|e| db_err("列代号册失败", e))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| db_err("读代号册失败", e))?);
    }
    Ok(out)
}

pub(crate) fn load_conn(
    conn: &Connection,
    kind: &str,
    id: &str,
) -> Result<Option<(StoredBook, Vec<StoredEntry>)>, String> {
    let book: Option<StoredBook> = conn
        .query_row(
            "SELECT id, version, name, source, note
             FROM code_book WHERE kind = ?1 AND id = ?2",
            params![kind, id],
            |row| {
                Ok(StoredBook {
                    id: row.get(0)?,
                    version: row.get::<_, i64>(1)?.max(0) as u32,
                    name: row.get(2)?,
                    source: row.get(3)?,
                    note: row.get(4)?,
                })
            },
        )
        .optional()
        .map_err(|e| db_err("读代号册失败", e))?;
    let Some(book) = book else {
        return Ok(None);
    };
    let mut stmt = conn
        .prepare(
            "SELECT code, name, group_name, entry_kind, direction, wire, note, aliases_json
             FROM code_book_entry
             WHERE kind = ?1 AND book_id = ?2
             ORDER BY ord",
        )
        .map_err(|e| db_err("读代号册条目失败", e))?;
    let rows = stmt
        .query_map(params![kind, id], |row| {
            let aliases_json: String = row.get(7)?;
            let aliases: Vec<String> = serde_json::from_str(&aliases_json).unwrap_or_default();
            Ok(StoredEntry {
                code: row.get(0)?,
                name: row.get(1)?,
                group: row.get(2)?,
                kind: row.get(3)?,
                dir: row.get(4)?,
                wire: row.get(5)?,
                note: row.get(6)?,
                aliases,
            })
        })
        .map_err(|e| db_err("读代号册条目失败", e))?;
    let mut entries = Vec::new();
    for row in rows {
        entries.push(row.map_err(|e| db_err("读代号册条目失败", e))?);
    }
    Ok(Some((book, entries)))
}

/// 写入一册（调用方负责事务）。
pub(crate) fn save_no_tx(
    conn: &Connection,
    kind: &str,
    book: &StoredBook,
    entries: &[StoredEntry],
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO code_book(kind, id, version, name, source, note, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(kind, id) DO UPDATE SET
            version = excluded.version,
            name = excluded.name,
            source = excluded.source,
            note = excluded.note,
            updated_at = excluded.updated_at",
        params![
            kind,
            book.id,
            book.version as i64,
            book.name,
            book.source,
            book.note,
            crate::db::now_ts()
        ],
    )
    .map_err(|e| db_err("保存代号册失败", e))?;
    conn.execute(
        "DELETE FROM code_book_entry WHERE kind = ?1 AND book_id = ?2",
        params![kind, book.id],
    )
    .map_err(|e| db_err("清理旧代号册条目失败", e))?;
    for (index, entry) in entries.iter().enumerate() {
        let aliases = serde_json::to_string(&entry.aliases)
            .map_err(|e| format!("序列化代号别名失败：{e}"))?;
        conn.execute(
            "INSERT INTO code_book_entry(
                kind, book_id, ord, code, name, group_name, entry_kind,
                direction, wire, note, aliases_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                kind,
                book.id,
                index as i64,
                entry.code,
                entry.name,
                entry.group,
                entry.kind,
                entry.dir,
                entry.wire,
                entry.note,
                aliases
            ],
        )
        .map_err(|e| db_err("保存代号册条目失败", e))?;
    }
    Ok(())
}

pub(crate) fn save_conn(
    conn: &mut Connection,
    kind: &str,
    book: &StoredBook,
    entries: &[StoredEntry],
) -> Result<(), String> {
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| db_err("开始保存代号册事务失败", e))?;
    save_no_tx(&tx, kind, book, entries)?;
    tx.commit()
        .map_err(|e| db_err("提交保存代号册失败", e))
}

pub(crate) fn delete_conn(conn: &mut Connection, kind: &str, id: &str) -> Result<bool, String> {
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| db_err("开始删除代号册事务失败", e))?;
    tx.execute(
        "DELETE FROM code_book_entry WHERE kind = ?1 AND book_id = ?2",
        params![kind, id],
    )
    .map_err(|e| db_err("删除代号册条目失败", e))?;
    let changed = tx
        .execute(
            "DELETE FROM code_book WHERE kind = ?1 AND id = ?2",
            params![kind, id],
        )
        .map_err(|e| db_err("删除代号册失败", e))?;
    tx.commit()
        .map_err(|e| db_err("提交删除代号册失败", e))?;
    Ok(changed > 0)
}

pub(crate) fn count(kind: &str) -> Result<usize, String> {
    crate::db::with_conn(|conn| count_conn(conn, kind))
}

pub(crate) fn ids(kind: &str) -> Result<Vec<String>, String> {
    crate::db::with_conn(|conn| ids_conn(conn, kind))
}

pub(crate) fn exists(kind: &str, id: &str) -> Result<bool, String> {
    crate::db::with_conn(|conn| exists_conn(conn, kind, id))
}

pub(crate) fn list(kind: &str) -> Result<Vec<BookMeta>, String> {
    crate::db::with_conn(|conn| list_conn(conn, kind))
}

pub(crate) fn load(
    kind: &str,
    id: &str,
) -> Result<Option<(StoredBook, Vec<StoredEntry>)>, String> {
    crate::db::with_conn(|conn| load_conn(conn, kind, id))
}

pub(crate) fn save(
    kind: &str,
    book: &StoredBook,
    entries: &[StoredEntry],
) -> Result<(), String> {
    crate::db::with_conn(|conn| save_conn(conn, kind, book, entries))
}

pub(crate) fn delete(kind: &str, id: &str) -> Result<bool, String> {
    crate::db::with_conn(|conn| delete_conn(conn, kind, id))
}