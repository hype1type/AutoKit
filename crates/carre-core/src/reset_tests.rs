use super::*;

fn fake_library(base: &Path) {
    let data = base.join("carre/data");
    std::fs::create_dir_all(data.join("json/pages")).unwrap();
    std::fs::create_dir_all(data.join("library/specs/images")).unwrap();
    std::fs::create_dir_all(data.join("db")).unwrap();
    std::fs::create_dir_all(data.join(".trash/old")).unwrap();
    std::fs::write(data.join("library/standard_parts.json"), "{\"条目\":[]}").unwrap();
    {
        // 必须是合法的 SQLite 文件：清空前会先做 WAL checkpoint
        let conn = rusqlite::Connection::open(data.join("db/autokit.db")).unwrap();
        conn.execute_batch("CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT);")
            .unwrap();
    }
    std::fs::write(data.join("json/pages/a.json"), b"{}").unwrap();
    std::fs::write(data.join("library/specs/images/p.png"), b"png").unwrap();
    std::fs::write(data.join(".trash/old/x.json"), b"{}").unwrap();
}

#[test]
fn clear_moves_everything_into_a_restorable_backup_and_keeps_the_base_marker() {
    let tmp = std::env::temp_dir().join(format!("carre-reset-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    fake_library(&tmp);

    let outcome = clear_data(&tmp).unwrap();
    let backup = outcome.backup;

    assert!(backup.name.starts_with(BACKUP_TAG), "实际：{}", backup.name);
    assert_eq!(backup.dir, tmp.join("carre/backups").join(&backup.name));

    // 旧数据整份留在备份里（含 SQLite、页面与规格图）
    assert!(backup.dir.join("data/db/autokit.db").is_file());
    assert!(backup.dir.join("data/json/pages/a.json").is_file());
    assert!(backup.dir.join("data/library/specs/images/p.png").is_file());
    assert_eq!(backup.files, 3, "应统计移走的数据库、页面与规格图");

    // 原数据目录只剩基础对照表（library 目录保留）与回收站
    let data = tmp.join("carre/data");
    assert!(data.join("library/standard_parts.json").is_file());
    assert!(data.join(".trash/old/x.json").is_file());
    assert!(!data.join("db").exists());
    assert!(!data.join("json").exists());
    assert!(!data.join("library/specs").exists());
    assert!(!data.join("library/standard_parts.json.tmp").exists());

    // 备份列表能看见这一份（桌面备份与还原入口要能一键恢复）
    let listed = backup::list(&tmp);
    assert!(listed.iter().any(|item| item.name == backup.name));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn clear_refuses_when_there_is_nothing_to_move() {
    let tmp = std::env::temp_dir().join(format!("carre-reset-empty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let data = tmp.join("carre/data");
    std::fs::create_dir_all(data.join("library")).unwrap();
    std::fs::write(data.join("library/standard_parts.json"), "{}").unwrap();

    let err = clear_data(&tmp).unwrap_err();
    assert!(err.contains("没有可清空"), "实际：{err}");
    // 失败时不留空备份目录
    let backups = tmp.join("carre/backups");
    let leftovers = std::fs::read_dir(&backups)
        .map(|it| it.flatten().count())
        .unwrap_or(0);
    assert_eq!(leftovers, 0);

    let _ = std::fs::remove_dir_all(&tmp);
}