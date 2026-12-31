use super::*;

use std::collections::BTreeMap;

/// 临时目录，用完删掉。测试之间不共用（并行跑）。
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
        let path = std::env::temp_dir().join(format!("carre-harness-{stamp}"));
        std::fs::create_dir_all(&path).expect("建临时目录");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn pin(no: &str, state: PinState, signal: &str) -> Pin {
    Pin {
        no: no.to_string(),
        state: state.as_str().to_string(),
        signal: signal.to_string(),
        ..Pin::default()
    }
}

// ───────────────────────────── 孔号 ─────────────────────────────

#[test]
fn pin_numbers_follow_cavity_count() {
    assert_eq!(pin_numbers(1), vec!["1".to_string()]);
    assert_eq!(
        pin_numbers(3),
        vec!["1".to_string(), "2".to_string(), "3".to_string()]
    );
}

/// 0 孔是空表，不是 `["1"]` —— 护套没填孔数时不能凭空造一个孔出来。
#[test]
fn pin_numbers_of_zero_is_empty() {
    assert!(pin_numbers(0).is_empty());
}

/// 孔号是接插件内的唯一键，重复会让孔位表串行。
#[test]
fn pin_numbers_are_unique_and_ordered() {
    let numbers = pin_numbers(35);
    assert_eq!(numbers.len(), 35);
    let unique: std::collections::BTreeSet<&String> = numbers.iter().collect();
    assert_eq!(unique.len(), 35);
    assert_eq!(numbers.first().map(String::as_str), Some("1"));
    assert_eq!(numbers.last().map(String::as_str), Some("35"));
}

// ───────────────────────────── id 与编号 ─────────────────────────────

#[test]
fn next_id_counts_from_max_not_length() {
    // 删掉 c-0002 之后还剩 c-0001 / c-0003：下一条必须是 c-0004，不能撞 c-0003
    let existing = vec!["c-0001", "c-0003"];
    assert_eq!(next_id(existing.into_iter(), "c-"), "c-0004");
}

#[test]
fn next_id_starts_at_one_and_ignores_foreign_ids() {
    assert_eq!(next_id(std::iter::empty(), "h-"), "h-0001");
    assert_eq!(next_id(["x-0009", "h-0002"].into_iter(), "h-"), "h-0003");
}

#[test]
fn connector_code_uses_harness_code_and_two_digit_sequence() {
    let existing = vec![
        Connector {
            code: "EN03".to_string(),
            ..Connector::default()
        },
        Connector {
            code: "EN35".to_string(),
            ..Connector::default()
        },
    ];
    assert_eq!(connector_code("EN", &existing), "EN36");
    // 旧格式 `.C03` 也要认，免得改造前建的接插件跟新编号撞号
    let legacy = vec![Connector {
        code: "HX-0101.C03".to_string(),
        ..Connector::default()
    }];
    assert_eq!(connector_code("EN", &legacy), "EN04");
    assert_eq!(connector_code("EN", &[]), "EN01");
    // 线束号没填也给一个能看的编号，不产出单独的数字
    assert_eq!(connector_code("", &[]), "HX01");
    // 线束代号本身以数字结尾（HX-0101）时，序号不能把线束号尾部数字也算进去
    let numeric_tail = vec![Connector {
        code: "HX-010101".to_string(),
        ..Connector::default()
    }];
    assert_eq!(connector_code("HX-0101", &numeric_tail), "HX-010102");
    let numeric_legacy = vec![Connector {
        code: "HX-0101.C03".to_string(),
        ..Connector::default()
    }];
    assert_eq!(connector_code("HX-0101", &numeric_legacy), "HX-010104");
}

// ───────────────────────────── 三态 ─────────────────────────────

#[test]
fn three_states_are_not_collapsed_into_two() {
    assert_eq!(PinState::parse("已用"), PinState::Used);
    assert_eq!(PinState::parse("空置"), PinState::Blank);
    assert_eq!(PinState::parse("预留"), PinState::Reserved);
    // 认不出的一律按「空置」，绝不按「已用」—— 空置至少要装盲堵，不会漏装
    assert_eq!(PinState::parse("随便写的"), PinState::Blank);
    assert_eq!(PinState::parse(""), PinState::Blank);
}

/// 盲堵只算「空置」。预留孔不装盲堵，混起来 BOM 就会多算。
#[test]
fn only_blank_pins_need_blind_plugs() {
    assert!(PinState::Blank.needs_blind_plug());
    assert!(!PinState::Reserved.needs_blind_plug());
    assert!(!PinState::Used.needs_blind_plug());
}

#[test]
fn used_pin_without_signal_is_incomplete() {
    assert!(!pin("1", PinState::Used, "").is_complete());
    assert!(pin("1", PinState::Used, "KL30").is_complete());
    // 空置 / 预留不要求信号名
    assert!(pin("1", PinState::Blank, "").is_complete());
    assert!(pin("1", PinState::Reserved, "").is_complete());
}

// ───────────────────────────── 孔位表 ─────────────────────────────

/// 改孔数时：同号孔上已填的东西要留着，多出来的裁掉，少了的补空行。
#[test]
fn ensure_pins_keeps_what_was_filled() {
    let mut set = PinSet {
        connector: "c-0001".to_string(),
        configs: BTreeMap::new(),
    };
    set.ensure_pins(PinSet::DEFAULT_CONFIG, 3);
    assert_eq!(set.pins(PinSet::DEFAULT_CONFIG).len(), 3);
    assert!(set
        .pins(PinSet::DEFAULT_CONFIG)
        .iter()
        .all(|item| item.state == "空置"));

    // 给 2 号孔填上功能，再把孔数按 2 重铺：2 号还在，3 号没了
    let table = set.configs.get_mut(PinSet::DEFAULT_CONFIG).unwrap();
    table[1] = pin("2", PinState::Used, "GND");
    set.ensure_pins(PinSet::DEFAULT_CONFIG, 2);
    let pins = set.pins(PinSet::DEFAULT_CONFIG);
    assert_eq!(pins.len(), 2);
    assert_eq!(pins[1].signal, "GND");
    assert_eq!(pins[1].state, "已用");
}

