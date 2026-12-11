//! 并接点的命令层测试（挂在 `harness_tests` 下面，共用那套夹具）。
//!
//! 钉住四件事：
//!
//! 1. **id 由后端分配**：前端不可能知道 `n-0007` 有没有被用掉；
//! 2. **并接点跟着导线一次存**：分开存就会出现「导线指着不存在的节点」；
//! 3. **删并接点前先看谁在用它**：还挂着线就拒存，别让人以为只是删了个名字；
//! 4. **存走向树不碰并接点**：它不在树上，被顺手删掉导线就全悬空了。

use carre_core::harness::Harness as CoreHarness;

use super::*;

fn splice_row(name: &str) -> SpliceRow {
    SpliceRow {
        id: String::new(),
        name: name.to_string(),
    }
}

/// 从孔出发、落在一个并接点上的导线。
fn wire_to_node(from: (&str, &str), node: &str) -> WireRow {
    WireRow {
        from_connector: from.0.to_string(),
        from_pin: from.1.to_string(),
        to_node: node.to_string(),
        ..wire_row(("", ""), ("", ""))
    }
}

#[test]
fn save_assigns_splice_ids() {
    let _guard = root();
    let (id, first, _second) = wired_harness("T-SPL-001");

    let doc = save_wires(PROJECT, 
        &id,
        vec![
            wire_to_node((&first, "1"), "n-0001"),
            wire_to_node((&first, "2"), "n-0001"),
        ],
        vec![splice_row("466"), splice_row("GND")],
    )
    .expect("存导线");

    assert_eq!(doc.splices.len(), 2);
    let first_splice = doc.splices.iter().find(|row| row.name == "466").unwrap();
    // 前端传的是空 id，后端分配成 `n-xxxx`
    assert!(first_splice.id.starts_with("n-"), "{}", first_splice.id);

    // 两根线都挂在同一个圆点上，统计里不算悬空
    assert_eq!(doc.stats.dangling, 0, "并接点端点不是悬空");
    assert_eq!(doc.wires.len(), 2);

    // 再存一次：id 不能变（导线指着它）
    let again = save_wires(PROJECT, 
        &id,
        doc.wires.clone(),
        doc.splices.clone(),
    )
    .expect("再存");
    assert_eq!(again.splices.len(), 2);
    assert!(again.splices.iter().any(|row| row.id == first_splice.id));
}

#[test]
fn dropping_a_splice_in_use_is_blocked() {
    let _guard = root();
    let (id, first, _second) = wired_harness("T-SPL-002");

    let doc = save_wires(PROJECT, 
        &id,
        vec![wire_to_node((&first, "1"), "n-0001")],
        vec![splice_row("466")],
    )
    .expect("存导线");

    // 只把并接点删掉、导线原样留着：导线的终点就成了悬空引用
    let err = save_wires(PROJECT, &id, doc.wires.clone(), Vec::new()).unwrap_err();
    assert!(err.contains("不存在"), "{err}");

    // 把导线也删掉就能一起清干净
    let doc = save_wires(PROJECT, &id, Vec::new(), Vec::new()).expect("全清");
    assert!(doc.splices.is_empty());
    assert_eq!(doc.stats.total, 0);
}

#[test]
fn duplicate_splice_names_are_rejected() {
    let _guard = root();
    let (id, first, _second) = wired_harness("T-SPL-003");

    let err = save_wires(PROJECT, 
        &id,
        vec![wire_to_node((&first, "1"), "n-0001")],
        vec![splice_row("466"), splice_row("466")],
    )
    .unwrap_err();
    assert!(err.contains("用了两次"), "{err}");
}

#[test]
fn wire_cannot_point_at_both_a_splice_and_a_pin() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-SPL-004");

    let mut row = wire_to_node((&first, "1"), "n-0001");
    row.to_connector = second.clone();
    row.to_pin = "1".to_string();

    let err = save_wires(PROJECT, &id, vec![row], vec![splice_row("466")]).unwrap_err();
    assert!(err.contains("同时指了"), "{err}");
}

#[test]
fn saving_the_tree_keeps_splices() {
    let _guard = root();
    let (id, first, _second) = wired_harness("T-SPL-005");
    save_wires(PROJECT, 
        &id,
        vec![wire_to_node((&first, "1"), "n-0001")],
        vec![splice_row("466")],
    )
    .expect("存导线");

    // 铺一版走向树（只有接插件节点），并接点不在树上
    let tree = seed_tree(PROJECT, &id).expect("铺树");
    assert!(!tree.nodes.is_empty());
    let saved = CoreHarness::load(&id).expect("读回来");
    let splices: Vec<&harness::Node> = saved
        .nodes
        .iter()
        .filter(|node| harness::NodeKind::parse(&node.kind) == harness::NodeKind::Splice)
        .collect();
    assert_eq!(splices.len(), 1, "铺树不能顺手把并接点删掉");
    assert_eq!(splices[0].name, "466");

    // 再存一次走向树（原样），并接点还得在
    let again = save_tree(PROJECT, 
        &id,
        tree.nodes.clone(),
        tree.segments.clone(),
    )
    .expect("存树");
    // 走向画面上不该出现并接点（它没有位置）
    assert!(again
        .nodes
        .iter()
        .all(|node| node.kind != harness::NodeKind::Splice.as_str()));
    let saved = CoreHarness::load(&id).expect("再读回来");
    assert_eq!(
        saved
            .nodes
            .iter()
            .filter(|node| harness::NodeKind::parse(&node.kind) == harness::NodeKind::Splice)
            .count(),
        1
    );
}

#[test]
fn splice_shows_up_as_a_dot_on_the_schematic() {
    let _guard = root();
    let (id, first, _second) = wired_harness("T-SPL-006");
    save_wires(PROJECT, 
        &id,
        vec![wire_to_node((&first, "1"), "n-0001")],
        vec![splice_row("466")],
    )
    .expect("存导线");

    let doc = schematic_doc(PROJECT, &id, &first).expect("画图");
    let row = doc.rows.iter().find(|row| row.wire.no == "W0001").expect("这一根");
    let node = row.far_node.as_ref().expect("对端是圆点");
    assert_eq!(node.label, "466");
    assert_eq!(node.wires, 1);
    assert_eq!(row.far_code, "466");
    assert!(row.far.no.is_empty());
}
