use super::*;

/// 电气数据都挂在项目下：这组用例共用一个测试项目（`p-0001`）。
///
/// 项目清单是唯一的全局文件，用例之间会互相看见 —— `root()` 保证它存在就够，
/// 不必每个用例各建一个（那样清单里会堆一串 `p-000N`）。
pub(super) const PROJECT: &str = "p-0001";

/// 保证测试项目在清单里（清单没了就补一份，已有的不动）。
fn ensure_project() {
    if carre_core::harness::project_exists(PROJECT) {
        return;
    }
    let mut list = vec![carre_core::harness::Project {
        id: PROJECT.to_string(),
        code: "P01".to_string(),
        name: "测试项目".to_string(),
        ..Default::default()
    }];
    carre_core::harness::save_projects(&mut list).expect("准备测试项目");
}

/// 每个用例第一行：定数据根（临时目录）+ 拿到串行锁 + 保证测试项目在。
///
/// 返回值要绑住（`let _guard = root();`），提前 drop 就等于放锁。
pub(super) fn root() -> std::sync::MutexGuard<'static, ()> {
    crate::test_support::home();
    let guard = crate::test_support::harness_lock();
    ensure_project();
    guard
}

pub(super) fn connector_row(model: &str, cavities: u32) -> ConnectorRow {
    ConnectorRow {
        id: String::new(),
        code: String::new(),
        name: String::new(),
        device_id: String::new(),
        role: "插座".to_string(),
        model: model.to_string(),
        cavities,
        mate: String::new(),
        pin_map: String::new(),
        sheets: Vec::new(),
        remark: String::new(),
        view_side: String::new(),
        pin_start: String::new(),
        latch: String::new(),
    }
}

pub(super) fn new_harness(code: &str) -> HarnessDoc {
    let row = create(PROJECT, code, "测试线束").expect("建线束");
    load(PROJECT, &row.id).expect("读回来")
}

#[test]
fn create_then_list_and_load() {
    let _guard = root();
    let doc = new_harness("T-LIST-001");
    assert_eq!(doc.code, "T-LIST-001");
    assert_eq!(doc.connectors.len(), 0);
    assert_eq!(doc.progress.missing_pins, 0);

    let rows = list(PROJECT);
    assert!(
        rows.iter().any(|row| row.code == "T-LIST-001"),
        "清单里应该有刚建的那条"
    );
}

#[test]
fn create_allows_duplicate_code_with_unique_id() {
    let _guard = root();
    let first = new_harness("T-DUP-001");
    let second = create(PROJECT, "T-DUP-001", "又一条").expect("同号线束允许重复");
    assert_eq!(first.code, second.code);
    assert_ne!(first.id, second.id, "同号线束靠内置 id 区分");
}

/// 新行（id 空）要边走边分配：连着加两个，编号按线束代号 + 两位序号排。
#[test]
fn save_assigns_ids_and_codes_in_order() {
    let _guard = root();
    let mut doc = new_harness("EN");
    doc.connectors.push(connector_row("DJ7021-6.3-21", 2));
    doc.connectors.push(connector_row("DJ7021-6.3-21", 4));
    save(PROJECT, doc).expect("保存");

    let row = list(PROJECT)
        .into_iter()
        .find(|row| row.code == "EN")
        .expect("找到 EN");
    let loaded = load(PROJECT, row.id.as_str()).expect("读回来");
    assert_eq!(loaded.connectors.len(), 2);
    assert_eq!(loaded.connectors[0].id, "c-0001");
    assert_eq!(loaded.connectors[1].id, "c-0002");
    assert_eq!(loaded.connectors[0].code, "EN01");
    assert_eq!(loaded.connectors[1].code, "EN02");
    assert_eq!(loaded.progress.connectors, 2);
}

#[test]
fn save_allows_unbound_connector_but_rejects_zero_cavities() {
    let _guard = root();
    let mut doc = new_harness("T-BAD-001");
    doc.connectors.push(connector_row("", 3));
    let saved = save(PROJECT, doc).expect("未绑定型号、先按孔数建应当允许");
    let doc = load(PROJECT, &saved.id).expect("读回来");
    assert_eq!(doc.connectors[0].model, "");
    let set = pins(PROJECT, &doc.id, &doc.connectors[0].id).expect("读孔位");
    assert_eq!(set.configs.get("标准").expect("默认配置").len(), 3);

    let mut doc = new_harness("T-BAD-002");
    doc.connectors.push(connector_row("DJ7021-6.3-21", 0));
    let err = save(PROJECT, doc).unwrap_err();
    assert!(err.contains("孔数是 0"), "{err}");
}

/// 打开一个还没填过的接插件：孔号按孔数铺好、状态全是空置，人只填功能。
#[test]
fn pins_are_seeded_from_cavity_count() {
    let _guard = root();
    let mut doc = new_harness("T-PIN-001");
    doc.connectors.push(connector_row("DJ7021-6.3-21", 3));
    let saved = save(PROJECT, doc).expect("保存");
    let doc = load(PROJECT, &saved.id).expect("读回来");
    let connector = &doc.connectors[0];

    let set = pins(PROJECT, &doc.id, &connector.id).expect("读孔位");
    let table = set.configs.get("标准").expect("默认配置");
    assert_eq!(table.len(), 3);
    let numbers: Vec<&str> = table.iter().map(|pin| pin.no.as_str()).collect();
    assert_eq!(numbers, vec!["1", "2", "3"]);
    assert!(table.iter().all(|pin| pin.state == "空置"));
}

#[test]
fn save_pins_roundtrip_and_keep_filled_values() {
    let _guard = root();
    let mut doc = new_harness("T-PIN-002");
    doc.connectors.push(connector_row("DJ7021-6.3-21", 2));
    let saved = save(PROJECT, doc).expect("保存");
    let doc = load(PROJECT, &saved.id).expect("读回来");
    let connector = &doc.connectors[0];

    let mut set = pins(PROJECT, &doc.id, &connector.id).expect("读孔位");
    let table = set.configs.get_mut("标准").unwrap();
    table[0].state = "已用".to_string();
    table[0].signal = "KL30".to_string();
    table[0].wire = Some(150);
    table[1].state = "预留".to_string();
    save_pins(PROJECT, &doc.id, set).expect("存孔位");

    let reloaded = pins(PROJECT, &doc.id, &connector.id).expect("再读");
    let table = reloaded.configs.get("标准").unwrap();
    assert_eq!(table[0].signal, "KL30");
    assert_eq!(table[0].wire, Some(150));
    assert_eq!(table[1].state, "预留");
}

