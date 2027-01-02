use super::*;

fn port(id: &str, role: &str) -> FunctionalPort {
    FunctionalPort {
        id: id.into(),
        name: id.into(),
        role: role.into(),
        slot: String::new(),
    }
}

#[test]
fn fusebox_port_slot_validation() {
    let mut fb = DeviceFunctional {
        kind: "fuseBox".into(),
        box_id: "box-0001".into(),
        ports: vec![port("P1", "supply"), port("P2", "supply")],
        ..Default::default()
    };
    assert!(fb.problems().is_empty(), "{:?}", fb.problems());
    // 未绑盒体时报错
    fb.box_id.clear();
    fb.ports[0].slot = "3".into();
    assert!(fb.problems().iter().any(|p| p.contains("还没绑定配电盒")));
    fb.box_id = "box-0001".into();
    assert!(fb.problems().is_empty(), "{:?}", fb.problems());
    // 非正整数 / 重复槽位
    fb.ports[1].slot = "3".into();
    assert!(fb.problems().iter().any(|p| p.contains("重复绑定")));
    fb.ports[1].slot = "x".into();
    assert!(fb.problems().iter().any(|p| p.contains("不是正整数")));
    fb.ports[1].slot = "0".into();
    assert!(fb.problems().iter().any(|p| p.contains("不是正整数")));
    // 非 fuseBox 带槽位：normalize 清掉，直接校验也会报错
    let mut sw = DeviceFunctional {
        kind: "switch".into(),
        ports: vec![port("1", "in"), port("2", "out")],
        positions: vec![SwitchPosition {
            id: "on".into(),
            name: "闭合".into(),
            closed: vec![["1".into(), "2".into()]],
        }],
        ..Default::default()
    };
    sw.ports[0].slot = "2".into();
    assert!(sw.problems().iter().any(|p| p.contains("才能给端口绑定槽位")));
    assert!(sw.normalize());
    assert!(sw.ports.iter().all(|p| p.slot.is_empty()));
    assert!(sw.problems().is_empty(), "{:?}", sw.problems());
}

#[test]
fn fusebox_port_slot_round_trips_json() {
    let json = r#"{"kind":"fuseBox","boxId":"box-0001","ports":[{"id":"P1","name":"进线","role":"supply","slot":"3"}],"links":[],"positions":[]}"#;
    let parsed: DeviceFunctional = serde_json::from_str(json).unwrap();
    assert_eq!(parsed.ports[0].slot, "3");
    let out = serde_json::to_string(&parsed).unwrap();
    assert!(out.contains("\"slot\":\"3\""), "{out}");
    // 老数据没有 slot 也能读
    let legacy: DeviceFunctional = serde_json::from_str(
        r#"{"kind":"fuseBox","boxId":"box-0001","ports":[{"id":"P1","role":"supply"}]}"#,
    )
    .unwrap();
    assert!(legacy.ports[0].slot.is_empty());
}

