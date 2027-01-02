//! 电源分配 / 接地的命令层测试（挂在 `harness_tests` 下面，共用那套夹具）。
//!
//! 这里钉住三件事：**id 由后端分配**、**删之前先看谁在用**、**悬空引用不让存**。
//! 三件事都是「悄悄改掉别人数据」的那一类 —— 出了错在图纸上看不出来。

use carre_core::harness;

use super::super::power::{power_doc, save_power, save_power_with_boxes};
use super::*;

/// `power.json` 是本项目的，用例之间会互相看见 —— 每次先清空。
fn clear_power() {
    let mut empty = harness::PowerSet::default();
    harness::save_power(PROJECT, &mut empty).expect("清空测试电源数据");
}

fn fuse_row(code: &str, rating_ma: Option<u32>, upstream: &str) -> FuseRow {
    FuseRow {
        id: String::new(),
        code: code.to_string(),
        rating_ma,
        kind: "片式".to_string(),
        upstream: upstream.to_string(),
        upstream_port: String::new(),
        place: String::new(),
        box_id: String::new(),
        feed: String::new(),
        slot: String::new(),
        remark: String::new(),
    }
}

fn ground_row(code: &str) -> GroundRow {
    GroundRow {
        id: String::new(),
        code: code.to_string(),
        place: "左前轮罩螺柱".to_string(),
        kind: "车身搭铁".to_string(),
        mount: String::new(),
        remark: String::new(),
    }
}

#[test]
fn save_assigns_ids_and_codes() {
    let _guard = root();
    clear_power();

    let doc = save_power(
        PROJECT,
        vec![
            fuse_row("F01", Some(15000), "BAT"),
            fuse_row("F02", Some(10000), "F01"),
        ],
        vec![ground_row("G1")],
    )
    .expect("存电源");
    assert_eq!(doc.fuses.len(), 2);
    assert_eq!(doc.fuses[0].fuse.id, "f-0001");
    assert_eq!(doc.fuses[1].fuse.id, "f-0002");
    assert_eq!(doc.grounds[0].ground.id, "gp-0001");
    // 链路是人话：F02 → F01 → 常电 BAT
    assert_eq!(
        doc.fuses[1].chain,
        vec!["F02".to_string(), "F01".to_string(), "常电 BAT".to_string()]
    );
    assert_eq!(doc.fuses[1].source_text, "上游 F01");
}

#[test]
fn logical_wires_round_trip_validate_and_survive_device_save() {
    let _guard = root();
    let port = |id: &str| harness::FunctionalPort {
        id: id.into(),
        name: id.into(),
        role: "in".into(),
                        slot: String::new(),
    };
    let mut devices = vec![
        harness::Device {
            id: "d-lw1".into(),
            tag: "S1".into(),
            functional: harness::DeviceFunctional {
                kind: "switch".into(),
                ports: vec![port("1"), port("2")],
                ..Default::default()
            },
            ..Default::default()
        },
        harness::Device {
            id: "d-lw2".into(),
            tag: "F1".into(),
            functional: harness::DeviceFunctional {
                kind: "fuse".into(),
                ports: vec![port("IN"), port("OUT")],
                ..Default::default()
            },
            ..Default::default()
        },
    ];
    harness::save_devices(PROJECT, &mut devices).expect("存测试器件");

    let saved = super::super::logical_wires::save_logical_wires(
        PROJECT,
        vec![super::super::LogicalWireRow {
            code: "W01".into(),
            from_device: "d-lw1".into(),
            from_port: "1".into(),
            to_device: "d-lw2".into(),
            to_port: "IN".into(),
            remark: "开关输出 → 保险丝输入".into(),
            ..Default::default()
        }],
    )
    .expect("存逻辑导线");
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].id, "lw-0001");
    assert_eq!(saved[0].code, "W01");

    // 读回一致
    let back = harness::load_logical_wires(PROJECT);
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].from_port, "1");
    assert_eq!(back[0].to_port, "IN");

    // 再存器件不能把逻辑导线弄丢
    let mut again = harness::load_devices(PROJECT);
    harness::save_devices(PROJECT, &mut again).expect("再存器件");
    assert_eq!(harness::load_logical_wires(PROJECT).len(), 1);

    // 端口不存在 → 拒绝
    let err = super::super::logical_wires::save_logical_wires(
        PROJECT,
        vec![super::super::LogicalWireRow {
            from_device: "d-lw1".into(),
            from_port: "NOPE".into(),
            to_device: "d-lw2".into(),
            to_port: "IN".into(),
            ..Default::default()
        }],
    )
    .unwrap_err();
    assert!(err.contains("端口") && err.contains("NOPE"), "{err}");
    // 被拒后磁盘上的旧数据不变
    assert_eq!(harness::load_logical_wires(PROJECT).len(), 1);
}

