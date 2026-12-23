use super::*;

fn seg(name: &str, length: Option<f64>) -> RawNode {
    RawNode {
        diameter_mm: Some(8.0),
        creation_mode: Some("Slack".to_string()),
        bend_radius_mm: Some(24.0),
        flexibility: Some("3".to_string()),
        ..RawNode::new(Level::Segment, name, "").with_length(length)
    }
}

#[test]
fn classifies_catia_electrical_names() {
    assert_eq!(
        Level::classify("Geometrical Bundle1"),
        Some(Level::GeometricalBundle)
    );
    assert_eq!(
        Level::classify("Multi-Branchable1"),
        Some(Level::MultiBranch)
    );
    assert_eq!(
        Level::classify("MultiBranchableBundleSegment_1"),
        Some(Level::MultiBranch)
    );
    assert_eq!(Level::classify("Branchable2"), Some(Level::Branch));
    assert_eq!(
        Level::classify("Bundle Segment1.1"),
        Some(Level::Segment)
    );
    assert_eq!(Level::classify("BundleSegment_3"), Some(Level::Segment));
    assert_eq!(Level::classify("几何线束1"), Some(Level::GeometricalBundle));
    // CATIA 中文界面 / 电气属性 Type 的原文（几何束 / 多段）
    assert_eq!(Level::classify("几何束1"), Some(Level::GeometricalBundle));
    assert_eq!(Level::classify("多段1"), Some(Level::MultiBranch));
    // CATIA 默认给多分支起名「几何束2-多分支2」：同时含几何束和多分支，必须判多分支
    assert_eq!(
        Level::classify("几何束2-多分支2 (几何束2-多分支2.1)"),
        Some(Level::MultiBranch)
    );
    assert_eq!(
        Level::classify("GeometricalBundle2-MultiBranchable2"),
        Some(Level::MultiBranch)
    );
    assert_eq!(Level::classify("多分支1"), Some(Level::MultiBranch));
    assert_eq!(Level::classify("分支1"), Some(Level::Branch));
    assert_eq!(Level::classify("束段1"), Some(Level::Segment));
    // 连接器 / 支架这些产品件不该被当线束层级
    assert_eq!(Level::classify("Connector_F"), None);
    assert_eq!(Level::classify("HarnessSupport"), None);
}

#[test]
fn only_segments_keep_electrical_attributes() {
    let raw = vec![RawNode {
        diameter_mm: Some(99.0),
        creation_mode: Some("Bend".to_string()),
        bend_radius_mm: Some(999.0),
        flexibility: Some("9".to_string()),
        ..RawNode::new(Level::GeometricalBundle, "Geometrical Bundle1", "GB-01")
            .with_children(vec![RawNode {
                diameter_mm: Some(88.0),
                ..RawNode::new(Level::MultiBranch, "Multi-Branchable1", "MB-01")
                    .with_children(vec![RawNode {
                        diameter_mm: Some(77.0),
                        ..RawNode::new(Level::Branch, "Branchable1", "").with_children(vec![seg(
                            "Bundle Segment1.1",
                            Some(100.0),
                        )])
                    }])
            }])
    }];
    let (tree, warnings) = build(&raw);
    assert!(warnings.is_empty());
    let geo = &tree[0];
    assert_eq!(geo.diameter_mm, None);
    assert_eq!(geo.creation_mode, None);
    assert_eq!(geo.bend_radius_mm, None);
    assert_eq!(geo.flexibility, None);
    let multi = &geo.children[0];
    assert_eq!(multi.diameter_mm, None);
    let branch = &multi.children[0];
    assert_eq!(branch.diameter_mm, None);
    let segment = &branch.children[0];
    assert_eq!(segment.diameter_mm, Some(8.0));
    assert_eq!(segment.creation_mode.as_deref(), Some("Slack"));
    assert_eq!(segment.bend_radius_mm, Some(24.0));
    assert_eq!(segment.flexibility.as_deref(), Some("3"));
    assert_eq!(segment.length_mm, Some(100.0));
}