/// 缩孔安全检查：空置 / 预留孔可以裁；填过内容或还有导线引用的孔必须报出来。
#[test]
fn pin_trim_blocks_used_or_wired_pins_only() {
    let connector = Connector {
        id: "c-0001".to_string(),
        code: "EN01".to_string(),
        ..Connector::default()
    };

    // 2 号孔是预留、没有其他内容：裁掉没问题
    let pins = vec![
        pin("1", PinState::Used, "KL30"),
        pin("2", PinState::Reserved, ""),
    ];
    assert!(pin_trim_problems(&connector, &pins, &[], 1).is_empty());

    // 2 号孔填了信号：拒绝并点名
    let pins = vec![
        pin("1", PinState::Used, "KL30"),
        pin("2", PinState::Used, "GND"),
    ];
    let problems = pin_trim_problems(&connector, &pins, &[], 1);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("2 号孔"), "{:?}", problems);
    assert!(problems[0].contains("已用"), "{:?}", problems);

    // 2 号孔本身是空的，但有导线引用：同样拒绝并带上线号
    let pins = vec![
        pin("1", PinState::Used, "KL30"),
        pin("2", PinState::Blank, ""),
    ];
    let wires = vec![Wire {
        no: "W0009".to_string(),
        from_connector: "c-0001".to_string(),
        from_pin: "2".to_string(),
        ..Wire::default()
    }];
    let problems = pin_trim_problems(&connector, &pins, &wires, 1);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("W0009"), "{:?}", problems);
}

#[test]
fn active_config_falls_back_to_first_one() {
    let mut set = PinSet::default();
    assert_eq!(set.active_config(), PinSet::DEFAULT_CONFIG);

    set.configs.insert("高配".to_string(), Vec::new());
    assert_eq!(set.active_config(), "高配");

    // 有「标准」就永远优先它（配置按整份复制，标准是主份）
    set.configs.insert("标准".to_string(), Vec::new());
    assert_eq!(set.active_config(), "标准");
}

// ───────────────────────────── 环 ─────────────────────────────

fn seg(from: &str, to: &str) -> Segment {
    Segment {
        id: format!("{from}-{to}"),
        from: from.to_string(),
        to: to.to_string(),
        ..Segment::default()
    }
}

#[test]
fn segments_without_cycle_pass() {
    assert!(!has_cycle(&[]));
    assert!(!has_cycle(&[
        seg("n1", "n2"),
        seg("n2", "n3"),
        seg("n2", "n4")
    ]));
}

/// 三角形就是环 —— 布局算法遇到环会直接崩，所以加边时必须能判出来。
#[test]
fn triangle_is_a_cycle() {
    assert!(has_cycle(&[
        seg("n1", "n2"),
        seg("n2", "n3"),
        seg("n3", "n1")
    ]));
}

#[test]
fn self_loop_and_dangling_edges_are_rejected() {
    assert!(has_cycle(&[seg("n1", "n1")]));
    // 起点或终点为空也是坏边：画不出来，也没法算长度
    assert!(has_cycle(&[seg("", "n2")]));
}

// ───────────────────────────── 走向树 ─────────────────────────────

fn node(id: &str, kind: NodeKind, connector: &str) -> Node {
    Node {
        id: id.to_string(),
        kind: kind.as_str().to_string(),
        connector: connector.to_string(),
        ..Node::default()
    }
}

fn connector(id: &str, code: &str) -> Connector {
    Connector {
        id: id.to_string(),
        code: code.to_string(),
        model: "DJ7021-6.3-21".to_string(),
        cavities: 2,
        ..Connector::default()
    }
}

/// 一条正经的走向：根（接插件）→ 分支点 → 两个接插件。
fn tree_fixture() -> (Vec<Connector>, Vec<Node>, Vec<Segment>) {
    let connectors = vec![
        connector("c-0001", "HX-0101.C01"),
        connector("c-0002", "HX-0101.C02"),
        connector("c-0003", "HX-0101.C03"),
    ];
    let nodes = vec![
        node("n-0001", NodeKind::Connector, "c-0001"),
        node("n-0002", NodeKind::Junction, ""),
        node("n-0003", NodeKind::Connector, "c-0002"),
        node("n-0004", NodeKind::Connector, "c-0003"),
    ];
    let segments = vec![
        seg("n-0001", "n-0002"),
        seg("n-0002", "n-0003"),
        seg("n-0002", "n-0004"),
    ];
    (connectors, nodes, segments)
}

#[test]
fn well_formed_tree_passes() {
    let (connectors, nodes, segments) = tree_fixture();
    assert!(tree_problems(&nodes, &segments, &connectors).is_empty());
}

/// 空走向不是错误：还没录入而已（界面上是空态，不是红框）。
#[test]
fn empty_tree_is_not_an_error() {
    assert!(tree_problems(&[], &[], &[]).is_empty());
    let connectors = vec![connector("c-0001", "HX-0101.C01")];
    assert!(tree_problems(&[], &[], &connectors).is_empty());
}

/// 悬空的边画不出来 —— 报出来，而不是画一条连到墙上的线。
#[test]
fn dangling_edge_is_reported() {
    let (connectors, mut nodes, mut segments) = tree_fixture();
    nodes.retain(|item| item.id != "n-0004");
    segments.retain(|item| item.to != "n-0004");
    segments.push(seg("n-0002", "n-9999"));
    let problems = tree_problems(&nodes, &segments, &connectors);
    assert!(
        problems
            .iter()
            .any(|text| text.contains("n-9999") && text.contains("不在节点里")),
        "{problems:?}"
    );
}