fn relay_ok() -> DeviceFunctional {
    DeviceFunctional {
        kind: "relay".into(),
        box_id: String::new(),
        fuse_id: String::new(),
        ground_id: String::new(),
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
        upstream_port: String::new(),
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
fn simple_functional_kinds_require_ports() {
    let templates: Vec<(&str, Vec<FunctionalPort>)> = vec![
        ("fuse", vec![port("IN", "in"), port("OUT", "out")]),
        ("load", vec![port("PWR", "supply"), port("GND", "ground")]),
        ("motor", vec![port("+", "supply"), port("-", "ground")]),
        ("lamp", vec![port("+", "supply"), port("-", "ground")]),
        ("horn", vec![port("+", "supply"), port("-", "ground")]),
        ("heater", vec![port("+", "supply"), port("-", "ground")]),
        ("valve", vec![port("+", "supply"), port("-", "ground")]),
        ("source", vec![port("B+", "supply"), port("B-", "ground")]),
        (
            "module",
            vec![
                port("PWR", "supply"),
                port("GND", "ground"),
                port("IN1", "in"),
                port("SIG", "signal"),
                port("COM", "comm"),
            ],
        ),
        (
            "sensor",
            vec![
                port("PWR", "supply"),
                port("GND", "ground"),
                port("SIG", "signal"),
            ],
        ),
        ("diode", vec![port("A", "anode"), port("K", "cathode")]),
    ];
    for (kind, ports) in templates {
        assert!(
            FUNCTIONAL_KINDS.contains(&kind),
            "{kind} 没登记到 FUNCTIONAL_KINDS"
        );
        let ok = DeviceFunctional {
            kind: kind.into(),
            ports,
            ..Default::default()
        };
        assert!(ok.problems().is_empty(), "{kind}: {:?}", ok.problems());
        let empty = DeviceFunctional {
            kind: kind.into(),
            ..Default::default()
        };
        assert!(!empty.problems().is_empty(), "{kind} 空端口应该报错");
    }
    for kind in ["fuse", "diode"] {
        let one = DeviceFunctional {
            kind: kind.into(),
            ports: vec![port("1", "in")],
            ..Default::default()
        };
        assert!(!one.problems().is_empty(), "{kind} 只有一个端口应该报错");
    }
    let unknown = DeviceFunctional {
        kind: "connector".into(),
        ports: vec![port("1", "in")],
        ..Default::default()
    };
    assert!(unknown
        .problems()
        .iter()
        .any(|p| p.contains("未知的功能类型")));
}

#[test]
fn next_box_id_never_reuses_gaps() {
    let boxes = vec![
        DistributionBox {
            id: "box-0001".into(),
            ..Default::default()
        },
        DistributionBox {
            id: "box-0003".into(),
            ..Default::default()
        },
    ];
    assert_eq!(next_box_id(&boxes), "box-0004");
}

#[test]
fn multi_feed_box_resolves_fuses_without_merging_bats() {
    let box_item = DistributionBox {
        id: "box-0002".into(),
        code: "FB-1".into(),
        name: "前舱配电盒".into(),
        supply: "BAT".into(),
        feeds: vec![
            BoxFeed {
                code: "BAT".into(),
                upstream: "BAT".into(),
                upstream_port: String::new(),
            rating_ma: None,
            },
            BoxFeed {
                code: "IG".into(),
                upstream: "IG".into(),
                upstream_port: String::new(),
            rating_ma: None,
            },
            BoxFeed {
                code: "ACC".into(),
                upstream: "ACC".into(),
                upstream_port: String::new(),
            rating_ma: None,
            },
        ],
        ..Default::default()
    };
    let boxes = vec![box_item];
    let make = |id: &str, code: &str, upstream: &str, feed: &str| Fuse {
        id: id.into(),
        code: code.into(),
        upstream: upstream.into(),
        upstream_port: String::new(),
        box_id: "box-0002".into(),
        feed: feed.into(),
        ..Default::default()
    };
    let fuses = vec![
        make("f-0001", "F01", "IG", ""),
        make("f-0002", "F02", "BAT", ""),
        make("f-0003", "F03", "ACC", "acc"),
        // 显式指定了馈电时，以显式选择为准（这里故意和上游不同）。
        make("f-0004", "F04", "BAT", "IG"),
    ];
    assert_eq!(
        resolve_fuse_feed(&fuses[0], &boxes).map(|f| f.code),
        Some("IG".to_string())
    );
    assert_eq!(
        resolve_fuse_feed(&fuses[1], &boxes).map(|f| f.code),
        Some("BAT".to_string())
    );
    assert_eq!(
        resolve_fuse_feed(&fuses[2], &boxes).map(|f| f.code),
        Some("ACC".to_string())
    );
    assert_eq!(
        resolve_fuse_feed(&fuses[3], &boxes).map(|f| f.code),
        Some("IG".to_string())
    );
    assert!(power_box_problems(&fuses, &boxes).is_empty());
    assert!(power_feed_notes(&fuses, &boxes).is_empty());
}

#[test]
fn old_single_supply_box_does_not_silently_merge_other_upstreams() {
    // 老数据只有 supply=BAT，但盒内 F01 的上游是 IG：不能悄悄算到 BAT 母线上。
    let boxes = vec![DistributionBox {
        id: "box-0002".into(),
        code: "FB-1".into(),
        supply: "BAT".into(),
        ..Default::default()
    }];
    let fuse = Fuse {
        id: "f-0001".into(),
        code: "F01".into(),
        upstream: "IG".into(),
        upstream_port: String::new(),
        box_id: "box-0002".into(),
        ..Default::default()
    };
    assert_eq!(boxes[0].effective_feeds().len(), 1);
    assert_eq!(boxes[0].effective_feeds()[0].code, "BAT");
    assert!(resolve_fuse_feed(&fuse, &boxes).is_none());
    let notes = power_feed_notes(&[fuse], &boxes);
    assert!(
        notes
            .iter()
            .any(|note| note.contains("对不上任何馈电") && note.contains("IG")),
        "{notes:?}"
    );
}

#[test]
fn feed_duplicate_or_empty_code_is_a_blocking_problem() {
    let boxes = vec![DistributionBox {
        id: "box-0001".into(),
        code: "IP-1".into(),
        feeds: vec![
            BoxFeed {
                code: "IG".into(),
                upstream: "IG".into(),
                upstream_port: String::new(),
            rating_ma: None,
            },
            BoxFeed {
                code: "ig".into(),
                upstream: "ACC".into(),
                upstream_port: String::new(),
            rating_ma: None,
            },
            BoxFeed {
                code: "".into(),
                upstream: "BAT".into(),
                upstream_port: String::new(),
            rating_ma: None,
            },
        ],
        ..Default::default()
    }];
    let problems = power_box_problems(&[], &boxes);
    assert!(
        problems.iter().any(|p| p.contains("馈电代号 ig 重复")),
        "{problems:?}"
    );
    assert!(
        problems.iter().any(|p| p.contains("没填代号")),
        "{problems:?}"
    );
}

#[test]
fn explicit_missing_feed_is_reported_but_not_merged() {
    let boxes = vec![DistributionBox {
        id: "box-0001".into(),
        code: "IP-1".into(),
        supply: "BAT".into(),
        ..Default::default()
    }];
    let fuse = Fuse {
        id: "f-0001".into(),
        code: "F01".into(),
        upstream: "BAT".into(),
        upstream_port: String::new(),
        box_id: "box-0001".into(),
        feed: "IG".into(),
        ..Default::default()
    };
    assert!(resolve_fuse_feed(&fuse, &boxes).is_none());
    let notes = power_feed_notes(&[fuse], &boxes);
    assert!(
        notes
            .iter()
            .any(|note| note.contains("指定的馈电 IG 不在配电盒 IP-1 里")),
        "{notes:?}"
    );
}

#[test]
fn build_power_with_boxes_exposes_resolved_feed_and_notes() {
    let harness_list = vec![Harness::new("h-0001", "HX-0101")];
    let boxes = vec![DistributionBox {
        id: "box-0002".into(),
        code: "FB-1".into(),
        supply: "BAT".into(),
        feeds: vec![
            BoxFeed {
                code: "BAT".into(),
                upstream: "BAT".into(),
                upstream_port: String::new(),
            rating_ma: None,
            },
            BoxFeed {
                code: "IG".into(),
                upstream: "IG".into(),
                upstream_port: String::new(),
            rating_ma: None,
            },
        ],
        ..Default::default()
    }];
    let fuses = vec![
        Fuse {
            id: "f-0001".into(),
            code: "F01".into(),
            upstream: "BAT".into(),
            upstream_port: String::new(),
            box_id: "box-0002".into(),
            ..Default::default()
        },
        Fuse {
            id: "f-0002".into(),
            code: "F02".into(),
            upstream: "IG".into(),
            upstream_port: String::new(),
            box_id: "box-0002".into(),
            ..Default::default()
        },
    ];
    let doc = build_power_with_boxes(&harness_list, &fuses, &[], &boxes);
    assert_eq!(doc.fuses[0].feed_code, "BAT");
    assert_eq!(doc.fuses[1].feed_code, "IG");
    assert_eq!(doc.fuses[1].feed_upstream, "IG");
}

#[test]
fn cross_box_feed_from_another_box_fuse_is_allowed() {
    let boxes = vec![
        DistributionBox {
            id: "box-0001".into(),
            code: "FB-1".into(),
            feeds: vec![BoxFeed {
                code: "BAT".into(),
                upstream: "BAT".into(),
                upstream_port: String::new(),
            rating_ma: None,
            }],
            ..Default::default()
        },
        DistributionBox {
            id: "box-0002".into(),
            code: "FB-2".into(),
            feeds: vec![
                BoxFeed {
                    code: "BAT".into(),
                    upstream: "f-0001".into(),
                    upstream_port: String::new(),
                rating_ma: None,
                },
                BoxFeed {
                    code: "IG".into(),
                    upstream: "f-0003".into(),
                    upstream_port: String::new(),
                rating_ma: None,
                },
            ],
            ..Default::default()
        },
    ];
    let fuses = vec![
        Fuse {
            id: "f-0001".into(),
            code: "F01".into(),
            upstream: "BAT".into(),
            upstream_port: String::new(),
            box_id: "box-0001".into(),
            ..Default::default()
        },
        Fuse {
            id: "f-0002".into(),
            code: "F02".into(),
            upstream: "f-0001".into(),
            upstream_port: String::new(),
            box_id: "box-0002".into(),
            ..Default::default()
        },
        Fuse {
            id: "f-0003".into(),
            code: "F03".into(),
            upstream: "IG".into(),
            upstream_port: String::new(),
            ..Default::default()
        },
    ];
    let problems = power_box_problems(&fuses, &boxes);
    assert!(problems.is_empty(), "{problems:?}");

    let doc = build_power_with_boxes(&[], &fuses, &[], &boxes);
    assert!(doc.problems.is_empty(), "{:?}", doc.problems);
    // 下游盒里的保险丝按上游 f-0001 自动落到 FB-2 的 BAT 馈电上。
    assert_eq!(doc.fuses[1].feed_code, "BAT");
    assert_eq!(doc.fuses[1].feed_upstream, "f-0001");
}

#[test]
fn cross_box_feed_cycle_is_blocked() {
    let boxes = vec![
        DistributionBox {
            id: "box-0001".into(),
            code: "FB-1".into(),
            feeds: vec![BoxFeed {
                code: "BAT".into(),
                upstream: "f-0002".into(),
                upstream_port: String::new(),
            rating_ma: None,
            }],
            ..Default::default()
        },
        DistributionBox {
            id: "box-0002".into(),
            code: "FB-2".into(),
            feeds: vec![BoxFeed {
                code: "BAT".into(),
                upstream: "box-0001".into(),
                upstream_port: String::new(),
            rating_ma: None,
            }],
            ..Default::default()
        },
    ];
    let fuses = vec![
        Fuse {
            id: "f-0001".into(),
            code: "F01".into(),
            upstream: "BAT".into(),
            upstream_port: String::new(),
            box_id: "box-0001".into(),
            ..Default::default()
        },
        Fuse {
            id: "f-0002".into(),
            code: "F02".into(),
            upstream: "BAT".into(),
            upstream_port: String::new(),
            box_id: "box-0002".into(),
            ..Default::default()
        },
    ];
    let problems = power_box_problems(&fuses, &boxes);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("绕回了自己") && p.contains("成环")),
        "{problems:?}"
    );
}