/// 接插件绑定更大孔数的型号：已有孔位保留，多出来的孔按空置追加。
#[test]
fn changing_cavities_resyncs_pins_and_keeps_same_numbers() {
    let _guard = root();
    let mut doc = new_harness("T-CAV-001");
    doc.connectors.push(connector_row("", 2));
    let saved = save(PROJECT, doc).expect("保存占位接插件");
    let mut doc = load(PROJECT, &saved.id).expect("读回来");
    let connector_id = doc.connectors[0].id.clone();
    let mut set = pins(PROJECT, &doc.id, &connector_id).expect("读孔位");
    let table = set.configs.get_mut("标准").unwrap();
    table[0].state = "已用".to_string();
    table[0].signal = "KL30".to_string();
    save_pins(PROJECT, &doc.id, set).expect("存孔位");

    doc.connectors[0].model = "DJ7021-6.3-21".to_string();
    doc.connectors[0].cavities = 4;
    save(PROJECT, doc).expect("绑定 4 孔型号");

    let set = pins(PROJECT, &saved.id, &connector_id).expect("再读孔位");
    let table = &set.configs["标准"];
    assert_eq!(table.len(), 4);
    assert_eq!(table[0].signal, "KL30", "同号孔内容必须保留");
    assert_eq!(table[1].no, "2");
    assert_eq!(table[3].no, "4");
    assert_eq!(table[3].state, "空置", "新增孔按空置追加");
}

/// 缩孔：多余孔都是空置 / 预留且没有导线引用时允许裁掉。
#[test]
fn shrinking_cavities_trims_blank_and_reserved_pins() {
    let _guard = root();
    let mut doc = new_harness("T-CAV-002");
    doc.connectors.push(connector_row("", 3));
    let saved = save(PROJECT, doc).expect("保存");
    let mut doc = load(PROJECT, &saved.id).expect("读回来");
    let connector_id = doc.connectors[0].id.clone();
    let mut set = pins(PROJECT, &doc.id, &connector_id).expect("读孔位");
    set.configs.get_mut("标准").unwrap()[1].state = "预留".to_string();
    save_pins(PROJECT, &doc.id, set).expect("存孔位");

    doc.connectors[0].cavities = 2;
    save(PROJECT, doc).expect("2、3 号孔可裁");
    let set = pins(PROJECT, &saved.id, &connector_id).expect("再读孔位");
    let table = &set.configs["标准"];
    assert_eq!(table.len(), 2);
    assert_eq!(table[1].state, "预留", "保留的同号孔内容不动");
}

/// 缩孔：多余孔填过内容（已用）时必须拒绝，并指出是哪一孔。
#[test]
fn shrinking_cavities_rejects_used_pin() {
    let _guard = root();
    let (id, first, _) = wired_harness("T-CAV-003");
    let mut doc = load(PROJECT, &id).expect("读回来");
    doc.connectors[0].cavities = 1;
    let err = save(PROJECT, doc).unwrap_err();
    assert!(err.contains("2 号孔"), "{err}");
    assert!(err.contains("已用"), "{err}");
    let doc = load(PROJECT, &id).expect("拒绝后数据不能变");
    assert_eq!(doc.connectors[0].cavities, 2);
    let _ = first;
}

/// 缩孔：孔本身清空了，但还有导线引用，同样必须拒绝。
#[test]
fn shrinking_cavities_rejects_wired_pin_even_if_blank() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-CAV-004");
    save_wires(
        PROJECT,
        &id,
        vec![wire_row((&first, "2"), (&second, "1"))],
        Vec::new(),
    )
    .expect("存导线");
    let mut set = pins(PROJECT, &id, &first).expect("读孔位");
    let pin = &mut set.configs.get_mut("标准").unwrap()[1];
    *pin = PinRow {
        no: "2".to_string(),
        state: "空置".to_string(),
        signal: String::new(),
        code: String::new(),
        desc: String::new(),
        desc_src: String::new(),
        kind: String::new(),
        dir: String::new(),
        current_ma: None,
        wire: None,
        terminal: String::new(),
        fuse: String::new(),
        fuse_terminal: String::new(),
        ground: String::new(),
        device_id: String::new(),
        device_port: String::new(),
        remark: String::new(),
    };
    save_pins(PROJECT, &id, set).expect("清空 2 号孔");

    let mut doc = load(PROJECT, &id).expect("读回来");
    doc.connectors[0].cavities = 1;
    let err = save(PROJECT, doc).unwrap_err();
    assert!(err.contains("2 号孔"), "{err}");
    assert!(err.contains("导线"), "{err}");
}

/// 已用的孔没填信号名，完成度必须算出来（这是「数据能不能交出去」的标志）。
#[test]
fn progress_flags_used_pins_without_signal() {
    let _guard = root();
    let mut doc = new_harness("T-PROG-001");
    doc.connectors.push(connector_row("DJ7021-6.3-21", 2));
    let saved = save(PROJECT, doc).expect("保存");
    let doc = load(PROJECT, &saved.id).expect("读回来");
    let connector = &doc.connectors[0];

    let mut set = pins(PROJECT, &doc.id, &connector.id).expect("读孔位");
    let table = set.configs.get_mut("标准").unwrap();
    table[0].state = "已用".to_string();
    save_pins(PROJECT, &doc.id, set).expect("存孔位");

    let doc = load(PROJECT, &saved.id).expect("读回来");
    assert_eq!(doc.progress.pins_without_signal, 1);
    assert_eq!(doc.progress.blank_pins, 1);
}

#[test]
fn save_pins_rejects_unknown_state() {
    let _guard = root();
    let mut doc = new_harness("T-PIN-003");
    doc.connectors.push(connector_row("DJ7021-6.3-21", 1));
    let saved = save(PROJECT, doc).expect("保存");
    let doc = load(PROJECT, &saved.id).expect("读回来");
    let connector = &doc.connectors[0];

    let mut set = pins(PROJECT, &doc.id, &connector.id).expect("读孔位");
    set.configs.get_mut("标准").unwrap()[0].state = "  ".to_string();
    let err = save_pins(PROJECT, &doc.id, set).unwrap_err();
    assert!(err.contains("没有状态"), "{err}");
}

#[test]
fn device_roundtrip_and_remove() {
    let _guard = root();
    let row = DeviceRow {
        id: String::new(),
        tag: "A1".to_string(),
        name: "左前门开关".to_string(),
        category: "开关".to_string(),
        system_tag: "电源".to_string(),
        location: "左前门内饰板".to_string(),
        coord: String::new(),
        functional: Default::default(),
        symbol_id: String::new(),
        remark: String::new(),
    };
    let saved = save_device(PROJECT, row).expect("存器件");
    assert_eq!(saved.id, "d-0001");
    assert!(devices(PROJECT,).iter().any(|item| item.tag == "A1"));

    assert!(remove_device(PROJECT, &saved.id).expect("删器件"));
    assert!(!devices(PROJECT,).iter().any(|item| item.tag == "A1"));
}

#[test]
fn save_device_rejects_duplicate_tag_in_same_project() {
    let _guard = root();
    let row = |tag: &str| DeviceRow {
        id: String::new(),
        tag: tag.to_string(),
        name: "重复位号测试".to_string(),
        category: "其他".to_string(),
        system_tag: String::new(),
        location: String::new(),
        coord: String::new(),
        functional: Default::default(),
        symbol_id: String::new(),
        remark: String::new(),
    };
    let first = save_device(PROJECT, row("TAG901")).expect("存第一条");
    let err = save_device(PROJECT, row("TAG901")).unwrap_err();
    assert!(err.contains("本项目") && err.contains("TAG901"), "{err}");

    // 改自己不算重复：同一个 id 带着原位号保存必须通过
    let mut edited = first.clone();
    edited.location = "改个位置".to_string();
    let saved = save_device(PROJECT, edited).expect("改自己");
    assert_eq!(saved.location, "改个位置");
    assert!(remove_device(PROJECT, &saved.id).expect("清理"));
}

