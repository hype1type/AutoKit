//! schema 版本升级测试（v1 旧库补齐 v2 新表）。

use rusqlite::Connection;

use super::*;

#[test]
fn v1_database_gets_v2_tables_and_version() {
    let mut conn = Connection::open_in_memory().expect("打开内存库");
    conn.execute_batch(
        "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         PRAGMA user_version = 1;",
    )
    .expect("造 v1 库");
    ensure_schema(&mut conn).expect("升级到 v2");
    let version: i32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("读版本");
    assert_eq!(version, SCHEMA_VERSION);
    for table in ["code_book", "code_book_entry", "ui_kv"] {
        let found: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |row| row.get(0),
            )
            .expect("查表");
        assert_eq!(found, 1, "缺表 {table}");
    }
}