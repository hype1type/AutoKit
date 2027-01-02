use super::*;

fn temp_data(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "carre-sync-trash-{tag}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".trash")).unwrap();
    dir
}

#[test]
fn lists_only_sync_snapshots_with_file_count_and_bytes() {
    let data = temp_data("list");
    let snap = data
        .join(".trash")
        .join("sync-overwrite-20261227-203000");
    fs::create_dir_all(snap.join("pages")).unwrap();
    fs::write(snap.join("pages/a.json"), b"12345").unwrap();
    fs::write(snap.join("b.txt"), b"abc").unwrap();
    fs::create_dir_all(data.join(".trash/other")).unwrap();

    let rows = list_in(&data);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].dir, "sync-overwrite-20261227-203000");
    assert_eq!(rows[0].mode, "覆盖同步");
    assert_eq!(rows[0].time, "2026-12-27 20:30");
    assert_eq!(rows[0].files, 2);
    assert_eq!(rows[0].bytes, 8);
    assert_eq!(rows[0].paths, vec!["b.txt", "pages/a.json"]);
    assert_eq!(size_label(rows[0].bytes), "8 B");
    assert_eq!(size_label(512), "512 B");
    assert_eq!(size_label(1536), "1.5 KB");
    let _ = fs::remove_dir_all(&data);
}

#[test]
fn skips_empty_snapshots_and_caps_path_list() {
    let data = temp_data("empty");
    fs::create_dir_all(data.join(".trash/sync-overwrite-20261227-203000/pages")).unwrap();
    let many = data.join(".trash/sync-incremental-20261227-203001");
    fs::create_dir_all(&many).unwrap();
    for i in 0..(MAX_PATHS + 5) {
        fs::write(many.join(format!("f{i:03}.txt")), b"x").unwrap();
    }
    let rows = list_in(&data);
    assert_eq!(rows.len(), 1, "空壳快照不显示");
    assert_eq!(rows[0].dir, "sync-incremental-20261227-203001");
    assert_eq!(rows[0].paths.len(), MAX_PATHS);
    assert!(rows[0].files > MAX_PATHS);
    let _ = fs::remove_dir_all(&data);
}

#[test]
fn restore_brings_back_missing_files_and_skips_existing_ones() {
    let data = temp_data("restore");
    let snap = data.join(".trash").join("sync-overwrite-20261227-203000");
    fs::create_dir_all(snap.join("pages")).unwrap();
    fs::write(snap.join("pages/old.json"), b"old").unwrap();
    fs::write(snap.join("current.txt"), b"old").unwrap();
    fs::write(data.join("current.txt"), b"new").unwrap();

    let (restored, skipped) = restore_in(&data, "sync-overwrite-20261227-203000").unwrap();
    assert_eq!((restored, skipped), (1, 1));
    assert_eq!(fs::read(data.join("pages/old.json")).unwrap(), b"old");
    assert_eq!(fs::read(data.join("current.txt")).unwrap(), b"new");
    assert!(!snap.join("pages").exists(), "搬空的子目录应清掉");
    assert!(snap.join("current.txt").is_file(), "跳过的旧文件留在快照里");
    let _ = fs::remove_dir_all(&data);
}

#[test]
fn fully_restored_snapshot_directory_is_removed() {
    let data = temp_data("full");
    let snap = data.join(".trash").join("sync-overwrite-20261227-203000");
    fs::create_dir_all(snap.join("pages")).unwrap();
    fs::write(snap.join("pages/old.json"), b"old").unwrap();
    assert_eq!(
        restore_in(&data, "sync-overwrite-20261227-203000").unwrap(),
        (1, 0)
    );
    assert!(!snap.exists());
    let _ = fs::remove_dir_all(&data);
}

