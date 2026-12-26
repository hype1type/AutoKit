//! 项目命令层的单测。
//!
//! 钉住界面真正会走的那几步：列（带统计）、建、派生、改名、删。
//! 规则本身在 core 里已经钉过一遍，这里只验「参数进得去、结果出得来、
//! 清单每次都是重算的」。

use super::*;

/// 命令层读写真实目录，必须串行。锁是**全局**那一把（`test_support::harness_lock`）：
/// 这组用例会整棵清空 `harness/`，跟 `harness_tests` 各拿各的锁等于没锁。
fn root() -> std::sync::MutexGuard<'static, ()> {
    crate::test_support::home();
    let guard = crate::test_support::harness_lock();
    // 每个用例从「一个项目都没有」开始：项目列表是全局单文件，不清会互相影响
    let harness_root = carre_core::harness::harness_root();
    let _ = std::fs::remove_dir_all(&harness_root);
    let _ = std::fs::create_dir_all(&harness_root);
    crate::test_support::reset_db();
    guard
}

#[test]
fn create_lists_project_with_its_own_counts() {
    let _guard = root();
    let doc = create("P01", "试验车", "", "").expect("建项目");
    assert_eq!(doc.projects.len(), 1);
    let project = &doc.projects[0];
    assert_eq!(project.code, "P01");
    assert_eq!(project.harnesses, 0);
    assert_eq!(project.devices, 0);

    crate::commands::harness::create(&project.id, "HX-0101", "仪表线束").expect("建线束");
    let again = projects();
    assert_eq!(again.projects[0].harnesses, 1, "统计是现算的");
}

#[test]
fn a_second_project_starts_empty() {
    let _guard = root();
    let first = create("P01", "A 车型", "", "").expect("建 A").projects[0]
        .id
        .clone();
    crate::commands::harness::create(&first, "HX-0101", "仪表线束").expect("建线束");

    let doc = create("P02", "B 车型", "", "").expect("建 B");
    let second = doc
        .projects
        .iter()
        .find(|item| item.code == "P02")
        .expect("B");
    assert_eq!(second.harnesses, 0, "新项目不能继承别人的线束");
    // 同号线束在 B 里也能建
    crate::commands::harness::create(&second.id, "HX-0101", "仪表线束").expect("B 里同号");
}

#[test]
fn derive_copies_harness_count() {
    let _guard = root();
    let src = create("P01", "A 车型", "", "").expect("建 A").projects[0]
        .id
        .clone();
    crate::commands::harness::create(&src, "HX-0101", "仪表线束").expect("c1");
    crate::commands::harness::create(&src, "HX-0102", "底盘线束").expect("c2");

    let doc = create("P02", "A 车型 改款", "", &src).expect("派生");
    let copy = doc
        .projects
        .iter()
        .find(|item| item.code == "P02")
        .expect("副本");
    assert_eq!(copy.harnesses, 2);
    assert_ne!(copy.id, src);
}

#[test]
fn rename_keeps_id_and_rejects_duplicate_code() {
    let _guard = root();
    let first = create("P01", "A 车型", "", "").expect("建 A").projects[0].clone();
    create("P02", "B 车型", "", "").expect("建 B");

    let mut row = first.clone();
    row.code = "P02".to_string();
    let err = save(row).unwrap_err();
    assert!(err.contains("已经有一个项目"), "{err}");

    let mut row = first.clone();
    row.name = "A 车型 小改".to_string();
    let doc = save(row).expect("改名");
    let renamed = doc
        .projects
        .iter()
        .find(|item| item.id == first.id)
        .expect("还在");
    assert_eq!(renamed.name, "A 车型 小改");
    assert_eq!(renamed.id, first.id, "id 不能变：目录名就是它");
}

#[test]
fn delete_removes_it_from_the_list() {
    let _guard = root();
    let id = create("P01", "A 车型", "", "").expect("建 A").projects[0]
        .id
        .clone();
    let doc = delete(&id).expect("删");
    assert!(doc.projects.is_empty());
}
