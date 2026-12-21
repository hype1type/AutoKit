//! 回路图网表的单测。
//!
//! 钉住四件事：
//!
//! 1. **以哪头为基准，方向就跟着翻**（本端是起点 / 终点），箭头不能画反；
//! 2. **没连线的孔按状态分三档**：预留 → 备用、空置 → 盲堵、已用 → 数据缺了线；
//! 3. **孔号按数值排**（`2` 在 `10` 前面），否则图上的顺序对不上护套；
//! 4. **数据有毛病要报出来**（孔位表里没这个孔、一个孔两根线、线径与要求不符），
//!    但**一条都不拦** —— 这一页是只读的。

use super::*;

/// 临时目录（孔位与导线都要落盘才读得出来）。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let stamp = format!(
            "{}-{}",
            tag,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let path = std::env::temp_dir().join(format!("carre-sch-{stamp}"));
        std::fs::create_dir_all(&path).expect("建临时目录");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn pin(no: &str, state: &str, signal: &str, wire: Option<u32>) -> Pin {
    Pin {
        no: no.to_string(),
        state: state.to_string(),
        signal: signal.to_string(),
        desc: format!("{signal} 的功能"),
        kind: "信号".to_string(),
        wire,
        ..Pin::default()
    }
}

fn wire(id: &str, no: &str, from: (&str, &str), to: (&str, &str), size: Option<u32>) -> Wire {
    Wire {
        id: id.to_string(),
        no: no.to_string(),
        from_connector: from.0.to_string(),
        from_pin: from.1.to_string(),
        to_connector: to.0.to_string(),
        to_pin: to.1.to_string(),
        wire: size,
        ..Wire::default()
    }
}

/// 一条两接插件的小线束：`c-0001`（3 孔）与 `c-0002`（2 孔）。
fn harness(
    dir: &std::path::Path,
    pins_one: Vec<Pin>,
    pins_two: Vec<Pin>,
    wires: &[Wire],
) -> Harness {
    let mut item = Harness::new("h-0001", "HX-0101");
    item.path = Some(dir.join("h-0001"));
    item.add_connector(Connector {
        code: "CN1".to_string(),
        cavities: pins_one.len() as u32,
        ..Connector::default()
    });
    item.add_connector(Connector {
        code: "CN2".to_string(),
        cavities: pins_two.len() as u32,
        ..Connector::default()
    });
    let mut set = PinSet {
        connector: "c-0001".to_string(),
        ..PinSet::default()
    };
    set.configs
        .insert(PinSet::DEFAULT_CONFIG.to_string(), pins_one);
    item.save_pins(&set).expect("写孔位 1");
    let mut set = PinSet {
        connector: "c-0002".to_string(),
        ..PinSet::default()
    };
    set.configs
        .insert(PinSet::DEFAULT_CONFIG.to_string(), pins_two);
    item.save_pins(&set).expect("写孔位 2");
    item.save_wires(wires).expect("写导线");
    item
}

/// 最常见的形状：一根线从 CN1 的 1 号孔出来去 CN2 的 1 号孔。
fn basic(dir: &std::path::Path) -> Harness {
    harness(
        dir,
        vec![pin("1", "已用", "SPD", Some(75))],
        vec![pin("1", "已用", "SPD_IN", Some(75))],
        &[wire(
            "w-0001",
            "C1",
            ("c-0001", "1"),
            ("c-0002", "1"),
            Some(75),
        )],
    )
}

#[test]
fn near_side_is_the_start() {
    let dir = TempDir::new("near");
    let item = basic(&dir.0);
    let doc = schematic(&item, "c-0001").expect("画图");
    assert_eq!(doc.code, "CN1");
    assert_eq!(doc.rows.len(), 1);
    let row = &doc.rows[0];
    assert_eq!(row.near.no, "1");
    assert_eq!(row.near.signal, "SPD");
    assert_eq!(row.far_code, "CN2");
    assert_eq!(row.far.no, "1");
    assert_eq!(row.far.signal, "SPD_IN");
    assert!(row.outward, "本端是起点");
    assert!(doc.notes.is_empty(), "{:?}", doc.notes);
}

