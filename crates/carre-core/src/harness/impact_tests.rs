//! 变更影响的单测。
//!
//! 这里钉住的是**「漏报」**：多报一条最多让人多看一眼，漏报一条就等于没做。
//! 尤其是跨线束那两类 —— 删完本束一身干净，另一条线束的连接分区红一片。

use super::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// 临时目录（导线和孔位都要落盘才读得出来）。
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
        let path = std::env::temp_dir().join(format!("carre-impact-{stamp}"));
        std::fs::create_dir_all(&path).expect("建临时目录");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn connector(id: &str, code: &str, device: &str, mate: &str) -> Connector {
    Connector {
        id: id.to_string(),
        code: code.to_string(),
        device_id: device.to_string(),
        model: "DJ7021-1.5-11".to_string(),
        cavities: 2,
        mate: mate.to_string(),
        ..Connector::default()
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

fn harness(id: &str, code: &str, connectors: Vec<Connector>, dir: &std::path::Path) -> Harness {
    let mut item = Harness::new(id, code);
    item.path = Some(dir.to_path_buf());
    item.connectors = connectors;
    item
}

fn node(id: &str, connector: &str, name: &str) -> Node {
    Node {
        id: id.to_string(),
        kind: NodeKind::Connector.as_str().to_string(),
        connector: connector.to_string(),
        name: name.to_string(),
        remark: String::new(),
        coord: String::new(),
    }
}

/// 一个填了信号名的孔位表。
fn pins_with_signal(connector: &str, signal: &str) -> PinSet {
    let mut configs = BTreeMap::new();
    configs.insert(
        PinSet::DEFAULT_CONFIG.to_string(),
        vec![Pin {
            no: "1".into(),
            signal: signal.into(),
            ..Pin::default()
        }],
    );
    PinSet {
        connector: connector.to_string(),
        configs,
    }
}

fn kinds(impact: &Impact) -> Vec<(&str, &str)> {
    impact
        .items
        .iter()
        .map(|item| (item.kind.as_str(), item.level.as_str()))
        .collect()
}

// ─────────────────────────── 接插件 ───────────────────────────

#[test]
fn connector_reports_wire_mate_node_and_pins() {
    let dir = TempDir::new("connector");
    let mut first = harness(
        "h-0001",
        "HX-0101",
        vec![
            connector("c-0001", "HX-0101.C01", "", ""),
            connector("c-0002", "HX-0101.C02", "", ""),
        ],
        &dir.0,
    );
    first.nodes.push(node("n-1", "c-0001", "前舱插头"));
    first
        .save_wires(&[wire("W0001", ("c-0001", "1"), ("c-0002", "2"))])
        .expect("存导线");
    first
        .save_pins(&pins_with_signal("c-0001", "KL30"))
        .expect("存孔位");

    // 另一条线束的接插件配对到 c-0001
    let second = harness(
        "h-0002",
        "HX-0102",
        vec![connector("c-0001", "HX-0102.C01", "", "h-0001/c-0001")],
        &dir.0,
    );
    let book = MateCatalog::of(&[first.clone(), second]);

    let impact = connector_impact(&first, &book, "c-0001");
    assert_eq!(impact.target, "HX-0101.C01");
    assert_eq!(impact.broken_count(), 3, "导线 + 配对件 + 走向节点");
    assert_eq!(
        kinds(&impact),
        vec![
            ("导线", "断引用"),
            ("配对件", "断引用"),
            ("走向节点", "断引用"),
            ("孔位", "一起没了"),
        ]
    );

    // 导线那条要说清「从哪儿到哪儿」，只写线号等于让人自己去翻
    let line = &impact.items[0];
    assert_eq!(line.place, "HX-0101 · W0001");
    assert_eq!(line.detail, "HX-0101.C01:1 → HX-0101.C02:2");

    // 配对件那条要指到**对方**（本束的那个是自己，跳过）
    assert_eq!(impact.items[1].place, "HX-0102 · HX-0102.C01");
    assert_eq!(impact.items[2].place, "HX-0101 · 前舱插头");
    assert!(impact.items[3].detail.contains("1 个孔"));
}

#[test]
fn connector_with_nothing_on_it_is_clear() {
    let dir = TempDir::new("clear");
    let item = harness(
        "h-0001",
        "HX-0101",
        vec![connector("c-0001", "HX-0101.C01", "", "")],
        &dir.0,
    );
    let book = MateCatalog::of(std::slice::from_ref(&item));
    let impact = connector_impact(&item, &book, "c-0001");
    assert!(impact.is_clear(), "{:?}", impact.items);
    assert_eq!(impact.broken_count(), 0);
}

#[test]
fn empty_pins_are_not_worth_mentioning() {
    let dir = TempDir::new("empty-pins");
    let item = harness(
        "h-0001",
        "HX-0101",
        vec![connector("c-0001", "HX-0101.C01", "", "")],
        &dir.0,
    );
    // 铺了空表（孔号在、信号名全空）不算「会丢东西」—— 全是空表，没什么可丢
    item.save_pins(&pins_with_signal("c-0001", ""))
        .expect("存孔位");
    let book = MateCatalog::of(std::slice::from_ref(&item));
    assert!(connector_impact(&item, &book, "c-0001").is_clear());
}

// ─────────────────────────── 器件 ───────────────────────────

#[test]
fn device_reports_connectors_across_harnesses() {
    let dir = TempDir::new("device");
    let first = harness(
        "h-0001",
        "HX-0101",
        vec![connector("c-0001", "HX-0101.C01", "dv-0001", "")],
        &dir.0,
    );
    let second = harness(
        "h-0002",
        "HX-0102",
        vec![
            connector("c-0001", "HX-0102.C01", "dv-0001", ""),
            connector("c-0002", "HX-0102.C02", "", ""),
        ],
        &dir.0,
    );
    let book = MateCatalog::of(&[first, second]);
    let device = Device {
        id: "dv-0001".into(),
        tag: "K3".into(),
        name: "启动继电器".into(),
        ..Device::default()
    };

    let impact = device_impact(&book, &device);
    // 器件是跨线束的：两条线束各挂一个，漏一条就删出两个孤儿
    assert_eq!(impact.broken_count(), 2);
    assert_eq!(impact.target, "K3 启动继电器");
    let places: Vec<&str> = impact
        .items
        .iter()
        .map(|item| item.place.as_str())
        .collect();
    assert_eq!(
        places,
        vec!["HX-0101 · HX-0101.C01", "HX-0102 · HX-0102.C01"]
    );
}

#[test]
fn device_without_connectors_is_clear() {
    let dir = TempDir::new("device-clear");
    let item = harness(
        "h-0001",
        "HX-0101",
        vec![connector("c-0001", "HX-0101.C01", "", "")],
        &dir.0,
    );
    let book = MateCatalog::of(std::slice::from_ref(&item));
    let device = Device {
        id: "dv-0001".into(),
        ..Device::default()
    };
    assert!(device_impact(&book, &device).is_clear());
}

// ─────────────────────────── 线束 ───────────────────────────

#[test]
fn harness_reports_outside_mates_and_own_contents() {
    let dir = TempDir::new("harness");
    let first = harness(
        "h-0001",
        "HX-0101",
        vec![
            connector("c-0001", "HX-0101.C01", "", ""),
            connector("c-0002", "HX-0101.C02", "", ""),
        ],
        &dir.0,
    );
    // 对端在另一条线束里配到本束的 c-0002
    let second = harness(
        "h-0002",
        "HX-0102",
        vec![connector("c-0001", "HX-0102.C01", "", "h-0001/c-0002")],
        &dir.0,
    );
    let book = MateCatalog::of(&[first.clone(), second]);

    let impact = harness_impact(&first, &book);
    assert_eq!(impact.target, "HX-0101");
    assert_eq!(impact.broken_count(), 1, "只有一条外部配对");
    assert_eq!(impact.items[0].place, "HX-0102 · HX-0102.C01");

    let lost = impact
        .items
        .iter()
        .find(|item| item.level == ImpactLevel::Lost)
        .expect("要说清整束会消失什么");
    assert_eq!(lost.kind, "线束内容");
    assert!(lost.detail.contains("2 个接插件"), "{}", lost.detail);
}

#[test]
fn empty_harness_has_nothing_to_lose() {
    let dir = TempDir::new("harness-empty");
    let item = harness("h-0001", "HX-0101", Vec::new(), &dir.0);
    let book = MateCatalog::of(std::slice::from_ref(&item));
    assert!(harness_impact(&item, &book).is_clear());
}

// ─────────────────────────── 接插件库条目 ───────────────────────────

#[test]
fn part_reports_connectors_using_it_as_model() {
    let dir = TempDir::new("part");
    let mut first = harness(
        "h-0001",
        "HX-0101",
        vec![connector("c-0001", "HX-0101.C01", "", "")],
        &dir.0,
    );
    // 件号比较忽略大小写：库里存的是大写，草稿里敲成小写也是同一个件
    first.connectors[0].model = "dj7021-1.5-11".into();
    let second = harness(
        "h-0002",
        "HX-0102",
        vec![connector("c-0002", "HX-0102.C02", "", "")],
        &dir.0,
    );
    let book = MateCatalog::of(&[first, second]);

    let impact = part_impact("DJ7021-1.5-11", &book);
    // 两条线束都用这个型号：一条存大写、一条存小写，都得算上
    assert_eq!(impact.broken_count(), 2);
    assert_eq!(impact.items[0].place, "HX-0101 · HX-0101.C01");
    assert!(impact.items[0].detail.contains("物料清单"));
}

#[test]
fn part_nobody_uses_is_clear() {
    let dir = TempDir::new("part-clear");
    let item = harness(
        "h-0001",
        "HX-0101",
        vec![connector("c-0001", "HX-0101.C01", "", "")],
        &dir.0,
    );
    let book = MateCatalog::of(std::slice::from_ref(&item));
    assert!(part_impact("DJ621", &book).is_clear());
}

#[test]
fn device_impact_full_reports_logical_wires_and_upstream_refs() {
    let dir = TempDir::new("device-full");
    let item = harness(
        "h-0001",
        "HX-0101",
        vec![connector("c-0001", "HX-0101.C01", "", "")],
        &dir.0,
    );
    let book = MateCatalog::of(std::slice::from_ref(&item));
    let device = Device {
        id: "d-bat".into(),
        tag: "BT1".into(),
        name: "蓄电池".into(),
        ..Device::default()
    };
    let wires = vec![LogicalWire {
        id: "lw-1".into(),
        code: "W01".into(),
        from_device: "d-bat".into(),
        from_port: "B+".into(),
        to_device: "d-lamp".into(),
        to_port: "+".into(),
        remark: String::new(),
    }];
    let fuses = vec![Fuse {
        id: "f-1".into(),
        code: "F01".into(),
        upstream_port: "d-bat:B+".into(),
        ..Default::default()
    }];
    let boxes = vec![DistributionBox {
        id: "box-1".into(),
        code: "IP-1".into(),
        feeds: vec![BoxFeed {
            code: "BAT".into(),
            upstream: "BAT".into(),
            upstream_port: "d-bat:B+".into(),
        rating_ma: None,
        }],
        ..Default::default()
    }];
    let impact = device_impact_full(&book, &device, &wires, &fuses, &boxes);
    assert_eq!(impact.broken_count(), 3);
    assert!(impact.items.iter().any(|item| item.kind == "逻辑导线"));
    assert!(impact.items.iter().any(|item| item.kind == "上游端口" && item.place.contains("F01")));
    assert!(impact.items.iter().any(|item| item.kind == "上游端口" && item.place.contains("IP-1")));
    assert!(device_impact_full(&book, &device, &[], &[], &[]).is_clear());
}