#[test]
fn duplicate_slot_in_same_box_is_blocked_but_other_box_is_fine() {
    let boxes = vec![
        DistributionBox {
            id: "box-0001".into(),
            code: "FB-1".into(),
            supply: "BAT".into(),
            ..Default::default()
        },
        DistributionBox {
            id: "box-0002".into(),
            code: "FB-2".into(),
            supply: "BAT".into(),
            ..Default::default()
        },
    ];
    let mut fuses = vec![
        Fuse {
            id: "f-1".into(),
            code: "F01".into(),
            upstream: "BAT".into(),
            upstream_port: String::new(),
            box_id: "box-0001".into(),
            slot: "2".into(),
            ..Default::default()
        },
        Fuse {
            id: "f-2".into(),
            code: "F02".into(),
            upstream: "BAT".into(),
            upstream_port: String::new(),
            box_id: "box-0001".into(),
            slot: " 2 ".into(),
            ..Default::default()
        },
    ];
    let problems = power_box_problems(&fuses, &boxes);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("槽位 2") && p.contains("F01") && p.contains("F02")),
        "{problems:?}"
    );

    // 换到另一只盒子的同一个槽位号是允许的
    fuses[1].box_id = "box-0002".into();
    let problems = power_box_problems(&fuses, &boxes);
    assert!(!problems.iter().any(|p| p.contains("槽位")), "{problems:?}");
}