#[test]
fn picked_from_the_far_side_flips_the_arrow() {
    let dir = TempDir::new("far");
    let item = basic(&dir.0);
    let doc = schematic(&item, "c-0002").expect("画图");
    assert_eq!(doc.code, "CN2");
    assert_eq!(doc.rows[0].near.no, "1");
    assert_eq!(doc.rows[0].far_code, "CN1");
    assert!(!doc.rows[0].outward, "本端是终点，箭头反过来");
}

#[test]
fn pins_are_sorted_by_number_not_by_text() {
    let dir = TempDir::new("order");
    let item = harness(
        &dir.0,
        vec![
            pin("10", "已用", "S10", Some(75)),
            pin("2", "已用", "S2", Some(75)),
            pin("1", "已用", "S1", Some(75)),
        ],
        vec![
            pin("1", "已用", "T1", None),
            pin("2", "已用", "T2", None),
            pin("10", "已用", "T10", None),
        ],
        &[
            wire("w-1", "A", ("c-0001", "10"), ("c-0002", "10"), Some(75)),
            wire("w-2", "B", ("c-0001", "2"), ("c-0002", "2"), Some(75)),
            wire("w-3", "C", ("c-0001", "1"), ("c-0002", "1"), Some(75)),
        ],
    );
    let doc = schematic(&item, "c-0001").expect("画图");
    let order: Vec<&str> = doc.rows.iter().map(|row| row.near.no.as_str()).collect();
    assert_eq!(order, ["1", "2", "10"], "字典序会把 10 排到 2 前面");
}

#[test]
fn unused_pins_split_into_three_kinds() {
    let dir = TempDir::new("classify");
    let item = harness(
        &dir.0,
        vec![
            pin("1", "已用", "SPD", Some(75)),
            pin("2", "预留", "", None),
            pin("3", "空置", "", None),
            pin("4", "已用", "NC", Some(75)),
        ],
        vec![pin("1", "已用", "SPD_IN", Some(75))],
        &[wire(
            "w-0001",
            "C1",
            ("c-0001", "1"),
            ("c-0002", "1"),
            Some(75),
        )],
    );
    let doc = schematic(&item, "c-0001").expect("画图");
    assert_eq!(doc.rows.len(), 1);
    assert_eq!(doc.spare.len(), 1);
    assert_eq!(doc.spare[0].no, "2");
    assert_eq!(doc.empty.len(), 1, "空置要装盲堵");
    assert_eq!(doc.dangling.len(), 1, "已用但没接线");
    assert_eq!(doc.dangling[0].no, "4");
    // 两件事都要说清楚，但都不挡（这一页只读）
    assert!(
        doc.notes.iter().any(|note| note.contains("没接线")),
        "{:?}",
        doc.notes
    );
    assert!(
        doc.notes.iter().any(|note| note.contains("盲堵")),
        "{:?}",
        doc.notes
    );
}

#[test]
fn missing_pin_definition_is_reported_but_still_drawn() {
    let dir = TempDir::new("nopin");
    let item = harness(
        &dir.0,
        vec![pin("1", "已用", "SPD", Some(75))],
        vec![pin("1", "已用", "SPD_IN", Some(75))],
        // 9 号孔在孔位表里根本不存在
        &[wire(
            "w-0001",
            "C1",
            ("c-0001", "9"),
            ("c-0002", "1"),
            Some(75),
        )],
    );
    let doc = schematic(&item, "c-0001").expect("画图");
    assert_eq!(doc.rows.len(), 1, "画不出来就真看不见了，还是要画");
    assert_eq!(doc.rows[0].near.no, "9");
    assert!(doc.rows[0].near.signal.is_empty());
    assert!(
        doc.notes.iter().any(|note| note.contains("孔位表里没有")),
        "{:?}",
        doc.notes
    );
}

