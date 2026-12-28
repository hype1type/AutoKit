use super::*;
use std::collections::BTreeMap;

fn node(id: &str, ref_name: &str, kind: &str, pins: &[&str], map: &[(&str, &str)]) -> SchematicNode {
    SchematicNode {
        id: id.to_string(),
        symbol_id: kind.to_string(),
        kind: kind.to_string(),
        ref_name: ref_name.to_string(),
        pins: pins.iter().map(|item| item.to_string()).collect(),
        pin_bindings: map
            .iter()
            .map(|(pin, port)| (pin.to_string(), port.to_string()))
            .collect::<BTreeMap<_, _>>(),
        x: 50.0,
        y: 50.0,
        ..SchematicNode::default()
    }
}

fn wire(id: &str, a: (&str, &str), b: (&str, &str)) -> SchematicWire {
    SchematicWire {
        id: id.to_string(),
        from: WireEnd {
            node_id: a.0.to_string(),
            pin_id: a.1.to_string(),
        },
        to: WireEnd {
            node_id: b.0.to_string(),
            pin_id: b.1.to_string(),
        },
        ..SchematicWire::default()
    }
}

#[test]
fn derives_named_net_and_merges_junction() {
    let mut page = SchematicPage::default();
    let mut battery = node("n1", "BT1", "battery", &["B+", "B-"], &[("B+", "B+"), ("B-", "B-")]);
    battery.x = 40.0;
    battery.y = 60.0;
    let mut fuse = node("n2", "FU1", "fuse", &["A", "B"], &[("A", "IN"), ("B", "OUT")]);
    fuse.x = 200.0;
    fuse.y = 60.0;
    let mut lamp = node("n3", "EL1", "lamp", &["1", "2"], &[("1", "+"), ("2", "-")]);
    lamp.x = 120.0;
    lamp.y = 140.0;
    let mut switch = node("n4", "S1", "switch", &["1", "2"], &[("1", "1"), ("2", "2")]);
    switch.x = 200.0;
    switch.y = 140.0;
    page.nodes = vec![battery, fuse, lamp, switch];
    // 两条线都经过 (120,60)，连接点把它们并成一个网络。
    let mut w1 = wire("w1", ("n1", "B+"), ("n2", "A"));
    w1.points = vec![Point { x: 120.0, y: 60.0 }];
    let mut w2 = wire("w2", ("n3", "1"), ("n4", "1"));
    w2.points = vec![Point { x: 120.0, y: 60.0 }];
    page.wires = vec![w1, w2];
    page.junctions = vec![SchematicJunction {
        id: "j1".to_string(),
        x: 120.0,
        y: 60.0,
    }];
    page.net_labels = vec![SchematicNetLabel {
        id: "l1".to_string(),
        wire_id: "w1".to_string(),
        text: "KL30".to_string(),
    }];
    let derived = derive_nets(&page);
    assert_eq!(derived.nets.len(), 1);
    assert_eq!(derived.nets[0].name, "KL30");
    assert_eq!(derived.nets[0].kind, "power");
    assert_eq!(derived.nets[0].members.len(), 4);
}

#[test]
fn validation_reports_duplicate_ref_and_power_ground_short() {
    let mut page = SchematicPage::default();
    page.nodes = vec![
        node("n1", "BT1", "battery", &["B+", "B-"], &[("B+", "B+"), ("B-", "B-")]),
        node("n2", "BT1", "battery", &["B+", "B-"], &[("B+", "B+"), ("B-", "B-")]),
        node("g1", "GND", "ground", &["—"], &[]),
    ];
    let report = validate_page(&page);
    assert!(report.errors.iter().any(|item| item.contains("位号 BT1 重复")));
    page.nodes.truncate(1);
    page.nodes.push(node("g1", "GND", "ground", &["—"], &[]));
    page.wires = vec![wire("w1", ("n1", "B+"), ("g1", "—"))];
    let report = validate_page(&page);
    assert!(report.errors.iter().any(|item| item.contains("电源与搭铁直接短接")));
}

#[test]
fn battery_negative_to_ground_is_not_a_power_short() {
    let mut page = SchematicPage::default();
    page.nodes = vec![
        node("n1", "BT1", "battery", &["B+", "B-"], &[("B+", "B+"), ("B-", "B-")]),
        node("g1", "GND", "ground", &["—"], &[]),
    ];
    page.wires = vec![wire("w1", ("n1", "B-"), ("g1", "—"))];
    let report = validate_page(&page);
    assert!(
        !report.errors.iter().any(|item| item.contains("电源与搭铁直接短接")),
        "{:?}",
        report.errors
    );
    let derived = derive_nets(&page);
    assert_eq!(derived.nets.len(), 1);
    assert_ne!(derived.nets[0].kind, "power");
}

#[test]
fn validation_reports_junction_off_wire() {
    let mut page = SchematicPage::default();
    page.nodes = vec![
        node("n1", "BT1", "battery", &["B+", "B-"], &[("B+", "B+"), ("B-", "B-")]),
        node("n2", "FU1", "fuse", &["A", "B"], &[("A", "IN"), ("B", "OUT")]),
    ];
    page.wires = vec![wire("w1", ("n1", "B+"), ("n2", "A"))];
    page.junctions = vec![SchematicJunction {
        id: "j1".to_string(),
        x: 999.0,
        y: 999.0,
    }];
    let report = validate_page(&page);
    assert!(report
        .errors
        .iter()
        .any(|item| item.contains("连接点 j1 没有落在任何导线上")));
}

