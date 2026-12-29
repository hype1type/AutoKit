//! 配对件与全路径的单测。
//!
//! 这两件事的错法都是**静默的**：配对填错只会在追溯时少一站，信号名打错只会
//! 让路径提前断掉 —— 图上看起来一切正常。所以每条规则都要有一条用例钉住。

use super::*;

fn entry(id: &str, harness: &str, code: &str, mate: &str) -> MateEntry {
    MateEntry {
        id: id.to_string(),
        harness_id: harness.to_string(),
        harness_code: format!("HX-{harness}"),
        code: code.to_string(),
        name: String::new(),
        device_id: String::new(),
        role: "插座".to_string(),
        model: String::new(),
        cavities: 2,
        mate: mate.to_string(),
        pin_map: String::new(),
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

fn wire(no: &str, from: (&str, &str), to: (&str, &str)) -> Wire {
    Wire {
        id: format!("w-{no}"),
        no: no.to_string(),
        from_connector: from.0.to_string(),
        from_pin: from.1.to_string(),
        to_connector: to.0.to_string(),
        to_pin: to.1.to_string(),
        ..Wire::default()
    }
}

fn catalog(
    entries: Vec<MateEntry>,
    pins: Vec<((&str, &str), Vec<Pin>)>,
    wires: Vec<(&str, Vec<Wire>)>,
) -> MateCatalog {
    MateCatalog {
        entries: entries.into_iter().map(|item| (item.key(), item)).collect(),
        pins: pins
            .into_iter()
            .map(|((harness, connector), list)| (mate_ref(harness, connector), list))
            .collect(),
        wires: wires
            .into_iter()
            .map(|(id, list)| (id.to_string(), list))
            .collect(),
    }
}

/// 两条线束对接：h-1 的 c-1（1 号孔 KL30）—— c-2（配对）—— h-2 的 c-3（1 号孔 KL30）。
fn across_harnesses() -> MateCatalog {
    catalog(
        vec![
            entry("c-1", "h-1", "HX-h1.C01", ""),
            entry("c-2", "h-1", "HX-h1.C02", "h-2/c-3"),
            entry("c-3", "h-2", "HX-h2.C01", "h-1/c-2"),
            entry("c-4", "h-2", "HX-h2.C02", ""),
        ],
        vec![
            (
                ("h-1", "c-1"),
                vec![
                    pin("1", PinState::Used, "KL30"),
                    pin("2", PinState::Blank, ""),
                ],
            ),
            (("h-1", "c-2"), vec![pin("1", PinState::Used, "KL30")]),
            (("h-2", "c-3"), vec![pin("1", PinState::Used, "KL30")]),
            (("h-2", "c-4"), vec![pin("1", PinState::Used, "GND")]),
        ],
        vec![
            ("h-1", vec![wire("W0001", ("c-1", "1"), ("c-2", "1"))]),
            ("h-2", vec![wire("W0101", ("c-3", "1"), ("c-4", "1"))]),
        ],
    )
}

// ───────────────────────────── 配对状态 ─────────────────────────────

#[test]
fn state_separates_unpaired_one_way_and_missing() {
    let book = across_harnesses();
    assert_eq!(
        book.state(book.get("h-1", "c-1").unwrap()),
        MateState::None,
        "器件那头的插头不配对"
    );
    assert_eq!(
        book.state(book.get("h-1", "c-2").unwrap()),
        MateState::Ok,
        "对接的两头互指"
    );
    assert_eq!(book.state(book.get("h-2", "c-3").unwrap()), MateState::Ok);

    // 只填了一头：现实里常见，必须和「没填」分开显示
    let half = entry("c-3", "h-2", "HX-h2.C01", "h-2/c-4");
    let book2 = catalog(
        vec![half, entry("c-4", "h-2", "HX-h2.C02", "")],
        Vec::new(),
        Vec::new(),
    );
    assert_eq!(
        book2.state(book2.get("h-2", "c-3").unwrap()),
        MateState::OneWay
    );

    let gone = entry("c-9", "h-2", "HX-h2.C09", "h-2/c-404");
    let book3 = catalog(vec![gone], Vec::new(), Vec::new());
    assert_eq!(
        book3.state(book3.get("h-2", "c-9").unwrap()),
        MateState::Missing
    );
}

#[test]
fn mate_problems_reports_self_dangling_and_one_way() {
    let harness = {
        let mut item = Harness::new("h-1", "HX-h1");
        item.connectors = vec![
            Connector {
                id: "c-1".to_string(),
                code: "HX-h1.C01".to_string(),
                mate: "h-1/c-1".to_string(),
                ..Connector::default()
            },
            Connector {
                id: "c-2".to_string(),
                code: "HX-h1.C02".to_string(),
                mate: "h-1/c-404".to_string(),
                ..Connector::default()
            },
        ];
        item
    };
    let book = catalog(
        vec![
            entry("c-1", "h-1", "HX-h1.C01", "h-1/c-1"),
            entry("c-2", "h-1", "HX-h1.C02", "h-1/c-404"),
        ],
        Vec::new(),
        Vec::new(),
    );

    let problems = mate_problems(&harness, &book);
    assert!(
        problems.iter().any(|item| item.contains("是它自己")),
        "{problems:?}"
    );
    assert!(
        problems.iter().any(|item| item.contains("不在任何线束里")),
        "{problems:?}"
    );
}

#[test]
fn mate_problems_stays_quiet_when_nothing_is_filled() {
    let mut harness = Harness::new("h-1", "HX-h1");
    harness.connectors = vec![Connector {
        id: "c-1".to_string(),
        ..Connector::default()
    }];
    let book = catalog(
        vec![entry("c-1", "h-1", "HX-h1.C01", "")],
        Vec::new(),
        Vec::new(),
    );
    assert!(
        mate_problems(&harness, &book).is_empty(),
        "没填配对件不算错"
    );
}

#[test]
fn pin_map_rejects_garbage_and_out_of_range() {
    assert!(pin_map_issue("1-2,2-1", 4).is_none());
    assert!(pin_map_issue("", 4).is_none());
    assert!(pin_map_issue("1=2", 4).is_some());
    assert!(pin_map_issue("1-9", 4).unwrap().contains("超出孔数"));
    assert!(pin_map_issue("1-2,1-3", 4).unwrap().contains("两次"));
}

#[test]
fn pin_map_checks_mate_cavities_and_duplicate_targets() {
    // 本端 2 孔、对方 4 孔：1-3 合法（目标看对方孔数）
    assert!(pin_map_issue_with_mate("1-3,2-4", 2, Some(4)).is_none());
    // 目标超过对方孔数
    let issue = pin_map_issue_with_mate("1-5", 2, Some(4)).unwrap();
    assert!(issue.contains("对方只有 4 孔"), "{issue}");
    // 两个本端孔映射到同一个对方孔
    let issue = pin_map_issue_with_mate("1-2,2-2", 4, Some(4)).unwrap();
    assert!(issue.contains("都映射到对方 2 号"), "{issue}");
}

#[test]
fn mate_problems_reports_conflicting_pin_maps() {
    let mut harness = Harness::new("h-1", "HX-h1");
    harness.connectors = vec![Connector {
        id: "c-1".to_string(),
        code: "HX-h1.C01".to_string(),
        cavities: 2,
        mate: "h-2/c-2".to_string(),
        pin_map: "1-2,2-1".to_string(),
        ..Connector::default()
    }];
    let book = catalog(
        vec![
            entry("c-1", "h-1", "HX-h1.C01", "h-2/c-2"),
            MateEntry {
                pin_map: "2-2,1-1".to_string(),
                ..entry("c-2", "h-2", "HX-h2.C02", "h-1/c-1")
            },
        ],
        Vec::new(),
        Vec::new(),
    );
    let problems = mate_problems(&harness, &book);
    assert!(
        problems.iter().any(|item| item.contains("孔号映射对不上")
            && item.contains("对方 2 号却接本端 2 号")),
        "{problems:?}"
    );
}

#[test]
fn purpose_separates_device_inline_and_open() {
    let device_entry = MateEntry {
        device_id: "d-1".to_string(),
        ..entry("c-1", "h-1", "HX-h1.C01", "h-2/c-2")
    };
    let inline_entry = entry("c-2", "h-1", "HX-h1.C02", "h-2/c-3");
    let open_entry = entry("c-3", "h-1", "HX-h1.C03", "");
    assert_eq!(device_entry.purpose(), ConnectorPurpose::Device);
    assert_eq!(inline_entry.purpose(), ConnectorPurpose::Inline);
    assert_eq!(open_entry.purpose(), ConnectorPurpose::Open);
    assert_eq!(ConnectorPurpose::Inline.as_str(), "中间对接");
}

#[test]
fn mate_pairs_groups_mutual_pairs_once_and_marks_inline() {
    let book = across_harnesses();
    let pairs = mate_pairs(&book);
    assert_eq!(pairs.len(), 1, "c-2 和 c-3 互指只输出一对：{pairs:?}");
    assert_eq!(pairs[0].state, MateState::Ok);
    assert_eq!(pairs[0].a.id, "c-2");
    assert_eq!(pairs[0].b.as_ref().map(|item| item.id.as_str()), Some("c-3"));
    assert!(pairs[0].inline, "双方都没挂器件，属于中间对接");

    let mut hosted = across_harnesses();
    hosted.entries.get_mut("h-1/c-2").unwrap().device_id = "d-1".to_string();
    let pairs = mate_pairs(&hosted);
    assert!(!pairs[0].inline, "任一端挂了器件就不是纯中间对接");
}

#[test]
fn mate_pairs_keeps_one_way_missing_and_self_as_not_inline() {
    let book = catalog(
        vec![
            entry("c-1", "h-1", "HX-h1.C01", "h-1/c-2"),
            entry("c-2", "h-1", "HX-h1.C02", ""),
            entry("c-3", "h-1", "HX-h1.C03", "h-1/c-404"),
            entry("c-4", "h-1", "HX-h1.C04", "h-1/c-4"),
        ],
        Vec::new(),
        Vec::new(),
    );
    let pairs = mate_pairs(&book);
    assert_eq!(pairs.len(), 3, "{pairs:?}");
    for pair in &pairs {
        assert!(!pair.inline, "单向 / 悬空 / 自指都不能算中间对接");
    }
    assert!(pairs.iter().any(|pair| pair.state == MateState::OneWay
        && pair.b.as_ref().map(|item| item.id.as_str()) == Some("c-2")));
    assert!(pairs
        .iter()
        .any(|pair| pair.state == MateState::Missing && pair.b.is_none()));
}

// ───────────────────────────── 全路径 ─────────────────────────────

#[test]
fn trace_crosses_a_mate_pair_by_signal() {
    let book = across_harnesses();
    let trace = trace_terminal(&book, "h-1", "c-1", "1");

    // 起点 → 本束导线 → 另一头 → 配对 → 对方孔位 → 对方导线 → 终点
    let stops: Vec<(&str, &str, &str)> = trace
        .hops
        .iter()
        .map(|hop| (hop.connector.as_str(), hop.pin.as_str(), hop.wire.as_str()))
        .collect();
    assert_eq!(
        stops,
        vec![
            ("HX-h1.C01", "1", ""),
            ("HX-h1.C02", "1", "W0001"),
            ("HX-h2.C01", "1", ""),
            ("HX-h2.C02", "1", "W0101"),
        ],
        "{:?}",
        trace.hops
    );
    assert!(trace.hops[2].via_mate(), "跨线束那一站不是导线带过来的");
    assert!(
        trace.notes.iter().any(|item| item.contains("没填配对件")),
        "{:?}",
        trace.notes
    );
}

#[test]
fn trace_stops_when_signal_is_missing_on_the_mate() {
    let mut book = across_harnesses();
    // 对方 1 号孔换成别的信号：路径必须断在这里并说明原因，而不是硬接一个孔
    book.pins
        .insert("h-2/c-3".to_string(), vec![pin("1", PinState::Used, "GND")]);
    let trace = trace_terminal(&book, "h-1", "c-1", "1");
    assert_eq!(trace.hops.len(), 2, "{:?} / {:?}", trace.hops, trace.notes);
    assert!(
        trace.notes.iter().any(|item| item.contains("没有信号")),
        "{:?}",
        trace.notes
    );
}

#[test]
fn trace_uses_pin_map_before_signal() {
    let mut book = across_harnesses();
    // c-2 上 1 号孔在对方是 2 号（非同信号名的映射）
    book.entries.get_mut("h-1/c-2").unwrap().pin_map = "1-2".to_string();
    book.pins.insert(
        "h-2/c-3".to_string(),
        vec![pin("2", PinState::Used, "KL30-2")],
    );
    let trace = trace_terminal(&book, "h-1", "c-1", "1");
    assert_eq!(trace.hops[2].pin, "2", "{:?}", trace.hops);
}

#[test]
fn trace_is_not_fooled_by_a_cycle() {
    let book = catalog(
        vec![
            entry("c-1", "h-1", "HX-h1.C01", "h-1/c-2"),
            entry("c-2", "h-1", "HX-h1.C02", "h-1/c-1"),
        ],
        vec![
            (("h-1", "c-1"), vec![pin("1", PinState::Used, "KL30")]),
            (("h-1", "c-2"), vec![pin("1", PinState::Used, "KL30")]),
        ],
        vec![("h-1", vec![wire("W0001", ("c-1", "1"), ("c-2", "1"))])],
    );
    let trace = trace_terminal(&book, "h-1", "c-1", "1");
    assert!(trace.hops.len() <= 8, "{:?}", trace.hops);
    assert!(
        trace.notes.iter().any(|item| item.contains("环")),
        "{:?}",
        trace.notes
    );
}

#[test]
fn trace_says_so_when_the_pin_has_no_wire() {
    let book = across_harnesses();
    let trace = trace_terminal(&book, "h-1", "c-1", "2");
    assert_eq!(trace.hops.len(), 1);
    assert!(
        trace.notes.iter().any(|item| item.contains("没有导线")),
        "{:?}",
        trace.notes
    );
}

// ───────────────────────────── 器件视角 ─────────────────────────────

#[test]
fn device_groups_collect_connectors_across_harnesses() {
    let mut book = across_harnesses();
    book.entries.get_mut("h-1/c-1").unwrap().device_id = "d-1".to_string();
    book.entries.get_mut("h-2/c-3").unwrap().device_id = "d-1".to_string();

    let devices = vec![Device {
        id: "d-1".to_string(),
        tag: "A1".to_string(),
        name: "ECU".to_string(),
        ..Device::default()
    }];
    let (groups, orphans) = device_groups(&book, &devices);
    assert_eq!(groups.len(), 1);
    let ids: Vec<&str> = groups[0]
        .connectors
        .iter()
        .map(|item| item.id.as_str())
        .collect();
    assert_eq!(ids, vec!["c-1", "c-3"], "跨线束的两个插头挂在同一个器件下");
    assert_eq!(orphans.len(), 2, "没挂器件的接插件要单独留着，不能悄悄丢");
}

#[test]
fn device_groups_keep_connectors_pointing_at_a_deleted_device() {
    let mut book = across_harnesses();
    book.entries.get_mut("h-1/c-1").unwrap().device_id = "d-404".to_string();
    let (groups, orphans) = device_groups(&book, &[]);
    assert!(groups.is_empty());
    assert!(
        orphans.iter().any(|item| item.id == "c-1"),
        "挂在已删器件上要露出来"
    );
}

#[test]
fn device_problems_only_speak_up_when_the_reference_is_broken() {
    let mut book = across_harnesses();
    // 空的（对接件 / 悬空端）和挂对的都不该出声
    book.entries.get_mut("h-1/c-1").unwrap().device_id = "d-1".to_string();
    let devices = vec![Device {
        id: "d-1".to_string(),
        tag: "A1".to_string(),
        ..Device::default()
    }];
    assert!(
        device_problems(&book, &devices).is_empty(),
        "没挂 / 挂对了都不算问题"
    );
}

#[test]
fn device_problems_say_which_connector_points_at_a_missing_device() {
    let mut book = across_harnesses();
    book.entries.get_mut("h-1/c-1").unwrap().device_id = "d-404".to_string();
    let problems = device_problems(&book, &[]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    // 三个信息缺一不可：哪条线束、哪个插头、指向了谁 —— 少一个都要人去翻文件
    assert!(problems[0].contains("h-1"), "{problems:?}");
    assert!(problems[0].contains("HX-h1.C01"), "{problems:?}");
    assert!(problems[0].contains("d-404"), "{problems:?}");
}
