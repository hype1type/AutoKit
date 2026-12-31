//! 项目维度的单测。
//!
//! 钉住四件事：
//!
//! 1. **旧布局自动迁移**（幂等、备份清单、只搬 h-* 与本项目的三个文件）；
//! 2. **项目之间真隔离**：同一线束号各项目都能用，本项目清单里看不到别项目；
//! 3. **写操作核对目录归属**：切项目时飞在半路的保存不能落到新项目里；
//! 4. **派生 = 复制 + 换 id + 改配对前缀**（不是共享）。

use super::*;

/// 这些用例要真的读写 `harness_root()`，所以必须**独占一个临时数据根** + 串行。
///
/// `paths::base_dir()` 是进程级 `OnceLock`：core 里只有这一组用例用它（其余
/// 用例都是「传目录进来」的纯函数），所以在这里定死一次不会踩到别人。
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

fn home() -> PathBuf {
    HOME.get_or_init(|| {
        let base = std::env::temp_dir().join(format!("carre-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("carre/data/library")).expect("建临时数据根");
        std::fs::create_dir_all(base.join("carre/data/json")).expect("建临时数据根");
        std::fs::create_dir_all(base.join("carre/data/db")).expect("建临时数据根");
        assert!(crate::paths::init_with(&base), "数据根已由别处指定");
        base
    })
    .clone()
}

/// 清掉测试数据库；Windows 上其他并行单测可能短暂持有 SQLite 连接，
/// 直接删文件会因共享冲突失败，需要重试到连接释放。
fn clear_database_files() {
    let db = crate::paths::db_file();
    let files = [
        db.clone(),
        db.with_file_name("autokit.db-wal"),
        db.with_file_name("autokit.db-shm"),
        db.with_file_name("autokit.db-journal"),
    ];
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let mut blocked = false;
        for path in &files {
            match std::fs::remove_file(path) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) if std::time::Instant::now() < deadline => blocked = true,
                Err(err) => panic!("清不掉测试数据库 {}：{err}", path.display()),
            }
        }
        if !blocked {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// 每个用例第一行：拿锁 + 清掉上一次留下的线束根。
fn root(tag: &str) -> std::sync::MutexGuard<'static, ()> {
    home();
    let guard = LOCK.lock().unwrap_or_else(|err| err.into_inner());
    let _ = std::fs::remove_dir_all(harness_root());
    clear_database_files();
    std::fs::create_dir_all(harness_root()).expect("建 harness 根");
    let _ = tag;
    guard
}

fn project() -> Project {
    create_project("P01", "试验车", "").expect("建项目")
}

// ───────────────────────────── 迁移 ─────────────────────────────

#[test]
fn migrate_legacy_collects_old_harnesses_into_p01() {
    let _guard = root("migrate");
    // 旧布局：清单 + 两条线束直接摊在 harness/ 下
    std::fs::write(harness_root().join("index.json"), r#"{"线束":[]}"#).expect("写旧清单");
    for id in ["h-0001", "h-0002"] {
        std::fs::create_dir_all(harness_root().join(id)).expect("建旧线束目录");
    }
    std::fs::create_dir_all(harness_root().join(".trash")).expect("建旧回收站");

    let migrated = migrate_legacy().expect("应该迁移");
    assert_eq!(migrated.code, "P01");
    assert_eq!(load_projects().len(), 1);

    let dir = project_dir(&migrated.id);
    assert!(dir.join("index.json").is_file(), "清单要搬进项目");
    assert!(dir.join("h-0001").is_dir(), "线束目录要搬进项目");
    assert!(dir.join("h-0002").is_dir());
    assert!(dir.join(".trash").is_dir(), "回收站跟着项目走");
    assert!(!harness_root().join("h-0001").exists(), "旧位置不能留一份");
    assert!(
        harness_root().join(".migrate_backup/index.json").is_file(),
        "迁移前要留一份清单备份"
    );
}

#[test]
fn migrate_legacy_runs_once() {
    let _guard = root("migrate-once");
    std::fs::write(harness_root().join("index.json"), r#"{"线束":[]}"#).expect("写旧清单");
    assert!(migrate_legacy().is_some());
    assert!(migrate_legacy().is_none(), "第二次不能再迁一遍");
}

#[test]
fn migrate_legacy_does_nothing_on_a_fresh_library() {
    let _guard = root("migrate-fresh");
    assert!(migrate_legacy().is_none(), "全新的库不该凭空建项目");
    assert!(load_projects().is_empty());
}

// ───────────────────────────── 项目 CRUD ─────────────────────────────

#[test]
fn create_project_rejects_blank_name_and_duplicate_code() {
    let _guard = root("create");
    create_project("P01", "试验车", "").expect("建项目");
    let err = create_project("p01", "另一个", "").unwrap_err();
    assert!(err.contains("已经有一个项目"), "{err}");
    let err = create_project("P02", "   ", "").unwrap_err();
    assert!(err.contains("名称不能空"), "{err}");
}

#[test]
fn delete_project_moves_the_whole_tree_into_trash() {
    let _guard = root("delete");
    let project = project();
    create(&project.id, "HX-0101", "发动机线束").expect("建线束");
    let moved = delete_project(&project.id).expect("删项目");
    assert!(moved.is_dir(), "整个目录要挪进回收站");
    assert!(
        moved.starts_with(harness_root().join(".trash")),
        "回收站位置"
    );
    assert!(!project_dir(&project.id).exists());
    assert!(load_projects().is_empty());
}

#[test]
fn require_project_rejects_unknown_and_blank() {
    let _guard = root("require");
    assert!(require_project("").is_err());
    assert!(require_project("p-0404").is_err(), "不在清单里的项目不能写");
}

// ───────────────────────────── 隔离 ─────────────────────────────

#[test]
fn same_harness_code_is_allowed_in_two_projects() {
    let _guard = root("isolation");
    let a = create_project("P01", "A 车型", "").expect("建 A");
    let b = create_project("P02", "B 车型", "").expect("建 B");

    let first = create(&a.id, "EN", "发动机线束").expect("A 里建 EN");
    let second = create(&b.id, "EN", "发动机线束").expect("B 里建同号的线束");

    // 线束号不唯一：真正区分线束的是内置 id
    assert_ne!(first.id, second.id, "id 必须全局唯一");
    assert_eq!(load_index(&a.id).len(), 1);
    assert_eq!(load_index(&b.id).len(), 1);
    assert_eq!(load_index(&b.id)[0].id, second.id);
    // 按 id 找目录要能找到（配对件那种只有 id 的场景）
    assert_eq!(
        harness_dir(&second.id),
        Some(project_dir(&b.id).join(&second.id))
    );
}

#[test]
fn same_harness_code_is_allowed_twice_in_one_project() {
    let _guard = root("same-project-code");
    let a = create_project("P01", "A 车型", "").expect("建 A");
    let first = create(&a.id, "EN", "发动机线束").expect("第一条 EN");
    let second = create(&a.id, "EN", "发动机线束（改款）").expect("同项目再建同号");

    assert_ne!(first.id, second.id, "同号线束靠内置 id 区分");
    assert_eq!(first.code, "EN");
    assert_eq!(second.code, "EN");
    let rows = load_index(&a.id);
    assert_eq!(rows.len(), 2);
    assert!(rows
        .iter()
        .any(|r| r.id == first.id && r.name == "发动机线束"));
    assert!(rows
        .iter()
        .any(|r| r.id == second.id && r.name == "发动机线束（改款）"));
}

#[test]
fn saving_a_harness_into_the_wrong_project_is_refused() {
    let _guard = root("cross-save");
    let a = create_project("P01", "A 车型", "").expect("建 A");
    let b = create_project("P02", "B 车型", "").expect("建 B");
    let in_a = create(&a.id, "HX-0101", "").expect("A 里建线束");

    // 模拟「切到 B 之后，A 的保存请求才回到后端」
    let err = save(&b.id, &in_a).unwrap_err();
    assert!(err.contains("不在项目"), "{err}");
    assert!(load_index(&b.id).is_empty(), "B 的清单不能被写脏");
}

#[test]
fn harness_ids_keep_going_up_across_projects() {
    let _guard = root("next-id");
    let a = create_project("P01", "A", "").expect("建 A");
    let b = create_project("P02", "B", "").expect("建 B");
    let first = create(&a.id, "HX-0101", "").expect("第一条");
    let second = create(&b.id, "HX-0201", "").expect("第二条");
    assert_eq!(first.id, "h-0001");
    assert_eq!(second.id, "h-0002", "id 不按项目重置");
}

// ───────────────────────────── 派生 ─────────────────────────────

#[test]
fn derive_copies_data_and_renumbers_ids_and_mates() {
    let _guard = root("derive");
    let src = create_project("P01", "A 车型", "").expect("建源项目");
    let c1 = create(&src.id, "HX-0101", "仪表线束").expect("c1");
    let c2 = create(&src.id, "HX-0102", "底盘线束").expect("c2");

    // c1 的 C01 配到 c2 的 C01（跨线束配对，项目内合法）
    let mut h1 = load_in(&src.id, &c1.id).expect("读 c1");
    let plug = h1.add_connector(Connector {
        model: "DJ7021-6.3-21".to_string(),
        cavities: 2,
        ..Default::default()
    });
    h1.connectors[0].mate = format!("{}/{}", c2.id, "c-0001");
    save(&src.id, &h1).expect("存 c1");

    let (copy, count) = derive_project(&src.id, "P02", "A 车型 改款").expect("派生");
    assert_eq!(count, 2);
    assert_ne!(copy.id, src.id);

    let heads = load_index(&copy.id);
    assert_eq!(heads.len(), 2);
    for head in &heads {
        assert!(
            !head.id.starts_with(&format!("{}", src.id)),
            "新项目的线束要换新 id"
        );
        assert!(head.id > c2.id, "新 id 必须排在全库最大值之后：{}", head.id);
    }
    // 线束号照抄：新项目还没出图，人正是照着老编号认的
    assert_eq!(heads[0].code, "HX-0101");

    // 配对件里的前缀必须改成新项目的那条线束
    let copied_h1 = heads
        .iter()
        .find(|head| head.code == "HX-0101")
        .expect("复制的仪表线束");
    let loaded = load_in(&copy.id, &copied_h1.id).expect("读复制件");
    let mate = &loaded.connectors[0].mate;
    let (mate_harness, _) = mate.split_once('/').expect("配对件要带线束");
    assert_ne!(mate_harness, c2.id, "不能还指着源项目那条");
    assert!(
        heads.iter().any(|head| head.id == mate_harness),
        "配对件要指向新项目内部的线束"
    );
    // 源项目不受影响
    let source = load_in(&src.id, &c1.id).expect("读源");
    assert_eq!(source.connectors[0].mate, format!("{}/c-0001", c2.id));
    let _ = plug;
}

#[test]
fn derive_copies_harness_board_and_schematic_layout_together() {
    let _guard = root("derive-layout");
    let src = create_project("P01", "A", "").expect("建源项目");
    let c1 = create(&src.id, "HX-0101", "布局线束").expect("建线束");
    let layout = crate::harness::schematic_layout::save_schematic_layout(
        &src.id,
        &c1.id,
        &serde_json::json!({ "sheet": { "conn:c-1": { "x": 12, "y": 34 } } }),
    )
    .expect("存 A3 版面");
    assert_eq!(layout["sheet"]["conn:c-1"]["x"], 12.0);
    let board = crate::harness::schematic_layout::save_harness_board_layout(
        &src.id,
        &c1.id,
        &serde_json::json!({ "positions": { "conn:c-1": { "x": 56, "y": 78 } }, "exits": { "conn:c-1": "right" } }),
    )
    .expect("存线束图版面");
    assert_eq!(board["exits"]["conn:c-1"], "right");
    // 再保存一次 A3 版面，不能把同记录里的线束图版面冲掉。
    crate::harness::schematic_layout::save_schematic_layout(
        &src.id,
        &c1.id,
        &serde_json::json!({ "sheet": { "conn:c-1": { "x": 90, "y": 91 } } }),
    )
    .expect("再存 A3 版面");
    let kept = crate::harness::schematic_layout::load_harness_board_layout(&src.id, &c1.id);
    assert_eq!(kept["positions"]["conn:c-1"]["x"], 56.0);

    // 清空线束图版面时，A3 版面保留、harnessBoard 真正消失。
    let cleared = crate::harness::schematic_layout::save_harness_board_layout(
        &src.id,
        &c1.id,
        &serde_json::Value::Null,
    )
    .expect("清空线束图版面");
    assert!(cleared.is_null(), "清空后应返回 null，实际 {cleared}");
    let after_clear = crate::harness::schematic_layout::load_schematic_layout(&src.id, &c1.id);
    assert!(after_clear.get("harnessBoard").is_none(), "清空后不应残留 harnessBoard");
    assert_eq!(after_clear["sheet"]["conn:c-1"]["x"], 90.0, "清空线束图版面不能动 A3 版面");

    // 再写回线束图版面后派生，验证同记录随项目一起复制。
    crate::harness::schematic_layout::save_harness_board_layout(
        &src.id,
        &c1.id,
        &serde_json::json!({ "positions": { "conn:c-1": { "x": 56, "y": 78 } }, "exits": { "conn:c-1": "right" } }),
    )
    .expect("重存线束图版面");

    let (copy, _) = derive_project(&src.id, "P02", "A 改款").expect("派生");
    let head = load_index(&copy.id).into_iter().next().expect("派生线束");
    let copied = crate::harness::schematic_layout::load_schematic_layout(&copy.id, &head.id);
    assert_eq!(copied["sheet"]["conn:c-1"]["x"], 90.0);
    assert_eq!(copied["harnessBoard"]["positions"]["conn:c-1"]["x"], 56.0);
    assert_eq!(copied["harnessBoard"]["exits"]["conn:c-1"], "right");
}

#[test]
fn derive_skips_trash() {
    let _guard = root("derive-trash");
    let src = create_project("P01", "A", "").expect("建源项目");
    let gone = create(&src.id, "HX-0101", "不要的线束").expect("建线束");
    delete(&src.id, &gone.id).expect("删线束");

    let (copy, count) = derive_project(&src.id, "P02", "B").expect("派生");
    assert_eq!(count, 0, "回收站里的东西不该复制过去");
    assert!(
        !project_dir(&copy.id).join(".trash").exists(),
        "整个 .trash 都跳过"
    );
}

// ───────────────────────────── 重复 id ─────────────────────────────

#[test]
fn duplicate_harness_ids_are_empty_with_db_primary_key() {
    let _guard = root("dup");
    let a = create_project("P01", "A", "").expect("建 A");
    let b = create_project("P02", "B", "").expect("建 B");
    let in_a = create(&a.id, "HX-0101", "").expect("A 里建线束");
    let in_b = create(&b.id, "HX-0101", "").expect("B 里建同号线束");

    assert_ne!(in_a.id, in_b.id);
    assert!(duplicate_harness_ids().is_empty());
    let ids = all_harness_ids();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&in_a.id) && ids.contains(&in_b.id));
}
// ───────────────────────────── SQLite 迁移 ─────────────────────────────

#[test]
fn legacy_json_is_imported_once_and_round_trips_through_db() {
    let _guard = root("db-import");
    // 标准件库 + 分组覆盖
    std::fs::write(
        crate::paths::catalog_file(),
        serde_json::json!({
            "_meta": {"说明": "legacy"},
            "条目": [{
                "代号": "Q320",
                "产品名称": "六角法兰面螺栓",
                "采用标准": "Q320",
                "备注": "旧数据",
                "页次": 123
            }]
        })
        .to_string(),
    )
    .expect("写标准件库");
    std::fs::write(
        crate::paths::page_groups_file(),
        serde_json::json!({
            "编号组": {"Q320": "P999"},
            "组共用": {"P999": {"标准件": "Q320"}}
        })
        .to_string(),
    )
    .expect("写分组覆盖");
    // 接插件库
    std::fs::write(
        crate::paths::connector_library_file(),
        serde_json::json!({
            "_meta": {"说明": "legacy"},
            "条目": [{
                "件号": "DJ7021-6.3-21",
                "名称": "护套",
                "类别": "接插件",
                "分组": "默认",
                "孔数": 2,
                "公母": "母"
            }]
        })
        .to_string(),
    )
    .expect("写接插件库");

    // 旧布局项目 + 一条带孔位和导线的线束
    let project = Project {
        id: "p-0001".to_string(),
        code: "P01".to_string(),
        name: "旧项目".to_string(),
        note: String::new(),
        created: "2026-01-01".to_string(),
    };
    let dir = project_dir(&project.id);
    std::fs::create_dir_all(&dir).expect("建旧项目目录");
    std::fs::write(
        projects_path(),
        serde_json::json!({"项目": [project.to_json()]}).to_string(),
    )
    .expect("写旧项目清单");
    std::fs::write(
        dir.join("devices.json"),
        serde_json::json!({"器件": [{
            "id": "d-0001",
            "位号": "BAT1",
            "名称": "蓄电池",
            "类别": "电源"
        }]}).to_string(),
    )
    .expect("写旧器件");

    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.name = "旧线束".to_string();
    harness.place_at(dir.join("h-0001"));
    let plug = harness.add_connector(Connector {
        model: "DJ7021-6.3-21".to_string(),
        cavities: 2,
        ..Default::default()
    });
    harness.save().expect("写旧 meta.json");
    let mut configs = std::collections::BTreeMap::new();
    configs.insert(
        "标准".to_string(),
        vec![
            Pin {
                no: "1".to_string(),
                state: "已用".to_string(),
                signal: "KL30".to_string(),
                ..Default::default()
            },
            Pin {
                no: "2".to_string(),
                state: "已用".to_string(),
                signal: "GND".to_string(),
                ..Default::default()
            },
        ],
    );
    harness
        .save_pins(&PinSet {
            connector: plug.id.clone(),
            configs,
        })
        .expect("写旧孔位");
    harness
        .save_wires(&[Wire {
            id: "w-0001".to_string(),
            no: "W0001".to_string(),
            from_connector: plug.id.clone(),
            from_pin: "1".to_string(),
            to_connector: plug.id.clone(),
            to_pin: "2".to_string(),
            wire: Some(75),
            color: "红".to_string(),
            length_src: "估算".to_string(),
            ..Default::default()
        }])
        .expect("写旧导线");

    let first = crate::db::init().expect("首次初始化");
    assert!(first.contains("标准件 1 条"), "{first}");
    assert!(first.contains("接插件物料 1 条"), "{first}");
    assert!(first.contains("项目 1 个、线束 1 条"), "{first}");
    assert!(crate::db::db_file().is_file());
    // 再初始化一次不能重复导入
    let second = crate::db::init().expect("第二次初始化");
    assert!(second.contains("数据库已就绪"), "{second}");
    assert!(!second.contains("首次迁移"), "{second}");
    assert_eq!(crate::catalog::Catalog::load_default().len(), 1);

    let catalog = crate::catalog::Catalog::load_default();
    assert_eq!(catalog.len(), 1);
    let entry = catalog.get("Q320").expect("Q320 已入库");
    assert_eq!(entry.name, "六角法兰面螺栓");
    assert_eq!(catalog.group_key("Q320"), "P999");
    assert_eq!(catalog.group_share("Q320", "标准件").map(String::as_str), Some("Q320"));
    // DB 模式就地编辑 + 分组保存
    let mut catalog = catalog;
    catalog
        .update_entry("Q320", "新名称", "Q320", "新备注", 124)
        .expect("DB 模式改条目");
    catalog.save_groups().expect("DB 模式存分组");
    let catalog = crate::catalog::Catalog::load_default();
    assert_eq!(catalog.get("Q320").expect("还在").name, "新名称");
    assert_eq!(catalog.group_key("Q320"), "P999");

    let mut connector_library = crate::connector_library::ConnectorLibrary::load_default();
    assert_eq!(connector_library.len(), 1);
    assert!(connector_library.get("DJ7021-6.3-21").is_some());
    let mut extra = crate::connector_library::ConnectorPart::new(
        "CAP-001",
        crate::connector_library::PartKind::Terminal,
    );
    extra.name = "端子".to_string();
    connector_library.upsert(extra);
    connector_library.save().expect("DB 模式存接插件库");
    let connector_library = crate::connector_library::ConnectorLibrary::load_default();
    assert_eq!(connector_library.len(), 2);
    assert!(connector_library.get("CAP-001").is_some());

    let projects = load_projects();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].code, "P01");
    assert_eq!(load_devices(&project.id).len(), 1);
    let loaded = load_in(&project.id, &harness.id).expect("DB 读线束");
    assert_eq!(loaded.name, "旧线束");
    assert_eq!(loaded.connectors.len(), 1);
    assert_eq!(loaded.connectors[0].id, "c-0001");
    let pins = loaded.load_pins("c-0001");
    assert_eq!(pins.pins("标准")[0].signal, "KL30");
    let wires = loaded.load_wires();
    assert_eq!(wires.len(), 1);
    assert_eq!(wires[0].no, "W0001");
    assert_eq!(wires[0].from_pin, "1");
}

