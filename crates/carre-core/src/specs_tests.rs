use super::*;

#[test]
fn length_checks_are_conservative() {
    assert_eq!(check_length("20 ~ 50", "30"), Some(true));
    assert_eq!(check_length("20 ~ 50", "60"), Some(false));
    assert_eq!(check_length("≥20", "20"), Some(true));
    assert_eq!(check_length("≤50", "80"), Some(false));
    assert_eq!(check_length("10,12,16", "12"), Some(true));
    assert_eq!(check_length("10,12,16", "14"), None);
    assert_eq!(check_length("20", "20"), Some(true));
    assert_eq!(check_length("20", "21"), None);
    assert_eq!(check_length("由工艺控制", "20"), None);
}

#[test]
fn coverage_counts_slots() {
    let c = Coverage {
        total: 10,
        part: 8,
        spec: 5,
        tech: 2,
        any: 9,
    };
    assert_eq!(c.missing(), 1);
    // 三槽位共 30 个「格子」，填了 15 个
    assert!((c.ratio() - 0.5).abs() < 1e-6);
    assert_eq!(Coverage::default().ratio(), 0.0);
}

#[test]
fn size_code_splits_by_layout() {
    let part = serde_json::json!({
        "尺寸代号构成": [{"段": "d", "位数": 2}, {"段": "L", "位数": 2}]
    });
    let seg = split_size_code(&part, "0616");
    assert_eq!(seg.get("d").map(|s| s.as_str()), Some("6"));
    assert_eq!(seg.get("L").map(|s| s.as_str()), Some("16"));
    assert!(split_size_code(&part, "06").is_empty());
}

#[test]
fn row_match_prefers_longest_prefix() {
    let table = serde_json::json!({
        "行键列": "规格代号",
        "列": [{"键": "规格代号", "表头": ["规格"]}],
        "行": [{"规格代号": "0"}, {"规格代号": "06"}]
    });
    let row = match_row(&table, "0616").unwrap();
    assert_eq!(cell(row, "规格代号"), "06");
}
