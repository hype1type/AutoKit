use super::*;
use crate::backup;
use rusqlite::{params, Connection};
use std::fs;
use std::path::{Path, PathBuf};

fn temp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-sync-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn seed_db(path: &Path, rows: &[(&str, &str)], version: i32) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    if path.exists() {
        fs::remove_file(path).unwrap();
    }
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE ui_kv (
            key TEXT PRIMARY KEY,
            value_json TEXT NOT NULL,
            updated_at TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )
    .unwrap();
    for (key, value) in rows {
        conn.execute(
            "INSERT INTO ui_kv (key, value_json, updated_at) VALUES (?1, ?2, 't')",
            params![key, format!("\"{value}\"")],
        )
        .unwrap();
    }
    conn.pragma_update(None, "user_version", version).unwrap();
}

fn read_ui_kv(path: &Path) -> Vec<(String, String)> {
    let conn = Connection::open(path).unwrap();
    let mut stmt = conn
        .prepare("SELECT key, value_json FROM ui_kv ORDER BY key")
        .unwrap();
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .unwrap();
    rows.map(|row| row.unwrap()).collect()
}

fn data_file(base: &Path, rel: &str) -> PathBuf {
    base.join("carre").join("data").join(rel)
}

fn write_data(base: &Path, rel: &str, body: &str) {
    let path = data_file(base, rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, body).unwrap();
}

fn has_file_named(dir: &Path, name: &str) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if has_file_named(&path, name) {
                return true;
            }
        } else if path.file_name().and_then(|n| n.to_str()) == Some(name) {
            return true;
        }
    }
    false
}

fn test_addr(host: &Host) -> String {
    let address = host.status().addresses.into_iter().next().unwrap();
    let (_, port) = address.rsplit_once(':').unwrap();
    format!("127.0.0.1:{port}")
}

fn manifest_with(paths: &[&str]) -> Manifest {
    Manifest {
        app: APP_ID.to_string(),
        version: PROTOCOL_VERSION,
        snapshot_id: "snap-1".to_string(),
        device_name: "测试端".to_string(),
        created_at: "2026-01-01 00:00:00".to_string(),
        files: paths
            .iter()
            .map(|path| ManifestFile {
                path: path.to_string(),
                size: 1,
                hash: "0123456789abcdef".to_string(),
            })
            .collect(),
    }
}

#[test]
fn parse_address_accepts_lan_forms_and_rejects_garbage() {
    assert_eq!(
        parse_address("192.168.1.8").unwrap(),
        ("192.168.1.8".to_string(), DEFAULT_PORT)
    );
    assert_eq!(
        parse_address(" 192.168.1.8:47821 ").unwrap(),
        ("192.168.1.8".to_string(), 47821)
    );
    assert_eq!(
        parse_address("http://10.0.0.5:5000/").unwrap(),
        ("10.0.0.5".to_string(), 5000)
    );
    for bad in [
        "",
        " ",
        ":47821",
        "192.168.1.8:0",
        "192.168.1.8:99999",
        "192.168.1.8:abc",
        "192.168.1.8/foo",
        "192.168.1.8:47821 extra",
    ] {
        assert!(parse_address(bad).is_err(), "应当拒绝地址：{bad:?}");
    }
}

