//! 数据库 schema 与版本门禁。
//!
//! 版本号存在 SQLite 的 `PRAGMA user_version`。规则与 JSON 格式版本一致：
//! 旧程序读到更高版本必须拒绝打开与写入，不能装作看懂后把库写坏。

use rusqlite::Connection;

/// 当前程序能读写的最新 schema 版本。
pub const SCHEMA_VERSION: i32 = 4;

/// 建表 SQL。只在新库（`user_version = 0`）执行一次。
const DDL: &str = r#"
CREATE TABLE meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE catalog_part (
    code TEXT PRIMARY KEY,
    name TEXT NOT NULL DEFAULT '',
    standard TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    page INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT ''
);

CREATE TABLE catalog_group_member (
    code TEXT PRIMARY KEY,
    group_key TEXT NOT NULL
);
CREATE INDEX idx_catalog_group_member_group ON catalog_group_member(group_key);

CREATE TABLE catalog_group_share (
    group_key TEXT NOT NULL,
    purpose TEXT NOT NULL,
    code TEXT NOT NULL,
    PRIMARY KEY (group_key, purpose)
);

CREATE TABLE catalog_edit_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at TEXT NOT NULL,
    code TEXT NOT NULL,
    action TEXT NOT NULL,
    detail_json TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE code_book (
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    name TEXT NOT NULL DEFAULT '',
    source TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (kind, id)
);

CREATE TABLE code_book_entry (
    kind TEXT NOT NULL,
    book_id TEXT NOT NULL,
    ord INTEGER NOT NULL,
    code TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL DEFAULT '',
    group_name TEXT NOT NULL DEFAULT '',
    entry_kind TEXT NOT NULL DEFAULT '',
    direction TEXT NOT NULL DEFAULT '',
    wire REAL,
    note TEXT NOT NULL DEFAULT '',
    aliases_json TEXT NOT NULL DEFAULT '[]',
    PRIMARY KEY (kind, book_id, ord),
    FOREIGN KEY (kind, book_id) REFERENCES code_book(kind, id) ON DELETE CASCADE
);

CREATE TABLE ui_kv (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT ''
);

CREATE TABLE connector_part (
    code TEXT PRIMARY KEY,
    name TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL DEFAULT '',
    group_name TEXT NOT NULL DEFAULT '',
    series TEXT NOT NULL DEFAULT '',
    cavities INTEGER,
    gender TEXT NOT NULL DEFAULT '',
    wire_lo INTEGER,
    wire_hi INTEGER,
    rated_current_ma INTEGER,
    sealing TEXT NOT NULL DEFAULT '',
    fits_json TEXT NOT NULL DEFAULT '[]',
    remark TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL DEFAULT ''
);

CREATE TABLE harness_project (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    created TEXT NOT NULL DEFAULT ''
);

