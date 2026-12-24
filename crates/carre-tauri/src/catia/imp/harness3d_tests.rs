//! 三维线束「点选束段」的分组纯逻辑测试（不连 CATIA）。

use super::*;

fn seg(name: &str, length_mm: f64) -> RawNode {
    RawNode::new(Level::Segment, name, "").with_length(Some(length_mm))
}

fn branch_with_segments(name: &str, segments: Vec<RawNode>) -> RawNode {
    RawNode::new(Level::Branch, name, "").with_children(segments)
}

#[test]
fn find_picked_segment_只返回选中的那一段() {
    let parsed = vec![branch_with_segments(
        "分支.1",
        vec![
            seg("束段.1", 100.0),
            seg("束段.2", 150.0),
            seg("束段.3", 80.0),
        ],
    )];

    let (branch, segment) = find_picked_segment(&parsed, "束段.2").expect("应找到束段.2");
    assert_eq!(branch.name, "分支.1");
    assert_eq!(segment.name, "束段.2");
    assert_eq!(segment.length_mm, Some(150.0));
    assert!(find_picked_segment(&parsed, "束段.9").is_none());
}

#[test]
fn find_picked_segment_忽略空格和实例括号写法() {
    let parsed = vec![branch_with_segments(
        "分支.1",
        vec![seg("束段.1", 100.0), seg("束段.2", 150.0)],
    )];

    let (_, segment) = find_picked_segment(&parsed, "束段.1 (几何束1-多分支1.1)")
        .expect("带实例后缀也能匹配");
    assert_eq!(segment.name, "束段.1");
    let (_, segment) = find_picked_segment(&parsed, "束段 2").expect("空格差异也能匹配");
    assert_eq!(segment.name, "束段.2");
}

#[test]
fn 同一分支选两段只出现一个分支且只挂选中的两段() {
    let mut picked = PickBranches::default();
    let key = pick_group_key("几何束2", "几何束2", "多分支2", "多分支2", "分支.1", "");
    assert!(picked.add_segment(
        key.clone(),
        "几何束2",
        "几何束2",
        "多分支2",
        "多分支2",
        "分支.1",
        "",
        seg("束段.1", 100.0)
    ));
    assert!(picked.add_segment(
        key.clone(),
        "几何束2",
        "几何束2",
        "多分支2",
        "多分支2",
        "分支.1",
        "",
        seg("束段.2", 150.0)
    ));
    // 同一段重复点一次不重复挂。
    assert!(!picked.add_segment(
        key.clone(),
        "几何束2",
        "几何束2",
        "多分支2",
        "多分支2",
        "分支.1",
        "",
        seg("束段.1", 100.0)
    ));

    let roots = picked.into_roots();
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].level, Level::GeometricalBundle);
    assert_eq!(roots[0].name, "几何束2");
    assert_eq!(roots[0].children.len(), 1);
    assert_eq!(roots[0].children[0].name, "多分支2");
    let branches = &roots[0].children[0].children;
    assert_eq!(branches.len(), 1);
    assert_eq!(branches[0].name, "分支.1");
    let names: Vec<&str> = branches[0]
        .children
        .iter()
        .map(|node| node.name.as_str())
        .collect();
    assert_eq!(names, vec!["束段.1", "束段.2"]);
    let total: f64 = branches[0]
        .children
        .iter()
        .filter_map(|node| node.length_mm)
        .sum();
    assert_eq!(total, 250.0);
}

#[test]
fn 不同分支各挂各自选中的束段() {
    let mut picked = PickBranches::default();
    assert!(picked.add_segment(
        pick_group_key("几何束2", "几何束2", "多分支2", "多分支2", "分支.1", ""),
        "几何束2",
        "几何束2",
        "多分支2",
        "多分支2",
        "分支.1",
        "",
        seg("束段.1", 100.0)
    ));
    assert!(picked.add_segment(
        pick_group_key("几何束2", "几何束2", "多分支2", "多分支2", "分支.2", ""),
        "几何束2",
        "几何束2",
        "多分支2",
        "多分支2",
        "分支.2",
        "",
        seg("束段.4", 60.0)
    ));

    let roots = picked.into_roots();
    let branches = &roots[0].children[0].children;
    assert_eq!(branches.len(), 2);
    assert_eq!(branches[0].name, "分支.1");
    assert_eq!(branches[0].children.len(), 1);
    assert_eq!(branches[1].name, "分支.2");
    assert_eq!(branches[1].children.len(), 1);
}