#[test]
fn device_doc_collects_connectors_across_harnesses() {
    let _guard = root();
    let device = save_device(
        PROJECT,
        DeviceRow {
            id: String::new(),
            tag: "TAG902".to_string(),
            name: "跨线束控制器".to_string(),
            category: "ECU".to_string(),
            system_tag: "信号".to_string(),
            location: "仪表台".to_string(),
            coord: "1,2,3".to_string(),
            functional: Default::default(),
            symbol_id: String::new(),
            remark: "测试".to_string(),
        },
    )
    .expect("存器件");

    let mut codes = Vec::new();
    let mut ids = Vec::new();
    for code in ["T-DEV-001", "T-DEV-002"] {
        let mut doc = new_harness(code);
        let mut conn = connector_row("DJ7021-6.3-21", 2);
        conn.name = format!("{code} 插头");
        conn.device_id = device.id.clone();
        doc.connectors.push(conn);
        let saved = save(PROJECT, doc).expect("存线束");
        ids.push(saved.id);
        codes.push(code.to_string());
    }

    let doc = device_doc(PROJECT).expect("读器件页");
    let row = doc
        .devices
        .iter()
        .find(|item| item.id == device.id)
        .expect("器件在列表里");
    assert_eq!(row.tag, "TAG902");
    assert_eq!(row.system_tag, "信号");
    assert_eq!(row.location, "仪表台");
    assert_eq!(row.connectors.len(), 2);
    let harnesses: Vec<&str> = row
        .connectors
        .iter()
        .map(|item| item.harness_code.as_str())
        .collect();
    assert!(
        harnesses.contains(&"T-DEV-001") && harnesses.contains(&"T-DEV-002"),
        "{harnesses:?}"
    );
    assert!(
        row.connectors.iter().all(|item| !item.name.is_empty()),
        "接插件名称要带过来"
    );

    for id in ids {
        delete(PROJECT, &id).expect("清理线束");
    }
    remove_device(PROJECT, &device.id).expect("清理器件");
}

#[test]
fn device_doc_carries_symbol_and_pin_bindings() {
    let _guard = root();
    let device = save_device(
        PROJECT,
        DeviceRow {
            id: String::new(),
            tag: "K-BIND-1".to_string(),
            name: "带符号的继电器".to_string(),
            category: "继电器".to_string(),
            system_tag: "电源".to_string(),
            location: String::new(),
            coord: String::new(),
            functional: carre_core::harness::DeviceFunctional {
                kind: "relay".into(),
                box_id: String::new(),
                fuse_id: String::new(),
                ground_id: String::new(),
                ports: vec![
                    carre_core::harness::FunctionalPort {
                        id: "86".into(),
                        name: "线圈+".into(),
                        role: "coil+".into(),
                        slot: String::new(),
                    },
                    carre_core::harness::FunctionalPort {
                        id: "85".into(),
                        name: "线圈-".into(),
                        role: "coil-".into(),
                        slot: String::new(),
                    },
                    carre_core::harness::FunctionalPort {
                        id: "30".into(),
                        name: "公共".into(),
                        role: "common".into(),
                        slot: String::new(),
                    },
                    carre_core::harness::FunctionalPort {
                        id: "87".into(),
                        name: "常开".into(),
                        role: "no".into(),
                        slot: String::new(),
                    },
                ],
                links: vec![carre_core::harness::RelayLink {
                    id: "K1".into(),
                    coil_a: "86".into(),
                    coil_b: "85".into(),
                    common: "30".into(),
                    no: "87".into(),
                    nc: String::new(),
                }],
                positions: vec![],
            },
            symbol_id: "user-relay".to_string(),
            remark: String::new(),
        },
    )
    .expect("存器件");
    assert_eq!(
        device.symbol_id, "user-relay",
        "符号引用要随器件落盘并能读回"
    );

    let (harness_id, first, second) = wired_harness("T-DEV-BIND");
    let mut set = pins(PROJECT, &harness_id, &first).expect("读孔位");
    set.configs.get_mut("标准").expect("标准配置")[0].device_id = device.id.clone();
    set.configs.get_mut("标准").expect("标准配置")[0].device_port = "86".into();
    save_pins(PROJECT, &harness_id, set).expect("绑定端口");
    save_wires(
        PROJECT,
        &harness_id,
        vec![wire_row((&first, "1"), (&second, "2"))],
        Vec::new(),
    )
    .expect("存导线");

    let doc = device_doc(PROJECT).expect("读器件页");
    let row = doc
        .devices
        .iter()
        .find(|item| item.id == device.id)
        .expect("器件在列表里");
    assert_eq!(row.symbol_id, "user-relay");
    assert_eq!(row.bindings.len(), 1, "一个孔位绑定对应一行");
    let bind = &row.bindings[0];
    assert_eq!(bind.port, "86");
    assert_eq!(bind.connector_id, first);
    assert_eq!(bind.pin, "1");
    assert_eq!(bind.signal, "KL30");
    assert_eq!(bind.wire_no, "W0001");
    assert_eq!(bind.wire_color, "黑");
    assert_eq!(bind.wire_gauge, Some(150));
    assert!(
        bind.peer.contains("孔 2"),
        "对端要能看出另一头孔位：{}",
        bind.peer
    );

    let _ = remove_device(PROJECT, &device.id);
    let _ = delete(PROJECT, &harness_id);
}

/// 删线束是「挪进 .trash」，不是真删 —— AGENTS §0 第三条。
#[test]
fn delete_moves_directory_into_trash() {
    let _guard = root();
    let doc = new_harness("T-DEL-001");
    delete(PROJECT, &doc.id).expect("删线束");
    assert!(!list(PROJECT,).iter().any(|row| row.id == doc.id));
    assert!(
        !carre_core::harness::project_dir(PROJECT)
            .join(&doc.id)
            .exists(),
        "线束目录应该已经挪走"
    );
    let trash = carre_core::harness::project_dir(PROJECT).join(".trash");
    let kept = std::fs::read_dir(&trash)
        .map(|items| items.count())
        .unwrap_or(0);
    assert!(kept > 0, "回收目录里应该有一份");
}

// ───────────────────────────── 导线 ─────────────────────────────

/// 建一条有两根接插件的线束，每个孔都是「已用」——导线才有地方落。
pub(super) fn wired_harness(code: &str) -> (String, String, String) {
    let mut doc = new_harness(code);
    doc.connectors.push(connector_row("DJ7021-6.3-21", 2));
    doc.connectors.push(connector_row("DJ7021-6.3-21", 2));
    let saved = save(PROJECT, doc).expect("保存");
    let doc = load(PROJECT, &saved.id).expect("读回来");
    for connector in &doc.connectors {
        let mut set = pins(PROJECT, &doc.id, &connector.id).expect("读孔位");
        let table = set.configs.get_mut("标准").unwrap();
        for (index, pin) in table.iter_mut().enumerate() {
            pin.state = "已用".to_string();
            pin.signal = if index == 0 { "KL30" } else { "GND" }.to_string();
        }
        save_pins(PROJECT, &doc.id, set).expect("存孔位");
    }
    (
        doc.id.clone(),
        doc.connectors[0].id.clone(),
        doc.connectors[1].id.clone(),
    )
}

