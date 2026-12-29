use super::*;

fn node(id: &str, kind: NodeKind, name: &str) -> Node {
    Node {
        id: id.to_string(),
        kind: kind.as_str().to_string(),
        name: name.to_string(),
        ..Node::default()
    }
}

/// 一根从并接点到某个孔的线（另一头由调用方改）。
fn wire(no: &str, node_id: &str, connector: &str, pin: &str) -> Wire {
    Wire {
        id: format!("w-{no}"),
        no: no.to_string(),
        from_node: node_id.to_string(),
        to_connector: connector.to_string(),
        to_pin: pin.to_string(),
        ..Wire::default()
    }
}

fn connector(id: &str, code: &str) -> Connector {
    Connector {
        id: id.to_string(),
        code: code.to_string(),
        ..Connector::default()
    }
}

fn ground(id: &str, code: &str) -> GroundPoint {
    GroundPoint {
        id: id.to_string(),
        code: code.to_string(),
        ..GroundPoint::default()
    }
}

fn device(id: &str, tag: &str, ports: &[&str]) -> Device {
    Device {
        id: id.to_string(),
        tag: tag.to_string(),
        functional: DeviceFunctional {
            ports: ports
                .iter()
                .map(|port| FunctionalPort {
                    id: (*port).to_string(),
                    ..FunctionalPort::default()
                })
                .collect(),
            ..DeviceFunctional::default()
        },
        ..Device::default()
    }
}

fn fuse(id: &str) -> Fuse {
    Fuse {
        id: id.to_string(),
        ..Fuse::default()
    }
}

/* ---------- 搭铁点当端点（§48） ---------- */

#[test]
fn ground_end_is_read_back_whole() {
    let mut item = wire("W1", "gnd:gp-0001", "c-0001", "1");
    let from = wire_end(&item, true);
    // 是本束之外的落点，不是并接点 —— 拿它去并接点表里查永远查不到
    assert!(from.is_node());
    assert!(!from.is_splice());
    assert_eq!(from.ground_id(), Some("gp-0001"));
    // 存进去什么样，读出来还是什么样（前缀不许在写回时被吃掉）
    item.from_node = format!("{GND_PREFIX}{}", from.ground_id().unwrap());
    assert_eq!(item.from_node, "gnd:gp-0001");
}

#[test]
fn splice_end_has_no_ground_id() {
    let item = wire("W1", "n-0001", "c-0001", "1");
    let from = wire_end(&item, true);
    assert_eq!(from.ground_id(), None);
    assert!(from.is_splice());
}

#[test]
fn missing_ground_is_reported() {
    let item = wire("W1", "gnd:gp-0009", "c-0001", "1");
    let problems = wire_end_problems(&item, &[], &[ground("gp-0001", "G1")], &[], &[]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("搭铁点 gp-0009 不存在"),
        "{problems:?}"
    );
}