/// 环只能报一次：has_cycle 把「空端点」也算成环，不能同时说两句话。
#[test]
fn cycle_is_reported_once() {
    let (connectors, nodes, _) = tree_fixture();
    let segments = vec![seg("n-0001", "n-0002"), seg("n-0002", "n-0001")];
    let problems = tree_problems(&nodes, &segments, &connectors);
    assert_eq!(
        problems.iter().filter(|text| text.contains("有环")).count(),
        1,
        "{problems:?}"
    );
}

/// 菱形不是树：两个上级会让布局算不出 y，必须在保存时挡住。
#[test]
fn two_parents_is_rejected() {
    let (connectors, nodes, _) = tree_fixture();
    let segments = vec![
        seg("n-0001", "n-0002"),
        seg("n-0001", "n-0003"),
        seg("n-0002", "n-0004"),
        seg("n-0003", "n-0004"),
    ];
    let problems = tree_problems(&nodes, &segments, &connectors);
    assert!(
        problems.iter().any(|text| text.contains("2 个上级")),
        "{problems:?}"
    );
}

#[test]
fn orphan_node_and_multiple_roots_are_reported() {
    let (connectors, nodes, _) = tree_fixture();
    let problems = tree_problems(&nodes, &[], &connectors);
    assert!(
        problems.iter().any(|text| text.contains("4 个起点")),
        "{problems:?}"
    );
    assert!(
        problems
            .iter()
            .any(|text| text.contains("没有连到任何分支段")),
        "{problems:?}"
    );
}

/// 接插件类节点必须真的指向一个接插件：指向空 / 指向已删的都不许落盘。
#[test]
fn connector_node_must_point_to_a_real_connector() {
    let (connectors, mut nodes, segments) = tree_fixture();
    nodes[2].connector = "c-9999".to_string();
    let problems = tree_problems(&nodes, &segments, &connectors);
    assert!(
        problems.iter().any(|text| text.contains("不在线束里")),
        "{problems:?}"
    );

    nodes[2].connector = String::new();
    let problems = tree_problems(&nodes, &segments, &connectors);
    assert!(
        problems.iter().any(|text| text.contains("没选接插件")),
        "{problems:?}"
    );
}

/// 和导线同一条规矩：有长度就必须有来源，不然那段长度看着可信其实是拍的。
#[test]
fn segment_with_length_must_have_source() {
    let (connectors, nodes, mut segments) = tree_fixture();
    segments[0].length_mm = Some(1200);
    let problems = tree_problems(&nodes, &segments, &connectors);
    assert!(
        problems.iter().any(|text| text.contains("没写来源")),
        "{problems:?}"
    );

    segments[0].length_src = "实测".to_string();
    assert!(tree_problems(&nodes, &segments, &connectors).is_empty());
}

/// 节点重复 id：后面的边全都会指错，必须挡。
#[test]
fn duplicate_node_ids_are_rejected() {
    let (connectors, mut nodes, segments) = tree_fixture();
    nodes[3].id = "n-0003".to_string();
    let problems = tree_problems(&nodes, &segments, &connectors);
    assert!(
        problems.iter().any(|text| text.contains("重复")),
        "{problems:?}"
    );
}

/// 同一台接插件被两个节点占用：画板上会画两台同名护套，导线却只能算到其中一台，
/// 另一台的断面变成「0 进 0 出」—— 数字错、图也不对，必须挡在保存这一步。
#[test]
fn one_connector_cannot_sit_on_two_nodes() {
    let (connectors, mut nodes, segments) = tree_fixture();
    nodes[3].connector = "c-0002".to_string();
    let problems = tree_problems(&nodes, &segments, &connectors);
    assert!(
        problems.iter().any(|text| text.contains("被 2 个节点占用")),
        "{problems:?}"
    );
}

#[test]
fn sync_connector_nodes_keeps_empty_tree_until_user_seeds() {
    let connectors = vec![
        connector("c-0001", "HX-0101.C01"),
        connector("c-0002", "HX-0101.C02"),
    ];
    let mut nodes = Vec::new();
    let mut segments = Vec::new();
    let (node_seq, segment_seq) =
        sync_connector_nodes(&connectors, &mut nodes, &mut segments, 0, 0);
    assert!(nodes.is_empty(), "空走向仍等用户铺一版，不擅自改流程");
    assert!(segments.is_empty());
    assert_eq!((node_seq, segment_seq), (0, 0));
}

#[test]
fn sync_connector_nodes_appends_missing_connectors_without_touching_existing_tree() {
    let connectors = vec![
        connector("c-0001", "HX-0101.C01"),
        connector("c-0002", "HX-0101.C02"),
        connector("c-0003", "HX-0101.C03"),
    ];
    let mut nodes = vec![
        node("n-0001", NodeKind::Connector, "c-0001"),
        node("n-0002", NodeKind::Junction, ""),
        node("n-0003", NodeKind::Connector, "c-0002"),
    ];
    let mut segments = vec![
        Segment {
            id: "s-0001".to_string(),
            from: "n-0001".to_string(),
            to: "n-0002".to_string(),
            length_mm: Some(1000),
            length_src: "实测".to_string(),
            ..Segment::default()
        },
        Segment {
            id: "s-0002".to_string(),
            from: "n-0002".to_string(),
            to: "n-0003".to_string(),
            length_mm: Some(300),
            length_src: "实测".to_string(),
            ..Segment::default()
        },
    ];
    let (node_seq, segment_seq) =
        sync_connector_nodes(&connectors, &mut nodes, &mut segments, 3, 2);
    assert_eq!(nodes.len(), 4, "少的那台接插件应自动补进走向树");
    assert_eq!(nodes[0].id, "n-0001");
    assert_eq!(nodes[1].kind, "分支点");
    assert_eq!(nodes[2].id, "n-0003");
    let added = nodes
        .iter()
        .find(|item| item.connector == "c-0003")
        .expect("补上的接插件节点");
    assert_eq!(added.id, "n-0004");
    // 新节点接在原来的末端后面，不破坏已有分支点与段长
    assert!(segments
        .iter()
        .any(|item| item.from == "n-0003" && item.to == "n-0004"));
    assert_eq!(segments[0].length_mm, Some(1000));
    assert_eq!(segments[1].length_mm, Some(300));
    assert!(tree_problems(&nodes, &segments, &connectors).is_empty());
    assert_eq!((node_seq, segment_seq), (4, 3));
}