#[test]
fn two_wires_on_one_pin_is_reported() {
    let dir = TempDir::new("dup");
    let item = harness(
        &dir.0,
        vec![pin("1", "已用", "SPD", Some(75))],
        vec![pin("1", "已用", "A", None), pin("2", "已用", "B", None)],
        &[
            wire("w-1", "A", ("c-0001", "1"), ("c-0002", "1"), Some(75)),
            wire("w-2", "B", ("c-0001", "1"), ("c-0002", "2"), Some(75)),
        ],
    );
    let doc = schematic(&item, "c-0001").expect("画图");
    assert!(
        doc.notes.iter().any(|note| note.contains("不止一根线")),
        "{:?}",
        doc.notes
    );
}

#[test]
fn size_mismatch_is_reported_with_both_numbers() {
    let dir = TempDir::new("size");
    let item = harness(
        &dir.0,
        // 孔上要求 0.75
        vec![pin("1", "已用", "SPD", Some(75))],
        vec![pin("1", "已用", "SPD_IN", None)],
        // 实际下的是 0.50
        &[wire(
            "w-0001",
            "C1",
            ("c-0001", "1"),
            ("c-0002", "1"),
            Some(50),
        )],
    );
    let doc = schematic(&item, "c-0001").expect("画图");
    assert_eq!(doc.rows[0].wire.size, Some(50));
    let note = doc
        .notes
        .iter()
        .find(|note| note.contains("要求"))
        .expect("要报线径不一致");
    assert!(note.contains("0.75"), "{note}");
    assert!(note.contains("0.5"), "{note}");
}

#[test]
fn missing_size_is_question_mark_not_zero() {
    let dir = TempDir::new("nosize");
    let item = harness(
        &dir.0,
        vec![pin("1", "已用", "SPD", None)],
        vec![pin("1", "已用", "SPD_IN", None)],
        &[wire("w-0001", "C1", ("c-0001", "1"), ("c-0002", "1"), None)],
    );
    let doc = schematic(&item, "c-0001").expect("画图");
    assert_eq!(size_text(doc.rows[0].wire.size), "?");
    assert!(
        doc.notes.iter().any(|note| note.contains("没填线径")),
        "{:?}",
        doc.notes
    );
}

#[test]
fn group_id_is_shown_as_its_code() {
    let dir = TempDir::new("group");
    let mut item = basic(&dir.0);
    item.groups.push(WireGroup {
        id: "g-0001".to_string(),
        code: "P1".to_string(),
        name: "CAN".to_string(),
        kind: "双绞".to_string(),
        ..WireGroup::default()
    });
    let wires = vec![Wire {
        group: "g-0001".to_string(),
        ..wire("w-0001", "C1", ("c-0001", "1"), ("c-0002", "1"), Some(75))
    }];
    item.save_wires(&wires).expect("写导线");
    let doc = schematic(&item, "c-0001").expect("画图");
    assert_eq!(doc.rows[0].wire.group, "P1", "图上要标人认得的组号");
}

#[test]
fn wire_to_another_harness_is_reported() {
    let dir = TempDir::new("cross");
    let item = harness(
        &dir.0,
        vec![pin("1", "已用", "SPD", Some(75))],
        vec![pin("1", "已用", "SPD_IN", None)],
        &[wire(
            "w-0001",
            "C1",
            ("c-0001", "1"),
            ("c-9999", "1"),
            Some(75),
        )],
    );
    let doc = schematic(&item, "c-0001").expect("画图");
    assert_eq!(doc.rows.len(), 1);
    assert_eq!(doc.rows[0].far_code, "c-9999", "找不到就标 id，别装看不见");
    assert!(
        doc.notes.iter().any(|note| note.contains("不在本线束里")),
        "{:?}",
        doc.notes
    );
}

#[test]
fn unknown_connector_is_an_error() {
    let dir = TempDir::new("err");
    let item = basic(&dir.0);
    let err = schematic(&item, "c-0404").unwrap_err();
    assert!(err.contains("c-0404"), "{err}");
}