#[test]
fn 整条分支优先且不再追加同分支的束段() {
    let mut picked = PickBranches::default();
    let key = pick_group_key("几何束2", "几何束2", "多分支2", "多分支2", "分支.1", "");
    assert!(picked.add_segment(
        key.clone(),
        "几何束2",
        "几何束2",
        "多分支2",
        "多分支2",
        "分支.1",
        "",
        seg("束段.2", 150.0)
    ));
    // 之后又选了整条分支：替换成完整分支，仍只有一个分支。
    let whole = branch_with_segments(
        "分支.1",
        vec![
            seg("束段.1", 100.0),
            seg("束段.2", 150.0),
            seg("束段.3", 80.0),
        ],
    );
    assert!(picked.add_whole("几何束2", "几何束2", "多分支2", "多分支2", whole));
    // 整条已经在里面，后续再点该分支下的束段不重复追加。
    assert!(!picked.add_segment(
        key.clone(),
        "几何束2",
        "几何束2",
        "多分支2",
        "多分支2",
        "分支.1",
        "",
        seg("束段.2", 150.0)
    ));

    let roots = picked.into_roots();
    let branches = &roots[0].children[0].children;
    assert_eq!(branches.len(), 1);
    assert_eq!(branches[0].children.len(), 3);
}

#[test]
fn 点选结果保留真实几何线束与多分支归属且同名分支不合并() {
    let mut picked = PickBranches::default();
    picked.add_whole(
        "几何束1",
        "几何束1",
        "多分支1",
        "多分支1",
        branch_with_segments("分支.1", vec![seg("束段.1", 10.0)]),
    );
    picked.add_whole(
        "几何束2",
        "几何束2",
        "多分支2",
        "多分支2",
        branch_with_segments("分支.1", vec![seg("束段.2", 20.0)]),
    );

    let roots = picked.into_roots();
    assert_eq!(roots.len(), 2);
    assert_eq!(roots[0].name, "几何束1");
    assert_eq!(roots[1].name, "几何束2");
    assert_eq!(roots[0].children[0].name, "多分支1");
    assert_eq!(roots[1].children[0].name, "多分支2");
    assert_eq!(roots[0].children[0].children[0].children[0].name, "束段.1");
    assert_eq!(roots[1].children[0].children[0].children[0].name, "束段.2");
}

#[test]
fn 批量分支查询名按树顺序映射且数量不符时回退() {
    assert_eq!(
        branch_batch_query(&["分支.1".to_string(), "分支.2".to_string()]),
        "Name=分支.1 + Name=分支.2,all"
    );

    let names = vec!["分支.1".to_string(), "分支.2".to_string()];
    let groups = vec![
        ExpandedBranchGroup {
            owner_key: "owner".to_string(),
            ea_names: vec!["CATIAElectricalAttributeAccess2".to_string()],
        },
        ExpandedBranchGroup {
            owner_key: "owner".to_string(),
            ea_names: vec!["CATIAElectricalAttributeAccess0".to_string()],
        },
    ];
    let mapped = candidate_ea_map_by_order(&names, &groups).expect("数量一致时应能映射");
    assert_eq!(
        mapped
            .get("CATIAElectricalAttributeAccess2")
            .map(String::as_str),
        Some("分支.1")
    );
    assert_eq!(
        mapped
            .get("CATIAElectricalAttributeAccess0")
            .map(String::as_str),
        Some("分支.2")
    );

    // 展开组数量和候选分支数量对不上时不能硬按顺序配，必须回退逐分支识别。
    assert!(candidate_ea_map_by_order(&names, &groups[..1]).is_none());
}

#[test]
fn 束段直接属性可补齐参数表里缺的字段() {
    let mut attrs = SegmentAttrs {
        diameter: Some(8.0),
        bend: None,
        length: None,
        flex: None,
    };
    let direct = SegmentAttrs {
        diameter: Some(9.0),
        bend: Some(24.0),
        length: Some(150.0),
        flex: Some("3".to_string()),
    };
    attrs.fill_missing_from(&direct);
    assert_eq!(attrs.diameter, Some(8.0));
    assert_eq!(attrs.bend, Some(24.0));
    assert_eq!(attrs.length, Some(150.0));
    assert_eq!(attrs.flex.as_deref(), Some("3"));
}