#[test]
fn sync_connector_nodes_removes_deleted_connector_and_keeps_subtree_lengths() {
    let connectors = vec![
        connector("c-0001", "HX-0101.C01"),
        connector("c-0003", "HX-0101.C03"),
    ];
    let mut nodes = vec![
        node("n-0001", NodeKind::Connector, "c-0001"),
        node("n-0002", NodeKind::Connector, "c-0002"),
        node("n-0003", NodeKind::Junction, ""),
        node("n-0004", NodeKind::Connector, "c-0003"),
    ];
    let mut segments = vec![
        Segment {
            id: "s-0001".to_string(),
            from: "n-0001".to_string(),
            to: "n-0002".to_string(),
            length_mm: Some(100),
            length_src: "实测".to_string(),
            ..Segment::default()
        },
        Segment {
            id: "s-0002".to_string(),
            from: "n-0002".to_string(),
            to: "n-0003".to_string(),
            length_mm: Some(200),
            length_src: "估算".to_string(),
            ..Segment::default()
        },
        Segment {
            id: "s-0003".to_string(),
            from: "n-0003".to_string(),
            to: "n-0004".to_string(),
            length_mm: Some(300),
            length_src: "实测".to_string(),
            ..Segment::default()
        },
    ];
    let (_, _) = sync_connector_nodes(&connectors, &mut nodes, &mut segments, 4, 3);
    assert!(!nodes.iter().any(|item| item.id == "n-0002"));
    assert!(nodes
        .iter()
        .any(|item| item.id == "n-0003" && item.kind == "分支点"));
    let merged = segments
        .iter()
        .find(|item| item.from == "n-0001" && item.to == "n-0003")
        .expect("删掉中间接插件后上游应直连下级分支点");
    assert_eq!(merged.length_mm, Some(300));
    assert_eq!(merged.length_src, "估算");
    assert!(tree_problems(&nodes, &segments, &connectors).is_empty());
    assert!(missing_connector_nodes(&connectors, &nodes).is_empty());
}

#[test]
fn missing_connector_nodes_lists_connectors_without_route_node() {
    let connectors = vec![
        connector("c-0001", "HX-0101.C01"),
        connector("c-0002", "HX-0101.C02"),
    ];
    let nodes = vec![node("n-0001", NodeKind::Connector, "c-0001")];
    assert_eq!(
        missing_connector_nodes(&connectors, &nodes),
        vec!["HX-0101.C02".to_string()]
    );
    assert!(missing_connector_nodes(&connectors, &[]).len() == 2);
}

// ───────────────────────────── 完成度 ─────────────────────────────

#[test]
fn progress_counts_missing_pins_and_signals() {
    let connectors = vec![
        Connector {
            id: "c-0001".to_string(),
            ..Connector::default()
        },
        Connector {
            id: "c-0002".to_string(),
            ..Connector::default()
        },
    ];
    let mut set = PinSet {
        connector: "c-0001".to_string(),
        configs: BTreeMap::new(),
    };
    set.ensure_pins(PinSet::DEFAULT_CONFIG, 4);
    let table = set.configs.get_mut(PinSet::DEFAULT_CONFIG).unwrap();
    table[0] = pin("1", PinState::Used, "KL30");
    table[1] = pin("2", PinState::Used, ""); // 已用但没信号名 → 缺
    table[2] = pin("3", PinState::Reserved, "");
    table[3] = pin("4", PinState::Blank, "");

    let progress = progress_of(&connectors, &[set]);
    assert_eq!(progress.connectors, 2);
    assert_eq!(progress.missing_pins, 1, "c-0002 还没建孔位表");
    assert_eq!(progress.pins_without_signal, 1);
    assert_eq!(progress.reserved_pins, 1);
    assert_eq!(progress.blank_pins, 1);
}

// ───────────────────────────── 目录读写 ─────────────────────────────

#[test]
fn harness_round_trips_through_its_directory() {
    let temp = TempDir::new("roundtrip");
    let mut harness = Harness::new("h-0001", "EN");
    harness.name = "发动机线束".to_string();
    harness.drawings = vec!["HX-0101-01".to_string()];
    harness.path = Some(temp.0.join("h-0001"));

    let added = harness.add_connector(Connector {
        model: "DJ7021-6.3-21".to_string(),
        cavities: 2,
        ..Connector::default()
    });
    assert_eq!(added.id, "c-0001");
    assert_eq!(added.code, "EN01");
    harness.save().expect("写 meta");

    let loaded = Harness::load_at(&temp.0.join("h-0001"), "h-0001").expect("读 meta");
    assert_eq!(loaded.code, "EN");
    assert_eq!(loaded.name, "发动机线束");
    assert_eq!(loaded.drawings, vec!["HX-0101-01".to_string()]);
    assert_eq!(loaded.connectors.len(), 1);
    assert_eq!(loaded.connectors[0].cavities, 2);
    assert_eq!(loaded.head().connector_count, 1);
}