#[test]
fn box_slot_count_blocks_out_of_range_slots() {
    let boxes = vec![DistributionBox {
        id: "box-0001".into(),
        code: "FB-1".into(),
        supply: "BAT".into(),
        slot_count: 4,
        ..Default::default()
    }];
    let fuse = |code: &str, slot: &str| Fuse {
        id: format!("f-{code}"),
        code: code.into(),
        upstream: "BAT".into(),
        upstream_port: String::new(),
        box_id: "box-0001".into(),
        slot: slot.into(),
        ..Default::default()
    };

    // 1..=4 与未指定槽位都合法
    let ok = vec![fuse("F01", "1"), fuse("F02", "4"), fuse("F03", "")];
    assert!(power_box_problems(&ok, &boxes).is_empty());

    // 0 和 >4 越界，报出盒体代号与允许范围
    let bad = vec![fuse("F01", "0"), fuse("F02", "5")];
    let problems = power_box_problems(&bad, &boxes);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(
        problems
            .iter()
            .any(|p| p.contains("F01") && p.contains("槽位 0") && p.contains("1~4")),
        "{problems:?}"
    );
    assert!(
        problems
            .iter()
            .any(|p| p.contains("F02") && p.contains("槽位 5") && p.contains("FB-1")),
        "{problems:?}"
    );

    // 未设置槽位总数时不判越界
    let boxes_unset = vec![DistributionBox {
        slot_count: 0,
        ..boxes[0].clone()
    }];
    assert!(power_box_problems(&bad, &boxes_unset).is_empty());
}

