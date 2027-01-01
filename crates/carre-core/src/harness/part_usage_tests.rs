//! 接插件物料使用关系 / 变更影响预览的单测。

use std::collections::BTreeMap;

use super::*;
use crate::connector_library::{
    ConnectorLibrary, ConnectorPart, PartKind, PartSpec, SealSpec, SheathSpec, TerminalSpec,
};

fn library() -> ConnectorLibrary {
    let mut lib = ConnectorLibrary::empty();
    let mut sheath = ConnectorPart::new("DJ7021-6.3-21", PartKind::Sheath);
    sheath.series = "6.3".into();
    sheath.spec = PartSpec::Sheath(SheathSpec {
        cavities: Some(4),
        gender: String::new(),
        sealing: "IP67".into(),
    });
    lib.upsert(sheath);

    for (code, lo, hi) in [("DJ621-6.3A", 35, 75), ("DJ621-6.3B", 100, 150)] {
        let mut terminal = ConnectorPart::new(code, PartKind::Terminal);
        terminal.series = "6.3".into();
        terminal.spec = PartSpec::Terminal(TerminalSpec {
            gender: String::new(),
            wire_lo: Some(lo),
            wire_hi: Some(hi),
            rated_current_ma: None,
            fits: Vec::new(),
        });
        lib.upsert(terminal);
    }
    let mut seal = ConnectorPart::new("SEAL-S", PartKind::Seal);
    seal.series = "6.3".into();
    seal.spec = PartSpec::Seal(SealSpec {
        wire_lo: Some(35),
        wire_hi: Some(75),
        fits: Vec::new(),
    });
    lib.upsert(seal);
    lib
}

fn sample_harness() -> (Harness, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "carre-part-usage-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut harness = Harness::new("h-0001", "HX-01");
    harness.name = "发动机线束".into();
    harness.connectors.push(Connector {
        id: "c-0001".into(),
        code: "HX-0101".into(),
        model: "DJ7021-6.3-21".into(),
        cavities: 4,
        ..Connector::default()
    });
    harness.place_at(dir.clone());
    let pins = vec![
        Pin {
            no: "1".into(),
            state: "已用".into(),
            signal: "KL30".into(),
            wire: Some(35),
            terminal: "6.3".into(),
            ..Pin::default()
        },
        Pin {
            no: "2".into(),
            state: "已用".into(),
            signal: "GND".into(),
            wire: Some(150),
            terminal: "6.3".into(),
            ..Pin::default()
        },
        Pin {
            no: "3".into(),
            state: "空置".into(),
            ..Pin::default()
        },
    ];
    let mut configs = BTreeMap::new();
    configs.insert(PinSet::DEFAULT_CONFIG.to_string(), pins);
    harness
        .save_pins(&PinSet {
            connector: "c-0001".into(),
            configs,
        })
        .unwrap();
    (harness, dir)
}

#[test]
fn usage_separates_direct_sheath_and_bom_derived_terminal() {
    let lib = library();
    let (harness, dir) = sample_harness();

    let sheath = part_usage("DJ7021-6.3-21", std::slice::from_ref(&harness), &lib);
    assert_eq!(sheath.direct.len(), 1);
    assert_eq!(sheath.direct[0].place, "HX-01 · HX-0101");
    assert_eq!(sheath.connector_count, 1);
    assert!(sheath.derived.is_empty());
    assert!(sheath.direct[0].detail.contains("孔位 2/3 已用"));

    let terminal = part_usage("DJ621-6.3A", std::slice::from_ref(&harness), &lib);
    assert!(terminal.direct.is_empty());
    assert_eq!(terminal.derived.len(), 1);
    assert_eq!(terminal.derived[0].qty, 1);
    assert!(terminal.derived[0].place.contains("HX-0101"));
    assert_eq!(terminal.total_qty, 1);

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn change_preview_reports_bom_diff_when_terminal_range_changes() {
    let lib = library();
    let (harness, dir) = sample_harness();
    let original = lib.get("DJ621-6.3A").unwrap().clone();
    let mut draft = original;
    // 把 0.35 端子收窄到 0.2–0.3：原来选它的孔算不出来了。
    if let PartSpec::Terminal(ref mut spec) = draft.spec {
        spec.wire_hi = Some(30);
    }

    let preview = preview_part_change(&draft, std::slice::from_ref(&harness), &lib);
    assert_eq!(preview.references.len(), 1);
    assert!(preview.change_count >= 1, "{:?}", preview.changes);
    let lines = &preview.changes[0].lines;
    assert!(
        lines.iter().any(|line| line.contains("DJ621-6.3A")),
        "{:?}",
        lines
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn delete_impact_includes_bom_derived_fittings() {
    let lib = library();
    let (harness, dir) = sample_harness();
    let impact = part_impact_full(std::slice::from_ref(&harness), &lib, "DJ621-6.3A");
    assert!(
        impact
            .items
            .iter()
            .any(|item| item.kind == "物料清单" && item.detail.contains("端子")),
        "{:?}",
        impact.items
    );
    assert!(impact.broken_count() >= 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn usage_and_preview_serialize_camel_case_for_frontend() {
    let lib = library();
    let (harness, dir) = sample_harness();

    let usage = part_usage("DJ621-6.3A", std::slice::from_ref(&harness), &lib);
    let json = serde_json::to_value(&usage).unwrap();
    assert!(json.get("harnessCount").is_some(), "{json}");
    assert!(json.get("connectorCount").is_some(), "{json}");
    assert!(json.get("totalQty").is_some(), "{json}");
    assert!(json.get("harness_count").is_none(), "{json}");
    assert!(json["derived"][0].get("harnessCode").is_some(), "{json}");
    assert!(json["derived"][0].get("harness_code").is_none(), "{json}");

    let original = lib.get("DJ621-6.3A").unwrap().clone();
    let mut draft = original;
    if let PartSpec::Terminal(ref mut spec) = draft.spec {
        spec.wire_hi = Some(30);
    }
    let preview = preview_part_change(&draft, std::slice::from_ref(&harness), &lib);
    let json = serde_json::to_value(&preview).unwrap();
    assert!(json.get("changeCount").is_some(), "{json}");
    assert!(json.get("change_count").is_none(), "{json}");
    assert!(json["changes"][0].get("harnessCode").is_some(), "{json}");
    assert!(json["changes"][0].get("harness_code").is_none(), "{json}");

    let _ = std::fs::remove_dir_all(dir);
}