pub(super) fn wire_row(from: (&str, &str), to: (&str, &str)) -> WireRow {
    WireRow {
        id: String::new(),
        no: String::new(),
        from_connector: from.0.to_string(),
        from_pin: from.1.to_string(),
        from_node: String::new(),
        to_connector: to.0.to_string(),
        to_pin: to.1.to_string(),
        to_node: String::new(),
        wire: Some(150),
        color: "黑".to_string(),
        color2: String::new(),
        length_mm: None,
        length_src: String::new(),
        group: String::new(),
        segments: Vec::new(),
        remark: String::new(),
    }
}

/// 新行（id / 线号都空）边走边分配：一次加两根，第二根不能也叫 W0001。
#[test]
fn wires_assign_number_and_id_in_order() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-WIRE-001");
    let doc = save_wires(
        PROJECT,
        &id,
        vec![
            wire_row((&first, "1"), (&second, "2")),
            wire_row((&first, "2"), (&second, "1")),
        ],
        Vec::new(),
    )
    .expect("存导线");

    assert_eq!(doc.wires.len(), 2);
    assert_eq!(doc.wires[0].no, "W0001");
    assert_eq!(doc.wires[1].no, "W0002");
    assert_eq!(doc.wires[0].id, "w-0001");
    assert_eq!(doc.wires[1].id, "w-0002");
    assert_eq!(doc.stats.total, 2);
    assert_eq!(doc.stats.no_wire, 0);
    assert_eq!(doc.stats.dangling, 0);
}

/// 端点落在空置孔上必须拒 —— 图纸上会连到不存在的孔。
#[test]
fn save_wires_rejects_endpoint_not_on_used_pin() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-WIRE-002");
    let err = save_wires(
        PROJECT,
        &id,
        vec![wire_row((&first, "9"), (&second, "1"))],
        Vec::new(),
    )
    .unwrap_err();
    assert!(err.contains("不在已用孔上"), "{err}");

    // 没选终点也算错
    let err = save_wires(
        PROJECT,
        &id,
        vec![wire_row((&first, "1"), ("", ""))],
        Vec::new(),
    )
    .unwrap_err();
    assert!(err.contains("终点没选"), "{err}");
}

#[test]
fn save_wires_rejects_duplicate_number_and_missing_source() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-WIRE-003");

    let mut one = wire_row((&first, "1"), (&second, "1"));
    one.no = "W0007".to_string();
    let mut two = wire_row((&first, "2"), (&second, "2"));
    two.no = "W0007".to_string();
    let err = save_wires(PROJECT, &id, vec![one.clone(), two], Vec::new()).unwrap_err();
    assert!(err.contains("W0007 有 2 根"), "{err}");

    // 填了长度却没写来源：看着像可信数据，实际是拍的
    one.id = "w-0001".to_string();
    one.length_mm = Some(1200);
    let err = save_wires(PROJECT, &id, vec![one], Vec::new()).unwrap_err();
    assert!(err.contains("没写来源"), "{err}");
}

/// 恢复历史：第二次保存只留一根，恢复快照要回到两根（且恢复本身也留快照）。
#[test]
fn restore_wires_goes_back_to_snapshot() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-WIRE-004");
    let both = save_wires(
        PROJECT,
        &id,
        vec![
            wire_row((&first, "1"), (&second, "1")),
            wire_row((&first, "2"), (&second, "2")),
        ],
        Vec::new(),
    )
    .expect("存两根");
    assert_eq!(both.wires.len(), 2);

    let one = save_wires(PROJECT, &id, vec![both.wires[0].clone()], Vec::new()).expect("存一根");
    assert_eq!(one.wires.len(), 1);
    assert_eq!(one.history.len(), 1, "第二次保存前留了一份快照");
    assert_eq!(one.history[0].rows, 2);

    let back = restore_wires(PROJECT, &id, &one.history[0].stamp).expect("恢复");
    assert_eq!(back.wires.len(), 2);
    assert_eq!(back.wires[0].no, "W0001");
    // 恢复前的那一版（1 根）也进了历史，恢复错了还能再回去
    assert!(back.history.len() >= 2);

    // 时间戳不存在要报错，不能悄悄清空
    assert!(restore_wires(PROJECT, &id, "20000101-000000-000").is_err());
}

// ───────────────────────────── 物料 BOM ─────────────────────────────

/// 一套够用的接插件库：防水护套 + 覆盖 1.5 mm² 的端子 / 防水栓 + 盲堵。
///
/// BOM 要用的 `ConnectorLibrary` 是**传进去**的（不走 AppState），所以这里直接造一份，
/// 不碰 `carre/data/connector_library.json` —— 用例不该改用户的库。
fn test_library() -> ConnectorLibrary {
    use carre_core::connector_library::{
        ConnectorPart, PartFields, PartKind,
    };

    let mut connector_library = ConnectorLibrary::empty();

    let make = |code: &str, kind: PartKind, cavities, wire_lo, wire_hi, sealing: &str| {
        ConnectorPart::from_fields(PartFields {
            code: code.to_string(),
            name: String::new(),
            kind,
            group: "DG".to_string(),
            series: "6.3".to_string(),
            cavities,
            gender: String::new(),
            wire_lo,
            wire_hi,
            rated_current_ma: None,
            sealing: sealing.to_string(),
            fits: Vec::new(),
            remark: String::new(),
        })
    };
    connector_library.upsert(make("DJ7021-6.3-21", PartKind::Sheath, Some(2), None, None, "IP67"));
    connector_library.upsert(make("DJ621-6.3B", PartKind::Terminal, None, Some(100), Some(150), ""));
    connector_library.upsert(make("SEAL-L", PartKind::Seal, None, Some(100), Some(150), ""));
    connector_library.upsert(make("PLUG-6.3", PartKind::Plug, None, None, None, ""));

    connector_library
}

fn count_kind(rows: &[MaterialRow], kind: &str) -> u32 {
    rows.iter()
        .filter(|item| item.kind == kind)
        .map(|item| item.qty)
        .sum()
}

/// 两个 2 孔接插件、每孔都「已用」→ 2 护套 + 4 端子 + 4 防水栓，盲堵 0。
#[test]
fn bom_expands_from_pins() {
    let _guard = root();
    let (id, _, _) = wired_harness("T-BOM-001");
    let doc = bom(PROJECT, &id, &test_library()).expect("算 BOM");

    assert_eq!(count_kind(&doc.materials, "护套"), 2);
    assert_eq!(count_kind(&doc.materials, "端子"), 4);
    assert_eq!(count_kind(&doc.materials, "防水栓"), 4);
    assert_eq!(count_kind(&doc.materials, "盲堵"), 0);
    assert!(doc.gaps.is_empty(), "{:?}", doc.gaps);
}

