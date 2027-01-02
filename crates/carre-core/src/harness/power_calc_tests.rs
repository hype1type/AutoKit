//! 电源分配计算单测：负载率口径、下游累计、馈电过载、缺失电流与端子 / 导线复核。

use super::*;
use crate::connector_library::{ConnectorPart, PartFields};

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
        let path = std::env::temp_dir().join(format!("carre-power-calc-{stamp}"));
        std::fs::create_dir_all(&path).expect("建临时目录");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fuse(id: &str, code: &str, rating_ma: Option<u32>, upstream: &str) -> Fuse {
    Fuse {
        id: id.to_string(),
        code: code.to_string(),
        rating_ma,
        upstream: upstream.to_string(),
        ..Fuse::default()
    }
}

fn pin(
    no: &str,
    kind: &str,
    current_ma: Option<u32>,
    fuse_ref: &str,
    ground: &str,
) -> Pin {
    Pin {
        no: no.to_string(),
        state: PinState::Used.as_str().to_string(),
        signal: "SIG".to_string(),
        kind: kind.to_string(),
        current_ma,
        fuse: fuse_ref.to_string(),
        ground: ground.to_string(),
        terminal: "4.8".to_string(),
        wire: Some(50),
        ..Pin::default()
    }
}

fn harness(dir: &std::path::Path, pins: Vec<Pin>) -> Harness {
    let mut item = Harness::new("h-0001", "HX-0101");
    item.place_at(dir.join("h-0001"));
    item.connectors = vec![Connector {
        id: "c-0001".to_string(),
        code: "EN01".to_string(),
        model: "DJ7021-1.5-11".to_string(),
        cavities: pins.len() as u32,
        ..Connector::default()
    }];
    let mut set = PinSet {
        connector: "c-0001".to_string(),
        configs: std::collections::BTreeMap::new(),
    };
    set.configs.insert(PinSet::DEFAULT_CONFIG.to_string(), pins);
    item.save_pins(&set).expect("写孔位");
    item
}

fn library_with_terminal(rated_current_ma: Option<u32>) -> ConnectorLibrary {
    let mut library = ConnectorLibrary::empty();
    let part = ConnectorPart::from_fields(PartFields {
        code: "T-001".to_string(),
        name: "4.8 公端子".to_string(),
        kind: PartKind::Terminal,
        group: "测试".to_string(),
        series: "4.8".to_string(),
        wire_lo: Some(35),
        wire_hi: Some(150),
        rated_current_ma,
        ..PartFields::default()
    });
    library.upsert(part);
    library
}

fn issue_rules(doc: &PowerCalcDoc) -> Vec<&str> {
    doc.issues.iter().map(|item| item.rule.as_str()).collect()
}

#[test]
fn required_rating_follows_load_factor_and_fuse_steps() {
    let profile = PowerCalcProfile::default();
    assert_eq!(profile.load_factor_pct, 70);
    // 截图同一口径：3 W / 10 V ≈ 0.30 A → 必要额定 0.43 A。
    assert_eq!(required_rating_ma(300, &profile), Some(429));
    // 19.33 A → 27.62 A → 下一档标准 30 A。
    let required = required_rating_ma(19_330, &profile);
    assert_eq!(required, Some(27_615));
    assert_eq!(recommended_fuse_ma(required), Some(30_000));
    // 1.0 A → 1.429 A，落到 5 A 档（最小常用档）。
    assert_eq!(recommended_fuse_ma(required_rating_ma(1_000, &profile)), Some(5_000));
}

#[test]
fn downstream_fuses_accumulate_into_upstream_total() {
    let dir = TempDir::new("downstream");
    let item = harness(
        &dir.0,
        vec![
            pin("1", "电源", Some(8_000), "f-0001", ""),
            pin("2", "电源", Some(8_000), "f-0002", ""),
        ],
    );
    let fuses = vec![
        fuse("f-0001", "F01", Some(15_000), "BAT"),
        fuse("f-0002", "F02", Some(10_000), "f-0001"),
    ];
    let doc = calculate_power(
        &[item],
        &fuses,
        &[],
        &[],
        &library_with_terminal(None),
        vec![],
    );
    let f1 = doc.fuses.iter().find(|f| f.fuse.id == "f-0001").unwrap();
    let f2 = doc.fuses.iter().find(|f| f.fuse.id == "f-0002").unwrap();
    assert_eq!(f1.load_ma, 8_000);
    assert_eq!(f1.total_ma, 16_000);
    assert_eq!(f1.child_fuses, vec!["f-0002".to_string()]);
    assert_eq!(f1.status, PowerCalcStatus::Overload);
    assert_eq!(f2.load_ma, 8_000);
    assert_eq!(f2.status, PowerCalcStatus::Ok);
    assert_eq!(f1.required_ma, Some(22_858));
    assert!(issue_rules(&doc).contains(&"fuse-overload"));
    assert_eq!(doc.summary.overloaded_fuses, 1);
}