#[test]
fn rejects_path_escape_and_empties_sync_snapshots() {
    let data = temp_data("safe");
    assert!(restore_in(&data, "../outside").is_err());
    assert!(purge_in(&data, "sync-../outside").is_err());
    let snap = data.join(".trash").join("sync-incremental-20261227-203001");
    fs::create_dir_all(&snap).unwrap();
    fs::write(snap.join("x"), b"1").unwrap();
    assert_eq!(empty_in(&data).unwrap(), (1, 1));
    assert!(list_in(&data).is_empty());
    let _ = fs::remove_dir_all(&data);
}

#[test]
fn lists_legacy_leftovers_apart_from_sync_and_schematic_trash() {
    let data = temp_data("leftovers");
    let trash = data.join(".trash");
    fs::create_dir_all(trash.join("legacy-json-20261226-202451/harness")).unwrap();
    fs::write(
        trash.join("legacy-json-20261226-202451/harness/a.json"),
        b"12345",
    )
    .unwrap();
    fs::create_dir_all(trash.join("storage-legacy-20261227-223057/db")).unwrap();
    fs::write(
        trash.join("storage-legacy-20261227-223057/db/autokit.db"),
        b"db",
    )
    .unwrap();
    fs::create_dir_all(trash.join("sync-overwrite-20261227-203000")).unwrap();
    fs::write(trash.join("sync-overwrite-20261227-203000/old.txt"), b"o").unwrap();
    fs::create_dir_all(trash.join("schematic")).unwrap();
    fs::write(trash.join("schematic/a.json"), b"{}").unwrap();
    fs::create_dir_all(trash.join("records")).unwrap();
    fs::write(trash.join("records/symbol-20261227-203000-000.json"), b"{}").unwrap();
    fs::write(trash.join("loose.txt"), b"xyz").unwrap();
    fs::write(trash.join("sync-note.txt"), b"n").unwrap();
    fs::create_dir_all(trash.join("empty-dir")).unwrap();

    let rows = list_leftovers_in(&data);
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "sync-note.txt",
            "storage-legacy-20261227-223057",
            "loose.txt",
            "legacy-json-20261226-202451",
            "empty-dir"
        ],
        "同步快照和原理图回收站不能混进历史遗留；文件名叫 sync-* 的散文件与空目录也不能漏"
    );
    let legacy = rows
        .iter()
        .find(|row| row.name.starts_with("legacy-json"))
        .unwrap();
    assert_eq!(legacy.label, "旧版 JSON 迁移备份");
    assert_eq!(legacy.time, "2026-12-26 20:24");
    assert_eq!(legacy.files, 1);
    assert_eq!(legacy.bytes, 5);
    assert_eq!(legacy.paths, vec!["harness/a.json"]);
    let loose = rows.iter().find(|row| row.name == "loose.txt").unwrap();
    assert!(!loose.is_dir);
    assert_eq!(loose.label, "其他历史文件");
    assert_eq!(loose.files, 1);
    assert_eq!(loose.bytes, 3);
    let empty = rows.iter().find(|row| row.name == "empty-dir").unwrap();
    assert!(empty.is_dir);
    assert_eq!(empty.files, 0);
    assert_eq!(empty.bytes, 0);

    assert!(purge_leftover_in(&data, "schematic").is_err());
    assert!(
        purge_leftover_in(&data, "records").is_err(),
        "记录型回收站在「资料库」栏，不属于历史遗留，不能从这里被删"
    );
    assert!(purge_leftover_in(&data, "sync-overwrite-20261227-203000").is_err());
    assert!(purge_leftover_in(&data, "../outside").is_err());

    let (count, bytes) = empty_leftovers_in(&data).unwrap();
    assert_eq!(count, 5);
    assert_eq!(bytes, 5 + 2 + 3 + 1);
    assert!(list_leftovers_in(&data).is_empty());
    assert!(trash
        .join("sync-overwrite-20261227-203000/old.txt")
        .is_file());
    assert!(trash.join("schematic/a.json").is_file());
    assert!(trash
        .join("records/symbol-20261227-203000-000.json")
        .is_file());
    assert_eq!(list_in(&data).len(), 1, "同步快照仍由同步栏管理");
    let _ = fs::remove_dir_all(&data);
}