#[test]
fn safe_paths_and_manifest_validation() {
    assert!(snapshot::safe_relative("library/specs/parts/Q320.json").is_ok());
    assert!(snapshot::safe_relative("db/autokit.db").is_ok());
    for bad in [
        "",
        "/etc/passwd",
        "a\\b.txt",
        "../escape.txt",
        "a/../../escape.txt",
        "a/./b.txt",
        "a//b.txt",
        "C:/Windows/win.ini",
        "a/b:c.txt",
        "a\0b",
    ] {
        assert!(
            snapshot::safe_relative(bad).is_err(),
            "不安全路径应当被拒绝：{bad:?}"
        );
    }

    assert!(snapshot::validate_manifest(&manifest_with(&[
        "db/autokit.db",
        "json/pages/a.json",
        "library/specs/images/a.png"
    ]))
    .is_ok());

    for bad in [
        vec!["../escape.txt"],
        vec!["/abs.txt"],
        vec!["a\\b.txt"],
        vec!["C:/x.txt"],
        vec!["a/../b.txt"],
        vec![".trash/old.txt"],
        vec!["json/pages/.trash/old.json"],
        vec!["backups/x.json"],
        vec!["ai.json"],
        vec!["autokit.db-wal"],
        vec!["dup.txt", "dup.txt"],
        vec!["Case.txt", "case.txt"],
    ] {
        assert!(
            snapshot::validate_manifest(&manifest_with(&bad)).is_err(),
            "非法清单应当被拒绝：{bad:?}"
        );
    }

    let mut wrong_app = manifest_with(&["a.txt"]);
    wrong_app.app = "other-app".into();
    assert!(snapshot::validate_manifest(&wrong_app).is_err());

    let mut wrong_version = manifest_with(&["a.txt"]);
    wrong_version.version = PROTOCOL_VERSION + 1;
    assert!(snapshot::validate_manifest(&wrong_version).is_err());

    let mut bad_hash = manifest_with(&["a.txt"]);
    bad_hash.files[0].hash = "not-a-hash".into();
    assert!(snapshot::validate_manifest(&bad_hash).is_err());
}