#[test]
fn outline_counts_used_and_wired() {
    let dir = TempDir::new("outline");
    let item = harness(
        &dir.0,
        vec![
            pin("1", "已用", "SPD", Some(75)),
            pin("2", "已用", "NC", Some(75)),
            pin("3", "预留", "", None),
        ],
        vec![pin("1", "已用", "SPD_IN", None)],
        &[wire(
            "w-0001",
            "C1",
            ("c-0001", "1"),
            ("c-0002", "1"),
            Some(75),
        )],
    );
    let rows = outline(&item);
    assert_eq!(rows.len(), 2);
    let one = rows.iter().find(|row| row.code == "CN1").expect("CN1");
    assert_eq!(one.used, 2);
    assert_eq!(one.wired, 1);
    let two = rows.iter().find(|row| row.code == "CN2").expect("CN2");
    assert_eq!(two.used, 1);
    assert_eq!(two.wired, 1);
}

#[test]
fn pin_order_mixes_numbers_and_text() {
    assert_eq!(pin_order("2", "10"), std::cmp::Ordering::Less);
    assert_eq!(pin_order("A1", "A2"), std::cmp::Ordering::Less);
    // 数字与文字混着时退回字面比较，不 panic
    assert_eq!(pin_order("1", "A1"), std::cmp::Ordering::Less);
}

// ─────────────────────── 并接点（§23） ───────────────────────

fn splice_node(id: &str, name: &str) -> Node {
    Node {
        id: id.to_string(),
        kind: NodeKind::Splice.as_str().to_string(),
        name: name.to_string(),
        ..Node::default()
    }
}

/// 一个孔出去三根线，全落在同一个并接点上（图上是一枚圆点，不是三个框）。
#[test]
fn far_side_can_be_a_splice() {
    let dir = TempDir::new("splice-far");
    let mut item = harness(
        &dir.0,
        vec![
            pin("1", "已用", "KL30", Some(75)),
            pin("2", "已用", "KL30B", Some(75)),
            pin("3", "已用", "KL30C", Some(150)),
        ],
        vec![],
        &[],
    );
    item.nodes.push(splice_node("n-0001", "466"));
    item.save_wires(&[
        Wire {
            id: "w-0001".to_string(),
            no: "466A".to_string(),
            from_connector: "c-0001".to_string(),
            from_pin: "1".to_string(),
            to_node: "n-0001".to_string(),
            ..Wire::default()
        },
        Wire {
            id: "w-0002".to_string(),
            no: "466B".to_string(),
            from_connector: "c-0001".to_string(),
            from_pin: "2".to_string(),
            to_node: "n-0001".to_string(),
            ..Wire::default()
        },
        Wire {
            id: "w-0003".to_string(),
            no: "466C".to_string(),
            from_connector: "c-0001".to_string(),
            from_pin: "3".to_string(),
            to_node: "n-0001".to_string(),
            ..Wire::default()
        },
    ])
    .expect("写导线");

    let doc = schematic(&item, "c-0001").expect("画图");
    assert_eq!(doc.rows.len(), 3);
    for row in &doc.rows {
        // 对端是圆点：没有框、没有孔，只有名字
        assert_eq!(row.far_connector, "");
        assert_eq!(row.far.no, "");
        assert_eq!(row.far_code, "466");
        let node = row.far_node.as_ref().expect("对端应是并接点");
        assert_eq!(node.label, "466");
        // 三根线都挂在这个圆点上，图上一句「还有 3 路」
        assert_eq!(node.wires, 3);
    }
    // 并接点不是「对端接插件不在本线束」—— 不该报跨线束的错
    assert!(
        !doc.notes.iter().any(|note| note.contains("不在本线束")),
        "{:?}",
        doc.notes
    );
}

#[test]
fn deleted_splice_is_marked_not_guessed() {
    let dir = TempDir::new("splice-gone");
    let item = harness(
        &dir.0,
        vec![pin("1", "已用", "KL30", Some(75))],
        vec![],
        &[],
    );
    // 导线指向一个不存在的节点：不编名字，也不假装它还在
    item.save_wires(&[Wire {
        id: "w-0001".to_string(),
        no: "466A".to_string(),
        from_connector: "c-0001".to_string(),
        from_pin: "1".to_string(),
        to_node: "n-9999".to_string(),
        ..Wire::default()
    }])
    .expect("写导线");

    let doc = schematic(&item, "c-0001").expect("画图");
    let node = doc.rows[0].far_node.as_ref().expect("仍应标成并接点");
    assert_eq!(node.label, "（已删除）");
    assert_eq!(node.wires, 0);
}

