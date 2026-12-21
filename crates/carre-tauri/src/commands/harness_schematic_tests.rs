//! 回路图命令的测试：只钉「传得对」，业务规则在 core 那边已经测过了。

use super::*;

#[test]
fn empty_connector_picks_one_that_has_wires() {
    let _guard = root();
    let (harness_id, first, _second) = wired_harness("T-SCH-001");
    save_wires(
        PROJECT,
        &harness_id,
        vec![wire_row((&first, "1"), (&_second, "1"))],
        Vec::new(),
    )
    .expect("存导线");

    // 不指定接插件：挑有线的那个（不能挑到只有孔没线的件，一打开是空图）
    let doc = schematic_doc(PROJECT, &harness_id, "").expect("画图");
    assert_eq!(doc.connector, first);
    assert_eq!(doc.rows.len(), 1);
    assert_eq!(doc.outline.len(), 2, "清单要一起给，切接插件不用再取一次");
    assert_eq!(doc.rows[0].wire.size, Some(150));
}

#[test]
fn picking_from_the_far_side_flips_the_arrow() {
    let _guard = root();
    let (harness_id, first, second) = wired_harness("T-SCH-002");
    save_wires(
        PROJECT,
        &harness_id,
        vec![wire_row((&first, "1"), (&second, "1"))],
        Vec::new(),
    )
    .expect("存导线");

    let near = schematic_doc(PROJECT, &harness_id, &first).expect("从起点看");
    assert!(near.rows[0].outward);

    let far = schematic_doc(PROJECT, &harness_id, &second).expect("从终点看");
    assert!(!far.rows[0].outward, "站在终点看，箭头要反过来");
    assert_eq!(far.rows[0].near.no, "1");
}

#[test]
fn unknown_connector_is_rejected() {
    let _guard = root();
    let (harness_id, _first, _second) = wired_harness("T-SCH-003");
    let err = schematic_doc(PROJECT, &harness_id, "c-0404").unwrap_err();
    assert!(err.contains("c-0404"), "{err}");
}

#[test]
fn spare_and_dangling_are_listed_separately() {
    let _guard = root();
    let (harness_id, first, second) = wired_harness("T-SCH-004");
    save_wires(
        PROJECT,
        &harness_id,
        vec![wire_row((&first, "1"), (&second, "1"))],
        Vec::new(),
    )
    .expect("存导线");

    // 把第一个接插件的 2 号孔改成预留：图上要画虚线，不能混进「悬空」
    let mut set = pins(PROJECT, &harness_id, &first).expect("读孔位");
    set.configs.get_mut("标准").expect("标准")[1].state = "预留".to_string();
    set.configs.get_mut("标准").expect("标准")[1].signal = String::new();
    save_pins(PROJECT, &harness_id, set).expect("存孔位");

    let doc = schematic_doc(PROJECT, &harness_id, &first).expect("画图");
    assert_eq!(doc.rows.len(), 1);
    assert_eq!(doc.spare.len(), 1);
    assert!(doc.dangling.is_empty(), "{:?}", doc.dangling);
}