#[test]
fn existing_ground_passes() {
    let item = wire("W1", "gnd:gp-0001", "c-0001", "1");
    let problems = wire_end_problems(&item, &[], &[ground("gp-0001", "G1")], &[], &[]);
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn ground_prefix_without_id_is_reported() {
    let item = wire("W1", "gnd:", "c-0001", "1");
    let problems = wire_end_problems(&item, &[], &[ground("gp-0001", "G1")], &[], &[]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("没写是哪一个"), "{problems:?}");
}

/// 搭铁点挂在导线上时不该被当成并接点：`splice_uses` 只数真的并接点。
#[test]
fn ground_end_is_not_counted_as_splice() {
    let nodes = vec![node("n-0001", NodeKind::Splice, "466")];
    let wires = vec![
        wire("A", "n-0001", "c-0001", "1"),
        wire("B", "gnd:gp-0001", "c-0002", "2"),
    ];
    let uses = splice_uses(&nodes, &wires, &[]);
    assert_eq!(uses[0].wires, 1, "搭铁端点不能算进并接点");
}

#[test]
fn end_reads_both_sides() {
    let mut item = wire("466", "n-0001", "c-0002", "1");
    item.from_connector = String::new();
    let from = wire_end(&item, true);
    assert!(from.is_node());
    assert!(!from.is_conflict());
    let to = wire_end(&item, false);
    assert_eq!(to.connector, "c-0002");
    assert_eq!(to.pin, "1");
    assert!(!to.is_node());
}

#[test]
fn end_with_both_filled_is_a_conflict() {
    let mut item = wire("466", "n-0001", "c-0002", "1");
    // 指了节点又留着接插件孔：数据坏了，不是「两个都连」
    item.from_connector = "c-0001".to_string();
    item.from_pin = "3".to_string();
    let end = wire_end(&item, true);
    assert!(end.is_node());
    assert!(end.is_conflict());
}

#[test]
fn empty_end_is_empty() {
    let end = wire_end(&Wire::default(), true);
    assert!(end.is_empty());
    assert!(!end.is_node());
    assert!(!end.is_conflict());
}

#[test]
fn only_splice_nodes_count_and_blank_names_sort_last() {
    let nodes = vec![
        node("n-0001", NodeKind::Splice, "B2"),
        node("n-0002", NodeKind::Junction, "分支"),
        node("n-0003", NodeKind::Splice, ""),
        node("n-0004", NodeKind::Connector, "插头"),
        node("n-0005", NodeKind::Splice, "A1"),
    ];
    let rows = splices(&nodes);
    let names: Vec<&str> = rows.iter().map(|node| node.name.as_str()).collect();
    // 没起名的排最后：它本来就该先被补上名字
    assert_eq!(names, vec!["A1", "B2", ""]);
}

#[test]
fn label_falls_back_to_id_not_to_a_made_up_name() {
    let named = node("n-0001", NodeKind::Splice, "466");
    assert_eq!(splice_label(&named), "466");
    let unnamed = node("n-0002", NodeKind::Splice, "  ");
    // 编一个 `J1` 出来会和真的 J1 撞号
    assert_eq!(splice_label(&unnamed), "（n-0002）");
}

#[test]
fn find_ignores_nodes_that_are_not_splices() {
    let nodes = vec![
        node("n-0001", NodeKind::Junction, "分支"),
        node("n-0002", NodeKind::Splice, "466"),
    ];
    assert!(find_splice(&nodes, "n-0001").is_none(), "分支点不是并接点");
    assert!(find_splice(&nodes, "n-0002").is_some());
    assert!(find_splice(&nodes, "n-9999").is_none());
    assert!(find_splice(&nodes, "  ").is_none());
}

#[test]
fn next_name_skips_taken_ones() {
    let nodes = vec![
        node("n-0001", NodeKind::Splice, "J1"),
        node("n-0002", NodeKind::Splice, "J2"),
    ];
    assert_eq!(next_splice_name(&nodes), "J3");
    // 名字按不区分大小写比：`j1` 与 `J1` 在图纸上是同一个
    let nodes = vec![node("n-0001", NodeKind::Splice, "j1")];
    assert_eq!(next_splice_name(&nodes), "J2");
}

#[test]
fn uses_count_wires_and_far_connectors() {
    let nodes = vec![
        node("n-0001", NodeKind::Splice, "466"),
        node("n-0002", NodeKind::Splice, "GND"),
    ];
    let connectors = vec![connector("c-0001", "CN1"), connector("c-0002", "CN2")];
    let wires = vec![
        wire("A", "n-0001", "c-0001", "1"),
        wire("B", "n-0001", "c-0002", "2"),
        wire("C", "n-0001", "c-0001", "3"),
        wire("D", "n-0002", "c-0001", "4"),
    ];
    let uses = splice_uses(&nodes, &wires, &connectors);
    assert_eq!(uses[0].label, "466");
    assert_eq!(uses[0].wires, 3);
    // 编号去重：CN1 出现两次只算一个
    assert_eq!(uses[0].connectors, vec!["CN1", "CN2"]);
    assert_eq!(uses[1].wires, 1);
    assert_eq!(uses[1].connectors, vec!["CN1"]);
}

#[test]
fn wire_without_connector_code_falls_back_to_id() {
    let nodes = vec![node("n-0001", NodeKind::Splice, "466")];
    let connectors = vec![connector("c-0001", "")];
    let wires = vec![wire("A", "n-0001", "c-0001", "1")];
    let uses = splice_uses(&nodes, &wires, &connectors);
    assert_eq!(uses[0].connectors, vec!["c-0001"]);
}

#[test]
fn wire_between_two_splices_is_not_a_connector() {
    let nodes = vec![
        node("n-0001", NodeKind::Splice, "466"),
        node("n-0002", NodeKind::Splice, "GND"),
    ];
    let mut item = wire("A", "n-0001", "", "");
    item.to_node = "n-0002".to_string();
    let uses = splice_uses(&nodes, &[item], &[]);
    // 两头都是并接点：两端各算一根，但都不带来接插件
    assert_eq!(uses[0].wires, 1);
    assert_eq!(uses[1].wires, 1);
    assert!(uses[0].connectors.is_empty());
}

#[test]
fn duplicate_names_block_saving() {
    let nodes = vec![
        node("n-0001", NodeKind::Splice, "466"),
        node("n-0002", NodeKind::Splice, "466"),
    ];
    let problems = splice_problems(&nodes);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("466"), "{problems:?}");
    assert!(
        problems[0].contains("n-0001"),
        "要说清另一个是哪个：{problems:?}"
    );
}