#[test]
fn splice_to_splice_is_not_a_row_on_a_connector() {
    let dir = TempDir::new("splice-mid");
    let mut item = harness(
        &dir.0,
        vec![pin("1", "已用", "KL30", Some(75))],
        vec![],
        &[],
    );
    item.nodes.push(splice_node("n-0001", "466"));
    item.nodes.push(splice_node("n-0002", "467"));
    item.save_wires(&[
        Wire {
            id: "w-0001".to_string(),
            no: "466A".to_string(),
            from_connector: "c-0001".to_string(),
            from_pin: "1".to_string(),
            to_node: "n-0001".to_string(),
            ..Wire::default()
        },
        // 两个并接点之间的一段：两头都不是接插件，接插件视角的图上不该出现
        Wire {
            id: "w-0002".to_string(),
            no: "467".to_string(),
            from_node: "n-0001".to_string(),
            to_node: "n-0002".to_string(),
            ..Wire::default()
        },
    ])
    .expect("写导线");

    let doc = schematic(&item, "c-0001").expect("画图");
    assert_eq!(doc.rows.len(), 1, "两并接点之间的那段不挂在任何接插件上");
    assert_eq!(doc.rows[0].far_node.as_ref().map(|n| n.wires), Some(2));
}

#[test]
fn splice_branches_list_every_pin_and_wire() {
    let dir = TempDir::new("splice-branches");
    let mut item = harness(
        &dir.0,
        vec![
            pin("1", "已用", "KL30", Some(75)),
            pin("2", "已用", "KL30B", Some(75)),
        ],
        vec![pin("1", "已用", "OUT", Some(75))],
        &[],
    );
    item.nodes.push(splice_node("n-0001", "466"));
    item.save_wires(&[
        Wire {
            id: "w-0001".to_string(),
            no: "466A".to_string(),
            from_connector: "c-0001".to_string(),
            from_pin: "1".to_string(),
            to_node: "n-0001".to_string(),
            ..Wire::default()
        },
        Wire {
            id: "w-0002".to_string(),
            no: "466B".to_string(),
            from_connector: "c-0001".to_string(),
            from_pin: "2".to_string(),
            to_node: "n-0001".to_string(),
            ..Wire::default()
        },
        Wire {
            id: "w-0003".to_string(),
            no: "466C".to_string(),
            from_node: "n-0001".to_string(),
            to_connector: "c-0002".to_string(),
            to_pin: "1".to_string(),
            ..Wire::default()
        },
    ])
    .expect("写导线");

    let doc = schematic(&item, "c-0001").expect("画图");
    let node = doc.rows[0].far_node.as_ref().expect("并接点");
    assert_eq!(node.branches.len(), 3, "三路都要能点出来");
    let labels: Vec<(String, String, String)> = node
        .branches
        .iter()
        .map(|b| (b.code.clone(), b.pin.clone(), b.wire.clone()))
        .collect();
    assert!(
        labels.contains(&("CN1".into(), "1".into(), "466A".into())),
        "{labels:?}"
    );
    assert!(
        labels.contains(&("CN1".into(), "2".into(), "466B".into())),
        "{labels:?}"
    );
    assert!(
        labels.contains(&("CN2".into(), "1".into(), "466C".into())),
        "{labels:?}"
    );
    // 同一行重复挂的并接点也要带上全部分支（不是只第一行有）
    assert_eq!(
        doc.rows[1].far_node.as_ref().map(|n| n.branches.len()),
        Some(3)
    );
}

