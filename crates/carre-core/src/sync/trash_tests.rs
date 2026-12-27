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