#[test]
fn duplicate_names_compare_case_insensitively() {
    let nodes = vec![
        node("n-0001", NodeKind::Splice, "J1"),
        node("n-0002", NodeKind::Splice, "j1"),
    ];
    assert_eq!(splice_problems(&nodes).len(), 1);
}

#[test]
fn unnamed_splice_is_not_an_error() {
    let nodes = vec![
        node("n-0001", NodeKind::Splice, ""),
        node("n-0002", NodeKind::Splice, ""),
    ];
    // 空名字不挡：图上有 id 兜底，人看得出来「这个还没起名」
    assert!(splice_problems(&nodes).is_empty());
}

#[test]
fn wire_to_missing_splice_is_reported() {
    let nodes = vec![node("n-0001", NodeKind::Splice, "466")];
    let item = wire("A", "n-0002", "c-0001", "1");
    let problems = wire_end_problems(&item, &nodes, &[], &[], &[]);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("起点"), "{problems:?}");
    assert!(problems[0].contains("不存在"), "{problems:?}");
}

#[test]
fn wire_to_unnamed_splice_is_reported() {
    let nodes = vec![node("n-0001", NodeKind::Splice, "")];
    let item = wire("A", "n-0001", "c-0001", "1");
    let problems = wire_end_problems(&item, &nodes, &[], &[], &[]);
    assert!(problems[0].contains("没起名"), "{problems:?}");
}

#[test]
fn conflict_is_reported_once_per_end() {
    let nodes = vec![node("n-0001", NodeKind::Splice, "466")];
    let mut item = wire("A", "n-0001", "c-0001", "1");
    item.from_connector = "c-0001".to_string();
    item.from_pin = "1".to_string();
    let problems = wire_end_problems(&item, &nodes, &[], &[], &[]);
    // 只报一条：起点两个落点；终点是接插件孔，这半不归这里管
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("同时指了"), "{problems:?}");
}

#[test]
fn notes_warn_about_lonely_splices() {
    let nodes = vec![
        node("n-0001", NodeKind::Splice, "466"),
        node("n-0002", NodeKind::Splice, "GND"),
        node("n-0003", NodeKind::Splice, ""),
    ];
    let wires = vec![
        wire("A", "n-0001", "c-0001", "1"),
        wire("B", "n-0001", "c-0002", "2"),
        wire("C", "n-0002", "c-0001", "3"),
    ];
    let notes = splice_notes(&nodes, &wires);
    assert!(
        notes.iter().any(|note| note.contains("孤立圆点")),
        "{notes:?}"
    );
    assert!(
        notes.iter().any(|note| note.contains("只挂了 1 根线")),
        "{notes:?}"
    );
    assert!(
        notes.iter().any(|note| note.contains("没起名")),
        "{notes:?}"
    );
}

