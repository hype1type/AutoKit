//! 清空数据后重建空库的整条链路
//! （`reset::clear_data` → `db::init` → 标准件对照表重新导入、业务数据为空）。
//! 独占一个测试进程：`CARRE_HOME` 是进程级环境变量。

use carre_core::{catalog::Catalog, db, page, reset};

#[test]
fn clear_data_then_db_init_rebuilds_empty_schema_with_catalog_baseline() {
    let home = std::env::temp_dir().join(format!("carre-reset-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let data = home.join("carre/data");
    std::fs::create_dir_all(data.join("library")).unwrap();
    std::fs::create_dir_all(data.join("db")).unwrap();
    std::fs::write(
        data.join("library").join("standard_parts.json"),
        r#"{"条目":[{"代号":"Q1","产品名称":"测试螺栓","采用标准":"GB/T 1","备注":""}]}"#,
    )
    .unwrap();
    std::env::set_var("CARRE_HOME", &home);

    db::init().expect("首次建库失败");
    page::save_page(&page::Page::new("清空前页面", "")).expect("建页失败");
    {
        let conn = rusqlite::Connection::open(data.join("db").join("autokit.db")).unwrap();
        conn.execute(
            "INSERT INTO harness_project(id, code, name, note, created)
             VALUES ('p-0001', 'P01', '清空前的项目', '', '')",
            [],
        )
        .unwrap();
    }

    let outcome = reset::clear_data(&home).expect("清空失败");
    assert!(outcome.backup.dir.join("data/db/autokit.db").is_file());
    assert!(outcome.backup.dir.join("data/json/pages/清空前页面.json").is_file());
    assert!(!data.join("db").join("autokit.db").exists(), "清空后旧库应被移走");
    assert!(data.join("library").join("standard_parts.json").is_file(), "基础对照表要留下");

    let summary = db::init().expect("清空后重建空库失败");
    assert!(summary.contains("数据库已就绪"), "实际：{summary}");

    // 新库：项目表为空，标准件目录从 standard_parts.json 重新导入
    let conn = rusqlite::Connection::open(data.join("db").join("autokit.db")).unwrap();
    let projects: i64 = conn
        .query_row("SELECT COUNT(*) FROM harness_project", [], |row| row.get(0))
        .unwrap();
    assert_eq!(projects, 0, "旧项目应被清空");
    drop(conn);
    assert!(page::list_pages().is_empty(), "旧页面应被清空");
    let catalog = Catalog::load_default();
    assert_eq!(catalog.len(), 1, "标准件基础对照表应重新导入");
    assert_eq!(catalog.get("Q1").unwrap().name, "测试螺栓");

    let _ = std::fs::remove_dir_all(&home);
}