#[test]
fn box_binding_checks_kind_existence_and_single_owner() {
    let boxes = vec![DistributionBox {
        id: "box-0001".into(),
        code: "FB-1".into(),
        supply: "BAT".into(),
        ..Default::default()
    }];
    let device = |id: &str, tag: &str, kind: &str, box_id: &str| Device {
        id: id.into(),
        tag: tag.into(),
        functional: DeviceFunctional {
            kind: kind.into(),
            box_id: box_id.into(),
            ports: vec![port("IN", "supply")],
            ..Default::default()
        },
        ..Default::default()
    };
    let a1 = device("d-1", "A1", "fuseBox", "box-0001");
    assert!(box_binding_problems(std::slice::from_ref(&a1), &boxes).is_empty());

    // 同一只盒体被两台器件绑定 → 拦截
    let a2 = device("d-2", "A2", "fuseBox", "box-0001");
    let problems = box_binding_problems(&[a1.clone(), a2], &boxes);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("FB-1") && p.contains("A1") && p.contains("A2")),
        "{problems:?}"
    );

    // 绑定的盒体不存在 → 拦截
    let missing = device("d-3", "A3", "fuseBox", "box-9999");
    let problems = box_binding_problems(&[missing], &boxes);
    assert!(
        problems.iter().any(|p| p.contains("不存在")),
        "{problems:?}"
    );

    // 非配电盒类型带 boxId → 拦截
    let wrong = device("d-4", "A4", "load", "box-0001");
    let problems = box_binding_problems(&[wrong], &boxes);
    assert!(
        problems.iter().any(|p| p.contains("不是配电盒")),
        "{problems:?}"
    );
}

#[test]
fn fuse_binding_checks_kind_existence_and_single_owner() {
    let fuses = vec![Fuse {
        id: "f-0001".into(),
        code: "F01".into(),
        rating_ma: Some(10000),
        kind: "片式".into(),
        upstream: "BAT".into(),
        upstream_port: String::new(),
        place: String::new(),
        box_id: String::new(),
        feed: String::new(),
        slot: String::new(),
        remark: String::new(),
    }];
    let device = |id: &str, tag: &str, kind: &str, fuse_id: &str| Device {
        id: id.into(),
        tag: tag.into(),
        functional: DeviceFunctional {
            kind: kind.into(),
            fuse_id: fuse_id.into(),
            ports: vec![port("IN", "in"), port("OUT", "out")],
            ..Default::default()
        },
        ..Default::default()
    };
    let f1 = device("d-1", "FU1", "fuse", "f-0001");
    assert!(fuse_binding_problems(std::slice::from_ref(&f1), &fuses).is_empty());

    // 同一条保险丝被两台器件绑定 → 拦截
    let f2 = device("d-2", "FU2", "fuse", "f-0001");
    let problems = fuse_binding_problems(&[f1.clone(), f2], &fuses);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("F01") && p.contains("FU1") && p.contains("FU2")),
        "{problems:?}"
    );

    // 绑定的保险丝不存在 → 拦截
    let missing = device("d-3", "FU3", "fuse", "f-9999");
    let problems = fuse_binding_problems(&[missing], &fuses);
    assert!(
        problems.iter().any(|p| p.contains("不存在")),
        "{problems:?}"
    );

    // 非保险丝类型带 fuseId → 拦截
    let wrong = device("d-4", "K1", "relay", "f-0001");
    let problems = fuse_binding_problems(&[wrong], &fuses);
    assert!(
        problems.iter().any(|p| p.contains("不是保险丝")),
        "{problems:?}"
    );

    // 未绑定 = 仅原理图示意，不报错；normalize 换类型会清掉绑定
    let schematic_only = device("d-5", "FU5", "fuse", "");
    assert!(fuse_binding_problems(&[schematic_only], &fuses).is_empty());
    let mut changed = f1.functional.clone();
    changed.kind = "load".into();
    assert!(changed.normalize());
    assert!(changed.fuse_id.is_empty());
}