/// 加了导线之后 BOM 里要出现导线行，长度合计跟着走。
#[test]
fn bom_counts_wires_by_gauge() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-BOM-002");
    let mut row = wire_row((&first, "1"), (&second, "2"));
    row.length_mm = Some(1500);
    row.length_src = "实测".to_string();
    save_wires(PROJECT, &id, vec![row], Vec::new()).expect("存导线");

    let doc = bom(PROJECT, &id, &test_library()).expect("算 BOM");
    let wires: Vec<&MaterialRow> = doc
        .materials
        .iter()
        .filter(|item| item.kind == "导线")
        .collect();
    assert_eq!(wires.len(), 1);
    assert_eq!(wires[0].qty, 1);
    assert_eq!(wires[0].length_mm, 1500);
    assert_eq!(doc.wire_count, 1);
    assert_eq!(doc.wire_length_mm, 1500);
}

/// 没建孔位表时只算得出护套，而且必须明说 —— 少了四种端子的清单不能当全的用。
#[test]
fn bom_reports_missing_pin_tables() {
    let _guard = root();
    let mut doc = new_harness("T-BOM-003");
    doc.connectors.push(connector_row("DJ7021-6.3-21", 2));
    let saved = save(PROJECT, doc).expect("保存");

    let out = bom(PROJECT, &saved.id, &test_library()).expect("算 BOM");
    assert_eq!(out.materials.len(), 1, "{:?}", out.materials);
    assert!(
        out.gaps.iter().any(|gap| gap.contains("还没建孔位表")),
        "{:?}",
        out.gaps
    );
}

/// 型号不在接插件库里：物料全算不出来，但要说清是哪一条、哪个件号。
#[test]
fn bom_reports_unknown_model() {
    let _guard = root();
    let mut doc = new_harness("T-BOM-004");
    doc.connectors.push(connector_row("DJ0000-9.9-99", 2));
    let saved = save(PROJECT, doc).expect("保存");

    let out = bom(PROJECT, &saved.id, &test_library()).expect("算 BOM");
    assert!(out.materials.is_empty());
    assert!(
        out.gaps.iter().any(|gap| gap.contains("接插件库里没有")),
        "{:?}",
        out.gaps
    );
}

/// 导出的 CSV 要能直接进 Excel / WPS：带 BOM、表头固定、含件号。
#[test]
fn bom_csv_is_exportable() {
    let _guard = root();
    let (id, _, _) = wired_harness("T-BOM-005");
    let csv = bom_csv(PROJECT, &id, &test_library()).expect("导出");

    assert!(csv.starts_with('\u{feff}'), "缺 UTF-8 BOM，Excel 会乱码");
    assert!(csv.contains("类别,件号,名称,数量,单位,长度合计(mm)"));
    assert!(csv.contains("DJ7021-6.3-21"));
}

// ───────────────────────────── 走向树 ─────────────────────────────

fn node_row(kind: &str, connector: &str) -> NodeRow {
    NodeRow {
        id: String::new(),
        kind: kind.to_string(),
        connector: connector.to_string(),
        name: String::new(),
        remark: String::new(),
        coord: String::new(),
    }
}

fn segment_row(from: &str, to: &str) -> SegmentRow {
    SegmentRow {
        id: String::new(),
        from: from.to_string(),
        to: to.to_string(),
        length_mm: None,
        length_src: String::new(),
        wrap: String::new(),
        dir: String::new(),
    }
}

/// 新节点 / 新分支段边走边分配：`n-0001` 与 `s-0001`，写进 meta 能原样读回来。
#[test]
fn tree_assigns_ids_and_round_trips() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-TREE-001");
    let saved = save_tree(
        PROJECT,
        &id,
        vec![
            node_row("接插件", &first),
            node_row("分支点", ""),
            node_row("接插件", &second),
        ],
        vec![
            segment_row("n-0001", "n-0002"),
            segment_row("n-0002", "n-0003"),
        ],
    )
    .expect("存走向");

    assert_eq!(saved.nodes.len(), 3);
    assert_eq!(saved.nodes[0].id, "n-0001");
    assert_eq!(saved.segments[0].id, "s-0001");
    assert!(saved.problems.is_empty(), "{:?}", saved.problems);

    let loaded = tree(PROJECT, &id).expect("读回来");
    assert_eq!(loaded.nodes.len(), 3);
    assert_eq!(loaded.segments.len(), 2);
    assert_eq!(loaded.nodes[1].kind, "分支点");
}

/// 分支段的方向要能存住：它是「这一支往哪边走」，不是坐标（§27）。
///
/// 顺手钉住两件事：**老数据没有「方向」这一栏也读得回来**（读成空 = 自动），
/// 否则升级一次，所有人打开旧线束都会报「meta.json 坏了」。
#[test]
fn tree_keeps_segment_dir() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-TREE-006");
    let mut up = segment_row("n-0001", "n-0002");
    up.dir = "上".to_string();
    let mut blank = segment_row("n-0002", "n-0003");
    blank.dir = String::new();

    save_tree(
        PROJECT,
        &id,
        vec![
            node_row("接插件", &first),
            node_row("分支点", ""),
            node_row("接插件", &second),
        ],
        vec![up, blank],
    )
    .expect("存走向");

    let loaded = tree(PROJECT, &id).expect("读回来");
    assert_eq!(loaded.segments[0].dir, "上");
    assert_eq!(loaded.segments[1].dir, "");

    // 老数据：旧目录 meta.json 里没有「方向」栏，也应当读成空而不是报错
    let dir = carre_core::harness::harness_root().join("legacy-meta-check");
    std::fs::create_dir_all(&dir).expect("建旧数据目录");
    let legacy = serde_json::json!({
        "id": id,
        "线束号": "T-TREE-006",
        "接插件": [],
        "节点": [
            {"id": "n-0001", "类型": "接插件"},
            {"id": "n-0002", "类型": "分支点"},
            {"id": "n-0003", "类型": "接插件"}
        ],
        "分支段": [
            {"id": "s-0001", "起点": "n-0001", "终点": "n-0002"},
            {"id": "s-0002", "起点": "n-0002", "终点": "n-0003"}
        ]
    });
    std::fs::write(
        dir.join("meta.json"),
        serde_json::to_string_pretty(&legacy).expect("写旧 meta"),
    )
    .expect("写 meta.json");
    let loaded_legacy =
        carre_core::harness::Harness::load_at(&dir, &id).expect("老数据也要读得回来");
    assert_eq!(loaded_legacy.segments[0].dir, "");
    assert_eq!(loaded_legacy.segments.len(), 2);
}