#[test]
fn writeback_reports_bound_duplicate_tag_and_syncs_pin_bindings() {
    let mut page = SchematicPage::default();
    page.nodes = vec![node(
        "n1",
        "BT1",
        "battery",
        &["B+", "B-"],
        &[("B+", "B+"), ("B-", "B-")],
    )];
    let first = plan_writeback(&page, &[], &[]);
    assert!(first.preview.errors.is_empty(), "{:?}", first.preview.errors);
    assert_eq!(
        first.bindings.pins.get("n1:B+").map(String::as_str),
        Some("B+")
    );
    // 已绑定器件位号改成另一个现有器件的位号，必须在预览里报重复。
    page.bindings = first.bindings.clone();
    page.nodes[0].ref_name = "BT9".to_string();
    let mut devices = first.devices.clone();
    let mut other = crate::harness::Device::default();
    other.id = "d-9999".to_string();
    other.tag = "BT9".to_string();
    devices.push(other);
    let plan = plan_writeback(&page, &devices, &first.wires);
    assert!(
        plan.preview
            .errors
            .iter()
            .any(|item| item.contains("器件位号 BT9 重复")),
        "{:?}",
        plan.preview.errors
    );
}

#[test]
fn writeback_creates_then_reuses_bindings_and_deletes_stale_wire() {
    let mut page = SchematicPage::default();
    page.project_id = "p-1".to_string();
    page.nodes = vec![
        node("n1", "BT1", "battery", &["B+", "B-"], &[("B+", "B+"), ("B-", "B-")]),
        node("n2", "FU1", "fuse", &["A", "B"], &[("A", "IN"), ("B", "OUT")]),
    ];
    page.wires = vec![wire("w1", ("n1", "B+"), ("n2", "A"))];
    let first = plan_writeback(&page, &[], &[]);
    assert!(first.preview.errors.is_empty(), "{:?}", first.preview.errors);
    assert_eq!(first.preview.devices.len(), 2);
    assert_eq!(first.preview.wires.len(), 1);
    assert_eq!(first.preview.wires[0].action, "create");
    assert_eq!(first.devices.len(), 2);
    assert_eq!(first.wires.len(), 1);

    let mut bound = page.clone();
    bound.bindings = first.bindings.clone();
    let second = plan_writeback(&bound, &first.devices, &first.wires);
    assert!(second.preview.errors.is_empty());
    assert!(second.preview.devices.iter().all(|item| item.action == "unchanged"));
    assert!(second.preview.wires.iter().all(|item| item.action == "unchanged"));

    let mut removed = bound.clone();
    removed.wires.clear();
    let third = plan_writeback(&removed, &first.devices, &first.wires);
    assert_eq!(third.wires.len(), 0);
    assert!(third.preview.wires.iter().any(|item| item.action == "delete"));
}

#[test]
fn writeback_rejects_existing_tag_without_binding() {
    let mut page = SchematicPage::default();
    page.nodes = vec![node("n1", "BT1", "battery", &["B+", "B-"], &[("B+", "B+"), ("B-", "B-")])];
    let mut existing = crate::harness::Device::default();
    existing.id = "d-0001".to_string();
    existing.tag = "BT1".to_string();
    let plan = plan_writeback(&page, &[existing], &[]);
    assert!(plan.preview.errors.iter().any(|item| item.contains("位号 BT1 已存在")));
}

#[test]
fn writeback_preserves_device_metadata_and_updates_network_remark() {
    let mut page = SchematicPage::default();
    page.nodes = vec![
        node("n1", "BT1", "battery", &["B+", "B-"], &[("B+", "B+"), ("B-", "B-")]),
        node("n2", "FU1", "fuse", &["A", "B"], &[("A", "IN"), ("B", "OUT")]),
    ];
    page.wires = vec![wire("w1", ("n1", "B+"), ("n2", "A"))];
    page.net_labels = vec![SchematicNetLabel {
        id: "l1".to_string(),
        wire_id: "w1".to_string(),
        text: "KL30".to_string(),
    }];
    let first = plan_writeback(&page, &[], &[]);
    assert!(first.preview.errors.is_empty(), "{:?}", first.preview.errors);
    let mut existing_devices = first.devices.clone();
    existing_devices[0].system_tag = "电源系统".to_string();
    existing_devices[0].location = "发动机舱".to_string();
    existing_devices[0].coord = "X1,Y2,Z3".to_string();
    page.net_labels[0].text = "IG1".to_string();
    let mut renamed = page.clone();
    renamed.bindings = first.bindings.clone();
    let second = plan_writeback(&renamed, &existing_devices, &first.wires);
    assert!(second.preview.errors.is_empty(), "{:?}", second.preview.errors);
    assert!(second.preview.devices.iter().all(|item| item.action == "unchanged"));
    assert_eq!(second.devices[0].system_tag, "电源系统");
    assert_eq!(second.devices[0].location, "发动机舱");
    assert_eq!(second.devices[0].coord, "X1,Y2,Z3");
    assert!(second.preview.wires.iter().any(|item| item.action == "update" && item.net == "IG1"));
    assert_eq!(second.wires[0].remark, "原理图网络 IG1");
}