#[test]
fn fuse_id_round_trips_json_and_legacy_defaults_empty() {
    let parsed: DeviceFunctional = serde_json::from_str(
        r#"{"kind":"fuse","fuseId":"f-0001","ports":[{"id":"IN","role":"in"},{"id":"OUT","role":"out"}]}"#,
    )
    .unwrap();
    assert_eq!(parsed.fuse_id, "f-0001");
    let out = serde_json::to_string(&parsed).unwrap();
    assert!(out.contains("\"fuseId\":\"f-0001\""), "{out}");
    let legacy: DeviceFunctional = serde_json::from_str(
        r#"{"kind":"fuse","ports":[{"id":"IN","role":"in"},{"id":"OUT","role":"out"}]}"#,
    )
    .unwrap();
    assert!(legacy.fuse_id.is_empty());
}

#[test]
fn box_binding_checks_port_slot_range() {
    let boxes = vec![DistributionBox {
        id: "box-0001".into(),
        code: "FB-1".into(),
        supply: "BAT".into(),
        slot_count: 5,
        ..Default::default()
    }];
    let make = |ports: Vec<FunctionalPort>| Device {
        id: "d-1".into(),
        tag: "A1".into(),
        functional: DeviceFunctional {
            kind: "fuseBox".into(),
            box_id: "box-0001".into(),
            ports,
            ..Default::default()
        },
        ..Default::default()
    };
    let with_slot = |slot: &str| {
        let mut p = port("P1", "supply");
        p.slot = slot.into();
        p
    };
    assert!(box_binding_problems(&[make(vec![with_slot("5")])], &boxes).is_empty());
    let out = box_binding_problems(&[make(vec![with_slot("6")])], &boxes);
    assert!(
        out.iter().any(|p| p.contains("越界") && p.contains("P1")),
        "{out:?}"
    );
    let zero = box_binding_problems(&[make(vec![with_slot("0")])], &boxes);
    assert!(zero.iter().any(|p| p.contains("越界")), "{zero:?}");
    // 盒体没设槽位总数（slot_count = 0）时不校验越界，交给功能定义本身的正整数校验
    let loose = vec![DistributionBox {
        id: "box-0001".into(),
        code: "FB-1".into(),
        supply: "BAT".into(),
        ..Default::default()
    }];
    assert!(box_binding_problems(&[make(vec![with_slot("99")])], &loose).is_empty());
}

#[test]
fn logical_wire_checks_endpoints_ports_self_and_duplicates() {
    let device = |id: &str, tag: &str, ports: &[&str]| Device {
        id: id.into(),
        tag: tag.into(),
        functional: DeviceFunctional {
            kind: "switch".into(),
            ports: ports
                .iter()
                .map(|id| port(id, "in"))
                .collect(),
            ..Default::default()
        },
        ..Default::default()
    };
    let devices = vec![
        device("d-1", "F1", &["IN", "OUT"]),
        device("d-2", "S1", &["1", "2"]),
    ];
    let wire = |id: &str, fd: &str, fp: &str, td: &str, tp: &str| LogicalWire {
        id: id.into(),
        code: id.into(),
        from_device: fd.into(),
        from_port: fp.into(),
        to_device: td.into(),
        to_port: tp.into(),
        ..Default::default()
    };

    let ok = vec![wire("W1", "d-1", "OUT", "d-2", "1")];
    assert!(logical_wire_problems(&ok, &devices).is_empty());

    // 自己连自己
    let self_wire = vec![wire("W1", "d-1", "OUT", "d-1", "OUT")];
    assert!(logical_wire_problems(&self_wire, &devices)
        .iter()
        .any(|p| p.contains("同一个器件端口")));

    // 器件 / 端口不存在
    let missing = vec![
        wire("W1", "d-9", "OUT", "d-2", "1"),
        wire("W2", "d-1", "NOPE", "d-2", "1"),
    ];
    let problems = logical_wire_problems(&missing, &devices);
    assert!(problems.iter().any(|p| p.contains("器件不存在")), "{problems:?}");
    assert!(problems.iter().any(|p| p.contains("NOPE") && p.contains("F1")), "{problems:?}");

    // 反向重复也拦截
    let duplicate = vec![
        wire("W1", "d-1", "OUT", "d-2", "1"),
        wire("W2", "d-2", "1", "d-1", "OUT"),
    ];
    let problems = logical_wire_problems(&duplicate, &devices);
    assert!(
        problems.iter().any(|p| p.contains("重复连接")),
        "{problems:?}"
    );

    // id 生成从已有最大号 + 1
    assert_eq!(next_logical_wire_id(["lw-0002", "lw-0009", "other"]), "lw-0010");
    assert_eq!(next_logical_wire_id(Vec::<&str>::new()), "lw-0001");
}

