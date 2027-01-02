use super::*;

#[test]
fn decode_utf16be_annotation_text() {
    // "线号 123" 的 UTF-16BE，PDF 里带 FE FF BOM。
    let mut bytes = vec![0xFE, 0xFF];
    for ch in "线号 123".encode_utf16() {
        bytes.extend_from_slice(&ch.to_be_bytes());
    }
    assert_eq!(decode_pdf_string(&bytes), "线号 123");
}

#[test]
fn decode_utf8_bom_text() {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice("左前".as_bytes());
    assert_eq!(decode_pdf_string(&bytes), "左前");
}

#[test]
fn plain_ascii_text_survives() {
    assert_eq!(decode_pdf_string(b"KL30"), "KL30");
}

#[test]
fn rect_union_and_clamp() {
    let a = ReaderRect::from_box(10.0, 20.0, 30.0, 40.0);
    let b = ReaderRect::from_box(-5.0, 35.0, 12.0, 60.0);
    let u = a.union(&b);
    assert_eq!((u.x, u.y, u.x1(), u.y1()), (-5.0, 20.0, 30.0, 60.0));
    let c = u.clamp_to(100.0, 50.0);
    assert_eq!((c.x, c.y, c.x1(), c.y1()), (0.0, 20.0, 30.0, 50.0));
}

#[test]
fn annot_scan_counts_subtypes_and_unknown() {
    let mut scan = AnnotScan {
        total: 0,
        subtypes: Vec::new(),
    };
    scan.record("Square");
    scan.record("FreeText");
    scan.record("Square");
    scan.record("");
    scan.subtypes
        .sort_by(|a, b| b.count.cmp(&a.count).then(a.subtype.cmp(&b.subtype)));
    assert_eq!(scan.total, 4);
    assert_eq!(
        scan.subtypes
            .iter()
            .map(|it| (it.subtype.as_str(), it.count))
            .collect::<Vec<_>>(),
        vec![("Square", 2), ("FreeText", 1), ("未知", 1)]
    );
}

#[test]
fn map_rect_applies_y_flip() {
    // PDF 用户空间 y 向上 → 页面显示 y 向下：高 100 的页面，y=10..30 变 70..90。
    let cov = [1.0, 0.0, 0.0, -1.0, 0.0, 100.0];
    let r = map_rect(cov, hayro::hayro_syntax::object::Rect::new(10.0, 10.0, 30.0, 30.0));
    assert!((r.x - 10.0).abs() < 1e-6);
    assert!((r.y - 70.0).abs() < 1e-6);
    assert!((r.w - 20.0).abs() < 1e-6);
    assert!((r.h - 20.0).abs() < 1e-6);
}