/// 环必须挡在保存前：布局递归遇到环会直接崩。
#[test]
fn save_tree_rejects_cycle_and_two_parents() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-TREE-002");
    let nodes = vec![
        node_row("接插件", &first),
        node_row("分支点", ""),
        node_row("接插件", &second),
    ];

    let err = save_tree(
        PROJECT,
        &id,
        nodes.clone(),
        vec![
            segment_row("n-0001", "n-0002"),
            segment_row("n-0002", "n-0001"),
        ],
    )
    .unwrap_err();
    assert!(err.contains("有环"), "{err}");

    let err = save_tree(
        PROJECT,
        &id,
        nodes,
        vec![
            segment_row("n-0001", "n-0002"),
            segment_row("n-0001", "n-0003"),
            segment_row("n-0002", "n-0003"),
        ],
    )
    .unwrap_err();
    assert!(err.contains("2 个上级") || err.contains("有环"), "{err}");
}

/// 接插件类节点指向已删的接插件：不许落盘（图上会画一个空盒子）。
#[test]
fn save_tree_rejects_connector_node_pointing_nowhere() {
    let _guard = root();
    let (id, first, _) = wired_harness("T-TREE-003");
    let err = save_tree(
        PROJECT,
        &id,
        vec![node_row("接插件", &first), node_row("接插件", "c-9999")],
        vec![segment_row("n-0001", "n-0002")],
    )
    .unwrap_err();
    assert!(err.contains("不在线束里"), "{err}");
}

/// 还没录走向时空态：不报错，也不许写一份空的把原来的抹了。
#[test]
fn empty_tree_reads_back_clean() {
    let _guard = root();
    let (id, _, _) = wired_harness("T-TREE-004");
    let doc = tree(PROJECT, &id).expect("读空走向");
    assert!(doc.nodes.is_empty());
    assert!(doc.segments.is_empty());
    assert!(doc.problems.is_empty());
}

/// 前端加节点时只会给占位 id（`new-1`）：保存后必须换成正式 id，
/// **而且边要跟着换** —— 不然新节点一存就成孤儿，图上直接少一个盒子。
#[test]
fn save_tree_renames_placeholder_ids_and_keeps_edges() {
    let _guard = root();
    let mut doc = new_harness("T-TREE-005");
    doc.connectors.push(connector_row("DJ7021-6.3-21", 2));
    let saved = save(PROJECT, doc).expect("保存单接插件线束");
    let doc = load(PROJECT, &saved.id).expect("读回来");
    let id = doc.id.clone();
    let first = doc.connectors[0].id.clone();
    let mut plain = node_row("分支点", "");
    plain.id = "new-1".to_string();
    let mut second = node_row("分支点", "");
    second.id = "new-2".to_string();

    let saved = save_tree(
        PROJECT,
        &id,
        vec![node_row("接插件", &first), plain, second],
        vec![
            segment_row("n-0001", "new-1"),
            segment_row("new-1", "new-2"),
        ],
    )
    .expect("存走向");

    let ids: Vec<&str> = saved.nodes.iter().map(|node| node.id.as_str()).collect();
    assert_eq!(ids, vec!["n-0001", "n-0002", "n-0003"]);
    assert!(
        saved
            .segments
            .iter()
            .all(|segment| !segment.from.starts_with("new-") && !segment.to.starts_with("new-")),
        "占位 id 不许落盘"
    );
    assert_eq!(saved.segments[0].to, "n-0002");
    assert_eq!(saved.segments[1].from, "n-0002");
    assert!(saved.problems.is_empty(), "{:?}", saved.problems);
}

// ─────────────────────── 配对 / 全路径（跨线束） ───────────────────────

/// 建一条「两个接插件 + 一根线」的线束，返回 (线束 id, 两个接插件 id)。
fn mated_pair(code: &str) -> (String, String, String) {
    let (id, first, second) = wired_harness(code);
    let mut doc = load(PROJECT, &id).expect("读回来");
    save_wires(
        PROJECT,
        &id,
        vec![wire_row((&first, "1"), (&second, "1"))],
        Vec::new(),
    )
    .expect("存导线");
    // 角色一公一母：配对校验会盯「公配公」（真插不上）
    doc.connectors[0].role = "插头".to_string();
    doc.connectors[1].role = "插座".to_string();
    save(PROJECT, doc).expect("存角色");
    (id, first, second)
}

#[test]
fn catalog_sees_connectors_of_every_harness() {
    let _guard = root();
    let (_, first_a, _) = mated_pair("T-MATE-001");
    let (_, first_b, _) = mated_pair("T-MATE-002");

    let rows = catalog(PROJECT).expect("取索引");
    assert!(
        rows.iter().any(|row| row.id == first_a),
        "另一条线束的接插件也要在里面"
    );
    assert!(rows.iter().any(|row| row.id == first_b));
    let codes: Vec<&str> = rows
        .iter()
        .filter(|row| row.harness_code.starts_with("T-MATE-00"))
        .map(|row| row.code.as_str())
        .collect();
    assert!(codes.iter().any(|code| code.ends_with("01")), "{codes:?}");
}

#[test]
fn connections_reports_one_way_pairing() {
    let _guard = root();
    let (id_a, _, second_a) = mated_pair("T-MATE-003");
    let (id_b, first_b, _) = mated_pair("T-MATE-004");

    // 只填一头：A 的第二个接插件配 B 的第一个
    let mut doc_a = load(PROJECT, &id_a).expect("读 A");
    doc_a.connectors[1].mate = format!("{id_b}/{first_b}");
    save(PROJECT, doc_a).expect("存 A");

    let doc = connections(PROJECT, &id_a).expect("取连接页");
    assert!(
        doc.problems.iter().any(|item| item.contains("只填了一头")),
        "{:?}",
        doc.problems
    );
    let row = doc
        .mates
        .iter()
        .find(|item| item.id == second_a)
        .expect("配对行");
    assert_eq!(row.state, "单向");
    assert!(row.key.starts_with(&format!("{id_a}/")), "{}", row.key);

    // 器件的视角：这些接插件都没挂器件，应该都在 orphans 里
    assert!(doc.orphans.iter().any(|item| item.id == second_a));

    // B 那边补上之后变成互相配对
    let mut doc_b = load(PROJECT, &id_b).expect("读 B");
    doc_b.connectors[0].mate = format!("{id_a}/{second_a}");
    save(PROJECT, doc_b).expect("存 B");
    let doc = connections(PROJECT, &id_a).expect("再取连接页");
    let row = doc
        .mates
        .iter()
        .find(|item| item.id == second_a)
        .expect("配对行");
    assert_eq!(row.state, "已配对");
    assert!(
        row.mate_harness.starts_with("T-MATE-004"),
        "{}",
        row.mate_harness
    );
}

#[test]
fn trace_walks_across_two_harnesses() {
    let _guard = root();
    let (id_a, first_a, second_a) = mated_pair("T-MATE-005");
    let (id_b, first_b, _second_b) = mated_pair("T-MATE-006");

    let mut doc_a = load(PROJECT, &id_a).expect("读 A");
    doc_a.connectors[1].mate = format!("{id_b}/{first_b}");
    save(PROJECT, doc_a).expect("存 A");
    let mut doc_b = load(PROJECT, &id_b).expect("读 B");
    doc_b.connectors[0].mate = format!("{id_a}/{second_a}");
    save(PROJECT, doc_b).expect("存 B");

    let trace = trace(PROJECT, &id_a, &first_a, "1").expect("追路径");
    let path: Vec<String> = trace
        .hops
        .iter()
        .map(|hop| format!("{}/{}", hop.connector, hop.pin))
        .collect();
    assert_eq!(path.len(), 4, "{path:?} / {:?}", trace.notes);
    assert!(trace.hops[2].via_mate, "跨线束那一站不是导线带过来的");
    assert!(
        trace.notes.iter().any(|item| item.contains("没填配对件")),
        "{:?}",
        trace.notes
    );
}