#[test]
fn duplicate_codes_are_rejected() {
    let _guard = root();
    clear_power();
    let err = save_power(
        PROJECT,
        vec![fuse_row("F01", None, "BAT"), fuse_row("F01", None, "BAT")],
        vec![],
    )
    .unwrap_err();
    assert!(err.contains("F01"), "{err}");
}

#[test]
fn deleting_a_fuse_in_use_is_blocked() {
    let _guard = root();
    clear_power();
    let (harness_id, connector, _other) = wired_harness("T-PWR-001");

    // 建两条：F01 留着不动（别的用例的孔可能指着 f-0001），只针对第二条做删除
    let doc = save_power(
        PROJECT,
        vec![
            fuse_row("F01", Some(30000), "BAT"),
            fuse_row("F02", Some(10000), "F01"),
        ],
        vec![],
    )
    .expect("存电源");
    let target = doc.fuses[1].fuse.id.clone();

    // 把一个电源孔挂到第二条上
    let mut set = pins(PROJECT, &harness_id, &connector).expect("读孔位");
    {
        let table = set.configs.get_mut("标准").expect("标准配置");
        table[0].kind = "电源".to_string();
        table[0].fuse = target.clone();
    }
    save_pins(PROJECT, &harness_id, set).expect("存孔位");

    // 删它：挡，并且要说清是谁在用
    let err = save_power(PROJECT, vec![fuse_row("F01", Some(30000), "BAT")], vec![]).unwrap_err();
    assert!(err.contains("还挂着孔"), "{err}");
    assert!(err.contains("号孔"), "要指出具体哪个孔：{err}");
    assert!(err.contains("T-PWR-001"), "要指出哪条线束：{err}");

    // 孔改回不指它之后就能删了
    let mut set = pins(PROJECT, &harness_id, &connector).expect("读孔位");
    set.configs.get_mut("标准").expect("标准配置")[0].fuse = String::new();
    save_pins(PROJECT, &harness_id, set).expect("存孔位");
    let doc = save_power(
        PROJECT,
        vec![FuseRow::of(&carre_core::harness::Fuse {
            id: doc.fuses[0].fuse.id.clone(),
            code: "F01".to_string(),
            rating_ma: Some(30000),
            upstream: "BAT".to_string(),
            ..Default::default()
        })],
        vec![],
    )
    .expect("这次能删");
    assert_eq!(doc.fuses.len(), 1);
    assert_eq!(doc.fuses[0].fuse.code, "F01");
}

#[test]
fn dangling_fuse_ref_is_rejected_on_pin_save() {
    let _guard = root();
    clear_power();
    let (harness_id, connector, _other) = wired_harness("T-PWR-002");
    // 没建任何保险丝，直接指一个不存在的 id
    let mut set = pins(PROJECT, &harness_id, &connector).expect("读孔位");
    {
        let table = set.configs.get_mut("标准").expect("标准配置");
        table[0].kind = "电源".to_string();
        table[0].fuse = "f-0009".to_string();
    }
    let err = save_pins(PROJECT, &harness_id, set).unwrap_err();
    assert!(err.contains("f-0009"), "{err}");
}