#[test]
fn doc_carries_connector_metadata_and_wire_details() {
    let dir = TempDir::new("meta");
    let mut item = harness(
        &dir.0,
        vec![pin("1", "已用", "SPD", Some(75))],
        vec![pin("1", "已用", "SPD_IN", Some(75))],
        &[],
    );
    item.connectors[0].name = "组合仪表插头".into();
    item.connectors[0].role = "插头".into();
    item.connectors[0].device_id = "d-0001".into();
    item.connectors[0].mate = "h-0001/c-0002".into();
    item.groups.push(WireGroup {
        id: "g-0001".into(),
        code: "P1".into(),
        name: "CAN 总线".into(),
        kind: "双绞".into(),
        pitch_mm: Some(20),
        shield: "铝箔".into(),
        ..WireGroup::default()
    });
    item.save_wires(&[Wire {
        id: "w-0001".into(),
        no: "C1".into(),
        from_connector: "c-0001".into(),
        from_pin: "1".into(),
        to_connector: "c-0002".into(),
        to_pin: "1".into(),
        wire: Some(75),
        color: "蓝".into(),
        group: "g-0001".into(),
        length_mm: Some(420),
        length_src: "实测".into(),
        remark: "走仪表台右侧".into(),
        ..Wire::default()
    }])
    .expect("写导线");

    let doc = schematic(&item, "c-0001").expect("画图");
    assert_eq!(doc.name, "组合仪表插头");
    assert_eq!(doc.role, "插头");
    assert_eq!(doc.device_id, "d-0001");
    assert_eq!(doc.mate, "CN2", "同线束配对件解析成编号");
    let wire = &doc.rows[0].wire;
    assert_eq!(wire.length_mm, Some(420));
    assert_eq!(wire.length_src, "实测");
    assert_eq!(wire.remark, "走仪表台右侧");
    assert_eq!(wire.group, "P1");
    assert_eq!(wire.group_name, "CAN 总线");
    assert_eq!(wire.group_kind, "双绞");
    assert_eq!(wire.group_pitch_mm, Some(20));
    assert_eq!(wire.group_shield, "铝箔");
    assert_eq!(doc.rows[0].near.wire_req, Some(75));
}

#[test]
fn issues_are_structured_with_targets() {
    let dir = TempDir::new("issues");
    let item = harness(
        &dir.0,
        vec![
            pin("1", "已用", "SPD", Some(75)),
            pin("2", "已用", "NC", Some(75)),
        ],
        vec![pin("1", "已用", "SPD_IN", None)],
        &[wire(
            "w-0001",
            "C1",
            ("c-0001", "1"),
            ("c-0002", "1"),
            Some(50),
        )],
    );
    let doc = schematic(&item, "c-0001").expect("画图");
    let size = doc
        .issues
        .iter()
        .find(|issue| {
            issue.target_kind == "wire" && issue.target == "w-0001" && issue.id.ends_with(":size")
        })
        .expect("线径不一致要定位到导线");
    assert_eq!(size.severity, "error");
    assert!(size.detail.contains("0.75"), "{}", size.detail);
    let dangling = doc
        .issues
        .iter()
        .find(|issue| issue.target_kind == "pin" && issue.target == "2")
        .expect("已用未接线要定位到孔");
    assert_eq!(dangling.severity, "error");
    // 旧版 notes 仍然保留，兼容没有读 issues 的入口
    assert!(doc.notes.iter().any(|note| note.contains("要求")));
}

#[test]
fn ground_endpoint_is_an_external_end_not_a_deleted_splice() {
    let dir = TempDir::new("gnd");
    let item = harness(&dir.0, vec![pin("1", "已用", "GND", Some(75))], vec![], &[]);
    item.save_wires(&[Wire {
        id: "w-0001".into(),
        no: "W1".into(),
        from_connector: "c-0001".into(),
        from_pin: "1".into(),
        to_node: "gnd:gp-0001".into(),
        ..Wire::default()
    }])
    .expect("写导线");
    let doc = schematic(&item, "c-0001").expect("画图");
    let row = &doc.rows[0];
    assert!(row.far_node.is_none(), "搭铁点不是并接点");
    assert_eq!(row.far_code, "搭铁 gp-0001");
    assert!(
        !doc.notes.iter().any(|note| note.contains("并接点")),
        "{:?}",
        doc.notes
    );
}
