//! AutoKit 本地 SQLite 数据库（`carre/data/db/autokit.db`）。
//!
//! 跨端约定：Windows 与 Android 共用同一份 schema 与 bundled SQLite。
//! 数据库是线束项目、标准件库与电器件库的唯一权威来源；配置 / 页面 / 模板 /
//! 历史快照等仍按原格式存文件。

mod import;
mod schema;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{Connection, OptionalExtension};

pub use schema::SCHEMA_VERSION;

/// 初始化 / 首次导入互斥：多个线程同时第一次打开时只能有一个执行建表与导入。
static INIT_LOCK: Mutex<()> = Mutex::new(());

/// 默认数据库文件：`carre/data/db/autokit.db`。
pub fn db_file() -> PathBuf {
    crate::paths::db_file()
}

/// 把 `autokit.db` 放到指定 data 目录下的 `db/`（备份 / 测试辅助）。
pub fn db_file_in(data_dir: &Path) -> PathBuf {
    data_dir
        .join(crate::paths::DB_DIR_NAME)
        .join("autokit.db")
}

pub(crate) fn db_err(context: &str, err: rusqlite::Error) -> String {
    format!("{context}：{err}")
}

/// 打开数据库并确保 schema 版本可用；不触发业务导入，供初始化内部使用。
pub(crate) fn open_raw() -> Result<Connection, String> {
    let path = db_file();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("数据目录建不出来：{e}"))?;
    }
    let mut conn =
        Connection::open(&path).map_err(|e| db_err("打开数据库失败", e))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| db_err("设置数据库等待超时失败", e))?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .map_err(|e| db_err("开启外键约束失败", e))?;
    schema::ensure_schema(&mut conn)?;
    Ok(conn)
}

/// 启动初始化：建库 / 升级检查，并在首次打开时把旧 JSON 数据导入数据库。
pub fn init() -> Result<String, String> {
    let imported = ensure_ready_inner()?;
    let conn = open_raw()?;
    let report = meta_get(&conn, "legacy_import_report")?.unwrap_or_default();
    if imported && !report.is_empty() {
        Ok(format!(
            "数据库已就绪：{}（首次迁移：{report}）",
            db_file().display()
        ))
    } else {
        Ok(format!("数据库已就绪：{}", db_file().display()))
    }
}

/// 保证数据库已就绪；若尚未做过旧 JSON 迁移则在这里一次性导入。
pub fn ensure_ready() -> Result<(), String> {
    ensure_ready_inner().map(|_| ())
}

/// 返回本次是否刚刚执行了旧 JSON 迁移（供启动日志区分「首次迁移」与日常打开）。
fn ensure_ready_inner() -> Result<bool, String> {
    let _guard = INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut conn = open_raw()?;
    let legacy_done = meta_get(&conn, "legacy_imported")?.as_deref() == Some("1");
    let mut migrated = !legacy_done;
    if !legacy_done {
        let summary = import::import_legacy(&mut conn)?;
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| db_err("开始迁移标记事务失败", e))?;
        meta_set(&tx, "legacy_imported", "1")?;
        meta_set(&tx, "legacy_import_report", &summary)?;
        tx.commit().map_err(|e| db_err("提交迁移标记失败", e))?;
    }
    let extra = import::import_extended(&mut conn)?;
    if !extra.is_empty() {
        let old = meta_get(&conn, "legacy_import_report")?.unwrap_or_default();
        let combined = if old.is_empty() {
            extra
        } else {
            format!("{old}；{extra}")
        };
        meta_set(&conn, "legacy_import_report", &combined)?;
        migrated = true;
    }
    Ok(migrated)
}