#[test]
fn upstream_port_refs_validation() {
    let devices = vec![Device {
        id: "d-0001".into(),
        tag: "BAT1".into(),
        functional: DeviceFunctional {
            kind: "source".into(),
            ports: vec![port("B+", "supply")],
            ..Default::default()
        },
        ..Default::default()
    }];
    let mut fuse = Fuse {
        id: "f-0001".into(),
        code: "F01".into(),
        upstream_port: "d-0001:B+".into(),
        ..Default::default()
    };
    assert!(upstream_port_problems(std::slice::from_ref(&fuse), &[], &devices).is_empty());

    // 格式不对
    fuse.upstream_port = "d-0001".into();
    assert!(upstream_port_problems(std::slice::from_ref(&fuse), &[], &devices)
        .iter()
        .any(|p| p.contains("格式不对")));

    // 器件不存在
    fuse.upstream_port = "d-9999:B+".into();
    assert!(upstream_port_problems(std::slice::from_ref(&fuse), &[], &devices)
        .iter()
        .any(|p| p.contains("不存在的器件")));

    // 端口不存在
    fuse.upstream_port = "d-0001:NOPE".into();
    assert!(upstream_port_problems(std::slice::from_ref(&fuse), &[], &devices)
        .iter()
        .any(|p| p.contains("NOPE") && p.contains("BAT1")));

    // 盒内馈电的上游端口同样校验
    fuse.upstream_port = String::new();
    let boxes = vec![DistributionBox {
        id: "box-0001".into(),
        code: "IP-1".into(),
        feeds: vec![BoxFeed {
            code: "BAT".into(),
            upstream: "BAT".into(),
            upstream_port: "d-404:B+".into(),
        rating_ma: None,
        }],
        ..Default::default()
    }];
    let problems = upstream_port_problems(std::slice::from_ref(&fuse), &boxes, &devices);
    assert!(problems.iter().any(|p| p.contains("馈电 BAT") && p.contains("d-404")), "{problems:?}");
}

#[test]
fn split_port_ref_handles_bad_input() {
    assert_eq!(split_port_ref(" d-1 : B+ "), Some(("d-1", "B+")));
    assert_eq!(split_port_ref("d-1"), None);
    assert_eq!(split_port_ref(":B+"), None);
    assert_eq!(split_port_ref("d-1:"), None);
}

#[test]
fn ground_functional_kind_normalize_and_problems() {
    let mut ground = DeviceFunctional {
        kind: "ground".into(),
        ground_id: " gp-0001 ".into(),
        ports: vec![port("GND", "ground")],
        ..Default::default()
    };
    assert!(ground.normalize());
    assert_eq!(ground.ground_id, "gp-0001");
    assert!(ground.problems().is_empty(), "{:?}", ground.problems());

    let mut wrong_role = ground.clone();
    wrong_role.ports = vec![port("P1", "signal")];
    assert!(wrong_role.problems().iter().any(|p| p.contains("地 / 搭铁")));

    let mut wrong_kind = ground.clone();
    wrong_kind.kind = "load".into();
    assert!(wrong_kind.problems().iter().any(|p| p.contains("搭铁点")));
    // normalize 会把非 ground 类型的 ground_id 清掉
    assert!(wrong_kind.normalize());
    assert!(wrong_kind.ground_id.is_empty());
}

