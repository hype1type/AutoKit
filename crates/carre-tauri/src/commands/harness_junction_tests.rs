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

    let doc = save_wires(
        PROJECT,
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
    let again = save_wires(PROJECT, &id, doc.wires.clone(), doc.splices.clone()).expect("再存");
    assert_eq!(again.splices.len(), 2);
    assert!(again.splices.iter().any(|row| row.id == first_splice.id));
}

#[test]
fn dropping_a_splice_in_use_is_blocked() {
    let _guard = root();
    let (id, first, _second) = wired_harness("T-SPL-002");

    let doc = save_wires(
        PROJECT,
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

    let err = save_wires(
        PROJECT,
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
    save_wires(
        PROJECT,
        &id,
        vec![wire_to_node((&first, "1"), "n-0001")],
        vec![splice_row("466")],
    )
    .expect("存导线");

    // 铺一版走向树（只有接插件节点），并接点不在树上
    let tree = seed_tree(PROJECT, &id, false).expect("铺树");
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
    let again = save_tree(PROJECT, &id, tree.nodes.clone(), tree.segments.clone()).expect("存树");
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
    save_wires(
        PROJECT,
        &id,
        vec![wire_to_node((&first, "1"), "n-0001")],
        vec![splice_row("466")],
    )
    .expect("存导线");

    let doc = schematic_doc(PROJECT, &id, &first).expect("画图");
    let row = doc
        .rows
        .iter()
        .find(|row| row.wire.no == "W0001")
        .expect("这一根");
    let node = row.far_node.as_ref().expect("对端是圆点");
    assert_eq!(node.label, "466");
    assert_eq!(node.wires, 1);
    assert_eq!(row.far_code, "466");
    assert!(row.far.no.is_empty());
}

/// 先存导线、后铺走向：两边都从 `n-0001` 起就会撞号，并接点于是「指向自己」，
/// 图上算不出压接位置、彻底不显示（h-0003 的坏法）。这里钉住「同一 id 只有一个含义」。
#[test]
fn splice_never_shares_an_id_with_a_tree_node() {
    let _guard = root();
    let (id, first, _second) = wired_harness("T-SPL-007");

    // ① 树还是空的：并接点先拿到 n-0001
    let doc = save_wires(
        PROJECT,
        &id,
        vec![wire_to_node((&first, "1"), "n-0001")],
        vec![splice_row("466")],
    )
    .expect("存导线");
    let splice_id = doc.splices[0].id.clone();
    assert_eq!(splice_id, "n-0001", "树为空时就是第一个号");

    // ② 现在铺走向：结构节点必须让开 n-0001
    seed_tree(PROJECT, &id, false).expect("铺树");
    let saved = CoreHarness::load(&id).expect("读回来");
    let mut ids: Vec<&str> = saved.nodes.iter().map(|node| node.id.as_str()).collect();
    ids.sort_unstable();
    let count = ids.len();
    ids.dedup();
    assert_eq!(
        ids.len(),
        count,
        "节点 id 撞号了：{:?}",
        saved
            .nodes
            .iter()
            .map(|node| (&node.id, &node.kind))
            .collect::<Vec<_>>()
    );
    // 并接点的号不能被任何结构节点占着（这就是「指向自己」的成因）
    let tree_ids: Vec<&str> = saved
        .nodes
        .iter()
        .filter(|node| harness::NodeKind::parse(&node.kind) != harness::NodeKind::Splice)
        .map(|node| node.id.as_str())
        .collect();
    for node in saved
        .nodes
        .iter()
        .filter(|node| harness::NodeKind::parse(&node.kind) == harness::NodeKind::Splice)
    {
        assert!(
            !tree_ids.contains(&node.id.as_str()),
            "并接点 {} 和结构节点同号",
            node.id
        );
    }
}

/// 撞号的老数据（已经坏在盘上）再存一次导线要**自愈**：并接点换号，指向它的导线跟着换。
#[test]
fn colliding_splice_id_is_renamed_and_wires_follow() {
    let _guard = root();
    let (id, first, _second) = wired_harness("T-SPL-008");
    seed_tree(PROJECT, &id, false).expect("先铺树");
    let tree = CoreHarness::load(&id).expect("读回来");
    let node_id = tree
        .nodes
        .iter()
        .find(|node| node.kind == "接插件")
        .map(|node| node.id.clone())
        .expect("有个接插件节点");

    // 故意让并接点用接插件节点的 id（这就是坏数据的样子）
    let doc = save_wires(
        PROJECT,
        &id,
        vec![wire_to_node((&first, "1"), &node_id)],
        vec![SpliceRow {
            id: node_id.clone(),
            name: "466".to_string(),
        }],
    )
    .expect("存导线应当自愈，而不是存进去");

    let fresh = doc.splices[0].id.clone();
    assert_ne!(fresh, node_id, "撞号的并接点必须换号");
    assert_eq!(doc.wires[0].to_node, fresh, "导线端点要跟着换到新号");

    let saved = CoreHarness::load(&id).expect("读回来");
    assert!(
        saved
            .nodes
            .iter()
            .filter(|node| node.id == fresh)
            .all(|node| harness::NodeKind::parse(&node.kind) == harness::NodeKind::Splice),
        "新号只能属于并接点"
    );
}

/// 导线表有硬错时，**只存并接点照样能存**。
///
/// 这条钉的是分区边界：并接点页的保存不该替导线页报账。以前两者共用
/// `save_wires`，于是「某根导线的孔不在已用」会把压接点改名也一起拒掉，
/// 人看到的提示是导线的问题，以为保存坏了。
#[test]
fn saving_splices_ignores_broken_wires() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-SPL-101");

    let doc = save_wires(
        PROJECT,
        &id,
        vec![
            wire_to_node((&first, "1"), "n-0001"),
            wire_row((&second, "1"), (&first, "2")),
        ],
        vec![splice_row("466")],
    )
    .expect("存导线");
    let point = doc.splices[0].id.clone();
    assert_eq!(doc.stats.dangling, 0);

    // 把 first 的孔全改成「空置」：盘上这两根线的端点立刻都不在已用孔上
    let mut set = pins(PROJECT, &id, &first).expect("读孔位");
    for pin in set.configs.get_mut("标准").unwrap() {
        pin.state = "空置".to_string();
    }
    save_pins(PROJECT, &id, set).expect("存孔位");

    // 整表保存被拦 —— 这是导线页的门，行为不变
    let err = save_wires(PROJECT, &id, doc.wires.clone(), doc.splices.clone()).unwrap_err();
    assert!(err.contains("不在已用孔上"), "{err}");

    // 只存并接点：改名照存，导线一个字都不动
    let after = save_splices(
        PROJECT,
        &id,
        vec![SpliceRow {
            id: point.clone(),
            name: "466A".to_string(),
        }],
    )
    .expect("只存并接点不该被导线的问题挡住");
    assert_eq!(after.splices.len(), 1);
    assert_eq!(after.splices[0].id, point, "已有点的号不能变（导线指着它）");
    assert_eq!(after.splices[0].name, "466A");
    assert_eq!(after.wires.len(), 2);
    assert_eq!(after.wires[0].to_node, "n-0001", "导线不能被顺手改掉");
}

/// 只存并接点这条路也要挡住「删掉一个还接着线的点」。
#[test]
fn splice_save_blocks_deleting_a_point_still_in_use() {
    let _guard = root();
    let (id, first, _second) = wired_harness("T-SPL-102");

    let doc = save_wires(
        PROJECT,
        &id,
        vec![wire_to_node((&first, "1"), "n-0001")],
        vec![splice_row("466")],
    )
    .expect("存导线");
    assert!(doc.splices[0].id.starts_with("n-"));

    let err = save_splices(PROJECT, &id, Vec::new()).unwrap_err();
    assert!(err.contains("还接着线"), "{err}");
    assert!(err.contains("W0001"), "要指名是哪几根线：{err}");

    // 把导线一起处理掉才能删点：这条路径上要先把端点改到别处
    let doc = save_wires(PROJECT, &id, Vec::new(), Vec::new()).expect("全清");
    assert!(doc.splices.is_empty());
}
