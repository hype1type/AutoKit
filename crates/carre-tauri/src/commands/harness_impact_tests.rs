//! 变更影响的命令层测试（挂在 `harness_tests` 下面，共用那套夹具）。
//!
//! 分开放是因为 `harness_tests.rs` 已经顶到 800 行的线：这类「查一遍、报一堆」
//! 的用例还会继续长（以后加线组、加电源分配都要问一遍引用）。

use super::*;

#[test]
fn impact_lists_wires_and_pins_before_deleting() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-IMPACT-001");
    save_wires(
        PROJECT,
        &id,
        vec![wire_row((&first, "1"), (&second, "1"))],
        Vec::new(),
    )
    .expect("存导线");

    let doc = impact(PROJECT, "connector", &first, &id).expect("查影响");

    // 导线留着就成断线：删之前必须看见
    let line = doc
        .items
        .iter()
        .find(|item| item.kind == "导线")
        .expect("应报出导线");
    assert_eq!(line.level, "断引用");
    assert!(
        line.detail.contains(':'),
        "要写清从哪孔到哪孔：{}",
        line.detail
    );
    assert_eq!(doc.broken, 1);
    // wired_harness 把两个孔都填了信号名 → 孔位表会跟着删
    assert_eq!(doc.lost, 1);
}

#[test]
fn impact_of_clean_connector_is_empty() {
    let _guard = root();
    let mut doc = new_harness("T-IMPACT-002");
    doc.connectors.push(connector_row("DJ7021-6.3-21", 2));
    let saved = save(PROJECT, doc).expect("保存");
    let saved = load(PROJECT, &saved.id).expect("读回来");
    let id = saved.connectors[0].id.clone();

    // 孔位还铺出来过（空表），没连线、没配对、没走向 —— 删了什么都不留
    let _ = pins(PROJECT, &saved.id, &id).expect("读孔位");
    let doc = impact(PROJECT, "connector", &id, &saved.id).expect("查影响");
    assert_eq!(doc.broken, 0);
    assert_eq!(doc.lost, 0);
    assert!(doc.items.is_empty(), "{:?}", doc.items);
}

#[test]
fn impact_of_part_reports_who_uses_the_model() {
    let _guard = root();
    let _ = wired_harness("T-IMPACT-003");

    let doc = impact(PROJECT, "part", "DJ7021-6.3-21", "").expect("查影响");

    // 测试 home 里的线束是累积的（同一个进程共用），只断言「至少报出这条束」
    assert!(doc.broken >= 1);
    let hit = doc
        .items
        .iter()
        .find(|item| item.place.contains("T-IMPACT-003"))
        .expect("应报出用这个型号的接插件");
    assert!(hit.detail.contains("物料清单"), "{}", hit.detail);
}

#[test]
fn impact_rejects_unknown_target() {
    let _guard = root();
    assert!(impact(PROJECT, "bogus", "x", "").is_err());
    // 线束不存在要报错，不能当成「没有影响」—— 那会让人以为删了没事
    assert!(impact(PROJECT, "connector", "c-0001", "h-9999").is_err());
}
