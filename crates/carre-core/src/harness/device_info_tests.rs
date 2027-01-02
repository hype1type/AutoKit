use super::*;
use crate::harness::{BoxFeed, DeviceFunctional, FunctionalPort};

fn port(id: &str, name: &str, role: &str) -> FunctionalPort {
    FunctionalPort {
        id: id.to_string(),
        name: name.to_string(),
        role: role.to_string(),
        slot: String::new(),
    }
}

fn device(id: &str, tag: &str, category: &str, kind: &str, ports: Vec<FunctionalPort>) -> Device {
    Device {
        id: id.to_string(),
        tag: tag.to_string(),
        name: tag.to_string(),
        category: category.to_string(),
        functional: DeviceFunctional {
            kind: kind.to_string(),
            ports,
            ..DeviceFunctional::default()
        },
        ..Device::default()
    }
}

fn binding(port_id: &str, pin: &str) -> DeviceBinding {
    DeviceBinding {
        port: port_id.to_string(),
        connector_code: "X04".to_string(),
        pin: pin.to_string(),
        ..DeviceBinding::default()
    }
}

fn sample_power() -> (Vec<Fuse>, Vec<GroundPoint>, Vec<DistributionBox>) {
    let fuses = vec![Fuse {
        id: "f-0001".to_string(),
        code: "F01".to_string(),
        rating_ma: Some(30000),
        upstream: "BAT".to_string(),
        upstream_port: "d-bat:B+".to_string(),
        box_id: "box-0001".to_string(),
        feed: "BAT".to_string(),
        slot: "1".to_string(),
        ..Fuse::default()
    }];
    let grounds = vec![GroundPoint {
        id: "gp-0002".to_string(),
        code: "G2".to_string(),
        place: "左前 A 柱下部".to_string(),
        kind: "车身搭铁".to_string(),
        ..GroundPoint::default()
    }];
    let boxes = vec![DistributionBox {
        id: "box-0001".to_string(),
        code: "FB-1".to_string(),
        name: "前舱配电盒".to_string(),
        feeds: vec![BoxFeed {
            code: "BAT".to_string(),
            upstream: "BAT".to_string(),
            upstream_port: "d-bat:B+".to_string(),
        rating_ma: None,
        }],
        ..DistributionBox::default()
    }];
    (fuses, grounds, boxes)
}

#[test]
fn detect_protocols_matches_bus_tokens_only() {
    assert_eq!(detect_protocols("CAN_H"), vec!["CAN"]);
    assert_eq!(detect_protocols("CANFD_TX"), vec!["CAN FD"]);
    assert_eq!(detect_protocols("LIN1"), vec!["LIN"]);
    assert_eq!(detect_protocols("K_LINE"), vec!["K-Line"]);
    assert_eq!(detect_protocols("ETH_TX+"), vec!["车载以太网"]);
    assert!(
        detect_protocols("CANARY").is_empty(),
        "普通单词不能误报 CAN"
    );
    assert!(detect_protocols("DCU_UP").is_empty());
    assert_eq!(
        detect_protocols("CAN_L/LIN"),
        vec!["CAN".to_string(), "LIN".to_string()]
    );
}

#[test]
fn derives_supply_ground_current_from_bindings() {
    let (fuses, grounds, boxes) = sample_power();
    let bat = device(
        "d-bat",
        "BAT1",
        "电源",
        "source",
        vec![port("B+", "正极", "supply")],
    );
    let dcm = device(
        "d-0003",
        "DCM1",
        "控制器",
        "module",
        vec![
            port("B+", "常电输入", "supply"),
            port("GND", "搭铁", "ground"),
            port("OUT+", "电机正极", "out"),
        ],
    );
    let devices = vec![bat.clone(), dcm.clone()];

    let mut b_plus = binding("B+", "1");
    b_plus.pin_kind = "电源".to_string();
    b_plus.current_ma = Some(12000);
    b_plus.fuse = "f-0001".to_string();
    b_plus.fuse_terminal = "OUT".to_string();
    b_plus.wire_gauge = Some(400);

    let mut gnd = binding("GND", "2");
    gnd.pin_kind = "接地".to_string();
    gnd.current_ma = Some(30000);
    gnd.ground = "gp-0002".to_string();
    gnd.wire_gauge = Some(400);

    let mut out = binding("OUT+", "5");
    out.pin_kind = "信号".to_string();
    out.current_ma = Some(12000);
    out.signal = "CAN_H".to_string();

    let info = device_electrical_info(
        &dcm,
        &[b_plus, gnd, out],
        &devices,
        &fuses,
        &grounds,
        &boxes,
    );
    assert!(!info.is_source);
    assert_eq!(info.supplies.len(), 1);
    let supply = &info.supplies[0];
    assert_eq!(supply.port, "B+");
    assert_eq!(supply.port_name, "常电输入");
    assert_eq!(supply.connector_code, "X04");
    assert_eq!(supply.pin, "1");
    assert_eq!(supply.fuse_code, "F01");
    assert_eq!(supply.fuse_rating_ma, Some(30000));
    assert_eq!(supply.terminal, "OUT");
    assert_eq!(supply.mode, "常电 KL30");
    assert_eq!(supply.source, "BAT1.B+");
    assert_eq!(supply.box_code, "FB-1");
    assert_eq!(supply.box_name, "前舱配电盒");
    assert_eq!(supply.slot, "1");

    assert_eq!(info.grounds.len(), 1);
    assert_eq!(info.grounds[0].ground_code, "G2");
    assert_eq!(info.grounds[0].place, "左前 A 柱下部");

    // 接地孔 30 A 不参与「供电电流」取值：只取供电类孔位的 12 A。
    assert_eq!(info.current_ma, Some(12000));
    assert_eq!(info.current_basis, "supply");
    assert_eq!(info.current_refs, vec!["B+ · X04.1"]);
    assert_eq!(info.wire_gauge, Some(400));

    assert_eq!(info.protocols, vec!["CAN"]);
    assert!(info.has_signal_pins);
    assert!(info.notes.is_empty());
}

