use super::*;

fn port(id: &str, role: &str) -> FunctionalPort {
    FunctionalPort {
        id: id.into(),
        name: id.into(),
        role: role.into(),
    }
}

fn relay_ok() -> DeviceFunctional {
    DeviceFunctional {
        kind: "relay".into(),
        ports: vec![
            port("86", "coil+"),
            port("85", "coil-"),
            port("30", "common"),
            port("87", "no"),
        ],
        links: vec![RelayLink {
            id: "K1".into(),
            coil_a: "86".into(),
            coil_b: "85".into(),
            common: "30".into(),
            no: "87".into(),
            nc: String::new(),
        }],
        positions: vec![],
    }
}

#[test]
fn relay_link_validates() {
    let ok = relay_ok();
    assert!(ok.problems().is_empty(), "{:?}", ok.problems());
    let mut bad = ok.clone();
    bad.links[0].no = "88".into();
    assert!(bad.problems().iter().any(|p| p.contains("88")));
    let mut missing = ok.clone();
    missing.links[0].coil_a.clear();
    assert!(missing.problems().iter().any(|p| p.contains("线圈 A 端")));
    let mut no_contact = ok.clone();
    no_contact.links[0].no.clear();
    assert!(no_contact.problems().iter().any(|p| p.contains("至少")));
}

#[test]
fn switch_positions_validate() {
    let mut sw = DeviceFunctional {
        kind: "switch".into(),
        ports: vec![port("1", "in"), port("2", "out"), port("3", "out")],
        positions: vec![SwitchPosition {
            id: "stop".into(),
            name: "断开".into(),
            closed: vec![["1".into(), "2".into()]],
        }],
        ..Default::default()
    };
    assert!(sw.problems().is_empty());
    sw.positions.push(SwitchPosition {
        id: "bad".into(),
        name: "断开".into(),
        closed: vec![["1".into(), "9".into()]],
    });
    let problems = sw.problems();
    assert!(problems.iter().any(|p| p.contains("重名")));
    assert!(problems.iter().any(|p| p.contains("9")));
}

#[test]
fn empty_functional_is_ok_but_orphans_are_not() {
    assert!(DeviceFunctional::default().problems().is_empty());
    let orphan = DeviceFunctional {
        ports: vec![port("1", "in")],
        ..Default::default()
    };
    assert!(!orphan.problems().is_empty());
}

#[test]
fn box_supply_must_exist_and_not_self_loop() {
    let mut fuses = vec![Fuse {
        id: "f-0001".into(),
        code: "F01".into(),
        upstream: "BAT".into(),
        box_id: "box-0001".into(),
        slot: "1".into(),
        ..Default::default()
    }];
    let mut boxes = vec![DistributionBox {
        id: "box-0001".into(),
        code: "IP-1".into(),
        name: "仪表板保险丝盒".into(),
        supply: "BAT".into(),
        ..Default::default()
    }];
    assert!(power_box_problems(&fuses, &boxes).is_empty());

    boxes[0].supply = "box-0001".into();
    assert!(power_box_problems(&fuses, &boxes)
        .iter()
        .any(|p| p.contains("自己")));
    boxes[0].supply = "F01".into();
    assert!(power_box_problems(&fuses, &boxes)
        .iter()
        .any(|p| p.contains("成环")));
    boxes[0].supply = "不存在".into();
    assert!(power_box_problems(&fuses, &boxes)
        .iter()
        .any(|p| p.contains("不存在")));

    fuses[0].box_id = "box-9999".into();
    boxes[0].supply = "BAT".into();
    assert!(power_box_problems(&fuses, &boxes)
        .iter()
        .any(|p| p.contains("配电盒不存在")));
}

#[test]
fn pin_binding_rejects_unknown_device_or_port() {
    let device = Device {
        id: "d-0001".into(),
        tag: "K1".into(),
        functional: relay_ok(),
        ..Default::default()
    };
    let devices = vec![device];
    let ok = vec![("C1 1 号孔".to_string(), "d-0001".into(), "86".into())];
    assert!(pin_binding_problems(&devices, &ok).is_empty());
    let bad_port = vec![("C1 1 号孔".to_string(), "d-0001".into(), "99".into())];
    assert!(pin_binding_problems(&devices, &bad_port)
        .iter()
        .any(|p| p.contains("99")));
    let bad_dev = vec![("C1 1 号孔".to_string(), "d-9999".into(), "86".into())];
    assert!(pin_binding_problems(&devices, &bad_dev)
        .iter()
        .any(|p| p.contains("器件不存在")));
    let no_port = vec![("C1 1 号孔".to_string(), "d-0001".into(), String::new())];
    assert!(pin_binding_problems(&devices, &no_port)
        .iter()
        .any(|p| p.contains("没填功能端口")));
}

#[test]
fn next_box_id_never_reuses_gaps() {
    let boxes = vec![
        DistributionBox { id: "box-0001".into(), ..Default::default() },
        DistributionBox { id: "box-0003".into(), ..Default::default() },
    ];
    assert_eq!(next_box_id(&boxes), "box-0004");
}