#[test]
fn incremental_then_overwrite_roundtrip_with_backup_and_trash() {
    let a = temp_root("a");
    let b = temp_root("b");

    // 共享端 A：两份文本 + 一个 SQLite 库；另有不应被同步的回收站 / ai.json / config。
    write_data(&a, "json/shared.txt", "from A");
    write_data(&a, "json/sub/info.txt", "nested");
    write_data(&a, ".trash/dead.txt", "dead");
    write_data(&a, "json/pages/.trash/nested-dead.json", "dead-nested");
    write_data(&a, "ai.json", "{\"api_key\":\"secret\"}");
    let a_config = a.join("carre/config/config.json");
    fs::create_dir_all(a_config.parent().unwrap()).unwrap();
    fs::write(&a_config, "{}").unwrap();
    seed_db(
        &data_file(&a, "db/autokit.db"),
        &[("k_shared", "A"), ("k_a_only", "A")],
        2,
    );

    // 本机 B：shared.txt 是旧值，另有一个本机独有文件与独有数据库行；已有本机回收站不能被同步清掉。
    write_data(&b, "json/shared.txt", "from B");
    write_data(&b, "json/local-only.txt", "only B");
    write_data(&b, ".trash/keep-local.txt", "keep");
    seed_db(
        &data_file(&b, "db/autokit.db"),
        &[("k_shared", "B"), ("k_b_only", "B")],
        2,
    );

    let host = Host::start_named(&a, Some("车间A")).unwrap();
    let addr = test_addr(&host);

    // 预览：只有 data 下 3 个文件（2 文本 + db）；回收站 / ai.json / config 不算。
    let info = preview(&addr).unwrap();
    assert_eq!(info.name, "车间A");
    assert_eq!(info.files, 3, "清单文件数：{:?}", info);
    assert!(info.bytes > 0);

    // 中途取消：错误文本是 CANCELLED，本地一个字节都不动，也不会生成备份。
    let err = pull(&b, &addr, SyncMode::Incremental, &mut |_, _, _| false).unwrap_err();
    assert_eq!(err, CANCELLED);
    assert_eq!(
        fs::read_to_string(data_file(&b, "json/shared.txt")).unwrap(),
        "from B"
    );
    assert!(backup::list(&b).is_empty(), "取消后不应产生备份");

    // 第一次增量：同名文件以 A 为准，B 独有文件与独有行保留，SQLite 逐行合并。
    let mut progress_calls = 0usize;
    let summary = pull(&b, &addr, SyncMode::Incremental, &mut |_, _, _| {
        progress_calls += 1;
        true
    })
    .unwrap();
    assert!(progress_calls > 0);
    assert_eq!(summary.mode, SyncMode::Incremental);
    assert_eq!(summary.files_total, 3);
    assert_eq!(
        summary.downloaded, 3,
        "shared.txt、sub/info.txt 与 autokit.db 需要下载"
    );
    assert_eq!(summary.skipped, 0);
    assert_eq!(summary.copied, 2, "两个非数据库文件被写入");
    assert_eq!(summary.merged_rows, 2, "A 的 k_shared 更新 + k_a_only 插入");
    assert!(!summary.backup_name.is_empty());
    assert_eq!(backup::list(&b).len(), 1, "同步前必须自动备份");

    assert_eq!(
        fs::read_to_string(data_file(&b, "json/shared.txt")).unwrap(),
        "from A"
    );
    assert_eq!(
        fs::read_to_string(data_file(&b, "json/sub/info.txt")).unwrap(),
        "nested"
    );
    assert_eq!(
        fs::read_to_string(data_file(&b, "json/local-only.txt")).unwrap(),
        "only B",
        "增量模式保留本机独有文件"
    );
    assert_eq!(
        read_ui_kv(&data_file(&b, "db/autokit.db")),
        vec![
            ("k_a_only".to_string(), "\"A\"".to_string()),
            ("k_b_only".to_string(), "\"B\"".to_string()),
            ("k_shared".to_string(), "\"A\"".to_string()),
        ],
        "同主键行以 A 为准，B 独有行保留"
    );
    assert!(
        !b.join("carre/config/config.json").exists(),
        "config 不应跨设备同步"
    );
    let sync_root = snapshot::sync_root(&b);
    assert!(
        fs::read_dir(&sync_root)
            .unwrap()
            .flatten()
            .all(|entry| !entry.file_name().to_string_lossy().starts_with("download-")),
        "暂存目录用完必须清理"
    );

    // 第二次增量且没有任何新增变化：非数据库文件全部跳过；数据库因保留着 B 独有行，
    // 文件摘要与 A 不同，仍会下载后做一次幂等合并，结果不变。
    let again = pull(&b, &addr, SyncMode::Incremental, &mut |_, _, _| true).unwrap();
    assert_eq!(again.downloaded, 1, "只有 autokit.db 的整文件摘要和 A 不同");
    assert_eq!(again.copied, 0);
    assert_eq!(again.skipped, 2);
    assert_eq!(backup::list(&b).len(), 2);
    assert_eq!(
        read_ui_kv(&data_file(&b, "db/autokit.db")).len(),
        3,
        "幂等合并不应多出或丢掉行"
    );

    // 覆盖同步：本机变成 A 的完整副本；local-only 进回收站，B 独有数据库行消失。
    let overwrite = pull(&b, &addr, SyncMode::Overwrite, &mut |_, _, _| true).unwrap();
    assert_eq!(overwrite.mode, SyncMode::Overwrite);
    assert_eq!(overwrite.downloaded, 1, "只有 autokit.db 与 A 不同");
    assert!(overwrite.trashed >= 1);
    assert_eq!(backup::list(&b).len(), 3);
    assert!(
        !data_file(&b, "json/local-only.txt").exists(),
        "覆盖模式本机独有文件不留在 data 根下"
    );
    assert!(
        has_file_named(&data_file(&b, ".trash"), "local-only.txt"),
        "被覆盖掉的本机独有文件必须进回收站"
    );
    assert!(
        data_file(&b, ".trash/keep-local.txt").is_file(),
        "本机原有回收站不能被覆盖同步清理"
    );
    assert!(
        !has_file_named(&data_file(&b, ".trash"), "dead.txt")
            && !has_file_named(&data_file(&b, ".trash"), "nested-dead.json"),
        "共享端顶层与嵌套的 .trash 都不能被同步过来"
    );
    let sync_trash = super::trash::list_in(&b.join("carre").join("data"));
    assert_eq!(
        sync_trash.len(),
        1,
        "覆盖同步生成的回收站快照必须能在客户端回收站列出：{sync_trash:?}"
    );
    assert!(sync_trash[0].dir.starts_with("sync-overwrite-"));
    assert!(sync_trash[0]
        .paths
        .iter()
        .any(|path| path == "json/local-only.txt"));
    assert_eq!(
        read_ui_kv(&data_file(&b, "db/autokit.db")),
        vec![
            ("k_a_only".to_string(), "\"A\"".to_string()),
            ("k_shared".to_string(), "\"A\"".to_string()),
        ],
        "覆盖模式数据库应与 A 一致"
    );
    assert_eq!(
        fs::read_to_string(data_file(&b, "json/shared.txt")).unwrap(),
        "from A"
    );

    host.stop();
    let _ = fs::remove_dir_all(&a);
    let _ = fs::remove_dir_all(&b);
}