#[test]
fn self_loop_on_a_splice_is_caught() {
    let mut item = wire("A", "n-0001", "", "");
    item.to_node = "n-0001".to_string();
    assert!(item.is_self_loop());
    item.to_node = "n-0002".to_string();
    assert!(!item.is_self_loop());
}

/* ---------- 器件端口 / 保险丝端子当端点（§56） ---------- */

#[test]
fn device_port_end_is_read_back_whole() {
    let item = wire("W1", "port:d-bat:B+", "c-0001", "1");
    let from = wire_end(&item, true);
    assert!(from.is_node());
    assert!(!from.is_splice());
    assert_eq!(from.device_port(), Some(("d-bat", "B+")));
    assert_eq!(external_endpoint_label(&item.from_node).as_deref(), Some("端口 d-bat.B+"));
}

#[test]
fn missing_device_or_port_is_reported() {
    let devices = vec![device("d-bat", "BAT", &["B+"])];
    let ok = wire("W1", "port:d-bat:B+", "c-0001", "1");
    assert!(wire_end_problems(&ok, &[], &[], &devices, &[]).is_empty());

    let missing_device = wire("W2", "port:d-nope:B+", "c-0001", "1");
    let problems = wire_end_problems(&missing_device, &[], &[], &devices, &[]);
    assert!(problems[0].contains("器件 d-nope 不存在"), "{problems:?}");

    let missing_port = wire("W3", "port:d-bat:OUT", "c-0001", "1");
    let problems = wire_end_problems(&missing_port, &[], &[], &devices, &[]);
    assert!(problems[0].contains("不存在的端口 OUT"), "{problems:?}");

    let malformed = wire("W4", "port:d-bat", "c-0001", "1");
    let problems = wire_end_problems(&malformed, &[], &[], &devices, &[]);
    assert!(problems[0].contains("格式不对"), "{problems:?}");
}

#[test]
fn fuse_terminal_end_is_read_back_whole() {
    let item = wire("W1", "fuse:f-0001:IN", "c-0001", "1");
    let from = wire_end(&item, true);
    assert!(from.is_node());
    assert!(!from.is_splice());
    assert_eq!(from.fuse_terminal(), Some(("f-0001", "IN")));
    assert_eq!(external_endpoint_label(&item.from_node).as_deref(), Some("保险丝 f-0001 IN"));
}

#[test]
fn missing_or_malformed_fuse_terminal_is_reported() {
    let fuses = vec![fuse("f-0001")];
    let ok = wire("W1", "fuse:f-0001:OUT", "c-0001", "1");
    assert!(wire_end_problems(&ok, &[], &[], &[], &fuses).is_empty());

    let missing = wire("W2", "fuse:f-0009:IN", "c-0001", "1");
    let problems = wire_end_problems(&missing, &[], &[], &[], &fuses);
    assert!(problems[0].contains("保险丝 f-0009 不存在"), "{problems:?}");

    let bad_terminal = wire("W3", "fuse:f-0001:SIDE", "c-0001", "1");
    let problems = wire_end_problems(&bad_terminal, &[], &[], &[], &fuses);
    assert!(problems[0].contains("格式不对"), "{problems:?}");
}

#[test]
fn external_ends_are_not_counted_as_splice() {
    let nodes = vec![node("n-0001", NodeKind::Splice, "466")];
    let wires = vec![
        wire("A", "n-0001", "c-0001", "1"),
        wire("B", "port:d-bat:B+", "c-0002", "2"),
        wire("C", "fuse:f-0001:IN", "c-0003", "3"),
    ];
    let uses = splice_uses(&nodes, &wires, &[]);
    assert_eq!(uses[0].wires, 1, "器件端口 / 保险丝端子不能算进并接点");
}
