//! 线组的单测。
//!
//! 这里钉住的是**「成员从导线反查」这条链**：线组自己不存成员清单，所以
//! 「哪几根线被绞在一起」完全取决于导线表那一格 —— 反查错了，图纸上看不出来，
//! BOM 也不会报，只会在装配时发现少绞了一对。

use super::*;

fn group(id: &str, code: &str, kind: &str) -> WireGroup {
    WireGroup {
        id: id.to_string(),
        code: code.to_string(),
        kind: kind.to_string(),
        ..WireGroup::default()
    }
}

fn wire(no: &str, group: &str) -> Wire {
    Wire {
        id: format!("w-{no}"),
        no: no.to_string(),
        group: group.to_string(),
        ..Wire::default()
    }
}

/// 两个接插件、每个两孔「已用」—— 引出线要落在已用孔上才算数。
fn connectors() -> Vec<Connector> {
    ["c-0001", "c-0002"]
        .iter()
        .map(|id| Connector {
            id: id.to_string(),
            model: "DJ7021-1.5-11".to_string(),
            cavities: 2,
            ..Connector::default()
        })
        .collect()
}

fn sets() -> Vec<PinSet> {
    connectors()
        .iter()
        .map(|connector| {
            let mut set = PinSet {
                connector: connector.id.clone(),
                configs: std::collections::BTreeMap::new(),
            };
            set.ensure_pins(PinSet::DEFAULT_CONFIG, connector.cavities);
            for pin in set.configs.get_mut(PinSet::DEFAULT_CONFIG).expect("刚铺好") {
                pin.state = PinState::Used.as_str().to_string();
            }
            set
        })
        .collect()
}

// ───────────────────────────── 组号 ─────────────────────────────

#[test]
fn next_code_counts_max_not_rows() {
    let groups = vec![
        group("g-0001", "P1", "双绞"),
        // 删掉 P2 之后新建，不该又生出 P2（图纸上已经有人认这个号）
        group("g-0003", "P5", "双绞"),
        group("g-0004", "CAN-P", "双绞"),
    ];
    assert_eq!(next_group_code(&groups, GroupKind::Twisted), "P6");
    // 前缀不同各数各的：屏蔽从 S1 开始
    assert_eq!(next_group_code(&groups, GroupKind::Shielded), "S1");
    assert_eq!(next_group_code(&groups, GroupKind::Both), "PS1");
}

// ───────────────────────────── 解析与成员 ─────────────────────────────

#[test]
fn finds_group_by_id_then_code() {
    let groups = vec![group("g-0001", "P1", "双绞")];
    // 旧数据里手填的是组号，新数据引用 id —— 两种都得认
    assert_eq!(
        find_group(&groups, "g-0001").map(|g| g.id.as_str()),
        Some("g-0001")
    );
    assert_eq!(
        find_group(&groups, "p1").map(|g| g.id.as_str()),
        Some("g-0001")
    );
    // 认不出来就是没有，不要退化成「第一个」
    assert!(find_group(&groups, "P9").is_none());
    assert!(find_group(&groups, "").is_none());
}

#[test]
fn members_follow_wire_table() {
    let groups = [group("g-0001", "P1", "双绞")];
    let wires = [
        wire("W0001", "g-0001"),
        wire("W0002", ""),
        wire("W0003", "P1"),
        // 指向一个不存在的组：不算任何组的成员
        wire("W0004", "g-0099"),
    ];
    let members = group_members(&wires, &groups[0]);
    let nos: Vec<&str> = members.iter().map(|item| item.no.as_str()).collect();
    assert_eq!(nos, vec!["W0001", "W0003"], "id 与组号都算这个组");
}

#[test]
fn drain_splits_connector_and_pin() {
    assert_eq!(
        drain_parts("c-0001/3"),
        Some(("c-0001".to_string(), "3".to_string()))
    );
    // 只有接插件没有孔 = 屏蔽没地方落，当成格式错
    assert!(drain_parts("c-0001").is_none());
    assert!(drain_parts("/3").is_none());
    assert!(drain_parts("c-0001/").is_none());
}

// ───────────────────────────── 校验 ─────────────────────────────

#[test]
fn twisted_pair_needs_two_wires_but_does_not_block_saving() {
    // 节距填上：这条只钉「成对」，节距另有自己的提示
    let mut twisted = group("g-0001", "P1", "双绞");
    twisted.pitch_mm = Some(20);
    let groups = vec![twisted];
    let wires = vec![wire("W0001", "g-0001")];

    // 提示：一对只挂了一根，图纸上照样标「P1 双绞」，没人会发现
    let notes = group_notes(&groups, &wires);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("成对"), "{notes:?}");
    assert!(notes[0].contains("W0001"), "要说是哪根：{notes:?}");

    // 但不能挡保存：先建组、再去导线表挂线，这中间就是「一根都还没有」
    assert!(group_problems(&groups, &wires, &connectors(), &sets()).is_empty());
    assert!(group_problems(&groups, &[], &connectors(), &sets()).is_empty());
}

