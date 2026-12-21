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
        std::fs::create_dir_all(base.join("carre/data")).expect("建临时数据根");
        assert!(crate::paths::init_with(&base), "数据根已由别处指定");
        base
    })
    .clone()
}

/// 每个用例第一行：拿锁 + 清掉上一次留下的线束根。
fn root(tag: &str) -> std::sync::MutexGuard<'static, ()> {
    home();
    let guard = LOCK.lock().unwrap_or_else(|err| err.into_inner());
    let _ = std::fs::remove_dir_all(harness_root());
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
fn duplicate_harness_ids_are_reported() {
    let _guard = root("dup");
    let a = create_project("P01", "A", "").expect("建 A");
    let b = create_project("P02", "B", "").expect("建 B");
    let in_a = create(&a.id, "HX-0101", "").expect("建线束");

    // 手工复制整个项目目录（做「派生」时最常见的手法）
    let copy = project_dir(&b.id).join(&in_a.id);
    std::fs::create_dir_all(&copy).expect("建目录");
    std::fs::copy(
        project_dir(&a.id).join(&in_a.id).join("meta.json"),
        copy.join("meta.json"),
    )
    .expect("拷 meta");
    save_index(
        &b.id,
        &mut [HarnessHead {
            id: in_a.id.clone(),
            code: "HX-0201".to_string(),
            name: String::new(),
            connector_count: 0,
            remark: String::new(),
        }],
    )
    .expect("写 B 的清单");

    let problems = duplicate_harness_ids();
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains(&in_a.id), "{}", problems[0]);
}