#[test]
fn trace_on_unknown_terminal_says_why() {
    let _guard = root();
    let (id_a, first_a, _) = mated_pair("T-MATE-007");
    let trace = trace(PROJECT, &id_a, &first_a, "9").expect("追路径");
    assert!(trace.hops.is_empty());
    assert!(
        trace
            .notes
            .iter()
            .any(|item| item.contains("还没有 9 号孔")),
        "{:?}",
        trace.notes
    );
}

// ───────────────────────────── 反向索引（图页） ─────────────────────────────

#[test]
fn save_rejects_unreadable_sheet() {
    let _guard = root();
    let mut doc = new_harness("T-SHEET-BAD");
    let mut row = connector_row("DJ7021-6.3-21", 2);
    // `/2` = 「第 2 页，但没说是哪张图」：这种不挡，反查就永远搜不到它
    row.sheets.push("/2".to_string());
    doc.connectors.push(row);
    let err = save(PROJECT, doc).unwrap_err();
    assert!(err.contains("看不懂"), "{err}");
}

#[test]
fn index_carries_sheets_and_wire_inherits_them() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-INDEX-001");
    let mut doc = load(PROJECT, &id).expect("读回来");
    doc.connectors[0].sheets = vec!["T-INDEX-00/1".to_string()];
    doc.connectors[1].sheets = vec!["T-INDEX-00/2".to_string()];
    save(PROJECT, doc).expect("存线束");
    save_wires(
        PROJECT,
        &id,
        vec![wire_row((&first, "1"), (&second, "2"))],
        Vec::new(),
    )
    .expect("存导线");

    let doc = index(PROJECT).expect("建索引");

    let connector = doc
        .entries
        .iter()
        .find(|item| item.kind == "接插件" && item.harness_id == id && item.connector == first)
        .expect("应有接插件条目");
    assert_eq!(connector.sheets, vec!["T-INDEX-00 第 1 页"]);

    // 导线不自己填图页：两端接插件的并集
    let wire = doc
        .entries
        .iter()
        .find(|item| item.kind == "导线" && item.harness_id == id)
        .expect("应有导线条目");
    assert_eq!(
        wire.sheets,
        vec!["T-INDEX-00 第 1 页", "T-INDEX-00 第 2 页"],
        "两端都在这张图的两页上"
    );

    // 图上画了谁的什么：两个接插件、一根线（同一张图的两页只算一根）
    let sheet = doc
        .sheets
        .iter()
        .find(|item| item.code == "T-INDEX-00")
        .expect("应有这张图");
    assert_eq!(sheet.connectors, 2);
    assert_eq!(sheet.wires, 1);
}

// ───────────────────────────── 整束版本历史 ─────────────────────────────

/// 历史对比的基准必须是「选中的历史版本」：拿现在的数据去和它对，
/// 当前多出来的算「新增」，当前没有而历史里有的算「删减」。
#[test]
fn compare_uses_history_as_base_and_lists_current_changes() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-CMP-001");
    let one = save_wires(
        PROJECT,
        &id,
        vec![wire_row((&first, "1"), (&second, "2"))],
        Vec::new(),
    )
    .expect("存第一根");
    // 再存第二根线：保存前会把「只有第一根」的状态留成快照
    save_wires(
        PROJECT,
        &id,
        vec![
            one.wires[0].clone(),
            wire_row((&second, "2"), (&first, "2")),
        ],
        Vec::new(),
    )
    .expect("存第二根");
    let base = history(PROJECT, &id).expect("历史").entries[0]
        .stamp
        .clone();
    let diff = compare(PROJECT, &id, &base, "").expect("历史 → 当前");
    let wires = diff
        .sections
        .iter()
        .find(|section| section.key == "wires")
        .expect("导线区块");
    assert_eq!(
        (wires.added, wires.removed, wires.changed),
        (1, 0, 0),
        "当前多出来的线应记为新增"
    );
    assert!(
        wires.rows.iter().any(|row| row.change == "added"),
        "新增行的 change 应是 added"
    );

    // 再删回一根：保存前快照里是两根，当前一根 → 删减 1
    save_wires(PROJECT, &id, vec![one.wires[0].clone()], Vec::new()).expect("删回一根");
    let base = history(PROJECT, &id).expect("历史").entries[0]
        .stamp
        .clone();
    let diff = compare(PROJECT, &id, &base, "").expect("历史 → 当前");
    let wires = diff
        .sections
        .iter()
        .find(|section| section.key == "wires")
        .expect("导线区块");
    assert_eq!(
        (wires.added, wires.removed),
        (0, 1),
        "当前少掉的线应记为删减"
    );
    assert!(
        wires.rows.iter().any(|row| row.change == "removed"),
        "删减行的 change 应是 removed"
    );
}

#[test]
fn functional_definition_is_validated_and_saved() {
    let _guard = root();
    let mut row = DeviceRow {
        id: String::new(),
        tag: "K-FUNC-1".to_string(),
        name: "主继电器".to_string(),
        category: "继电器".to_string(),
        system_tag: "电源".to_string(),
        location: String::new(),
        coord: String::new(),
        functional: Default::default(),
        symbol_id: String::new(),
        remark: String::new(),
    };
    row.functional = carre_core::harness::DeviceFunctional {
        kind: "relay".into(),
        box_id: String::new(),
        fuse_id: String::new(),
        ground_id: String::new(),
        ports: vec![
            carre_core::harness::FunctionalPort {
                id: "86".into(),
                name: "线圈+".into(),
                role: "coil+".into(),
                        slot: String::new(),
            },
            carre_core::harness::FunctionalPort {
                id: "85".into(),
                name: "线圈-".into(),
                role: "coil-".into(),
                        slot: String::new(),
            },
            carre_core::harness::FunctionalPort {
                id: "30".into(),
                name: "公共".into(),
                role: "common".into(),
                        slot: String::new(),
            },
            carre_core::harness::FunctionalPort {
                id: "87".into(),
                name: "常开".into(),
                role: "no".into(),
                        slot: String::new(),
            },
        ],
        links: vec![carre_core::harness::RelayLink {
            id: "K1".into(),
            coil_a: "86".into(),
            coil_b: "85".into(),
            common: "30".into(),
            no: "87".into(),
            nc: String::new(),
        }],
        positions: vec![],
    };
    let saved = save_device(PROJECT, row.clone()).expect("合法继电器应能保存");
    assert_eq!(saved.functional.links.len(), 1);
    let reloaded = devices(PROJECT);
    let got = reloaded
        .iter()
        .find(|item| item.id == saved.id)
        .expect("读回器件");
    assert_eq!(got.functional.links[0].no, "87");

    let mut bad = row;
    bad.tag = "K-FUNC-2".to_string();
    bad.functional.links[0].no = "88".into();
    let err = save_device(PROJECT, bad).unwrap_err();
    assert!(err.contains("88"), "{err}");
    let _ = remove_device(PROJECT, &saved.id);
}