#[test]
fn twisted_group_without_pitch_is_a_note_only() {
    // 一对绞线没填节距：图纸上「P1 双绞」照样标得出来，绞线机却不知道按多少绞
    let groups = vec![group("g-0001", "P1", "双绞")];
    let wires = vec![wire("W0001", "g-0001"), wire("W0002", "g-0001")];
    let notes = group_notes(&groups, &wires);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("节距"), "{notes:?}");
    assert!(group_problems(&groups, &wires, &connectors(), &sets()).is_empty());
}

#[test]
fn shielded_group_without_wires_is_a_note_only() {
    let groups = vec![group("g-0001", "S1", "屏蔽")];
    let notes = group_notes(&groups, &[]);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("还没有线"), "{notes:?}");
    assert!(group_problems(&groups, &[], &connectors(), &sets()).is_empty());
}

#[test]
fn unknown_kind_is_reported_once() {
    let groups = vec![group("g-0001", "X1", "胶带")];
    let problems = group_problems(&groups, &[], &connectors(), &sets());
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("看不懂"), "{problems:?}");
}

#[test]
fn duplicate_code_is_reported() {
    let groups = vec![
        group("g-0001", "P1", "双绞"),
        // 大小写不同也算同一组：图纸上 `p1` 和 `P1` 分不清
        group("g-0002", "p1", "双绞"),
    ];
    let wires = vec![wire("W0001", "g-0001"), wire("W0002", "g-0001")];
    let problems = group_problems(&groups, &wires, &connectors(), &sets());
    assert!(
        problems.iter().any(|item| item.contains("有 2 组")),
        "{problems:?}"
    );
}

#[test]
fn drain_must_land_on_used_pin() {
    let mut groups = vec![group("g-0001", "S1", "屏蔽")];
    let wires = vec![wire("W0001", "g-0001")];

    // 格式看不懂
    groups[0].drain = "车身".to_string();
    let problems = group_problems(&groups, &wires, &connectors(), &sets());
    assert!(problems[0].contains("看不懂"), "{problems:?}");

    // 接插件不在本束
    groups[0].drain = "c-0099/1".to_string();
    let problems = group_problems(&groups, &wires, &connectors(), &sets());
    assert!(problems[0].contains("不在本束"), "{problems:?}");

    // 孔不在「已用」上（孔数 2，3 号孔不存在）
    groups[0].drain = "c-0001/3".to_string();
    let problems = group_problems(&groups, &wires, &connectors(), &sets());
    assert!(problems[0].contains("已用"), "{problems:?}");

    // 落在已用孔上：通过
    groups[0].drain = "c-0001/1".to_string();
    assert!(group_problems(&groups, &wires, &connectors(), &sets()).is_empty());
}

#[test]
fn empty_drain_is_allowed() {
    // 两端靠屏蔽夹接车身是常规做法 —— 逼着填一个孔只会逼出假数据
    let groups = vec![group("g-0001", "S1", "屏蔽")];
    let wires = vec![wire("W0001", "g-0001")];
    assert!(group_problems(&groups, &wires, &connectors(), &sets()).is_empty());
}

#[test]
fn detach_clears_only_dangling_refs() {
    let groups = vec![group("g-0001", "P1", "双绞")];
    let mut wires = vec![
        wire("W0001", "g-0001"),
        wire("W0002", "P1"),
        wire("W0003", "P7"),
        wire("W0004", ""),
    ];
    let cleared = detach_missing(&groups, &mut wires);
    assert_eq!(cleared, 1, "只有指向 P7 的那根要清");
    assert_eq!(wires[2].group, "");
    // 认得出的两种写法都不能动
    assert_eq!(wires[0].group, "g-0001");
    assert_eq!(wires[1].group, "P1");
}

#[test]
fn group_title_reads_like_a_drawing_note() {
    assert_eq!(group_title(&group("g-0001", "P1", "双绞")), "P1 双绞");
    // 组号空着退回 id —— 报错里总得有个能指认的东西
    assert_eq!(group_title(&group("g-0001", "", "双绞")), "g-0001");
    assert_eq!(
        group_title(&group("g-0001", "P1", "")),
        "P1",
        "类型空着就别硬拼类型"
    );
}

#[test]
fn dangling_wire_group_is_reported_not_silent() {
    let groups = vec![group("g-0001", "P1", "双绞")];
    let wires = vec![wire("W0001", "g-0001"), wire("W0002", "P9")];
    let problems = group_problems(&groups, &wires, &connectors(), &sets());
    // 「只有一根」是提示，「指向不存在的组」是硬错 —— 只报后者
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("W0002") && problems[0].contains("不存在"),
        "{problems:?}"
    );
}
