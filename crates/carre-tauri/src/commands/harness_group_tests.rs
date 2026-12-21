//! 线组的命令层测试（挂在 `harness_tests` 下面，共用那套夹具）。
//!
//! 分开放的理由和 `harness_impact_tests` 一样：`harness_tests.rs` 已经贴着
//! 800 行的线。

use super::*;

fn group_row(code: &str, kind: &str) -> GroupRow {
    GroupRow {
        id: String::new(),
        code: code.to_string(),
        name: String::new(),
        kind: kind.to_string(),
        pitch_mm: None,
        shield: String::new(),
        drain: String::new(),
        remark: String::new(),
        members: Vec::new(),
    }
}

/// 导线表（读回来，改 group 之后整份存回去）。
fn wire_rows(id: &str) -> Vec<WireRow> {
    wire_doc(PROJECT, id).expect("读导线").wires
}

/// 一条两接插件、两根导线的线束（导线端点都在「已用」孔上）。
fn wired(code: &str) -> (String, String, String) {
    let (id, first, second) = wired_harness(code);
    save_wires(
        PROJECT,
        &id,
        vec![
            wire_row((&first, "1"), (&second, "1")),
            wire_row((&first, "2"), (&second, "2")),
        ],
        Vec::new(),
    )
    .expect("存导线");
    (id, first, second)
}

#[test]
fn save_groups_assigns_ids_and_reads_members_back() {
    let _guard = root();
    let (id, _first, _second) = wired("T-GROUP-001");

    let doc = save_groups(PROJECT, &id, vec![group_row("P1", "双绞")]).expect("存线组");
    assert_eq!(doc.groups.len(), 1);
    assert_eq!(doc.groups[0].id, "g-0001", "新组要拿到正式 id");
    // 刚建好还没人属于它
    assert!(doc.groups[0].members.is_empty());
    assert_eq!(doc.unassigned, 2);

    // 把两根线挂上去：引用的是 id（导线表里那一格）
    let mut wires = wire_rows(&id);
    for wire in wires.iter_mut() {
        wire.group = doc.groups[0].id.clone();
    }
    save_wires(PROJECT, &id, wires, Vec::new()).expect("存导线");

    let doc = groups(PROJECT, &id).expect("读线组");
    assert_eq!(doc.groups[0].members.len(), 2, "成员从导线反查");
    assert_eq!(doc.unassigned, 0);
    assert!(doc.problems.is_empty(), "{:?}", doc.problems);
}

#[test]
fn member_refs_survive_group_code_rename() {
    let _guard = root();
    let (id, _first, _second) = wired("T-GROUP-002");
    let saved = save_groups(PROJECT, &id, vec![group_row("P1", "双绞")]).expect("存线组");
    let mut wires = wire_rows(&id);
    for wire in wires.iter_mut() {
        wire.group = saved.groups[0].id.clone();
    }
    save_wires(PROJECT, &id, wires, Vec::new()).expect("存导线");

    // 改组号（图纸上重标了一遍），引用不该断 —— 导线存的是 id 不是组号
    let mut row = saved.groups[0].clone();
    row.code = "P7".to_string();
    let doc = save_groups(PROJECT, &id, vec![row]).expect("存线组");
    assert_eq!(doc.groups[0].members.len(), 2, "{:?}", doc.problems);
    assert_eq!(doc.unassigned, 0);
}

#[test]
fn single_wire_pair_is_a_note_not_a_block() {
    let _guard = root();
    let (id, _first, _second) = wired("T-GROUP-003");
    let mut pair = group_row("P1", "双绞");
    pair.pitch_mm = Some(20);
    let saved = save_groups(PROJECT, &id, vec![pair]).expect("存线组");

    let mut wires = wire_rows(&id);
    wires[0].group = saved.groups[0].id.clone();
    save_wires(PROJECT, &id, wires, Vec::new()).expect("存导线");

    // 只挂了一根：说，但不挡 —— 挡下来这一步就永远走不过去
    let doc = save_groups(PROJECT, &id, vec![saved.groups[0].clone()]).expect("存线组");
    assert_eq!(doc.notes.len(), 1, "{:?}", doc.notes);
    assert!(doc.notes[0].contains("成对"), "{:?}", doc.notes);
    assert!(doc.problems.is_empty(), "{:?}", doc.problems);
}

#[test]
fn delete_group_clears_wire_refs_and_says_how_many() {
    let _guard = root();
    let (id, _first, _second) = wired("T-GROUP-004");
    let saved = save_groups(PROJECT, &id, vec![group_row("P1", "双绞")]).expect("存线组");
    let mut wires = wire_rows(&id);
    for wire in wires.iter_mut() {
        wire.group = saved.groups[0].id.clone();
    }
    save_wires(PROJECT, &id, wires, Vec::new()).expect("存导线");

    // 整组删掉：导线不该留着指向不存在组的引用（那会变成一堆「未分组」的幽灵）
    let doc = save_groups(PROJECT, &id, Vec::new()).expect("删组");
    assert!(doc.groups.is_empty());
    assert_eq!(doc.cleared, 2, "要如实报出清了几根");
    assert_eq!(doc.unassigned, 2);

    let wires = wire_rows(&id);
    assert!(wires.iter().all(|wire| wire.group.is_empty()));
}

#[test]
fn unknown_drain_connector_is_rejected() {
    let _guard = root();
    let (id, _first, _second) = wired("T-GROUP-005");
    let mut row = group_row("S1", "屏蔽");
    row.drain = "c-0099/1".to_string();
    let err = save_groups(PROJECT, &id, vec![row]).unwrap_err();
    assert!(err.contains("不在本束"), "{err}");
}
