use super::*;
use crate::connector_library::ConnectorLibrary;
use crate::harness::{bom_of_with_extras, NodeKind, Segment};

fn seg(id: &str, length: Option<u32>) -> Segment {
    Segment {
        id: id.to_string(),
        from: "n-1".to_string(),
        to: "n-2".to_string(),
        length_mm: length,
        length_src: "实测".to_string(),
        wrap: "胶带".to_string(),
        dir: String::new(),
    }
}

fn fixed(segment: &str, pos: Option<u32>, code: &str) -> FixedPoint {
    FixedPoint {
        segment_id: segment.to_string(),
        position_mm: pos,
        kind: "卡扣".to_string(),
        code: code.to_string(),
        name: "线夹".to_string(),
        ..FixedPoint::default()
    }
}

#[test]
fn normalize_assigns_sequential_ids_and_keeps_existing_max() {
    let mut fixed = vec![
        FixedPoint {
            id: "fp-0007".to_string(),
            ..fixed("s1", None, "A")
        },
        FixedPoint::default(),
        FixedPoint {
            kind: "  ".to_string(),
            code: " B ".to_string(),
            ..FixedPoint::default()
        },
    ];
    let mut prot = vec![Protection {
        material: "  ".to_string(),
        ..Protection::default()
    }];
    let mut att = vec![Attachment {
        qty: 0,
        unit: " ".to_string(),
        code: "X".to_string(),
        ..Attachment::default()
    }];
    normalize_extras(&mut fixed, &mut prot, &mut att);
    assign_extra_ids(&mut fixed, &mut prot, &mut att);
    assert_eq!(fixed[0].id, "fp-0007");
    assert_eq!(fixed[1].id, "fp-0008");
    assert_eq!(fixed[2].id, "fp-0009");
    assert_eq!(fixed[1].kind, "卡扣");
    assert_eq!(fixed[2].code, "B");
    assert_eq!(prot[0].id, "pr-0001");
    assert_eq!(prot[0].material, "胶带");
    assert_eq!(att[0].id, "at-0001");
    assert_eq!(att[0].kind, "附件");
    assert_eq!(att[0].qty, 1);
    assert_eq!(att[0].unit, "个");
}

#[test]
fn extras_problems_catches_missing_segment_and_out_of_range_mileage() {
    let segs = vec![seg("s1", Some(300))];
    let mut f = fixed("s1", Some(120), "C01");
    assert!(extras_problems(&[f.clone()], &[], &[], &segs).is_empty());
    f.segment_id = "missing".to_string();
    assert!(extras_problems(&[f], &[], &[], &segs)[0].contains("没选分支段"));

    let mut too_far = fixed("s1", Some(301), "C01");
    assert!(extras_problems(&[too_far.clone()], &[], &[], &segs)[0].contains("超出了"));
    too_far.position_mm = None;
    assert!(extras_problems(&[too_far], &[], &[], &segs).is_empty());

    let bad_prot = Protection {
        segment_id: "s1".to_string(),
        start_mm: Some(200),
        end_mm: Some(100),
        material: "波纹管".to_string(),
        spec: "Φ10".to_string(),
        ..Protection::default()
    };
    assert!(extras_problems(&[], &[bad_prot], &[], &segs)[0].contains("必须小于"));
    let over = Protection {
        segment_id: "s1".to_string(),
        start_mm: Some(0),
        end_mm: Some(400),
        material: "胶带".to_string(),
        overlap_pct: Some(150),
        ..Protection::default()
    };
    let all = extras_problems(&[], &[over], &[], &segs);
    assert!(all.iter().any(|p| p.contains("终点")));
    assert!(all.iter().any(|p| p.contains("搭接率")));

    let att = Attachment::default();
    assert!(extras_problems(&[], &[], &[att], &segs)[0].contains("既没有件号也没有名称"));
}