/// 序号水位必须落盘：只在内存里记着的话，应用一重启就退回「现存最大值 + 1」，
/// 删过的号又会被捡回来 —— 那这道防线就等于没做。
#[test]
fn id_watermark_round_trips_through_meta_json() {
    let temp = TempDir::new("seq");
    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.path = Some(temp.0.join("h-0001"));
    harness.node_seq = 17;
    harness.segment_seq = 15;
    harness.save().expect("写 meta");

    let loaded = Harness::load_at(&temp.0.join("h-0001"), "h-0001").expect("读 meta");
    assert_eq!(loaded.node_seq, 17);
    assert_eq!(loaded.segment_seq, 15);

    // 老数据里没有这两个键：缺省 0，不是读失败
    let mut legacy = Harness::new("h-0002", "HX-0102");
    legacy.path = Some(temp.0.join("h-0002"));
    legacy.save().expect("写 meta");
    let text = std::fs::read_to_string(temp.0.join("h-0002").join("meta.json")).expect("读文本");
    assert!(text.contains("节点序号"), "新建的线束也要把这个键写出来");
}

#[test]
fn pins_round_trip_and_missing_file_is_not_an_error() {
    let temp = TempDir::new("pins");
    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.path = Some(temp.0.clone());

    // 还没填过：空表，不是错误
    let empty = harness.load_pins("c-0001");
    assert!(empty.pins(PinSet::DEFAULT_CONFIG).is_empty());

    let mut set = PinSet {
        connector: "c-0001".to_string(),
        configs: BTreeMap::new(),
    };
    set.ensure_pins(PinSet::DEFAULT_CONFIG, 2);
    set.configs.get_mut(PinSet::DEFAULT_CONFIG).unwrap()[0] = Pin {
        signal: "KL30".to_string(),
        current_ma: Some(8000),
        wire: Some(150),
        terminal: "6.3".to_string(),
        ..pin("1", PinState::Used, "KL30")
    };
    harness.save_pins(&set).expect("写孔位");

    let loaded = harness.load_pins("c-0001");
    let pins = loaded.pins(PinSet::DEFAULT_CONFIG);
    assert_eq!(pins.len(), 2);
    assert_eq!(pins[0].signal, "KL30");
    assert_eq!(pins[0].current_ma, Some(8000));
    assert_eq!(pins[0].wire, Some(150));
    assert_eq!(pins[0].terminal, "6.3");
}

#[test]
fn fuse_terminal_round_trips_and_old_data_defaults_to_empty() {
    let temp = TempDir::new("fuse-term");
    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.path = Some(temp.0.clone());
    let mut set = PinSet {
        connector: "c-0001".to_string(),
        configs: BTreeMap::new(),
    };
    set.ensure_pins(PinSet::DEFAULT_CONFIG, 1);
    set.configs.get_mut(PinSet::DEFAULT_CONFIG).unwrap()[0] = Pin {
        state: PinState::Used.as_str().to_string(),
        signal: "KL30".to_string(),
        kind: "电源".to_string(),
        fuse: "f-0001".to_string(),
        fuse_terminal: "IN".to_string(),
        ..pin("1", PinState::Used, "KL30")
    };
    harness.save_pins(&set).expect("写孔位");
    let loaded = harness.load_pins("c-0001");
    assert_eq!(
        loaded.pins(PinSet::DEFAULT_CONFIG)[0].fuse_terminal,
        "IN"
    );

    let old = serde_json::json!({
        "孔号": "1", "状态": "已用", "信号名": "KL30", "类型": "电源", "保险丝": "f-0001"
    });
    let parsed = Pin::from_json(&old).expect("老数据没有保险丝端子也能读");
    assert_eq!(parsed.fuse_terminal, "");
}

/// 坏文件不许把整个页面带崩：读不出来就当空表（人还能重新填）。
#[test]
fn broken_pins_file_degrades_to_empty() {
    let temp = TempDir::new("broken");
    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.path = Some(temp.0.clone());
    std::fs::create_dir_all(temp.0.join("pins")).unwrap();
    std::fs::write(temp.0.join("pins").join("c-0001.json"), "{ 这不是 json").unwrap();

    let set = harness.load_pins("c-0001");
    assert!(set.pins(PinSet::DEFAULT_CONFIG).is_empty());
    assert_eq!(set.connector, "c-0001");
}

// ───────────────────────────── 导线：线号 ─────────────────────────────

fn wire(no: &str, from: (&str, &str), to: (&str, &str)) -> Wire {
    Wire {
        no: no.to_string(),
        from_connector: from.0.to_string(),
        from_pin: from.1.to_string(),
        to_connector: to.0.to_string(),
        to_pin: to.1.to_string(),
        ..Wire::default()
    }
}

/// 线号按**最大值**往下排：删了 W0003 空出来的号不许再用（图纸已经发出去了）。
#[test]
fn wire_no_counts_from_max() {
    assert_eq!(wire_no(&[]), "W0001");
    let existing = vec![
        wire("W0003", ("c-1", "1"), ("c-2", "1")),
        wire("W0007", ("c-1", "2"), ("c-2", "2")),
    ];
    assert_eq!(wire_no(&existing), "W0008");
    // 人改过的线号（不是 W+数字）不参与取最大值，但也不影响生成
    let odd = vec![
        wire("X1-2", ("c-1", "1"), ("c-2", "1")),
        wire("W0002", ("c-1", "2"), ("c-2", "2")),
    ];
    assert_eq!(wire_no(&odd), "W0003");
}

// ───────────────────────────── 导线：校验 ─────────────────────────────