#[test]
fn source_device_lists_outputs_instead_of_supply() {
    let (fuses, grounds, boxes) = sample_power();
    let bat = device(
        "d-bat",
        "BAT1",
        "电源",
        "source",
        vec![port("B+", "正极", "supply"), port("B-", "负极", "ground")],
    );
    let mut plus = binding("B+", "1");
    plus.pin_kind = "电源".to_string();
    plus.current_ma = Some(30000);
    plus.fuse = "f-0001".to_string();
    plus.connector_code = "X01".to_string();

    let info = device_electrical_info(
        &bat,
        &[plus],
        std::slice::from_ref(&bat),
        &fuses,
        &grounds,
        &boxes,
    );
    assert!(info.is_source);
    assert!(info.supplies.is_empty(), "电源端器件不显示被保险丝供电");
    assert_eq!(info.source_outputs, vec!["F01 · 30 A"]);
    assert_eq!(info.current_ma, Some(30000));
    assert_eq!(info.current_basis, "supply");
    assert!(info.protocols.is_empty());
    assert!(!info.has_signal_pins);
}

#[test]
fn load_device_falls_back_to_bound_pin_current_and_marks_drive() {
    let motor = device(
        "d-0004",
        "M1",
        "电机",
        "motor",
        vec![port("+", "正极", "load"), port("-", "负极", "load")],
    );
    let mut plus = binding("+", "1");
    plus.connector_code = "X05".to_string();
    plus.pin_kind = "信号".to_string();
    plus.current_ma = Some(12000);
    plus.wire_gauge = Some(250);
    let mut minus = binding("-", "2");
    minus.connector_code = "X05".to_string();
    minus.pin_kind = "信号".to_string();
    minus.current_ma = Some(12000);

    let info = device_electrical_info(
        &motor,
        &[plus, minus],
        std::slice::from_ref(&motor),
        &[],
        &[],
        &[],
    );
    assert!(info.supplies.is_empty());
    assert!(info.driven_by_peer);
    assert_eq!(info.current_ma, Some(12000));
    assert_eq!(info.current_basis, "pin");
    assert_eq!(info.current_refs, vec!["+ · X05.1", "- · X05.2"]);
    assert_eq!(info.wire_gauge, Some(250));
    assert!(info.has_signal_pins);
    assert!(info.protocols.is_empty(), "没有总线信号时不伪造协议");
}

#[test]
fn notes_call_out_supply_or_ground_port_without_target() {
    let ecu = device(
        "d-x",
        "ECU1",
        "控制器",
        "module",
        vec![port("B+", "供电", "supply"), port("GND", "接地", "ground")],
    );
    let mut plus = binding("B+", "1");
    plus.pin_kind = "电源".to_string();
    let mut gnd = binding("GND", "2");
    gnd.pin_kind = "接地".to_string();

    let info = device_electrical_info(
        &ecu,
        &[plus, gnd],
        std::slice::from_ref(&ecu),
        &[],
        &[],
        &[],
    );
    assert_eq!(info.notes.len(), 2);
    assert!(info.notes[0].contains("供电端口 B+") && info.notes[0].contains("保险丝"));
    assert!(info.notes[1].contains("接地端口 GND") && info.notes[1].contains("接地点"));
}

