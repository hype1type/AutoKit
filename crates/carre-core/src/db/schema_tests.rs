//! schema 版本升级测试（v1 旧库补齐 v2 新表；v2 旧库迁移 v3 接插件库改名）。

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

#[test]
fn fresh_database_uses_connector_part_table() {
    let mut conn = Connection::open_in_memory().expect("打开内存库");
    ensure_schema(&mut conn).expect("建新库");
    let found: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'connector_part'",
            [],
            |row| row.get(0),
        )
        .expect("查表");
    assert_eq!(found, 1, "新库应直接建 connector_part 表");
    let version: i32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("读版本");
    assert_eq!(version, SCHEMA_VERSION);
}

#[test]
fn v2_database_renames_old_table_and_meta_keeping_data() {
    let mut conn = Connection::open_in_memory().expect("打开内存库");
    conn.execute_batch(
        "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE electric_part (
             code TEXT PRIMARY KEY,
             name TEXT NOT NULL DEFAULT ''
         );
         INSERT INTO electric_part (code, name) VALUES ('DJ7021-6.3-21', '旧端子');
         INSERT INTO meta (key, value) VALUES ('electric_meta', '\"meta\"');
         PRAGMA user_version = 2;",
    )
    .expect("造 v2 库");
    ensure_schema(&mut conn).expect("升级到 v3");

    let version: i32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("读版本");
    assert_eq!(version, SCHEMA_VERSION);

    let old_table: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'electric_part'",
            [],
            |row| row.get(0),
        )
        .expect("查旧表");
    assert_eq!(old_table, 0, "旧表应已改名");

    let name: String = conn
        .query_row(
            "SELECT name FROM connector_part WHERE code = 'DJ7021-6.3-21'",
            [],
            |row| row.get(0),
        )
        .expect("旧数据应保留");
    assert_eq!(name, "旧端子");

    let meta: String = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'connector_library_meta'",
            [],
            |row| row.get(0),
        )
        .expect("旧元信息应换到新键");
    assert_eq!(meta, "\"meta\"");
    let old_meta: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM meta WHERE key = 'electric_meta'",
            [],
            |row| row.get(0),
        )
        .expect("查旧元信息");
    assert_eq!(old_meta, 0);
}