/// 端点只能落在「已用」孔上：空置孔没端子、预留孔是将来用的。
fn wiring_fixture() -> (Vec<Connector>, Vec<PinSet>) {
    let connectors = vec![
        Connector {
            id: "c-0001".to_string(),
            ..Connector::default()
        },
        Connector {
            id: "c-0002".to_string(),
            ..Connector::default()
        },
    ];
    let mut first = PinSet {
        connector: "c-0001".to_string(),
        configs: BTreeMap::new(),
    };
    first.ensure_pins(PinSet::DEFAULT_CONFIG, 2);
    let table = first.configs.get_mut(PinSet::DEFAULT_CONFIG).unwrap();
    table[0] = pin("1", PinState::Used, "KL30");
    table[1] = pin("2", PinState::Blank, "");

    let mut second = PinSet {
        connector: "c-0002".to_string(),
        configs: BTreeMap::new(),
    };
    second.ensure_pins(PinSet::DEFAULT_CONFIG, 1);
    second.configs.get_mut(PinSet::DEFAULT_CONFIG).unwrap()[0] = pin("1", PinState::Used, "GND");

    (connectors, vec![first, second])
}

#[test]
fn wire_problems_reports_every_bad_row() {
    let (connectors, sets) = wiring_fixture();
    let wires = vec![
        // 好的一根（终点没填长度来源不算错，长度本身是空的）
        wire("W0001", ("c-0001", "1"), ("c-0002", "1")),
        // 起点落在空置孔上 → 悬空
        wire("W0002", ("c-0001", "2"), ("c-0002", "1")),
        // 起点终点同一个孔
        wire("W0003", ("c-0001", "1"), ("c-0001", "1")),
        // 线号重复
        wire("W0001", ("c-0001", "1"), ("c-0002", "1")),
    ];
    let problems = wire_problems(&wires, &connectors, &sets, &[], &[], &[], &[]);
    assert!(
        problems.iter().any(|text| text.contains("不在已用孔上")),
        "{problems:?}"
    );
    assert!(
        problems
            .iter()
            .any(|text| text.contains("起点和终点是同一个孔")),
        "{problems:?}"
    );
    assert!(
        problems.iter().any(|text| text.contains("W0001 有 2 根")),
        "{problems:?}"
    );
}

/// 有长度没来源必须拦住 —— 那是最像「可信数据」的假数据。
#[test]
fn wire_with_length_must_have_source() {
    let (connectors, sets) = wiring_fixture();
    let mut one = wire("W0001", ("c-0001", "1"), ("c-0002", "1"));
    one.length_mm = Some(1200);
    assert_eq!(
        wire_problems(&[one.clone()], &connectors, &sets, &[], &[], &[], &[]).len(),
        1
    );

    one.length_src = "实测".to_string();
    assert!(wire_problems(&[one], &connectors, &sets, &[], &[], &[], &[]).is_empty());
}

#[test]
fn wire_stats_separate_the_two_kinds_of_missing_length() {
    let (connectors, sets) = wiring_fixture();
    let mut missing = wire("W0001", ("c-0001", "1"), ("c-0002", "1"));
    missing.wire = Some(150);
    let mut sourced = wire("W0002", ("c-0001", "1"), ("c-0002", "1"));
    sourced.length_mm = Some(800);
    sourced.length_src = "估算".to_string();

    let stats = wire_stats(&[missing, sourced], &connectors, &sets, &[], &[], &[], &[]);
    assert_eq!(stats.total, 2);
    assert_eq!(stats.no_wire, 1);
    assert_eq!(stats.no_length, 1);
    assert_eq!(stats.no_length_src, 0);
    assert_eq!(stats.dangling, 0);
    assert_eq!(stats.duplicate_no, 0);
}

/// 搭铁点上的地线不算端点失效：`gnd:` 不是本束的节点，得按电源页的搭铁点查。
#[test]
fn wire_stats_accepts_existing_ground_and_counts_missing_ground() {
    let wire = Wire {
        no: "W0027".to_string(),
        from_connector: "c-0001".to_string(),
        from_pin: "1".to_string(),
        to_node: "gnd:gp-0001".to_string(),
        ..Wire::default()
    };
    let (connectors, sets) = wiring_fixture();
    let live: Vec<Node> = Vec::new();
    let grounds = vec![GroundPoint {
        id: "gp-0001".to_string(),
        ..GroundPoint::default()
    }];
    let stats = wire_stats(&[wire.clone()], &connectors, &sets, &live, &grounds, &[], &[]);
    assert_eq!(stats.dangling, 0, "搭铁点真实存在时不该报端点失效");

    let stats = wire_stats(&[wire], &connectors, &sets, &live, &[], &[], &[]);
    assert_eq!(stats.dangling, 1, "搭铁点被删了才该报失效");
}

/// 导线直接落器件端口 / 保险丝端子时，统计按目标是否存在判悬空。
#[test]
fn wire_stats_accepts_device_port_and_fuse_terminal() {
    let (connectors, sets) = wiring_fixture();
    let devices = vec![Device {
        id: "d-bat".to_string(),
        functional: DeviceFunctional {
            ports: vec![FunctionalPort {
                id: "B+".to_string(),
                ..FunctionalPort::default()
            }],
            ..DeviceFunctional::default()
        },
        ..Device::default()
    }];
    let fuses = vec![Fuse {
        id: "f-0001".to_string(),
        ..Fuse::default()
    }];
    let wire = Wire {
        no: "W0028".to_string(),
        from_connector: "c-0001".to_string(),
        from_pin: "1".to_string(),
        to_node: "port:d-bat:B+".to_string(),
        ..Wire::default()
    };
    let stats = wire_stats(&[wire.clone()], &connectors, &sets, &[], &[], &devices, &fuses);
    assert_eq!(stats.dangling, 0, "器件端口存在时不算悬空");

    let with_fuse = Wire {
        to_node: "fuse:f-0001:OUT".to_string(),
        ..wire
    };
    let stats = wire_stats(&[with_fuse.clone()], &connectors, &sets, &[], &[], &devices, &fuses);
    assert_eq!(stats.dangling, 0, "保险丝端子存在时不算悬空");
    let stats = wire_stats(&[with_fuse], &connectors, &sets, &[], &[], &devices, &[]);
    assert_eq!(stats.dangling, 1, "保险丝被删了才该报失效");
}