#[test]
fn schema_mismatch_is_rejected_before_touching_local_files() {
    let a = temp_root("mismatch-a");
    let b = temp_root("mismatch-b");
    write_data(&a, "json/shared.txt", "from new A");
    seed_db(&data_file(&a, "db/autokit.db"), &[("k", "A")], 3);
    write_data(&b, "json/shared.txt", "old B");
    seed_db(&data_file(&b, "db/autokit.db"), &[("k", "B")], 2);

    let host = Host::start_named(&a, Some("新版本端")).unwrap();
    let addr = test_addr(&host);
    let err = pull(&b, &addr, SyncMode::Incremental, &mut |_, _, _| true).unwrap_err();
    assert!(err.contains("版本不一致"), "错误应说明版本不一致：{err}");
    assert_eq!(
        fs::read_to_string(data_file(&b, "json/shared.txt")).unwrap(),
        "old B",
        "版本不兼容时不能先写非数据库文件"
    );
    assert!(
        backup::list(&b).is_empty(),
        "兼容性检查在备份之前，失败不应留下空备份"
    );
    assert_eq!(
        read_ui_kv(&data_file(&b, "db/autokit.db")),
        vec![("k".to_string(), "\"B\"".to_string())]
    );

    host.stop();
    let _ = fs::remove_dir_all(&a);
    let _ = fs::remove_dir_all(&b);
}

#[test]
fn merge_database_handles_composite_primary_key_and_keeps_local_rows() {
    let local = temp_root("merge-local");
    let incoming = temp_root("merge-incoming");
    fs::create_dir_all(&local).unwrap();
    fs::create_dir_all(&incoming).unwrap();
    let local_db = local.join("local.db");
    let incoming_db = incoming.join("incoming.db");
    let ddl = "CREATE TABLE pair (
            a TEXT NOT NULL,
            b TEXT NOT NULL,
            v TEXT NOT NULL,
            PRIMARY KEY (a, b)
        );
        CREATE TABLE only_local_table (x TEXT PRIMARY KEY);";
    {
        let conn = Connection::open(&local_db).unwrap();
        conn.execute_batch(ddl).unwrap();
        conn.execute_batch(
            "INSERT INTO pair VALUES ('p','1','local-p1'), ('p','2','local-p2');
             INSERT INTO only_local_table VALUES ('keep-me');
             PRAGMA user_version = 2;",
        )
        .unwrap();
    }
    {
        let conn = Connection::open(&incoming_db).unwrap();
        conn.execute_batch(ddl).unwrap();
        conn.execute_batch(
            "INSERT INTO pair VALUES ('p','1','remote-p1'), ('p','3','remote-p3');
             PRAGMA user_version = 2;",
        )
        .unwrap();
    }
    let changed = dbmerge::merge_database(&local_db, &incoming_db).unwrap();
    assert_eq!(changed, 2, "p/1 更新 + p/3 插入");
    let conn = Connection::open(&local_db).unwrap();
    let rows: Vec<(String, String, String)> = conn
        .prepare("SELECT a, b, v FROM pair ORDER BY b")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(
        rows,
        vec![
            ("p".into(), "1".into(), "remote-p1".into()),
            ("p".into(), "2".into(), "local-p2".into()),
            ("p".into(), "3".into(), "remote-p3".into()),
        ]
    );
    let kept: String = conn
        .query_row("SELECT x FROM only_local_table", [], |row| row.get(0))
        .unwrap();
    assert_eq!(kept, "keep-me", "本机独有表不动");

    let _ = fs::remove_dir_all(&local);
    let _ = fs::remove_dir_all(&incoming);
}