CREATE TABLE project_device (
    project_id TEXT NOT NULL REFERENCES harness_project(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    tag TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL DEFAULT '',
    category TEXT NOT NULL DEFAULT '',
    system_tag TEXT NOT NULL DEFAULT '',
    location TEXT NOT NULL DEFAULT '',
    coord TEXT NOT NULL DEFAULT '',
    functional_json TEXT NOT NULL DEFAULT '{}',
    symbol_id TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (project_id, id)
);

CREATE TABLE logical_wire (
    project_id TEXT NOT NULL REFERENCES harness_project(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    code TEXT NOT NULL DEFAULT '',
    from_device TEXT NOT NULL DEFAULT '',
    from_port TEXT NOT NULL DEFAULT '',
    to_device TEXT NOT NULL DEFAULT '',
    to_port TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (project_id, id)
);

CREATE TABLE distribution_box (
    project_id TEXT NOT NULL REFERENCES harness_project(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    code TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL DEFAULT '',
    supply TEXT NOT NULL DEFAULT '',
    slot_count INTEGER NOT NULL DEFAULT 0,
    remark TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (project_id, id)
);

CREATE TABLE box_feed (
    project_id TEXT NOT NULL,
    box_id TEXT NOT NULL,
    ord INTEGER NOT NULL,
    code TEXT NOT NULL DEFAULT '',
    upstream TEXT NOT NULL DEFAULT '',
    upstream_port TEXT NOT NULL DEFAULT '',
    rating_ma INTEGER,
    PRIMARY KEY (project_id, box_id, ord),
    FOREIGN KEY (project_id, box_id) REFERENCES distribution_box(project_id, id) ON DELETE CASCADE
);

CREATE TABLE fuse (
    project_id TEXT NOT NULL REFERENCES harness_project(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    code TEXT NOT NULL DEFAULT '',
    rating_ma INTEGER,
    kind TEXT NOT NULL DEFAULT '',
    upstream TEXT NOT NULL DEFAULT '',
    upstream_port TEXT NOT NULL DEFAULT '',
    place TEXT NOT NULL DEFAULT '',
    box_id TEXT NOT NULL DEFAULT '',
    feed TEXT NOT NULL DEFAULT '',
    slot TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (project_id, id)
);

CREATE TABLE ground_point (
    project_id TEXT NOT NULL REFERENCES harness_project(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    code TEXT NOT NULL DEFAULT '',
    place TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL DEFAULT '',
    mount TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (project_id, id)
);

CREATE TABLE harness (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES harness_project(id) ON DELETE CASCADE,
    code TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    drawings_json TEXT NOT NULL DEFAULT '[]',
    drawing_props_json TEXT NOT NULL DEFAULT '{}',
    node_seq INTEGER NOT NULL DEFAULT 0,
    segment_seq INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT ''
);
CREATE INDEX idx_harness_project ON harness(project_id);

CREATE TABLE harness_revision (
    harness_id TEXT NOT NULL REFERENCES harness(id) ON DELETE CASCADE,
    ord INTEGER NOT NULL,
    version TEXT NOT NULL DEFAULT '',
    date TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    by_name TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (harness_id, ord)
);

CREATE TABLE harness_drawing (
    harness_id TEXT NOT NULL REFERENCES harness(id) ON DELETE CASCADE,
    ord INTEGER NOT NULL,
    drawing_no TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (harness_id, ord)
);

CREATE TABLE harness_layout (
    harness_id TEXT PRIMARY KEY REFERENCES harness(id) ON DELETE CASCADE,
    layout_json TEXT NOT NULL DEFAULT '{}',
    updated_at TEXT NOT NULL DEFAULT ''
);

CREATE TABLE connector (
    harness_id TEXT NOT NULL REFERENCES harness(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    code TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL DEFAULT '',
    device_id TEXT NOT NULL DEFAULT '',
    role TEXT NOT NULL DEFAULT '',
    model TEXT NOT NULL DEFAULT '',
    cavities INTEGER NOT NULL DEFAULT 0,
    mate TEXT NOT NULL DEFAULT '',
    pin_map TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    view_side TEXT NOT NULL DEFAULT '',
    pin_start TEXT NOT NULL DEFAULT '',
    latch TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (harness_id, id)
);

CREATE TABLE connector_sheet (
    harness_id TEXT NOT NULL,
    connector_id TEXT NOT NULL,
    ord INTEGER NOT NULL,
    sheet TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (harness_id, connector_id, ord),
    FOREIGN KEY (harness_id, connector_id) REFERENCES connector(harness_id, id) ON DELETE CASCADE
);

CREATE TABLE connector_pin_config (
    harness_id TEXT NOT NULL,
    connector_id TEXT NOT NULL,
    config TEXT NOT NULL,
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (harness_id, connector_id, config),
    FOREIGN KEY (harness_id, connector_id) REFERENCES connector(harness_id, id) ON DELETE CASCADE
);

CREATE TABLE connector_pin (
    harness_id TEXT NOT NULL,
    connector_id TEXT NOT NULL,
    config TEXT NOT NULL,
    no TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT '',
    signal TEXT NOT NULL DEFAULT '',
    code TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    desc_src TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL DEFAULT '',
    direction TEXT NOT NULL DEFAULT '',
    current_ma INTEGER,
    wire INTEGER,
    terminal TEXT NOT NULL DEFAULT '',
    fuse TEXT NOT NULL DEFAULT '',
    fuse_terminal TEXT NOT NULL DEFAULT '',
    ground TEXT NOT NULL DEFAULT '',
    device_id TEXT NOT NULL DEFAULT '',
    device_port TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (harness_id, connector_id, config, no),
    FOREIGN KEY (harness_id, connector_id, config)
        REFERENCES connector_pin_config(harness_id, connector_id, config) ON DELETE CASCADE
);

CREATE TABLE node (
    harness_id TEXT NOT NULL REFERENCES harness(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT '',
    connector TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    coord TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (harness_id, id)
);

CREATE TABLE segment (
    harness_id TEXT NOT NULL REFERENCES harness(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    from_node TEXT NOT NULL DEFAULT '',
    to_node TEXT NOT NULL DEFAULT '',
    length_mm INTEGER,
    length_src TEXT NOT NULL DEFAULT '',
    wrap TEXT NOT NULL DEFAULT '',
    direction TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (harness_id, id)
);

CREATE TABLE wire_group (
    harness_id TEXT NOT NULL REFERENCES harness(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    code TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL DEFAULT '',
    pitch_mm INTEGER,
    shield TEXT NOT NULL DEFAULT '',
    drain TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (harness_id, id)
);

CREATE TABLE wire (
    harness_id TEXT NOT NULL REFERENCES harness(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    no TEXT NOT NULL DEFAULT '',
    from_connector TEXT NOT NULL DEFAULT '',
    from_pin TEXT NOT NULL DEFAULT '',
    from_node TEXT NOT NULL DEFAULT '',
    to_connector TEXT NOT NULL DEFAULT '',
    to_pin TEXT NOT NULL DEFAULT '',
    to_node TEXT NOT NULL DEFAULT '',
    wire INTEGER,
    color TEXT NOT NULL DEFAULT '',
    color2 TEXT NOT NULL DEFAULT '',
    length_mm INTEGER,
    length_src TEXT NOT NULL DEFAULT '',
    group_id TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (harness_id, id)
);

CREATE TABLE wire_segment (
    harness_id TEXT NOT NULL,
    wire_id TEXT NOT NULL,
    ord INTEGER NOT NULL,
    segment_id TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (harness_id, wire_id, ord),
    FOREIGN KEY (harness_id, wire_id) REFERENCES wire(harness_id, id) ON DELETE CASCADE
);

CREATE TABLE fixed_point (
    harness_id TEXT NOT NULL REFERENCES harness(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    segment_id TEXT NOT NULL DEFAULT '',
    position_mm INTEGER,
    kind TEXT NOT NULL DEFAULT '',
    code TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL DEFAULT '',
    orientation TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (harness_id, id)
);

CREATE TABLE protection (
    harness_id TEXT NOT NULL REFERENCES harness(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    segment_id TEXT NOT NULL DEFAULT '',
    start_mm INTEGER,
    end_mm INTEGER,
    material TEXT NOT NULL DEFAULT '',
    spec TEXT NOT NULL DEFAULT '',
    color TEXT NOT NULL DEFAULT '',
    overlap_pct INTEGER,
    remark TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (harness_id, id)
);

CREATE TABLE attachment (
    harness_id TEXT NOT NULL REFERENCES harness(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT '',
    code TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL DEFAULT '',
    qty INTEGER NOT NULL DEFAULT 1,
    unit TEXT NOT NULL DEFAULT '',
    remark TEXT NOT NULL DEFAULT '',
    ord INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (harness_id, id)
);
"#;

/// v2 新增的代号册与业务偏好表；已有 v1 库升级时补建。
const V2_DDL: &str = r#"
CREATE TABLE code_book (
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    name TEXT NOT NULL DEFAULT '',
    source TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (kind, id)
);

CREATE TABLE code_book_entry (
    kind TEXT NOT NULL,
    book_id TEXT NOT NULL,
    ord INTEGER NOT NULL,
    code TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL DEFAULT '',
    group_name TEXT NOT NULL DEFAULT '',
    entry_kind TEXT NOT NULL DEFAULT '',
    direction TEXT NOT NULL DEFAULT '',
    wire REAL,
    note TEXT NOT NULL DEFAULT '',
    aliases_json TEXT NOT NULL DEFAULT '[]',
    PRIMARY KEY (kind, book_id, ord),
    FOREIGN KEY (kind, book_id) REFERENCES code_book(kind, id) ON DELETE CASCADE
);

CREATE TABLE ui_kv (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT ''
);
"#;

/// 检查版本并在新库上建表。
pub fn ensure_schema(conn: &mut Connection) -> Result<(), String> {
    let version: i32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| format!("读取数据库版本失败：{e}"))?;
    if version > SCHEMA_VERSION {
        return Err(format!(
            "数据库版本 {version} 比当前程序支持的 {SCHEMA_VERSION} 新，请升级汽车工具箱（AutoKit）后再打开，避免写坏数据"
        ));
    }
    if version == 0 {
        conn.execute_batch(DDL)
            .map_err(|e| format!("创建数据库表失败：{e}"))?;
        conn.pragma_update(None, "user_version", SCHEMA_VERSION)
            .map_err(|e| format!("写入数据库版本失败：{e}"))?;
    } else if version < SCHEMA_VERSION {
        if version < 2 {
            conn.execute_batch(V2_DDL)
                .map_err(|e| format!("升级数据库 v2 表失败：{e}"))?;
        }
        if version < 3 {
            migrate_v3(conn).map_err(|e| format!("升级数据库 v3 失败：{e}"))?;
        }
        if version < 4 {
            migrate_v4(conn).map_err(|e| format!("升级数据库 v4 失败：{e}"))?;
        }
        conn.pragma_update(None, "user_version", SCHEMA_VERSION)
            .map_err(|e| format!("更新数据库版本失败：{e}"))?;
    }
    Ok(())
}

/// v3：电器库更名为接插件库，旧表/旧元信息键原地改名为新名称，保留用户数据。
fn migrate_v3(conn: &Connection) -> Result<(), String> {
    if !table_exists(conn, "connector_part")? && table_exists(conn, "electric_part")? {
        conn.execute_batch("ALTER TABLE electric_part RENAME TO connector_part;")
            .map_err(|e| format!("重命名旧表失败：{e}"))?;
    }
    if table_exists(conn, "meta")? {
        conn.execute_batch(
            "UPDATE OR IGNORE meta SET key = 'connector_library_meta' WHERE key = 'electric_meta';
             DELETE FROM meta WHERE key = 'electric_meta';",
        )
        .map_err(|e| format!("迁移旧元信息失败：{e}"))?;
    }
    Ok(())
}

/// v4：配电盒馈电增加可选额定电流（mA），用于总通道过载核算。
fn migrate_v4(conn: &Connection) -> Result<(), String> {
    if table_exists(conn, "box_feed")? && !column_exists(conn, "box_feed", "rating_ma")? {
        conn.execute_batch("ALTER TABLE box_feed ADD COLUMN rating_ma INTEGER;")
            .map_err(|e| format!("为 box_feed 增加 rating_ma 失败：{e}"))?;
    }
    Ok(())
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| format!("读取表结构失败：{e}"))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| format!("读取表结构失败：{e}"))?;
    for name in rows {
        if name.map_err(|e| format!("读取表结构失败：{e}"))? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn table_exists(conn: &Connection, name: &str) -> Result<bool, String> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [name],
            |row| row.get(0),
        )
        .map_err(|e| format!("检查数据表失败：{e}"))?;
    Ok(count > 0)
}

#[cfg(test)]
#[path = "schema_tests.rs"]
mod tests;