// ───────────────────────────── 导线：分片与历史 ─────────────────────────────

fn sample_wires(count: usize) -> Vec<Wire> {
    (1..=count)
        .map(|index| {
            let mut one = wire(&format!("W{index:04}"), ("c-0001", "1"), ("c-0002", "1"));
            one.id = format!("w-{index:04}");
            one
        })
        .collect()
}

/// 超过一片的行数要分成多个文件，读回来顺序不能乱。
#[test]
fn wires_shard_across_files_and_reload_in_order() {
    let temp = TempDir::new("wire-shards");
    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.path = Some(temp.0.clone());

    let wires = sample_wires(1200);
    assert!(harness.save_wires(&wires).expect("写导线"));

    let dir = temp.0.join("wires");
    let shards = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with("wires-"))
        })
        .count();
    assert_eq!(shards, 3, "1200 行 / 每片 500 → 3 片");

    let loaded = harness.load_wires();
    assert_eq!(loaded, wires);
    assert_eq!(loaded.first().map(|w| w.no.as_str()), Some("W0001"));
    assert_eq!(loaded.last().map(|w| w.no.as_str()), Some("W1200"));
}

/// 内容没变就是空操作：不写盘、不留快照（否则点几次保存就有几份历史）。
#[test]
fn saving_identical_wires_writes_nothing() {
    let temp = TempDir::new("wire-noop");
    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.path = Some(temp.0.clone());

    let wires = sample_wires(3);
    assert!(harness.save_wires(&wires).expect("第一次写"));
    assert!(!harness.save_wires(&wires).expect("第二次不该写"));
    assert!(
        harness.wire_history().is_empty(),
        "第一次写盘前没有旧内容，不该有快照"
    );
}

/// 行数变少之后多出来的分片进 `.trash/`，不 remove_file。
#[test]
fn shrinking_moves_surplus_shards_to_trash() {
    let temp = TempDir::new("wire-shrink");
    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.path = Some(temp.0.clone());

    harness.save_wires(&sample_wires(1200)).expect("写满三片");
    harness.save_wires(&sample_wires(10)).expect("缩到一片");

    let dir = temp.0.join("wires");
    let left = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with("wires-"))
        })
        .count();
    assert_eq!(left, 1);
    let trashed = std::fs::read_dir(dir.join(".trash")).unwrap().count();
    assert_eq!(trashed, 2, "两片多余的进了回收目录");
    assert_eq!(harness.load_wires().len(), 10);
}

/// 快照只留最近 10 份，多出来的进 `.trash/`。
#[test]
fn history_keeps_only_latest_ten() {
    let temp = TempDir::new("wire-history");
    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.path = Some(temp.0.clone());

    for count in 1..=12 {
        harness.save_wires(&sample_wires(count)).expect("写导线");
    }
    let history = harness.wire_history();
    assert_eq!(history.len(), WIRE_HISTORY_KEEP);
    // 新的在前：最新一份是上一次保存前的内容（11 行）
    assert_eq!(history[0].wires.len(), 11);
    assert_eq!(history.last().map(|item| item.wires.len()), Some(2));
}

/// 取一份快照能把内容原样拿回来（界面据此覆盖当前表，再走一次保存）。
#[test]
fn snapshot_restores_previous_content() {
    let temp = TempDir::new("wire-restore");
    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.path = Some(temp.0.clone());

    let first = sample_wires(3);
    harness.save_wires(&first).expect("写第一版");
    harness.save_wires(&sample_wires(1)).expect("写第二版");

    let history = harness.wire_history();
    assert_eq!(history.len(), 1);
    let restored = harness.snapshot(&history[0].stamp).expect("取快照");
    assert_eq!(restored, first);

    // 找不到的时间戳要报错，不能悄悄给空表（空表一保存就把数据抹了）
    assert!(harness.snapshot("20000101-000000-000").is_err());
}

/// 初版走向：一个接插件一个节点，串成一条链（n-1 条边），立刻就是一棵合法的树。
#[test]
fn seed_chain_wires_connectors_in_order() {
    let connectors = vec![
        connector("c-0001", "HX-0101.C01"),
        connector("c-0002", "HX-0101.C02"),
    ];
    assert!(seed_chain(&[], 0).0.is_empty(), "没有接插件就铺不出东西");

    let (nodes, segments) = seed_chain(&connectors, 0);
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0].id, "n-0001");
    assert_eq!(nodes[1].id, "n-0002");
    assert_eq!(nodes[0].kind, "接插件");
    assert_eq!(nodes[0].connector, "c-0001");
    assert_eq!(segments.len(), 1);
    assert_eq!(
        (segments[0].from.as_str(), segments[0].to.as_str()),
        ("n-0001", "n-0002")
    );
    assert!(tree_problems(&nodes, &segments, &connectors).is_empty());

    // 水位：并接点已经占了 n-0001 时，结构节点必须从它后面起（同 id 会让并接点「指向自己」）
    let (later, _) = seed_chain(&connectors, 3);
    assert_eq!(later[0].id, "n-0004");
    assert_eq!(later[1].id, "n-0005");
}