#[test]
fn power_doc_aggregates_across_connectors() {
    let _guard = root();
    clear_power();
    let (harness_id, connector, other) = wired_harness("T-PWR-003");
    let saved = save_power(
        PROJECT,
        vec![fuse_row("F01", Some(10000), "BAT")],
        vec![ground_row("G1")],
    )
    .expect("存电源");
    let (fuse_id, ground_id) = (
        saved.fuses[0].fuse.id.clone(),
        saved.grounds[0].ground.id.clone(),
    );

    for (index, target) in [connector.as_str(), other.as_str()].iter().enumerate() {
        let mut set = pins(PROJECT, &harness_id, target).expect("读孔位");
        {
            let table = set.configs.get_mut("标准").expect("标准配置");
            table[0].kind = "电源".to_string();
            table[0].current_ma = Some(6000);
            table[0].fuse = fuse_id.clone();
            table[1].kind = "接地".to_string();
            table[1].ground = ground_id.clone();
        }
        save_pins(PROJECT, &harness_id, set).expect("存孔位");
        let _ = index;
    }

    let doc = power_doc(PROJECT).expect("汇总");
    let fuse = &doc.fuses[0];
    // 两个接插件各挂一个 6 A 的孔 → 12 A > 10 A
    assert_eq!(fuse.members.len(), 2);
    assert_eq!(fuse.load_ma, 12000);
    assert!(fuse.overload);
    assert!(
        doc.notes.iter().any(|note| note.contains("超过")),
        "{:?}",
        doc.notes
    );
    assert_eq!(doc.grounds[0].members.len(), 2);
    // 类型对上了就不该再算「没指定来源」（别条用例的线束也会出现在汇总里，
    // 这里只看自己这一条）
    assert!(
        !doc.bare_power
            .iter()
            .any(|row| row.harness_id == harness_id),
        "{:?}",
        doc.bare_power
    );
    assert!(
        !doc.bare_ground
            .iter()
            .any(|row| row.harness_id == harness_id),
        "{:?}",
        doc.bare_ground
    );
}

#[test]
fn power_file_round_trips_through_store() {
    let _guard = root();
    clear_power();
    save_power(
        PROJECT,
        vec![fuse_row("F1", Some(5000), "IG")],
        vec![ground_row("G1")],
    )
    .expect("存");
    let back = harness::load_power(PROJECT);
    assert_eq!(back.fuses.len(), 1);
    assert_eq!(back.fuses[0].rating_ma, Some(5000));
    assert_eq!(back.grounds[0].code, "G1");
    // 再存一次：编号没变，id 也不能变（孔引用的是 id）
    let first = back.fuses[0].id.clone();
    let doc = save_power(
        PROJECT,
        vec![FuseRow::of(&back.fuses[0])],
        vec![GroundRow::of(&back.grounds[0])],
    )
    .expect("再存");
    assert_eq!(doc.fuses[0].fuse.id, first);
}

#[test]
fn boxes_round_trip_and_fuse_slot_is_kept() {
    let _guard = root();
    clear_power();
    let doc = save_power_with_boxes(
        PROJECT,
        vec![fuse_row("F01", Some(15000), "BAT")],
        vec![],
        vec![BoxRow {
            id: String::new(),
            code: "IP-1".into(),
            name: "仪表板保险丝盒".into(),
            supply: "BAT".into(),
            feeds: Vec::new(),
            slot_count: 0,
            remark: String::new(),
        }],
    )
    .expect("存配电盒");
    assert_eq!(doc.boxes.len(), 1);
    let box_id = doc.boxes[0].id.clone();
    assert!(box_id.starts_with("box-"));
    let mut fuse = doc.fuses[0].fuse.clone();
    fuse.box_id = box_id.clone();
    fuse.slot = "12".into();
    let saved =
        save_power_with_boxes(PROJECT, vec![fuse], vec![], doc.boxes.clone()).expect("槽位保存");
    assert_eq!(saved.fuses[0].fuse.slot, "12");
    let back = harness::load_power(PROJECT);
    assert_eq!(back.boxes[0].code, "IP-1");
    assert_eq!(back.fuses[0].box_id, box_id);

    let mut dangling = saved.fuses[0].fuse.clone();
    dangling.box_id = "box-9999".into();
    let err =
        save_power_with_boxes(PROJECT, vec![dangling], vec![], saved.boxes.clone()).unwrap_err();
    assert!(err.contains("配电盒"), "{err}");
}

