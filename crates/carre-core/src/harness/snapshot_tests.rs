//! 整束版本历史：快照落盘、保留份数、恢复与差异计算。

use super::*;

use std::collections::BTreeMap;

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
        let path = std::env::temp_dir().join(format!("carre-snapshot-{stamp}"));
        std::fs::create_dir_all(&path).expect("建临时目录");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn connector(id: &str, code: &str, cavities: u32) -> Connector {
    Connector {
        id: id.to_string(),
        code: code.to_string(),
        model: "DJ7021-1.5-11".to_string(),
        cavities,
        ..Connector::default()
    }
}

fn pins(connector: &str, cavities: u32) -> PinSet {
    let mut set = PinSet {
        connector: connector.to_string(),
        configs: BTreeMap::new(),
    };
    set.ensure_pins(PinSet::DEFAULT_CONFIG, cavities);
    set
}

fn wire(id: &str, no: &str, from: &str, to: &str) -> Wire {
    Wire {
        id: id.to_string(),
        no: no.to_string(),
        from_connector: from.to_string(),
        from_pin: "1".to_string(),
        to_connector: to.to_string(),
        to_pin: "1".to_string(),
        wire: Some(75),
        color: "R".to_string(),
        length_mm: Some(120),
        length_src: "实测".to_string(),
        ..Wire::default()
    }
}

fn saved(dir: &TempDir, harness: &mut Harness) {
    harness.place_at(dir.0.clone());
    harness.save().expect("写 meta");
    let sets: Vec<PinSet> = harness
        .connectors
        .iter()
        .map(|item| harness.load_pins(&item.id))
        .filter(|set| !set.configs.is_empty())
        .collect();
    for set in sets {
        harness.save_pins(&set).expect("写孔位");
    }
}

#[test]
fn snapshot_only_when_content_changed_and_round_trips() {
    let dir = TempDir::new("roundtrip");
    let mut item = Harness::new("h-0001", "HX-0001");
    item.name = "前舱线束".to_string();
    item.connectors.push(connector("c-0001", "HX-0001.C01", 2));
    saved(&dir, &mut item);
    let mut set = pins("c-0001", 2);
    set.configs
        .get_mut(PinSet::DEFAULT_CONFIG)
        .unwrap()
        .first_mut()
        .unwrap()
        .state = PinState::Used.as_str().to_string();
    item.save_pins(&set).expect("写孔位");
    item.save_wires(&[wire("w-0001", "W0001", "c-0001", "c-0001")])
        .expect("写导线");

    // 首次拍当前状态
    let first = item
        .snapshot_before_change()
        .expect("第一次快照")
        .expect("首次应该有快照");
    let version = item.harness_version(&first).expect("读快照");
    assert_eq!(version.meta.name, "前舱线束");
    assert_eq!(version.wires.len(), 1);
    assert_eq!(version.pins.len(), 1);

    // 没改过：不制造重复快照
    assert_eq!(item.snapshot_before_change().unwrap(), None);

    item.name = "第二版".to_string();
    item.save().expect("存第二版");
    let second = item.snapshot_before_change().expect("第二份").expect("有变化");
    assert_ne!(first, second);

    let history = item.harness_history();
    assert_eq!(history.current.name, "第二版");
    assert_eq!(history.entries.len(), 2);
    assert_eq!(history.entries[0].stamp, second);
    assert_eq!(history.entries[0].name, "第二版");
    assert_eq!(history.entries[1].stamp, first);
    assert_eq!(history.entries[1].name, "前舱线束");
}

