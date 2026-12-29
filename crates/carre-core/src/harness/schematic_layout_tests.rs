use super::*;

#[test]
fn old_layout_without_blocks_is_read_as_empty() {
    let doc = normalize(&json!({
        "sheet": { "conn:c-0001": { "x": 120, "y": 80 } },
        "lanes": { "conn:c-0001": { "x": 140, "y": 90 } }
    }));
    assert_eq!(
        doc["sheet"]["conn:c-0001"],
        json!({ "x": 120.0, "y": 80.0 })
    );
    assert_eq!(
        doc["lanes"]["conn:c-0001"],
        json!({ "x": 140.0, "y": 90.0 })
    );
    assert_eq!(doc["blocks"], json!({}));
}

#[test]
fn blocks_are_cleaned_rounded_and_bad_points_dropped() {
    let doc = normalize(&json!({
        "blocks": {
            "conn:c-0001": { "x": 366.234, "y": 111.96 },
            "conn:c-0002": { "x": "bad", "y": 20 },
            "fuse:f-0001": { "x": 68, "y": null }
        }
    }));
    assert_eq!(
        doc["blocks"]["conn:c-0001"],
        json!({ "x": 366.2, "y": 112.0 })
    );
    assert!(doc["blocks"].get("conn:c-0002").is_none());
    assert!(doc["blocks"].get("fuse:f-0001").is_none());
}

#[test]
fn harness_board_layout_rides_in_same_document() {
    let doc = normalize(&json!({
        "sheet": { "conn:c-1": { "x": 10, "y": 20 } },
        "harnessBoard": {
            "positions": { "conn:c-1": { "x": 1, "y": 2 } },
            "exits": { "conn:c-1": "right" }
        }
    }));
    assert_eq!(doc["sheet"]["conn:c-1"], json!({ "x": 10.0, "y": 20.0 }));
    assert_eq!(doc["harnessBoard"]["exits"]["conn:c-1"], json!("right"));
}