/// 只读检查数据库是否已完成初始化与迁移。
///
/// MCP 等只读入口在调用业务读取前先走这里：用只读方式打开，不建目录、不写
/// schema、不导入旧 JSON。只有当前 schema 版本已经一致且一次性导入标记齐全，
/// 后续 `with_conn` 里的 `ensure_ready()` 才会全部跳过写入路径。
pub fn check_ready_readonly() -> Result<(), String> {
    let path = db_file();
    if !path.is_file() {
        return Err(format!(
            "数据库尚未初始化（{} 不存在）：请先打开一次汽车工具箱完成初始化",
            path.display()
        ));
    }
    let conn = Connection::open_with_flags(
        &path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| db_err("只读打开数据库失败", e))?;
    let version: i32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| db_err("读取数据库版本失败", e))?;
    if version != SCHEMA_VERSION {
        return Err(format!(
            "数据库版本 {version} 与当前只读入口要求的 {SCHEMA_VERSION} 不一致：请先打开一次汽车工具箱完成升级后再使用 MCP"
        ));
    }
    for key in [
        "legacy_imported",
        "codebooks_imported",
        "catalog_edits_imported",
        "ui_extra_split_imported",
    ] {
        let value: Option<String> = conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| row.get(0))
            .optional()
            .map_err(|e| db_err("读取数据库导入状态失败", e))?;
        if value.as_deref() != Some("1") {
            return Err(format!(
                "数据库初始化尚未完成（缺少 {key} 标记）：请先打开一次汽车工具箱完成迁移后再使用 MCP"
            ));
        }
    }
    Ok(())
}

/// 在已就绪的数据库上执行一段操作。
pub(crate) fn with_conn<T>(
    f: impl FnOnce(&mut Connection) -> Result<T, String>,
) -> Result<T, String> {
    ensure_ready()?;
    let mut conn = open_raw()?;
    f(&mut conn)
}

pub(crate) fn meta_get(conn: &Connection, key: &str) -> Result<Option<String>, String> {
    conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
        row.get::<_, String>(0)
    })
    .optional()
    .map_err(|e| db_err("读取数据库元信息失败", e))
}

pub(crate) fn meta_set(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO meta(key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![key, value],
    )
    .map_err(|e| db_err("写入数据库元信息失败", e))?;
    Ok(())
}

/// 写入 RFC3339 UTC 时间戳（跨端统一，不依赖本地时区）。
pub(crate) fn now_ts() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// `ui_extra` 中的哪些键属于跨端共享的业务状态（进 SQLite），其余仍是本机界面偏好（留 JSON）。
pub fn ui_extra_key_is_db(key: &str) -> bool {
    matches!(key, "harnessProject" | "harnessDomainColors")
        || key.starts_with("entryGroups:")
        || key.starts_with("entryGroupsSort:")
        || key.starts_with("templateGroups:")
        || key.starts_with("titleBlock:")
        || key.starts_with("harness-board-")
        || key.starts_with("schematicBoardLocks:")
        || key.starts_with("schematicBoardLayoutTemplates:")
}

pub(crate) fn ui_kv_get_conn(
    conn: &Connection,
    key: &str,
) -> Result<Option<serde_json::Value>, String> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value_json FROM ui_kv WHERE key = ?1",
            [key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| db_err("读取 ui_extra 失败", e))?;
    Ok(raw.and_then(|text| serde_json::from_str(&text).ok()))
}

/// 读一个业务键（不存在返回 `None`）。
pub fn ui_kv_get(key: &str) -> Result<Option<serde_json::Value>, String> {
    with_conn(|conn| ui_kv_get_conn(conn, key))
}

pub(crate) fn ui_kv_set_conn(
    conn: &Connection,
    key: &str,
    value: &serde_json::Value,
) -> Result<(), String> {
    let text = serde_json::to_string(value).map_err(|e| format!("序列化失败：{e}"))?;
    conn.execute(
        "INSERT INTO ui_kv(key, value_json, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        rusqlite::params![key, text, now_ts()],
    )
    .map_err(|e| db_err("保存 ui_extra 失败", e))?;
    Ok(())
}

/// 写一个业务键。
pub fn ui_kv_set(key: &str, value: &serde_json::Value) -> Result<(), String> {
    with_conn(|conn| ui_kv_set_conn(conn, key, value))
}

/// 删一个业务键。
pub fn ui_kv_delete(key: &str) -> Result<(), String> {
    with_conn(|conn| {
        conn.execute("DELETE FROM ui_kv WHERE key = ?1", [key])
            .map_err(|e| db_err("删除 ui_extra 失败", e))?;
        Ok(())
    })
}

/// 备份前把 WAL 内容并回主库，保证只拷 `.db` 文件也能得到完整数据。
pub fn checkpoint_at(db_path: &Path) -> Result<(), String> {
    if !db_path.is_file() {
        return Ok(());
    }
    let conn = Connection::open(db_path).map_err(|e| db_err("打开数据库做 checkpoint 失败", e))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| db_err("设置 checkpoint 等待超时失败", e))?;
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
        .map_err(|e| db_err("合并数据库 WAL 失败", e))?;
    Ok(())
}