#[test]
fn restore_restores_meta_pins_wires_and_keeps_current_snapshot() {
    let dir = TempDir::new("restore");
    let mut item = Harness::new("h-0001", "HX-0001");
    item.name = "原始版".to_string();
    item.connectors.push(connector("c-0001", "HX-0001.C01", 2));
    saved(&dir, &mut item);
    let set = pins("c-0001", 2);
    item.save_pins(&set).expect("写孔位");
    let old_wire = wire("w-0001", "W0001", "c-0001", "c-0001");
    item.save_wires(std::slice::from_ref(&old_wire))
        .expect("写导线");

    // 先留一份原始状态，再改 meta / 孔位 / 导线 / 加一个接插件
    let first = item.snapshot_before_change().expect("拍原始状态").expect("有内容");
    item.name = "改坏版".to_string();
    item.connectors
        .push(connector("c-0002", "HX-0001.C02", 2));
    item.save().expect("存 meta");
    let mut set2 = pins("c-0001", 2);
    set2.configs
        .get_mut(PinSet::DEFAULT_CONFIG)
        .unwrap()
        .first_mut()
        .unwrap()
        .state = PinState::Reserved.as_str().to_string();
    item.save_pins(&set2).expect("写孔位");
    item.save_pins(&pins("c-0002", 2)).expect("写 c-0002 孔位");
    item.save_wires(&[wire("w-0002", "W0002", "c-0001", "c-0002")])
        .expect("写导线");

    let restored = item.restore_harness_version(&first).expect("恢复");
    assert_eq!(restored.name, "原始版");
    assert_eq!(restored.connectors.len(), 1);
    assert_eq!(restored.load_wires(), vec![old_wire]);
    let pins_after = restored.load_pins("c-0001");
    assert_eq!(pins_after.pins(PinSet::DEFAULT_CONFIG)[0].state, "空置");
    assert!(!restored.dir().join("pins/c-0002.json").exists());
    assert!(restored.dir().join("pins/.trash").is_dir());

    let history = restored.harness_history();
    assert_eq!(history.current.name, "原始版");
    assert!(
        history.entries.len() >= 2,
        "恢复前当前状态也要留一份快照"
    );
    assert!(
        history.entries.iter().any(|entry| entry.name == "改坏版"),
        "恢复前被覆盖的那一版应能从历史里找回"
    );
}

#[test]
fn history_keeps_latest_n_and_moves_old_ones_to_trash() {
    let dir = TempDir::new("prune");
    let mut item = Harness::new("h-0001", "HX-0001");
    saved(&dir, &mut item);

    for index in 0..(HARNESS_HISTORY_KEEP + 3) {
        item.name = format!("第 {index} 版");
        item.save().expect("存 meta");
        item.snapshot_before_change().expect("拍快照");
    }
    let history = item.harness_history();
    assert_eq!(history.entries.len(), HARNESS_HISTORY_KEEP);
    let trashed = std::fs::read_dir(item.dir().join(".history/.trash"))
        .expect("回收目录")
        .count();
    assert_eq!(trashed, 3);
}

#[test]
fn diff_lists_meta_connector_pin_wire_and_tree_changes() {
    let mut left = Harness::new("h-0001", "HX-0001");
    left.name = "旧名".to_string();
    left.connectors.push(connector("c-0001", "HX-0001.C01", 2));
    left.nodes.push(Node {
        id: "n-0001".to_string(),
        kind: "分支点".to_string(),
        name: "B1".to_string(),
        ..Node::default()
    });
    let mut left_pins = pins("c-0001", 2);
    left_pins
        .configs
        .get_mut(PinSet::DEFAULT_CONFIG)
        .unwrap()
        .first_mut()
        .unwrap()
        .signal = "KL30".to_string();
    let left_wire = wire("w-0001", "W0001", "c-0001", "c-0001");
    let left_version = HarnessVersion {
        stamp: "a".to_string(),
        at: "2026-12-16 10:00:00".to_string(),
        meta: left,
        pins: vec![left_pins.clone()],
        wires: vec![left_wire],
    };

    let mut right = left_version.meta.clone();
    right.name = "新名".to_string();
    right.connectors.push(connector("c-0002", "HX-0001.C02", 2));
    right.nodes[0].remark = "加了备注".to_string();
    let mut right_pins = left_pins;
    right_pins
        .configs
        .get_mut(PinSet::DEFAULT_CONFIG)
        .unwrap()
        .first_mut()
        .unwrap()
        .signal = "KL15".to_string();
    let mut right_wire = wire("w-0001", "W0001", "c-0001", "c-0001");
    right_wire.color = "B".to_string();
    let right_version = HarnessVersion {
        stamp: "b".to_string(),
        at: "2026-12-16 11:00:00".to_string(),
        meta: right,
        pins: vec![right_pins],
        wires: vec![
            right_wire,
            wire("w-0002", "W0002", "c-0001", "c-0001"),
        ],
    };

    let diff = left_version.diff(&right_version);
    let section = |key: &str| {
        diff.sections
            .iter()
            .find(|item| item.key == key)
            .unwrap_or_else(|| panic!("缺少 {key} 区块"))
    };
    assert_eq!(diff.total_changes, 6);
    assert_eq!(section("meta").changed, 1);
    assert_eq!(section("connectors").added, 1);
    assert_eq!(section("pins").changed, 1);
    assert_eq!(section("wires").changed, 1);
    assert_eq!(section("wires").added, 1);
    assert_eq!(section("nodes").changed, 1);
    let pin_row = &section("pins").rows[0];
    assert_eq!(pin_row.fields[0].field, "信号名");
    assert_eq!(pin_row.fields[0].before, "KL30");
    assert_eq!(pin_row.fields[0].after, "KL15");
}