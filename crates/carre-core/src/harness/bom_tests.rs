//! BOM 展开的单测：孔位表 → 物料。

use super::*;

use crate::connector_library::{ConnectorLibrary, ConnectorPart, PartKind};

fn part(code: &str, kind: PartKind, series: &str) -> ConnectorPart {
    let mut item = ConnectorPart::new(code, kind);
    item.series = series.to_string();
    item
}

/// 一套够用的库：一个 6.3 系列防水护套 + 两个线径段的端子 / 防水栓 + 一种盲堵。
fn library() -> ConnectorLibrary {
    let mut connector_library = ConnectorLibrary::empty();

    let mut sheath = part("DJ7021-6.3-21", PartKind::Sheath, "6.3");
    sheath.cavities = Some(6);
    sheath.sealing = "IP67".to_string();
    connector_library.upsert(sheath);

    let mut small = part("DJ621-6.3A", PartKind::Terminal, "6.3");
    small.wire_lo = Some(35);
    small.wire_hi = Some(75);
    connector_library.upsert(small);

    let mut big = part("DJ621-6.3B", PartKind::Terminal, "6.3");
    big.wire_lo = Some(100);
    big.wire_hi = Some(150);
    connector_library.upsert(big);

    let mut seal_s = part("SEAL-S", PartKind::Seal, "6.3");
    seal_s.wire_lo = Some(35);
    seal_s.wire_hi = Some(75);
    connector_library.upsert(seal_s);

    let mut seal_l = part("SEAL-L", PartKind::Seal, "6.3");
    seal_l.wire_lo = Some(100);
    seal_l.wire_hi = Some(150);
    connector_library.upsert(seal_l);

    connector_library.upsert(part("PLUG-6.3", PartKind::Plug, "6.3"));

    connector_library
}

fn connector(model: &str) -> Connector {
    Connector {
        id: "c-0001".to_string(),
        code: "HX-0101.C01".to_string(),
        model: model.to_string(),
        cavities: 6,
        ..Connector::default()
    }
}

fn pin(no: &str, state: PinState, wire: Option<u32>, terminal: &str) -> Pin {
    Pin {
        no: no.to_string(),
        state: state.as_str().to_string(),
        signal: "SIG".to_string(),
        wire,
        terminal: terminal.to_string(),
        ..Pin::default()
    }
}

fn set(pins: Vec<Pin>) -> PinSet {
    let mut set = PinSet {
        connector: "c-0001".to_string(),
        configs: BTreeMap::new(),
    };
    set.configs.insert(PinSet::DEFAULT_CONFIG.to_string(), pins);
    set
}

fn qty(bom: &Bom, kind: &str, code: &str) -> u32 {
    bom.materials
        .iter()
        .find(|item| item.kind == kind && item.code == code)
        .map(|item| item.qty)
        .unwrap_or(0)
}

/// 一个防水护套、6 个孔：3 已用（两种线径）、2 空置、1 预留。
#[test]
fn expands_sheath_terminals_seals_and_plugs() {
    let connector_library = library();
    let connectors = vec![connector("DJ7021-6.3-21")];
    let sets = vec![set(vec![
        pin("1", PinState::Used, Some(35), "6.3"),
        pin("2", PinState::Used, Some(35), "6.3"),
        pin("3", PinState::Used, Some(150), "6.3"),
        pin("4", PinState::Blank, None, ""),
        pin("5", PinState::Blank, None, ""),
        pin("6", PinState::Reserved, None, ""),
    ])];

    let bom = bom_of(&connectors, &sets, &[], &connector_library);
    assert_eq!(qty(&bom, "护套", "DJ7021-6.3-21"), 1);
    assert_eq!(qty(&bom, "端子", "DJ621-6.3A"), 2);
    assert_eq!(qty(&bom, "端子", "DJ621-6.3B"), 1);
    assert_eq!(qty(&bom, "防水栓", "SEAL-S"), 2);
    assert_eq!(qty(&bom, "防水栓", "SEAL-L"), 1);
    // 预留孔不装盲堵 —— 这一条错了就会多买一批用不上的堵头
    assert_eq!(qty(&bom, "盲堵", "PLUG-6.3"), 2);
    assert!(bom.gaps.is_empty(), "{:?}", bom.gaps);

    // 护套排在端子前面（照装配顺序）
    let kinds: Vec<&str> = bom
        .materials
        .iter()
        .map(|item| item.kind.as_str())
        .collect();
    assert_eq!(kinds.first(), Some(&"护套"));
}

