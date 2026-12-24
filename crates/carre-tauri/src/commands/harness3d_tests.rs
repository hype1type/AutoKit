use super::*;
use carre_core::harness3d::{Level, RawNode};

#[test]
fn build_read_rolls_lengths_and_maps_wire_shape() {
    let raw = vec![RawNode::new(
        Level::GeometricalBundle,
        "Geometrical Bundle1",
        "GB-01",
    )
    .with_children(vec![RawNode::new(
        Level::MultiBranch,
        "Multi-Branchable1",
        "MB-01",
    )
    .with_children(vec![RawNode::new(Level::Branch, "Branchable1", "")
        .with_children(vec![
            RawNode {
                diameter_mm: Some(8.0),
                creation_mode: Some("Slack".to_string()),
                bend_radius_mm: Some(24.0),
                flexibility: Some("3".to_string()),
                ..RawNode::new(Level::Segment, "Bundle Segment1.1", "").with_length(Some(120.0))
            },
            RawNode::new(Level::Segment, "Bundle Segment1.2", "").with_length(Some(30.0)),
        ])])])];

    let read = build_read("Harness.CATProduct".to_string(), &raw, vec!["warning".to_string()]);
    assert_eq!(read.product, "Harness.CATProduct");
    assert_eq!(read.warnings, vec!["warning"]);
    assert_eq!(read.total_length_mm, Some(150.0));
    let geo = &read.tree[0];
    assert_eq!(geo.level, "geometricalBundle");
    assert_eq!(geo.title, "GB-01 Geometrical Bundle1");
    assert_eq!(geo.length_mm, Some(150.0));
    let branch = &geo.children[0].children[0];
    assert_eq!(branch.level, "branch");
    assert_eq!(branch.title, "Branchable1");
    assert_eq!(branch.length_mm, Some(150.0));
    let segment = &branch.children[0];
    assert_eq!(segment.level, "segment");
    assert_eq!(segment.diameter_mm, Some(8.0));
    assert_eq!(segment.bend_radius_mm, Some(24.0));
    assert_eq!(segment.creation_mode.as_deref(), Some("Slack"));
    assert_eq!(segment.flexibility.as_deref(), Some("3"));
    assert_eq!(segment.length_mm, Some(120.0));
}