#[test]
fn pin_binding_rejects_unknown_port_on_save() {
    let _guard = root();
    let device = save_device(
        PROJECT,
        DeviceRow {
            id: String::new(),
            tag: "K-FUNC-3".to_string(),
            name: "继电器".to_string(),
            category: "继电器".to_string(),
            system_tag: "电源".to_string(),
            location: String::new(),
            coord: String::new(),
            functional: carre_core::harness::DeviceFunctional {
                kind: "relay".into(),
                box_id: String::new(),
                fuse_id: String::new(),
                ground_id: String::new(),
                ports: vec![
                    carre_core::harness::FunctionalPort {
                        id: "86".into(),
                        name: "线圈+".into(),
                        role: "coil+".into(),
                        slot: String::new(),
                    },
                    carre_core::harness::FunctionalPort {
                        id: "85".into(),
                        name: "线圈-".into(),
                        role: "coil-".into(),
                        slot: String::new(),
                    },
                    carre_core::harness::FunctionalPort {
                        id: "30".into(),
                        name: "公共".into(),
                        role: "common".into(),
                        slot: String::new(),
                    },
                    carre_core::harness::FunctionalPort {
                        id: "87".into(),
                        name: "常开".into(),
                        role: "no".into(),
                        slot: String::new(),
                    },
                ],
                links: vec![carre_core::harness::RelayLink {
                    id: "K1".into(),
                    coil_a: "86".into(),
                    coil_b: "85".into(),
                    common: "30".into(),
                    no: "87".into(),
                    nc: String::new(),
                }],
                positions: vec![],
            },
            symbol_id: String::new(),
            remark: String::new(),
        },
    )
    .expect("存器件");
    let (harness_id, connector, _other) = wired_harness("T-FUNC-002");
    let mut set = pins(PROJECT, &harness_id, &connector).expect("读孔位");
    set.configs.get_mut("标准").expect("标准配置")[0].device_id = device.id.clone();
    set.configs.get_mut("标准").expect("标准配置")[0].device_port = "99".into();
    let err = save_pins(PROJECT, &harness_id, set.clone()).unwrap_err();
    assert!(err.contains("99"), "{err}");

    set.configs.get_mut("标准").expect("标准配置")[0].device_port = "86".into();
    let saved = save_pins(PROJECT, &harness_id, set).expect("合法端口应能保存");
    assert_eq!(saved.configs["标准"][0].device_port, "86");
    let _ = remove_device(PROJECT, &device.id);
}

#[test]
fn pins_inherit_connector_device_until_port_is_bound() {
    let _guard = root();
    let device = save_device(
        PROJECT,
        DeviceRow {
            id: String::new(),
            tag: "K-INHERIT-1".to_string(),
            name: "继承器件继电器".to_string(),
            category: "继电器".to_string(),
            system_tag: "电源".to_string(),
            location: String::new(),
            coord: String::new(),
            functional: carre_core::harness::DeviceFunctional {
                kind: "relay".into(),
                box_id: String::new(),
                fuse_id: String::new(),
                ground_id: String::new(),
                ports: vec![
                    carre_core::harness::FunctionalPort {
                        id: "86".into(),
                        name: "线圈+".into(),
                        role: "coil+".into(),
                        slot: String::new(),
                    },
                    carre_core::harness::FunctionalPort {
                        id: "85".into(),
                        name: "线圈-".into(),
                        role: "coil-".into(),
                        slot: String::new(),
                    },
                    carre_core::harness::FunctionalPort {
                        id: "30".into(),
                        name: "公共".into(),
                        role: "common".into(),
                        slot: String::new(),
                    },
                    carre_core::harness::FunctionalPort {
                        id: "87".into(),
                        name: "常开".into(),
                        role: "no".into(),
                        slot: String::new(),
                    },
                ],
                links: vec![carre_core::harness::RelayLink {
                    id: "K1".into(),
                    coil_a: "86".into(),
                    coil_b: "85".into(),
                    common: "30".into(),
                    no: "87".into(),
                    nc: String::new(),
                }],
                positions: vec![],
            },
            symbol_id: String::new(),
            remark: String::new(),
        },
    )
    .expect("存器件");

    let mut doc = new_harness("T-INHERIT-001");
    let mut connector = connector_row("DJ7021-6.3-21", 2);
    connector.device_id = device.id.clone();
    doc.connectors.push(connector);
    let saved_harness = save(PROJECT, doc).expect("保存线束");
    let loaded = load(PROJECT, &saved_harness.id).expect("读回线束");
    let connector_id = loaded.connectors[0].id.clone();

    // 读孔位时：接插件挂了器件，孔位默认填上这台器件，端口仍为空
    let set = pins(PROJECT, &loaded.id, &connector_id).expect("读孔位");
    let rows = set.configs.get("标准").expect("标准配置");
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter().all(|pin| pin.device_id == device.id),
        "{rows:?}"
    );
    assert!(
        rows.iter().all(|pin| pin.device_port.is_empty()),
        "{rows:?}"
    );

    // 还没选端口就保存：继承值不落盘，也不挡保存；返回视图仍显示器件
    let saved = save_pins(PROJECT, &loaded.id, set).expect("未选端口应允许保存");
    assert_eq!(
        saved.configs["标准"][0].device_id, device.id,
        "返回给界面的行仍要带继承器件"
    );
    let stored = load(PROJECT, &loaded.id).expect("重读线束");
    let stored_rows = stored
        .pins
        .iter()
        .find(|item| item.connector == connector_id)
        .and_then(|item| item.configs.get("标准"))
        .expect("落盘孔位");
    assert!(
        stored_rows.iter().all(|pin| pin.device_id.is_empty()),
        "未绑定端口前不该把继承器件写进孔位文件"
    );

    // 选了端口再保存：器件 + 端口一起落盘
    let mut bound = pins(PROJECT, &loaded.id, &connector_id).expect("重读孔位");
    bound.configs.get_mut("标准").expect("标准配置")[0].device_port = "86".into();
    save_pins(PROJECT, &loaded.id, bound).expect("绑定端口");
    let after = load(PROJECT, &loaded.id).expect("再读线束");
    let saved_pin = &after
        .pins
        .iter()
        .find(|item| item.connector == connector_id)
        .and_then(|item| item.configs.get("标准"))
        .expect("落盘孔位")[0];
    assert_eq!(saved_pin.device_id, device.id);
    assert_eq!(saved_pin.device_port, "86");

    let _ = delete(PROJECT, &loaded.id);
    let _ = remove_device(PROJECT, &device.id);
}

#[path = "harness_impact_tests.rs"]
mod impact;

#[path = "harness_group_tests.rs"]
mod group;

#[path = "harness_power_tests.rs"]
mod power;

#[path = "harness_schematic_tests.rs"]
mod schematic;

#[path = "harness_junction_tests.rs"]
mod junction;

#[path = "harness_seed_tests.rs"]
mod seed;