#[test]
fn cancelled_after_download_does_not_modify_local_data() {
    let a = temp_root("cancel-a");
    let b = temp_root("cancel-b");
    write_data(&a, "json/shared.txt", "from A");
    write_data(&b, "json/shared.txt", "old B");
    let host = Host::start_named(&a, Some("A")).unwrap();
    let addr = test_addr(&host);

    let mut saw_download = false;
    let err = pull(&b, &addr, SyncMode::Overwrite, &mut |_, _, msg| {
        if msg.starts_with("已下载") {
            saw_download = true;
            return false;
        }
        true
    })
    .unwrap_err();
    assert_eq!(err, CANCELLED);
    assert!(saw_download, "应在下载完成后取消");
    assert_eq!(
        fs::read_to_string(data_file(&b, "json/shared.txt")).unwrap(),
        "old B"
    );
    assert!(backup::list(&b).is_empty(), "取消发生在备份前");

    host.stop();
    let _ = fs::remove_dir_all(&a);
    let _ = fs::remove_dir_all(&b);
}

#[test]
fn share_snapshot_skips_library_and_syncs_it_on_demand() {
    let a = temp_root("lib-a");
    let b = temp_root("lib-b");

    write_data(&a, "json/shared.txt", "from A");
    write_data(&a, "library/specs/images/a.png", "IMG-A");
    write_data(&a, "library/connector_library.json", "{}");
    seed_db(&data_file(&a, "db/autokit.db"), &[("k_shared", "A")], 2);

    let host = Host::start_named(&a, Some("资料库A")).unwrap();
    let addr = test_addr(&host);

    // 开始共享只做基础数据快照：状态 / 预览默认都不含 library，快照目录里也没有 library。
    let status = host.status();
    assert_eq!(status.files, 2, "只含 json 与 db");
    assert!(status.bytes > 0);
    assert!(status.library_available);
    let mut snapshot_dirs = 0usize;
    for entry in fs::read_dir(snapshot::sync_root(&a)).unwrap().flatten() {
        if entry.file_name().to_string_lossy().starts_with("share-") {
            snapshot_dirs += 1;
            assert!(
                !entry.path().join("data").join("library").exists(),
                "共享快照不应复制 data/library"
            );
        }
    }
    assert_eq!(snapshot_dirs, 1);

    let base_info = preview(&addr).unwrap();
    assert_eq!(base_info.files, 2, "默认预览只统计基础数据");
    let lib_info = preview_with_library(&addr, true).unwrap();
    assert_eq!(lib_info.files, 4, "含 library 预览应合并资料库文件");
    assert!(lib_info.bytes > base_info.bytes);
    assert!(
        snapshot::sync_root(&a)
            .join("library-hash-cache.json")
            .is_file(),
        "按需生成资料库清单后应留下哈希缓存"
    );

    // 本机 B 已有一份自己的资料库文件；不含 library 的增量同步保留它且不下载 A 的资料库。
    write_data(&b, "library/specs/images/local.png", "LOCAL-B");
    let incremental = pull(&b, &addr, SyncMode::Incremental, &mut |_, _, _| true).unwrap();
    assert!(!incremental.include_library);
    assert_eq!(incremental.files_total, 2);
    assert_eq!(
        fs::read_to_string(data_file(&b, "json/shared.txt")).unwrap(),
        "from A"
    );
    assert!(!data_file(&b, "library/specs/images/a.png").exists());
    assert_eq!(
        fs::read_to_string(data_file(&b, "library/specs/images/local.png")).unwrap(),
        "LOCAL-B"
    );

    // 含 library 的增量同步：补下 A 的资料库文件，B 独有资料库文件不受影响。
    let with_lib =
        pull_with_library(&b, &addr, SyncMode::Incremental, true, &mut |_, _, _| true).unwrap();
    assert!(with_lib.include_library);
    assert_eq!(with_lib.files_total, 4);
    assert_eq!(
        fs::read_to_string(data_file(&b, "library/specs/images/a.png")).unwrap(),
        "IMG-A"
    );
    assert_eq!(
        fs::read_to_string(data_file(&b, "library/connector_library.json")).unwrap(),
        "{}"
    );
    assert_eq!(
        fs::read_to_string(data_file(&b, "library/specs/images/local.png")).unwrap(),
        "LOCAL-B"
    );

    // 重新开始共享时重建快照不能删掉资料库哈希缓存，含 library 仍可正常预览。
    host.stop();
    let host = Host::start_named(&a, Some("资料库A")).unwrap();
    let addr = test_addr(&host);
    assert!(
        snapshot::sync_root(&a)
            .join("library-hash-cache.json")
            .is_file(),
        "重建快照应保留资料库哈希缓存"
    );
    let again = preview_with_library(&addr, true).unwrap();
    assert_eq!(again.files, 4);

    host.stop();
    let _ = fs::remove_dir_all(&a);
    let _ = fs::remove_dir_all(&b);
}