#[test]
fn box_multi_feeds_and_fuse_feed_round_trip() {
    let _guard = root();
    clear_power();
    let doc = save_power_with_boxes(
        PROJECT,
        vec![fuse_row("F01", Some(15000), "IG")],
        vec![],
        vec![BoxRow {
            id: String::new(),
            code: "FB-1".into(),
            name: "前舱配电盒".into(),
            supply: "BAT".into(),
            feeds: vec![
                BoxFeedRow {
                    code: "BAT".into(),
                    upstream: "BAT".into(),
                    upstream_port: String::new(),
                    rating_ma: None,
                },
                BoxFeedRow {
                    code: "IG".into(),
                    upstream: "IG".into(),
                    upstream_port: String::new(),
                    rating_ma: None,
                },
                BoxFeedRow {
                    code: "ACC".into(),
                    upstream: "ACC".into(),
                    upstream_port: String::new(),
                    rating_ma: None,
                },
            ],
            slot_count: 0,
            remark: String::new(),
        }],
    )
    .expect("存多路馈电配电盒");
    assert_eq!(doc.boxes.len(), 1);
    assert_eq!(doc.boxes[0].feeds.len(), 3);
    let box_id = doc.boxes[0].id.clone();

    let mut fuse = doc.fuses[0].fuse.clone();
    fuse.box_id = box_id.clone();
    fuse.feed = "ACC".into();
    let saved =
        save_power_with_boxes(PROJECT, vec![fuse], vec![], doc.boxes.clone()).expect("存指定馈电");
    assert_eq!(saved.fuses[0].fuse.feed, "ACC");

    let back = harness::load_power(PROJECT);
    assert_eq!(back.boxes[0].feeds.len(), 3);
    assert_eq!(back.boxes[0].feeds[1].code, "IG");
    assert_eq!(back.fuses[0].feed, "ACC");
    assert_eq!(
        harness::resolve_fuse_feed(&back.fuses[0], &back.boxes).map(|feed| feed.code),
        Some("ACC".to_string())
    );
}

#[test]
fn fuse_box_device_binds_power_box_and_blocks_delete_until_unbound() {
    let _guard = root();
    clear_power();
    let doc = save_power_with_boxes(
        PROJECT,
        vec![],
        vec![],
        vec![BoxRow {
            id: String::new(),
            code: "FB-BIND".into(),
            name: "绑定测试盒".into(),
            supply: "BAT".into(),
            feeds: vec![],
            slot_count: 0,
            remark: String::new(),
        }],
    )
    .expect("建绑定的配电盒");
    let box_id = doc.boxes[0].id.clone();

    let make = |tag: &str, box_id: &str| DeviceRow {
        id: String::new(),
        tag: tag.into(),
        name: "配电盒器件".into(),
        category: "电源".into(),
        system_tag: String::new(),
        location: String::new(),
        coord: String::new(),
        functional: carre_core::harness::DeviceFunctional {
            kind: "fuseBox".into(),
            box_id: box_id.into(),
            fuse_id: String::new(),
            ground_id: String::new(),
            ports: vec![carre_core::harness::FunctionalPort {
                id: "B+".into(),
                name: "电池正".into(),
                role: "supply".into(),
                        slot: String::new(),
            }],
            links: vec![],
            positions: vec![],
        },
        symbol_id: String::new(),
        remark: String::new(),
    };

    let device = save_device(PROJECT, make("KF-BIND-1", &box_id)).expect("绑定配电盒");
    assert_eq!(device.functional.box_id, box_id, "绑定要能读回");

    let duplicate = save_device(PROJECT, make("KF-BIND-2", &box_id)).unwrap_err();
    assert!(duplicate.contains("FB-BIND"), "{duplicate}");

    let err = save_power_with_boxes(PROJECT, vec![], vec![], vec![]).unwrap_err();
    assert!(err.contains("KF-BIND-1"), "{err}");

    let mut unbound = device.clone();
    unbound.functional.box_id.clear();
    save_device(PROJECT, unbound).expect("解绑");
    save_power_with_boxes(PROJECT, vec![], vec![], vec![]).expect("解绑后才能删盒");
    remove_device(PROJECT, &device.id).expect("清理器件");
}