#[test]
fn logical_links_fill_missing_supply_load_ground_paths() {
    use crate::harness::DeviceLink;
    let (fuses, grounds, boxes) = sample_power();
    let lamp = device(
        "d-lamp",
        "EL1",
        "车灯",
        "lamp",
        vec![
            port("PWR", "供电", "supply"),
            port("SIG", "控制", "load"),
            port("GND", "搭铁", "ground"),
        ],
    );
    let info0 = device_electrical_info(
        &lamp,
        &[],
        &[lamp.clone()],
        &fuses,
        &grounds,
        &boxes,
    );
    assert!(info0.supplies.is_empty());
    let links = vec![
        DeviceLink {
            port: "PWR".to_string(),
            source: "logical".to_string(),
            direction: "in".to_string(),
            code: "W01".to_string(),
            peer_device: "d-bat".to_string(),
            peer_device_label: "BAT1".to_string(),
            peer_port: "B+".to_string(),
            target: "BAT1.B+".to_string(),
            remark: String::new(),
        },
        DeviceLink {
            port: "SIG".to_string(),
            source: "logical".to_string(),
            direction: "in".to_string(),
            code: "W02".to_string(),
            peer_device: "d-sw".to_string(),
            peer_device_label: "S1".to_string(),
            peer_port: "OUT".to_string(),
            target: "S1.OUT".to_string(),
            remark: String::new(),
        },
        DeviceLink {
            port: "GND".to_string(),
            source: "logical".to_string(),
            direction: "in".to_string(),
            code: "W03".to_string(),
            peer_device: "d-g".to_string(),
            peer_device_label: "G1".to_string(),
            peer_port: "GND".to_string(),
            target: "G1.GND".to_string(),
            remark: String::new(),
        },
    ];
    let mut info = info0;
    merge_logical_links(&lamp, &links, &mut info);
    assert_eq!(info.supplies.len(), 1);
    assert_eq!(info.supplies[0].port, "PWR");
    assert_eq!(info.supplies[0].mode, "逻辑连接");
    assert_eq!(info.supplies[0].source, "BAT1.B+");
    assert!(info.driven_by_peer);
    assert_eq!(info.grounds.len(), 1);
    assert_eq!(info.grounds[0].kind, "逻辑连接");
    assert_eq!(info.grounds[0].ground_code, "G1.GND");
}

#[test]
fn logical_links_dedupe_with_physical_supply_and_extend_source_outputs() {
    use crate::harness::DeviceLink;
    let (fuses, grounds, boxes) = sample_power();
    let dcm = device(
        "d-0003",
        "DCM1",
        "控制器",
        "module",
        vec![port("B+", "常电输入", "supply")],
    );
    let mut plus = binding("B+", "1");
    plus.pin_kind = "电源".to_string();
    plus.fuse = "f-0001".to_string();
    let mut info = device_electrical_info(
        &dcm,
        &[plus],
        &[dcm.clone()],
        &fuses,
        &grounds,
        &boxes,
    );
    let links = vec![DeviceLink {
        port: "B+".to_string(),
        source: "logical".to_string(),
        direction: "in".to_string(),
        code: "W01".to_string(),
        peer_device: "d-bat".to_string(),
        peer_device_label: "BAT1".to_string(),
        peer_port: "B+".to_string(),
        target: "BAT1.B+".to_string(),
        remark: String::new(),
    }];
    merge_logical_links(&dcm, &links, &mut info);
    assert_eq!(info.supplies.len(), 1, "物理供电路径已存在时不重复补逻辑供电路径");

    let bat = device(
        "d-bat",
        "BAT1",
        "电源",
        "source",
        vec![port("B+", "正极", "supply")],
    );
    let mut bat_info = device_electrical_info(
        &bat,
        &[],
        &[bat.clone()],
        &[],
        &grounds,
        &[],
    );
    let out = vec![DeviceLink {
        port: "B+".to_string(),
        source: "logical".to_string(),
        direction: "out".to_string(),
        code: "W01".to_string(),
        peer_device: "d-0003".to_string(),
        peer_device_label: "DCM1".to_string(),
        peer_port: "B+".to_string(),
        target: "DCM1.B+".to_string(),
        remark: String::new(),
    }];
    merge_logical_links(&bat, &out, &mut bat_info);
    assert!(bat_info.is_source);
    assert_eq!(bat_info.source_outputs.len(), 1);
    assert!(bat_info.source_outputs[0].contains("DCM1.B+"));
}

#[test]
fn ground_function_binding_dedupes_with_physical_ground_binding() {
    let (fuses, grounds, boxes) = sample_power();
    let mut gdev = device(
        "d-g",
        "G1",
        "电源",
        "ground",
        vec![port("GND", "搭铁", "ground")],
    );
    gdev.functional.ground_id = "gp-0002".to_string();
    let mut gnd = binding("GND", "1");
    gnd.pin_kind = "接地".to_string();
    gnd.ground = "gp-0002".to_string();
    let info = device_electrical_info(
        &gdev,
        &[gnd],
        &[gdev.clone()],
        &fuses,
        &grounds,
        &boxes,
    );
    assert_eq!(info.grounds.len(), 1, "同一接地点只出现一次");
    assert_eq!(info.grounds[0].connector_code, "X04", "保留带孔位的物理路径");
    assert!(!info.notes.iter().any(|note| note.contains("尚未绑定")));
}