#[test]
fn lengths_roll_up_from_segments_to_geometrical_bundle() {
    let raw = vec![RawNode::new(
        Level::GeometricalBundle,
        "Geometrical Bundle1",
        "GB-01",
    )
    .with_children(vec![
        RawNode::new(Level::MultiBranch, "Multi-Branchable1", "MB-01").with_children(vec![
            RawNode::new(Level::Branch, "Branchable1", "").with_children(vec![
                seg("Bundle Segment1.1", Some(110.0)),
                seg("Bundle Segment1.2", Some(90.5)),
            ]),
            RawNode::new(Level::Branch, "Branchable2", "").with_children(vec![
                seg("Bundle Segment2.1", Some(40.0)),
            ]),
        ]),
        RawNode::new(Level::MultiBranch, "Multi-Branchable2", "MB-02").with_children(vec![
            RawNode::new(Level::Branch, "Branchable3", "").with_children(vec![
                seg("Bundle Segment3.1", Some(15.25)),
            ]),
        ]),
    ])];

    let (tree, warnings) = build(&raw);
    assert!(warnings.is_empty());
    let geo = &tree[0];
    let multi1 = &geo.children[0];
    let multi2 = &geo.children[1];
    assert_eq!(multi1.children[0].length_mm, Some(200.5)); // 110 + 90.5
    assert_eq!(multi1.children[1].length_mm, Some(40.0));
    assert_eq!(multi1.length_mm, Some(240.5)); // 200.5 + 40
    assert_eq!(multi2.length_mm, Some(15.3)); // 15.25 四舍五入到 0.1mm
    assert_eq!(geo.length_mm, Some(255.8)); // 240.5 + 15.3
}

#[test]
fn missing_length_is_not_treated_as_zero() {
    let branch = RawNode::new(Level::Branch, "Branchable1", "")
        .with_children(vec![seg("Bundle Segment1.1", None)]);
    let multi = RawNode::new(Level::MultiBranch, "Multi-Branchable1", "")
        .with_children(vec![branch]);
    let raw = vec![
        RawNode::new(Level::GeometricalBundle, "Geometrical Bundle1", "")
            .with_children(vec![multi]),
    ];

    let (tree, _) = build(&raw);
    let geo = &tree[0];
    assert_eq!(geo.children[0].children[0].children[0].length_mm, None);
    assert_eq!(geo.children[0].children[0].length_mm, None);
    assert_eq!(geo.children[0].length_mm, None);
    assert_eq!(geo.length_mm, None);
}

#[test]
fn partial_lengths_sum_what_is_readable() {
    let branch = RawNode::new(Level::Branch, "Branchable1", "").with_children(vec![
        seg("Bundle Segment1.1", Some(50.0)),
        seg("Bundle Segment1.2", None),
    ]);
    let multi = RawNode::new(Level::MultiBranch, "Multi-Branchable1", "")
        .with_children(vec![branch]);
    let raw = vec![
        RawNode::new(Level::GeometricalBundle, "Geometrical Bundle1", "")
            .with_children(vec![multi]),
    ];

    let (tree, _) = build(&raw);
    let branch = &tree[0].children[0].children[0];
    assert_eq!(branch.length_mm, Some(50.0));
    assert_eq!(tree[0].length_mm, Some(50.0));
}

#[test]
fn wrong_level_children_are_reported_not_silently_kept() {
    let raw = vec![RawNode::new(Level::GeometricalBundle, "Geometrical Bundle1", "")
        .with_children(vec![seg("Bundle Segment1.1", Some(10.0))])];
    let (tree, warnings) = build(&raw);
    assert_eq!(tree.len(), 1);
    assert!(tree[0].children.is_empty());
    assert_eq!(tree[0].length_mm, None);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("不属于下一层"));
}

#[test]
fn title_prefers_part_number_and_falls_back_to_name() {
    let mut node = Node {
        level: Level::Segment,
        part_number: "PN-01".to_string(),
        name: "Bundle Segment1.1".to_string(),
        diameter_mm: None,
        creation_mode: None,
        bend_radius_mm: None,
        length_mm: None,
        flexibility: None,
        children: Vec::new(),
    };
    assert_eq!(node.title(), "PN-01 Bundle Segment1.1");
    node.part_number.clear();
    assert_eq!(node.title(), "Bundle Segment1.1");
    node.part_number = "PN-01".to_string();
    node.name = "PN-01".to_string();
    assert_eq!(node.title(), "PN-01");
}