/// 空置与预留必须分开：都是「没装端子」，但只有空置要堵。
#[test]
fn reserved_cavities_do_not_need_plugs() {
    let connector_library = library();
    let connectors = vec![connector("DJ7021-6.3-21")];
    let sets = vec![set(vec![
        pin("1", PinState::Reserved, None, ""),
        pin("2", PinState::Reserved, None, ""),
        pin("3", PinState::Blank, None, ""),
    ])];

    let bom = bom_of(&connectors, &sets, &[], &connector_library);
    assert_eq!(qty(&bom, "盲堵", "PLUG-6.3"), 1);
}

/// 没建孔位表时只算护套，而且必须报出来 —— 少了几十颗端子的 BOM 不能当成全的。
#[test]
fn missing_pin_set_only_counts_sheath_and_says_so() {
    let connector_library = library();
    let connectors = vec![connector("DJ7021-6.3-21")];

    let bom = bom_of(&connectors, &[], &[], &connector_library);
    assert_eq!(qty(&bom, "护套", "DJ7021-6.3-21"), 1);
    assert!(bom.materials.len() == 1, "{:?}", bom.materials);
    assert!(
        bom.gaps.iter().any(|gap| gap.contains("还没建孔位表")),
        "{:?}",
        bom.gaps
    );
}

/// 型号查不到 / 指向的不是护套：算不出物料，但要说清是哪一条、为什么。
#[test]
fn unknown_or_wrong_kind_model_is_reported() {
    let connector_library = library();

    let bom = bom_of(&[connector("DJ9999")], &[], &[], &connector_library);
    assert!(bom.materials.is_empty());
    assert!(
        bom.gaps
            .iter()
            .any(|gap| gap.contains("接插件库里没有 DJ9999")),
        "{:?}",
        bom.gaps
    );

    let bom = bom_of(&[connector("DJ621-6.3A")], &[], &[], &connector_library);
    assert!(bom.materials.is_empty());
    assert!(
        bom.gaps.iter().any(|gap| gap.contains("不是护套")),
        "{:?}",
        bom.gaps
    );
}

/// 护套没标防水等级 → 按非防水算，并且明说没算防水栓（不能悄悄少一列物料）。
#[test]
fn sheath_without_sealing_skips_seals_and_says_so() {
    let mut connector_library = library();
    let mut sheath = part("PLAIN-2.8-11", PartKind::Sheath, "2.8");
    sheath.cavities = Some(2);
    connector_library.upsert(sheath);
    let mut terminal = part("T-2.8", PartKind::Terminal, "2.8");
    terminal.wire_lo = Some(35);
    terminal.wire_hi = Some(75);
    connector_library.upsert(terminal);

    let connectors = vec![Connector {
        id: "c-0001".to_string(),
        code: "HX-0101.C01".to_string(),
        model: "PLAIN-2.8-11".to_string(),
        cavities: 2,
        ..Connector::default()
    }];
    let sets = vec![set(vec![
        pin("1", PinState::Used, Some(35), ""),
        pin("2", PinState::Used, Some(35), ""),
    ])];

    let bom = bom_of(&connectors, &sets, &[], &connector_library);
    assert_eq!(qty(&bom, "端子", "T-2.8"), 2);
    assert!(
        !bom.materials.iter().any(|item| item.kind == "防水栓"),
        "非防水护套不该出现防水栓行"
    );
    assert!(
        bom.gaps.iter().any(|gap| gap.contains("没标防水等级")),
        "{:?}",
        bom.gaps
    );
}