/// 重铺：形状和初版一样，但**接插件节点的 id 一个都不许换**。
///
/// 导线端点存的是节点 id（`Wire.from_node`），重铺换号 = 那批导线集体指向不存在的节点。
/// 名字（人写的备注）也留着；旧的分支点不进新树。
#[test]
fn seed_chain_keeping_stays_on_the_same_node_ids() {
    let connectors = vec![
        connector("c-0001", "HX-0101.C01"),
        connector("c-0002", "HX-0101.C02"),
        connector("c-0003", "HX-0101.C03"),
    ];
    // 旧树：CN1(n-0005) → 分支点(n-0006) → CN2(n-0007)，CN3 那时候还没挂上去
    let mut first = node("n-0005", NodeKind::Connector, "c-0001");
    first.name = "仪表插头".to_string();
    let existing = vec![
        first,
        node("n-0006", NodeKind::Junction, ""),
        node("n-0007", NodeKind::Connector, "c-0002"),
    ];

    let (nodes, segments) = seed_chain_keeping(&connectors, &existing, 10);
    assert_eq!(nodes.len(), 3);
    assert_eq!(nodes[0].id, "n-0005", "CN1 必须还是原来那个号");
    assert_eq!(nodes[0].name, "仪表插头", "人写的名字重铺不该抹掉");
    assert_eq!(nodes[1].id, "n-0007", "CN2 也是");
    assert_eq!(nodes[2].id, "n-0011", "新挂上来的 CN3 从水位 10 后面发号");
    assert_eq!(segments.len(), 2);
    assert_eq!(
        (segments[1].from.as_str(), segments[1].to.as_str()),
        ("n-0007", "n-0011")
    );
    // 旧的分支点不进新树
    assert!(!nodes.iter().any(|item| item.id == "n-0006"));
    assert!(tree_problems(&nodes, &segments, &connectors).is_empty());

    // 同一个接插件只认一台：旧树里两台都指 c-0001 时，第二台必须拿新号，不能共用一个 id
    let twice = vec![
        node("n-0001", NodeKind::Connector, "c-0001"),
        node("n-0002", NodeKind::Connector, "c-0001"),
    ];
    let (kept, _) = seed_chain_keeping(&connectors[..1], &twice, 0);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].id, "n-0001");
}

/// 占位 id → 正式 id：节点换号，边的两端必须跟着换，否则新节点一存就成孤儿。
#[test]
fn assign_ids_renames_nodes_and_rewrites_edges() {
    let mut nodes = vec![
        node("n-0001", NodeKind::Connector, "c-0001"),
        node("new-1", NodeKind::Junction, ""),
        node("new-2", NodeKind::Connector, "c-0002"),
    ];
    let mut segments = vec![
        Segment {
            id: "s-0001".to_string(),
            from: "n-0001".to_string(),
            to: "new-1".to_string(),
            ..Segment::default()
        },
        Segment {
            id: String::new(),
            from: "new-1".to_string(),
            to: "new-2".to_string(),
            ..Segment::default()
        },
    ];

    assign_ids(&mut nodes, &mut segments, (0, 0));

    assert_eq!(
        nodes[0].id, "n-0001",
        "已经存在的节点不该因为加了个新节点就换号"
    );
    assert_eq!(nodes[1].id, "n-0002");
    assert_eq!(nodes[2].id, "n-0003");
    assert_eq!(
        (segments[0].from.as_str(), segments[0].to.as_str()),
        ("n-0001", "n-0002")
    );
    assert_eq!(
        (segments[1].from.as_str(), segments[1].to.as_str()),
        ("n-0002", "n-0003")
    );
    assert_eq!(segments[0].id, "s-0001");
    assert_eq!(segments[1].id, "s-0002", "新边也要补 id");

    // 换完号之后必须是一棵合法的树（不然上面这些断言只是自娱自乐）
    let connectors = vec![
        connector("c-0001", "HX-0101.C01"),
        connector("c-0002", "HX-0101.C02"),
    ];
    assert!(tree_problems(&nodes, &segments, &connectors).is_empty());
}

/// 空 id 也当占位：老数据 / 手改的文件里会有空 id，别让它一路带到 `meta.json`。
#[test]
fn assign_ids_fills_empty_ids() {
    let mut nodes = vec![
        node("", NodeKind::Junction, ""),
        node("", NodeKind::Junction, ""),
    ];
    let mut segments: Vec<Segment> = Vec::new();
    assign_ids(&mut nodes, &mut segments, (0, 0));
    assert_eq!(nodes[0].id, "n-0001");
    assert_eq!(nodes[1].id, "n-0002");
}

/// 删掉末尾那个节点之后，下一个新点不许把它号捡回来。
///
/// 只按「现存最大值 + 1」数的话：`n-0001..n-0003` 删掉 `n-0003` 再加一个，新点又成
/// `n-0003`。并接点被导线记着端点时，那根旧线就「指到」了新节点 —— 两端都存在、
/// 校验一条都不报，是最难查的那种错。
#[test]
fn assign_ids_does_not_reuse_a_deleted_number() {
    let mut nodes = vec![
        node("n-0001", NodeKind::Connector, "c-0001"),
        node("n-0002", NodeKind::Junction, ""),
    ];
    let mut segments: Vec<Segment> = Vec::new();
    nodes.push(node("new-1", NodeKind::Junction, ""));

    // 上一次保存时最高到 n-0005（后来删掉了），这次只加一个白底的新点
    let seq = assign_ids(&mut nodes, &mut segments, (5, 0));

    assert_eq!(nodes[2].id, "n-0006", "水位是 5，下一个就是 6");
    assert_eq!(seq.0, 6, "分配完要把新水位交回去，下次接着用");
}

/// 没有新节点时，水位不能因为「现存最大值更小」而退回。
#[test]
fn assign_ids_keeps_the_watermark_when_nothing_is_added() {
    let mut nodes = vec![node("n-0001", NodeKind::Junction, "")];
    let mut segments: Vec<Segment> = Vec::new();
    let seq = assign_ids(&mut nodes, &mut segments, (9, 4));
    assert_eq!(seq, (9, 4));
}