#[test]
fn overwrite_without_library_keeps_local_library_and_with_library_replaces_it() {
    let a = temp_root("lib-ow-a");
    let b = temp_root("lib-ow-b");

    write_data(&a, "json/shared.txt", "from A");
    write_data(&a, "library/shared.png", "A-shared");
    seed_db(&data_file(&a, "db/autokit.db"), &[("k_shared", "A")], 2);

    write_data(&b, "json/shared.txt", "old B");
    write_data(&b, "json/local-only.txt", "only B");
    write_data(&b, "library/shared.png", "B-old");
    write_data(&b, "library/only-b.png", "B-only");
    seed_db(
        &data_file(&b, "db/autokit.db"),
        &[("k_shared", "B"), ("k_b_only", "B")],
        2,
    );

    let host = Host::start_named(&a, Some("覆盖测试")).unwrap();
    let addr = test_addr(&host);

    // 不含 library 的覆盖：基础数据被替换，本机独有基础文件进回收站；本机资料库原样保留。
    let no_lib = pull(&b, &addr, SyncMode::Overwrite, &mut |_, _, _| true).unwrap();
    assert!(!no_lib.include_library);
    assert_eq!(
        fs::read_to_string(data_file(&b, "json/shared.txt")).unwrap(),
        "from A"
    );
    assert!(!data_file(&b, "json/local-only.txt").exists());
    assert!(has_file_named(&data_file(&b, ".trash"), "local-only.txt"));
    assert_eq!(
        fs::read_to_string(data_file(&b, "library/shared.png")).unwrap(),
        "B-old",
        "不含 library 的覆盖不能清掉本机资料库同名文件"
    );
    assert_eq!(
        fs::read_to_string(data_file(&b, "library/only-b.png")).unwrap(),
        "B-only",
        "不含 library 的覆盖不能清掉本机独有资料库文件"
    );
    assert_eq!(
        read_ui_kv(&data_file(&b, "db/autokit.db")),
        vec![("k_shared".to_string(), "\"A\"".to_string())],
        "数据库按覆盖模式只留共享端内容"
    );

    // 含 library 的覆盖：资料库也被共享端替换，本机独有旧资料文件进回收站。
    let with_lib =
        pull_with_library(&b, &addr, SyncMode::Overwrite, true, &mut |_, _, _| true).unwrap();
    assert!(with_lib.include_library);
    assert_eq!(
        fs::read_to_string(data_file(&b, "library/shared.png")).unwrap(),
        "A-shared"
    );
    assert!(!data_file(&b, "library/only-b.png").exists());
    assert!(has_file_named(&data_file(&b, ".trash"), "only-b.png"));

    host.stop();
    let _ = fs::remove_dir_all(&a);
    let _ = fs::remove_dir_all(&b);
}
