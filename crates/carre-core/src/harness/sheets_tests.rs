//! 图页标注与反向索引的单测。
//!
//! 这里钉住的是**「图页继承」这条链**：接插件标错一处不要紧（看得见），
//! 但导线继承错了是看不出来的 —— 图上导线照样画着，反查却指向另一页。

use super::*;

/// 临时目录（导线要落盘才读得出来）。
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
        let path = std::env::temp_dir().join(format!("carre-sheets-{stamp}"));
        std::fs::create_dir_all(&path).expect("建临时目录");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn connector(id: &str, code: &str, device: &str, sheets: &[&str]) -> Connector {
    Connector {
        id: id.to_string(),
        code: code.to_string(),
        device_id: device.to_string(),
        model: "DJ7021-1.5-11".to_string(),
        cavities: 2,
        sheets: sheets.iter().map(|item| item.to_string()).collect(),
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

// ───────────────────────────── 解析 ─────────────────────────────

#[test]
fn parses_sheet_ref() {
    let sheet = parse_sheet("HX-0101-00/2").expect("应能解析");
    assert_eq!(sheet.code, "HX-0101-00");
    assert_eq!(sheet.page, "2");

    // 页次可省：单页图只写图号
    let sheet = parse_sheet("HX-0101-00").expect("应能解析");
    assert_eq!(sheet.code, "HX-0101-00");
    assert_eq!(sheet.page, "");
}

#[test]
fn rejects_sheet_without_code() {
    // `/2` 是「第 2 页，但没说是哪张图」—— 这种必须报出来，不能当成整张图
    assert_eq!(parse_sheet("/2"), None);
    assert_eq!(parse_sheet("   "), None);
}

#[test]
fn ref_does_not_keep_trailing_slash() {
    assert_eq!(sheet_ref("HX-0101-00", ""), "HX-0101-00");
    assert_eq!(sheet_ref("HX-0101-00", "2"), "HX-0101-00/2");
    assert_eq!(sheet_ref(" HX-0101-00 ", " 2 "), "HX-0101-00/2");
}

#[test]
fn labels_read_like_chinese() {
    assert_eq!(sheet_label("HX-0101-00/2"), "HX-0101-00 第 2 页");
    assert_eq!(sheet_label("HX-0101-00"), "HX-0101-00");
    // 解析不了就原样给 —— 界面不能把证据吞掉
    assert_eq!(sheet_label("/2"), "/2");
}

// ───────────────────────────── 继承 ─────────────────────────────

#[test]
fn wire_inherits_both_ends() {
    let dir = TempDir::new("inherit");
    let item = harness(
        "h-0001",
        "HX-0101",
        vec![
            connector("c-0001", "HX-0101.C01", "", &["HX-0101-00/1"]),
            connector("c-0002", "HX-0101.C02", "", &["HX-0101-00/3"]),
        ],
        &dir.0,
    );
    let line = wire("W0001", ("c-0001", "1"), ("c-0002", "2"));
    assert_eq!(
        wire_sheets(&line, &item),
        vec!["HX-0101-00 第 1 页", "HX-0101-00 第 3 页"]
    );
}

#[test]
fn wire_dedupes_same_sheet_on_both_ends() {
    let dir = TempDir::new("dedupe");
    let item = harness(
        "h-0001",
        "HX-0101",
        vec![
            connector("c-0001", "C01", "", &["HX-0101-00/1"]),
            connector("c-0002", "C02", "", &["HX-0101-00/1"]),
        ],
        &dir.0,
    );
    let line = wire("W0001", ("c-0001", "1"), ("c-0002", "2"));
    assert_eq!(wire_sheets(&line, &item), vec!["HX-0101-00 第 1 页"]);
}

// ───────────────────────────── 校验 ─────────────────────────────

#[test]
fn reports_unreadable_and_duplicate_sheets() {
    let dir = TempDir::new("problems");
    let item = harness(
        "h-0001",
        "HX-0101",
        vec![connector(
            "c-0001",
            "HX-0101.C01",
            "",
            &["HX-0101-00/1", "HX-0101-00/1", "/2", ""],
        )],
        &dir.0,
    );
    let problems = sheet_problems(&item);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems.iter().any(|text| text.contains("标了两遍")));
    assert!(problems.iter().any(|text| text.contains("看不懂")));
}

#[test]
fn unchanged_connector_has_no_problems() {
    // 不标图页不是错：不是每个接插件都在图上单独画了一页
    let dir = TempDir::new("clean");
    let item = harness(
        "h-0001",
        "HX-0101",
        vec![connector("c-0001", "C01", "", &[])],
        &dir.0,
    );
    assert!(sheet_problems(&item).is_empty());
}

// ───────────────────────────── 反查 ─────────────────────────────

/// 两束：`h-0001` 两个接插件画在同一张图的两页，`h-0002` 一个接插件画在第二张图。
fn two_harnesses(dir: &std::path::Path) -> Vec<Harness> {
    let first = harness(
        "h-0001",
        "HX-0101",
        vec![
            connector("c-0001", "HX-0101.C01", "dv-0001", &["HX-0101-00/1"]),
            connector("c-0002", "HX-0101.C02", "", &["HX-0101-00/3"]),
        ],
        dir,
    );
    // 一根线，两端都在 HX-0101-00 上（不同页）—— 统计图号时只能算一次
    first
        .save_wires(&[wire("W0001", ("c-0001", "1"), ("c-0002", "2"))])
        .expect("存导线");

    let second = harness(
        "h-0002",
        "HX-0102",
        vec![connector("c-0001", "HX-0102.C01", "", &["HX-0101-00/2"])],
        dir,
    );
    vec![first, second]
}

fn device() -> Device {
    Device {
        id: "dv-0001".to_string(),
        tag: "K3".to_string(),
        name: "点火继电器".to_string(),
        location: "前舱保险盒".to_string(),
        coord: "X120 Y340 Z-80".to_string(),
        ..Device::default()
    }
}

#[test]
fn index_counts_connectors_and_wires_per_sheet() {
    let dir = TempDir::new("index-sheets");
    let list = two_harnesses(&dir.0);
    let doc = build_index(&list, &[device()]);

    let sheet = doc
        .sheets
        .iter()
        .find(|item| item.code == "HX-0101-00")
        .expect("应有这张图");
    // 两个接插件跨两条线束，都画在这张图上
    assert_eq!(sheet.connectors, 3);
    assert_eq!(sheet.harnesses, vec!["HX-0101", "HX-0102"]);
    // 一根线两端同图不同页：按图号只算一次
    assert_eq!(sheet.wires, 1);
}

#[test]
fn index_entry_carries_place_from_device() {
    let dir = TempDir::new("index-place");
    let list = two_harnesses(&dir.0);
    let doc = build_index(&list, &[device()]);

    let entry = doc
        .entries
        .iter()
        .find(|item| item.kind == "接插件" && item.title == "HX-0101.C01")
        .expect("应有接插件条目");
    assert!(entry.place.contains("前舱保险盒"), "{}", entry.place);
    assert!(entry.place.contains("X120"), "{}", entry.place);
    assert_eq!(entry.sheets, vec!["HX-0101-00 第 1 页"]);
    // 搜索串里要能搜到编号、图号、器件名（大小写都行）
    assert!(entry.search.contains("hx-0101.c01"));
    assert!(entry.search.contains("点火继电器"));
}

#[test]
fn wire_entry_inherits_sheets() {
    let dir = TempDir::new("index-wire");
    let list = two_harnesses(&dir.0);
    let doc = build_index(&list, &[device()]);

    let entry = doc
        .entries
        .iter()
        .find(|item| item.kind == "导线" && item.title == "W0001")
        .expect("应有导线条目");
    assert_eq!(entry.sheets.len(), 2, "{:?}", entry.sheets);
    // 两端按「编号:孔号」显示，图纸上认的就是这个
    assert!(
        entry.subtitle.contains("HX-0101.C01:1"),
        "{}",
        entry.subtitle
    );
}

#[test]
fn device_entry_lists_every_harness_it_touches() {
    let dir = TempDir::new("index-device");
    let list = two_harnesses(&dir.0);
    let doc = build_index(&list, &[device()]);

    let entry = doc
        .entries
        .iter()
        .find(|item| item.kind == "器件")
        .expect("应有器件条目");
    assert_eq!(entry.title, "K3");
    assert_eq!(entry.harness_code, "HX-0101");
    assert_eq!(entry.sheets, vec!["HX-0101-00 第 1 页"]);
}