/// 孔上填的端子系列只用来收窄候选；同线径有多个时按它挑对那个。
#[test]
fn terminal_series_hint_narrows_the_pick() {
    let mut connector_library = library();
    // 再放一个「同线径、不同系列」的端子：不加提示会挑到件号更小的那个
    let mut other = part("DJ621-2.8A", PartKind::Terminal, "2.8");
    other.wire_lo = Some(35);
    other.wire_hi = Some(75);
    connector_library.upsert(other);

    let connectors = vec![connector("DJ7021-6.3-21")];
    let sets = vec![set(vec![pin("1", PinState::Used, Some(35), "6.3")])];
    let bom = bom_of(&connectors, &sets, &[], &connector_library);
    assert_eq!(qty(&bom, "端子", "DJ621-6.3A"), 1);
    assert_eq!(qty(&bom, "端子", "DJ621-2.8A"), 0);

    // 提示写错（`63` 不在库里）时退回按线径挑，不让整条 BOM 空掉
    let sets = vec![set(vec![pin("1", PinState::Used, Some(35), "63")])];
    let bom = bom_of(&connectors, &sets, &[], &connector_library);
    assert_eq!(
        bom.materials
            .iter()
            .filter(|item| item.kind == "端子")
            .map(|item| item.qty)
            .sum::<u32>(),
        1
    );
}

/// 导线按线径分组：根数、长度合计、长度来源；缺长度的必须报。
#[test]
fn wires_group_by_gauge_and_report_missing_length() {
    let connector_library = library();
    let connectors = vec![connector("DJ7021-6.3-21")];
    let sets = vec![set(vec![
        pin("1", PinState::Used, Some(35), "6.3"),
        pin("2", PinState::Used, Some(35), "6.3"),
    ])];

    let wire = |no: &str, gauge: Option<u32>, length: Option<u32>, src: &str| Wire {
        id: format!("w-{no}"),
        no: no.to_string(),
        wire: gauge,
        length_mm: length,
        length_src: src.to_string(),
        ..Wire::default()
    };
    let wires = vec![
        wire("W0001", Some(35), Some(1200), "实测"),
        wire("W0002", Some(35), Some(800), "计算"),
        wire("W0003", Some(35), None, ""),
        wire("W0004", Some(150), Some(500), ""),
    ];

    let bom = bom_of(&connectors, &sets, &wires, &connector_library);
    assert_eq!(bom.wire_count, 4);
    assert_eq!(bom.wire_length_mm, 2500);
    assert_eq!(bom.wire_no_length, 1);
    assert_eq!(bom.wire_no_src, 1);

    let small = bom
        .materials
        .iter()
        .find(|item| item.kind == "导线" && item.code == "0.35 mm²")
        .expect("0.35 那一行");
    assert_eq!(small.qty, 3);
    assert_eq!(small.length_mm, 2000);
    assert_eq!(small.remark, vec!["实测", "计算"]);

    assert!(
        bom.gaps.iter().any(|gap| gap.contains("没有长度")),
        "{:?}",
        bom.gaps
    );
    assert!(
        bom.gaps.iter().any(|gap| gap.contains("没写来源")),
        "{:?}",
        bom.gaps
    );
}

/// 线径标签：存的是 `mm² × 100`，显示时要还原，且不留多余的零。
#[test]
fn wire_label_restores_square_millimetres() {
    assert_eq!(wire_label(Some(35)), "0.35 mm²");
    assert_eq!(wire_label(Some(150)), "1.5 mm²");
    assert_eq!(wire_label(Some(100)), "1 mm²");
    assert_eq!(wire_label(Some(250)), "2.5 mm²");
    assert_eq!(wire_label(None), "线径未定");
}

/// CSV：带 BOM（否则 Excel 中文乱码）、表头固定、有逗号的单元格要加引号。
#[test]
fn csv_has_bom_header_and_escapes() {
    let connector_library = library();
    let connectors = vec![connector("DJ7021-6.3-21")];
    let sets = vec![set(vec![pin("1", PinState::Used, Some(35), "6.3")])];
    let mut bom = bom_of(&connectors, &sets, &[], &connector_library);
    // 用半角逗号测：全角逗号不是 CSV 分隔符，本来就不该加引号
    bom.gaps.push("某条缺项, 里面有逗号".to_string());

    let csv = to_csv(&bom);
    assert!(csv.starts_with('\u{feff}'), "缺 UTF-8 BOM");
    assert!(csv.contains("类别,件号,名称,数量,单位,长度合计(mm),用在哪,备注"));
    assert!(csv.contains("DJ7021-6.3-21"));
    // 缺项里的逗号会被包起来，不会多切一列
    assert!(csv.contains("\"某条缺项, 里面有逗号\""));
    assert!(csv.contains("# 缺项 1 条"));
}