#[test]
fn extras_round_trip_through_meta_json() {
    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.fixed_points = vec![FixedPoint {
        id: "fp-0001".to_string(),
        segment_id: "s1".to_string(),
        position_mm: Some(50),
        kind: "扎带".to_string(),
        code: "ZT-001".to_string(),
        name: "扎带".to_string(),
        orientation: "朝下".to_string(),
        remark: "备注".to_string(),
    }];
    harness.protections = vec![Protection {
        id: "pr-0001".to_string(),
        segment_id: "s1".to_string(),
        start_mm: Some(0),
        end_mm: Some(120),
        material: "胶带".to_string(),
        spec: "PVC".to_string(),
        color: "黑".to_string(),
        overlap_pct: Some(50),
        remark: String::new(),
    }];
    harness.attachments = vec![Attachment {
        id: "at-0001".to_string(),
        kind: "支架".to_string(),
        code: "BR-01".to_string(),
        name: "支架".to_string(),
        qty: 2,
        unit: "个".to_string(),
        remark: String::new(),
    }];
    let json = harness.meta_json();
    let back = Harness::from_meta_json(&json, None, "h-0001").expect("读回");
    assert_eq!(back.fixed_points, harness.fixed_points);
    assert_eq!(back.protections, harness.protections);
    assert_eq!(back.attachments, harness.attachments);

    // 老数据没有这三个字段时按空表读，不报错
    let mut old = json.clone();
    let obj = old.as_object_mut().expect("对象");
    obj.remove("固定点");
    obj.remove("包覆");
    obj.remove("附件");
    let old_back = Harness::from_meta_json(&old, None, "h-0001").expect("老数据");
    assert!(
        old_back.fixed_points.is_empty()
            && old_back.protections.is_empty()
            && old_back.attachments.is_empty()
    );
}

#[test]
fn segment_table_labels_wires_and_csv() {
    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.nodes = vec![
        Node {
            id: "n-1".to_string(),
            kind: NodeKind::Connector.as_str().to_string(),
            connector: "c-1".to_string(),
            ..Node::default()
        },
        Node {
            id: "n-2".to_string(),
            kind: NodeKind::Junction.as_str().to_string(),
            name: "分支点1".to_string(),
            ..Node::default()
        },
    ];
    harness.connectors = vec![crate::harness::Connector {
        id: "c-1".to_string(),
        code: "HX-0101.C01".to_string(),
        name: "顶灯".to_string(),
        ..crate::harness::Connector::default()
    }];
    harness.segments = vec![seg("s1", Some(300))];
    harness.fixed_points = vec![fixed("s1", Some(100), "C01")];
    harness.protections = vec![Protection {
        segment_id: "s1".to_string(),
        start_mm: Some(0),
        end_mm: Some(300),
        material: "波纹管".to_string(),
        spec: "Φ10".to_string(),
        ..Protection::default()
    }];
    let mut wire = crate::harness::Wire::default();
    wire.segments = vec!["s1".to_string()];
    let rows = segment_table(&harness, &[wire]);
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.from_label, "HX-0101.C01（顶灯）");
    assert_eq!(row.to_label, "分支点1");
    assert_eq!(row.wire_count, 1);
    assert!(row.fixed_summary.contains("线夹@100"));
    assert!(row.protection_summary.contains("波纹管 0-300"));
    let csv = segment_table_csv(&rows);
    assert!(csv.starts_with('\u{feff}'));
    assert!(csv.contains("段号,起点,终点,长度(mm)"));
    assert!(csv.contains("线夹@100"));
}

#[test]
fn bom_merges_extras_and_reports_missing_codes() {
    let f = fixed("s1", Some(10), "C01");
    let prot = Protection {
        segment_id: "s1".to_string(),
        start_mm: Some(0),
        end_mm: Some(100),
        material: "波纹管".to_string(),
        spec: "Φ10".to_string(),
        ..Protection::default()
    };
    let att = Attachment {
        kind: "支架".to_string(),
        code: "BR-01".to_string(),
        name: "支架".to_string(),
        qty: 2,
        unit: "个".to_string(),
        ..Attachment::default()
    };
    let no_code = fixed("s1", None, "");
    let bom = bom_of_with_extras(
        &[],
        &[],
        &[],
        &ConnectorLibrary::default(),
        &[f, no_code],
        &[prot],
        &[att],
    );
    let find = |kind: &str, code: &str| {
        bom.materials
            .iter()
            .find(|m| m.kind == kind && m.code == code)
    };
    assert_eq!(find("卡扣", "C01").map(|m| m.qty), Some(1));
    assert_eq!(find("波纹管", "Φ10").map(|m| m.qty), Some(1));
    assert_eq!(find("支架", "BR-01").map(|m| m.qty), Some(2));
    assert!(find("卡扣", "（未填件号）").is_some());
    assert!(bom.gaps.iter().any(|g| g.contains("没填件号")));
}