#[test]
fn upstream_port_round_trip_and_validation() {
    let _guard = root();
    clear_power();
    let mut devices = vec![harness::Device {
        id: "d-src".into(),
        tag: "BAT1".into(),
        functional: harness::DeviceFunctional {
            kind: "source".into(),
            ports: vec![harness::FunctionalPort {
                id: "B+".into(),
                name: "正极".into(),
                role: "supply".into(),
                slot: String::new(),
            }],
            ..Default::default()
        },
        ..Default::default()
    }];
    harness::save_devices(PROJECT, &mut devices).expect("存电源器件");

    let mut row = fuse_row("F01", Some(10000), "BAT");
    row.upstream_port = "d-src:B+".into();
    save_power_with_boxes(
        PROJECT,
        vec![row.clone()],
        vec![],
        vec![BoxRow {
            id: String::new(),
            code: "FB-1".into(),
            name: "前舱盒".into(),
            supply: "BAT".into(),
            feeds: vec![BoxFeedRow {
                code: "BAT".into(),
                upstream: "BAT".into(),
                upstream_port: "d-src:B+".into(),
                    rating_ma: None,
            }],
            slot_count: 0,
            remark: String::new(),
        }],
    )
    .expect("上游端口合法时能存");

    let back = harness::load_power(PROJECT);
    assert_eq!(back.fuses[0].upstream_port, "d-src:B+");
    assert_eq!(back.boxes[0].feeds[0].upstream_port, "d-src:B+");

    let doc = power_doc(PROJECT).expect("重新读电源页");
    assert_eq!(doc.fuses[0].fuse.upstream_port, "d-src:B+");
    assert_eq!(doc.boxes[0].feeds[0].upstream_port, "d-src:B+");

    // 不存在的器件 → 挡保存
    row.upstream_port = "d-nope:B+".into();
    let err = save_power_with_boxes(PROJECT, vec![row], vec![], vec![]).unwrap_err();
    assert!(err.contains("上游端口") && err.contains("d-nope"), "{err}");
    clear_power();
}

#[test]
fn device_doc_derives_electrical_info_from_bound_pins() {
    let _guard = root();
    clear_power();
    let device = save_device(
        PROJECT,
        DeviceRow {
            id: String::new(),
            tag: "DCM-INFO".into(),
            name: "带电气推导的控制器".into(),
            category: "控制器".into(),
            system_tag: "电源".into(),
            location: "仪表台".into(),
            coord: String::new(),
            functional: harness::DeviceFunctional {
                kind: "module".into(),
                ports: vec![
                    harness::FunctionalPort {
                        id: "B+".into(),
                        name: "常电输入".into(),
                        role: "supply".into(),
                        slot: String::new(),
                    },
                    harness::FunctionalPort {
                        id: "GND".into(),
                        name: "搭铁".into(),
                        role: "ground".into(),
                        slot: String::new(),
                    },
                ],
                ..Default::default()
            },
            symbol_id: String::new(),
            remark: String::new(),
        },
    )
    .expect("存器件");
    let power = save_power(
        PROJECT,
        vec![fuse_row("F01", Some(20000), "BAT")],
        vec![ground_row("G2")],
    )
    .expect("存电源");
    let fuse_id = power.fuses[0].fuse.id.clone();
    let ground_id = power.grounds[0].ground.id.clone();

    let (harness_id, first, _second) = wired_harness("T-DEV-INFO");
    let mut set = pins(PROJECT, &harness_id, &first).expect("读孔位");
    {
        let table = set.configs.get_mut("标准").expect("标准配置");
        table[0].device_id = device.id.clone();
        table[0].device_port = "B+".into();
        table[0].kind = "电源".into();
        table[0].current_ma = Some(12000);
        table[0].wire = Some(250);
        table[0].fuse = fuse_id.clone();
        table[0].fuse_terminal = "OUT".into();
        table[1].device_id = device.id.clone();
        table[1].device_port = "GND".into();
        table[1].kind = "接地".into();
        table[1].current_ma = Some(30000);
        table[1].ground = ground_id.clone();
    }
    save_pins(PROJECT, &harness_id, set).expect("存孔位");

    let doc = device_doc(PROJECT).expect("读器件页");
    let row = doc
        .devices
        .iter()
        .find(|item| item.id == device.id)
        .expect("器件在列表里");
    let first_bind = row
        .bindings
        .iter()
        .find(|item| item.port == "B+")
        .expect("供电绑定");
    assert_eq!(first_bind.pin_kind, "电源");
    assert_eq!(first_bind.current_ma, Some(12000));
    assert_eq!(first_bind.fuse, fuse_id);
    assert_eq!(first_bind.fuse_terminal, "OUT");

    let info = &row.electrical;
    assert!(!info.is_source);
    assert_eq!(info.supplies.len(), 1);
    assert_eq!(info.supplies[0].fuse_code, "F01");
    assert_eq!(info.supplies[0].fuse_rating_ma, Some(20000));
    assert_eq!(info.supplies[0].mode, "常电 KL30");
    assert_eq!(info.grounds.len(), 1);
    assert_eq!(info.grounds[0].ground_code, "G2");
    assert_eq!(info.current_ma, Some(12000));
    assert_eq!(info.current_basis, "supply");

    let _ = remove_device(PROJECT, &device.id);
    let _ = delete(PROJECT, &harness_id);
    clear_power();
}