// ───────────────────────────── 扩展数据迁移（代号册 / 编辑历史 / ui_extra） ─────────────────────────────

#[test]
fn extended_legacy_json_imports_into_db_and_runtime_reads_db() {
    let _guard = root("db-extra-import");
    let data_dir = crate::paths::data_dir();
    for dir in [
        crate::paths::terminal_dir(),
        crate::paths::harness_code_dir(),
        crate::paths::connector_code_dir(),
    ] {
        let _ = std::fs::remove_dir_all(&dir);
    }
    let _ = std::fs::remove_file(crate::catalog_edit::file_path());
    let _ = std::fs::remove_file(crate::paths::json_file("ui_extra.json"));

    // 三类代号册的旧 JSON 文件
    std::fs::create_dir_all(crate::paths::terminal_dir()).expect("建端子目录");
    std::fs::write(
        crate::paths::terminal_dir().join("special.json"),
        serde_json::json!({
            "格式版本": 1,
            "id": "special",
            "名称": "专用端子表",
            "来源": "自定义",
            "条目": [{
                "代号": "K1",
                "名称": "外部代号",
                "别名": ["EXT1"],
                "分组": "外部",
                "类型": "信号",
                "方向": "出",
                "线径": 0.75,
                "备注": "示例"
            }]
        })
        .to_string(),
    )
    .expect("写端子册");
    std::fs::create_dir_all(crate::paths::harness_code_dir()).expect("建线束代号目录");
    std::fs::write(
        crate::paths::harness_code_dir().join("custom-h.json"),
        serde_json::json!({
            "格式版本": 1,
            "id": "custom-h",
            "名称": "自定义线束代号",
            "条目": [{"代号": "EN", "名称": "发动机线束"}]
        })
        .to_string(),
    )
    .expect("写线束册");
    std::fs::create_dir_all(crate::paths::connector_code_dir()).expect("建接插件代号目录");
    std::fs::write(
        crate::paths::connector_code_dir().join("custom-c.json"),
        serde_json::json!({
            "格式版本": 1,
            "id": "custom-c",
            "名称": "自定义接插件代号",
            "条目": [{"代号": "CA01", "分组": "CA", "名称": "发动机连接器"}]
        })
        .to_string(),
    )
    .expect("写接插件册");

    // 目录编辑历史旧 JSON
    std::fs::write(
        crate::catalog_edit::file_path(),
        serde_json::json!([{
            "at": "2026-11-01 22:31:05",
            "code": "Q320",
            "changes": [{"field": "备注", "from": "旧", "to": "新"}],
            "before": {"name": "螺栓", "standard": "Q320", "remark": "旧", "page": 24}
        }])
        .to_string(),
    )
    .expect("写编辑历史");

    // ui_extra：业务键进库、本机偏好留 JSON
    std::fs::write(
        crate::paths::json_file("ui_extra.json"),
        serde_json::json!({
            "harnessProject": "p-0001",
            "entryGroups:demo": {"v": 2, "groups": [], "assign": {}},
            "searchRegex": true,
            "fontSizes": {"body": 14}
        })
        .to_string(),
    )
    .expect("写 ui_extra");

    let first = crate::db::init().expect("首次初始化");
    assert!(first.contains("代号册 3 册"), "{first}");
    assert!(first.contains("目录编辑历史 1 条"), "{first}");
    assert!(first.contains("ui_extra 业务键 2 项"), "{first}");

    // 代号册：迁移后可读、可写，且不再依赖旧文件
    let terminal = crate::terminal::load("special").expect("读端子册");
    assert_eq!(terminal.name, "专用端子表");
    assert_eq!(terminal.entries[0].aliases, vec!["EXT1".to_string()]);
    assert_eq!(terminal.entries[0].wire, Some(0.75));
    let extra = crate::terminal::CodeBook {
        version: crate::terminal::BOOK_VERSION,
        id: "new-book".to_string(),
        name: "新建端子册".to_string(),
        source: "自定义".to_string(),
        note: String::new(),
        entries: vec![crate::terminal::CodeEntry {
            code: "30".to_string(),
            name: "常电".to_string(),
            aliases: Vec::new(),
            group: String::new(),
            kind: String::new(),
            dir: String::new(),
            wire: None,
            note: String::new(),
        }],
    };
    crate::terminal::save(&extra).expect("DB 存端子册");
    assert!(crate::terminal::list()
        .expect("列端子册")
        .iter()
        .any(|item| item.id == "new-book"));
    assert!(
        !crate::paths::terminal_dir().join("new-book.json").exists(),
        "DB 模式下不该再往旧目录写 JSON"
    );

    let harness_book = crate::harness_code::load("custom-h").expect("读线束册");
    assert_eq!(harness_book.entries[0].code, "EN");
    let connector_book = crate::connector_code::load("custom-c").expect("读接插件册");
    assert_eq!(connector_book.entries[0].group, "CA");

    // 编辑历史：迁移一条，新增一条，清空返回 2
    let edits = crate::catalog_edit::load();
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].code, "Q320");
    assert_eq!(edits[0].changes[0].field, "备注");
    crate::catalog_edit::record(crate::catalog_edit::EntryEdit {
        at: crate::catalog_edit::now(),
        code: "Q321".to_string(),
        changes: vec![crate::catalog_edit::FieldChange {
            field: "备注".to_string(),
            from: "a".to_string(),
            to: "b".to_string(),
        }],
        before: crate::catalog_edit::EntrySnapshot {
            name: "n".to_string(),
            standard: "s".to_string(),
            remark: "a".to_string(),
            page: 1,
        },
    })
    .expect("记录编辑");
    assert_eq!(crate::catalog_edit::load().len(), 2);
    assert_eq!(crate::catalog_edit::clear().expect("清空编辑历史"), 2);
    assert!(crate::catalog_edit::load().is_empty());

    // ui_extra：业务键在库，本机键仍在 JSON
    assert_eq!(
        crate::db::ui_kv_get("harnessProject").expect("读业务键"),
        Some(serde_json::json!("p-0001"))
    );
    assert!(crate::db::ui_kv_get("entryGroups:demo").expect("读分组").is_some());
    let local: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(crate::paths::json_file("ui_extra.json")).expect("读本地偏好"),
    )
    .expect("解析本地偏好");
    assert!(local.get("harnessProject").is_none(), "业务键不该留在 JSON");
    assert!(local.get("searchRegex").is_some(), "本机偏好应留在 JSON");
    assert!(local.get("fontSizes").is_some());
    assert!(crate::paths::json_dir().join(".migrate_backup/ui_extra.json").is_file());
    assert!(crate::db::ui_extra_key_is_db("harness-board-layout-v2:h-1"));
    assert!(crate::db::ui_extra_key_is_db("schematicBoardLocks:p-1:h-1"));
    assert!(!crate::db::ui_extra_key_is_db("sidebarMode"));

    let second = crate::db::init().expect("第二次初始化");
    assert!(second.contains("数据库已就绪"), "{second}");
    assert!(!second.contains("首次迁移"), "{second}");
}