#[test]
fn ground_binding_is_one_to_one_and_allows_unbound() {
    let grounds = vec![GroundPoint {
        id: "gp-0001".into(),
        code: "G1".into(),
        place: "左塔".into(),
        kind: "车身搭铁".into(),
        mount: String::new(),
        remark: String::new(),
    }];
    let device = |id: &str, tag: &str, kind: &str, ground_id: &str| Device {
        id: id.into(),
        tag: tag.into(),
        name: "器件".into(),
        category: String::new(),
        system_tag: String::new(),
        location: String::new(),
        coord: String::new(),
        functional: DeviceFunctional {
            kind: kind.into(),
            ground_id: ground_id.into(),
            ports: vec![port("GND", "ground")],
            ..Default::default()
        },
        symbol_id: String::new(),
        remark: String::new(),
    };
    let unbound = device("d-1", "G1", "ground", "");
    assert!(ground_binding_problems(&[unbound], &grounds).is_empty());
    let bound = device("d-2", "G2", "ground", "gp-0001");
    assert!(ground_binding_problems(&[bound.clone()], &grounds).is_empty());
    // 未绑定不是错误；悬空引用报错
    let missing = device("d-3", "G3", "ground", "gp-9999");
    assert!(ground_binding_problems(&[missing], &grounds)
        .iter()
        .any(|p| p.contains("不存在")));
    // 非 ground 类型不能占用
    let wrong_kind = device("d-4", "K1", "relay", "gp-0001");
    assert!(ground_binding_problems(&[wrong_kind], &grounds)
        .iter()
        .any(|p| p.contains("不能绑定电源页接地点")));
    // 一台接地点只能绑定一台器件
    let dup = device("d-5", "G5", "ground", "gp-0001");
    let problems = ground_binding_problems(&[bound, dup], &grounds);
    assert!(problems.iter().any(|p| p.contains("被多个器件绑定") && p.contains("G1")));
}

#[test]
fn device_tag_prefix_and_next_number() {
    assert_eq!(crate::harness::device_tag_prefix("ground"), "G");
    assert_eq!(crate::harness::device_tag_prefix("heater"), "EH");
    assert_eq!(crate::harness::device_tag_prefix("valve"), "YV");
    assert_eq!(crate::harness::device_tag_prefix("fuseBox"), "FB");
    assert_eq!(crate::harness::device_tag_prefix("unknown"), "E");
    let existing = ["K1", "K3", "K3A", "KA", "FU2", "G7", "EL9", "BT1"];
    assert_eq!(crate::harness::next_device_tag(existing, "relay"), "K4");
    assert_eq!(crate::harness::next_device_tag(existing, "fuse"), "FU3");
    assert_eq!(crate::harness::next_device_tag(existing, "ground"), "G8");
    assert_eq!(crate::harness::next_device_tag(existing, "lamp"), "EL10");
    assert_eq!(crate::harness::next_device_tag(existing, "heater"), "EH1");
}

#[test]
fn device_links_collect_logical_upstream_and_ground() {
    use crate::harness::logical_wire::{device_links, LogicalWire};
    let devices = vec![
        Device {
            id: "d-bat".into(),
            tag: "BT1".into(),
            name: "蓄电池".into(),
            category: "电源".into(),
            system_tag: String::new(),
            location: String::new(),
            coord: String::new(),
            functional: DeviceFunctional {
                kind: "source".into(),
                ports: vec![port("B+", "supply"), port("B-", "return")],
                ..Default::default()
            },
            symbol_id: String::new(),
            remark: String::new(),
        },
        Device {
            id: "d-ground".into(),
            tag: "G1".into(),
            name: "搭铁点".into(),
            category: "电源".into(),
            system_tag: String::new(),
            location: String::new(),
            coord: String::new(),
            functional: DeviceFunctional {
                kind: "ground".into(),
                ground_id: "gp-0001".into(),
                ports: vec![port("GND", "ground")],
                ..Default::default()
            },
            symbol_id: String::new(),
            remark: String::new(),
        },
    ];
    let wires = vec![LogicalWire {
        id: "lw-1".into(),
        code: "W01".into(),
        from_device: "d-bat".into(),
        from_port: "B+".into(),
        to_device: "d-fuse".into(),
        to_port: "IN".into(),
        remark: String::new(),
    }];
    let fuses = vec![Fuse {
        id: "f-1".into(),
        code: "F01".into(),
        upstream_port: "d-bat:B+".into(),
        ..Default::default()
    }];
    let grounds = vec![GroundPoint {
        id: "gp-0001".into(),
        code: "G1".into(),
        place: "左塔".into(),
        kind: "车身搭铁".into(),
        mount: String::new(),
        remark: String::new(),
    }];
    let links = device_links(&devices[0], &devices, &wires, &fuses, &grounds, &[]);
    assert!(links.iter().any(|l| l.source == "logical"
        && l.port == "B+"
        && l.target == "d-fuse.IN"
        && l.code == "W01"));
    assert!(links.iter().any(|l| l.source == "upstream"
        && l.port == "B+"
        && l.target == "保险丝 F01"));
    let glinks = device_links(&devices[1], &devices, &wires, &fuses, &grounds, &[]);
    assert!(glinks.iter().any(|l| l.source == "ground" && l.target == "接地点 G1"));
}