#[test]
fn fuse_device_binds_power_fuse_and_delete_is_blocked() {
    let _guard = root();
    clear_power();
    let doc = save_power(PROJECT, vec![fuse_row("F01", Some(10000), "BAT")], vec![]).expect("存保险丝");
    let fuse_id = doc.fuses[0].fuse.id.clone();
    let make = |tag: &str, fuse_id: &str| DeviceRow {
        id: String::new(),
        tag: tag.into(),
        name: "保险丝器件".into(),
        category: "保险丝".into(),
        system_tag: "电源".into(),
        location: String::new(),
        coord: String::new(),
        functional: carre_core::harness::DeviceFunctional {
            kind: "fuse".into(),
            fuse_id: fuse_id.into(),
            ground_id: String::new(),
            ports: vec![
                carre_core::harness::FunctionalPort {
                    id: "IN".into(),
                    name: "输入".into(),
                    role: "in".into(),
                    slot: String::new(),
                },
                carre_core::harness::FunctionalPort {
                    id: "OUT".into(),
                    name: "输出".into(),
                    role: "out".into(),
                    slot: String::new(),
                },
            ],
            links: vec![],
            positions: vec![],
            ..Default::default()
        },
        symbol_id: String::new(),
        remark: String::new(),
    };

    let device = save_device(PROJECT, make("KF-FUSE-1", &fuse_id)).expect("绑定保险丝");
    assert_eq!(device.functional.fuse_id, fuse_id, "绑定要能读回");

    let duplicate = save_device(PROJECT, make("KF-FUSE-2", &fuse_id)).unwrap_err();
    assert!(duplicate.contains("F01") && duplicate.contains("KF-FUSE-1"), "{duplicate}");

    let missing = save_device(PROJECT, make("KF-FUSE-3", "f-9999")).unwrap_err();
    assert!(missing.contains("不存在"), "{missing}");

    // 未绑定 = 仅原理图示意，可以正常保存
    let schematic_only = save_device(PROJECT, make("KF-FUSE-4", "")).expect("未绑定也能存");
    let _ = remove_device(PROJECT, &schematic_only.id);

    // 被器件绑定的保险丝不能直接删
    let err = save_power_with_boxes(PROJECT, vec![], vec![], vec![]).unwrap_err();
    assert!(err.contains("KF-FUSE-1"), "{err}");
    assert!(err.contains("解绑"), "{err}");

    let mut unbound = device.clone();
    unbound.functional.fuse_id.clear();
    save_device(PROJECT, unbound).expect("解绑");
    save_power_with_boxes(PROJECT, vec![], vec![], vec![]).expect("解绑后才能删保险丝");
    remove_device(PROJECT, &device.id).expect("清理器件");
}