#[test]
fn feed_rating_detects_total_channel_overload() {
    let dir = TempDir::new("feed");
    let item = harness(
        &dir.0,
        vec![
            pin("1", "电源", Some(9_000), "f-0001", ""),
            pin("2", "电源", Some(9_000), "f-0002", ""),
        ],
    );
    let boxes = vec![DistributionBox {
        id: "box-0001".to_string(),
        code: "BCM".to_string(),
        name: "车身控制器".to_string(),
        feeds: vec![BoxFeed {
            code: "IG1".to_string(),
            upstream: "IG".to_string(),
            upstream_port: String::new(),
            rating_ma: Some(15_000),
        }],
        ..DistributionBox::default()
    }];
    let mut f1 = fuse("f-0001", "F01", Some(10_000), "IG1");
    f1.box_id = "box-0001".to_string();
    f1.feed = "IG1".to_string();
    let mut f2 = fuse("f-0002", "F02", Some(10_000), "IG1");
    f2.box_id = "box-0001".to_string();
    f2.feed = "IG1".to_string();
    let doc = calculate_power(
        &[item],
        &[f1, f2],
        &[],
        &boxes,
        &library_with_terminal(None),
        vec!["h-bad".to_string()],
    );
    let feed = &doc.boxes[0].feeds[0];
    assert_eq!(feed.total_ma, 18_000);
    assert!(feed.overloaded);
    assert_eq!(doc.summary.overloaded_feeds, 1);
    assert_eq!(doc.unreadable, vec!["h-bad".to_string()]);
    assert!(doc
        .issues
        .iter()
        .any(|i| i.rule == "feed-overload" && i.key == "feed-overload:box-0001:IG1"));
}

#[test]
fn missing_current_is_not_treated_as_zero() {
    let dir = TempDir::new("missing");
    let item = harness(&dir.0, vec![pin("1", "电源", None, "f-0001", "")]);
    let fuses = vec![fuse("f-0001", "F01", Some(10_000), "BAT")];
    let doc = calculate_power(
        &[item],
        &fuses,
        &[],
        &[],
        &library_with_terminal(None),
        vec![],
    );
    let calc = &doc.fuses[0];
    assert_eq!(calc.missing_current, 1);
    assert!(!calc.total_complete);
    assert_eq!(calc.required_ma, None);
    assert_eq!(calc.status, PowerCalcStatus::Unknown);
    let missing = doc
        .issues
        .iter()
        .find(|i| i.rule == "fuse-load-missing")
        .expect("缺电流要报");
    assert_eq!(missing.key, "fuse-load-missing:f-0001:h-0001:c-0001:1");
}

#[test]
fn terminal_and_wire_ratings_are_checked_with_stable_keys() {
    let dir = TempDir::new("pin");
    let item = harness(&dir.0, vec![pin("1", "电源", Some(20_000), "f-0001", "")]);
    let fuses = vec![fuse("f-0001", "F01", Some(30_000), "BAT")];
    let doc = calculate_power(
        &[item],
        &fuses,
        &[],
        &[],
        &library_with_terminal(Some(10_000)),
        vec![],
    );
    let rules = issue_rules(&doc);
    assert!(rules.contains(&"pin-terminal-amp"), "{rules:?}");
    assert!(rules.contains(&"pin-wire-amp"), "{rules:?}");
    assert!(doc
        .issues
        .iter()
        .any(|i| i.key == "pin-wire-amp:h-0001:c-0001:1"));
}

#[test]
fn recommended_wire_finds_smallest_bundled_gauge() {
    // 2.5 mm² 成束 18.9 A 扛不住 20 A → 下一档 4.0 mm²（24.5 A）。
    assert_eq!(recommended_wire_for(Some(20_000)), Some(400));
    assert_eq!(recommended_wire_for(Some(8_000)), Some(75));
    assert_eq!(recommended_wire_for(Some(1_000)), Some(35));
    assert_eq!(recommended_wire_for(None), None);
    assert_eq!(recommended_wire_for(Some(50_000)), None);
    assert_eq!(wire_ampacity_ma(Some(400)), Some(24_500));
}

#[test]
fn profile_load_factor_flows_into_requirements_and_issues() {
    let dir = TempDir::new("profile");
    let item = harness(&dir.0, vec![pin("1", "电源", Some(9_000), "f-0001", "")]);
    let fuses = vec![fuse("f-0001", "F01", Some(15_000), "BAT")];
    let library = library_with_terminal(None);

    // 70%：9 A → 12.86 A 必要 → 15 A 够用，不报余量不足。
    let at70 = calculate_power(&[item], &fuses, &[], &[], &library, vec![]);
    assert_eq!(at70.profile.load_factor_pct, 70);
    assert_eq!(at70.fuses[0].required_ma, Some(12_858));
    assert!(!issue_rules(&at70).contains(&"fuse-margin-low"));

    // 50%：9 A → 18 A 必要 → 15 A 低于必要值，必须提示并推荐 20 A。
    let dir2 = TempDir::new("profile2");
    let item2 = harness(&dir2.0, vec![pin("1", "电源", Some(9_000), "f-0001", "")]);
    let at50 = calculate_power_with_profile(
        &[item2],
        &fuses,
        &[],
        &[],
        &library,
        vec![],
        PowerCalcProfile {
            load_factor_pct: 50,
        },
    );
    assert_eq!(at50.profile.load_factor_pct, 50);
    assert_eq!(at50.fuses[0].required_ma, Some(18_000));
    assert_eq!(at50.fuses[0].recommended_fuse_ma, Some(20_000));
    let hit = at50
        .issues
        .iter()
        .find(|issue| issue.rule == "fuse-margin-low")
        .expect("50% 口径下 15 A 低于必要值要报");
    assert!(hit.title.contains("50%"), "{}", hit.title);
}

#[test]
fn empty_fuse_is_spare_and_not_flagged() {
    let dir = TempDir::new("spare");
    let item = harness(&dir.0, vec![]);
    let fuses = vec![fuse("f-0001", "F01", Some(10_000), "BAT")];
    let doc = calculate_power(
        &[item],
        &fuses,
        &[],
        &[],
        &library_with_terminal(None),
        vec![],
    );
    assert_eq!(doc.fuses[0].status, PowerCalcStatus::Spare);
    assert_eq!(doc.summary.spare_fuse_count, 1);
    assert!(doc.issues.is_empty(), "{:?}", doc.issues);
}
