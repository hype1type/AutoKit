//! 命令层整束版本历史：保存入口自动留快照、对比、恢复。

use super::tests::{root, wire_row, wired_harness, PROJECT};
use super::*;

#[test]
fn wire_save_records_whole_harness_snapshot_and_compare_lists_changes() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-HIST-001");
    let before = history(PROJECT, &id).expect("历史清单");
    let entries_before = before.entries.len();

    save_wires(
        PROJECT,
        &id,
        vec![wire_row((&first, "1"), (&second, "2"))],
        Vec::new(),
    )
    .expect("存导线");

    let after = history(PROJECT, &id).expect("再取历史");
    assert_eq!(
        after.entries.len(),
        entries_before + 1,
        "一次真实保存只多一份快照"
    );
    let stamp = &after.entries[0].stamp;
    assert_eq!(after.entries[0].wires, 0, "快照是保存前状态");
    assert_eq!(after.entries[0].pins, 4);

    let diff = compare(PROJECT, &id, stamp, "").expect("和当前对比");
    let wires = diff
        .sections
        .iter()
        .find(|item| item.key == "wires")
        .expect("导线差异");
    assert_eq!(wires.added, 1);
    assert_eq!(wires.removed + wires.changed, 0);
}

#[test]
fn restore_whole_harness_version_brings_back_meta_pins_and_wires() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-HIST-002");
    save_wires(
        PROJECT,
        &id,
        vec![wire_row((&first, "1"), (&second, "2"))],
        Vec::new(),
    )
    .expect("存导线");

    // 导线保存前那份快照：名字 = 测试线束、孔位 4 行、导线 0 根
    let stamp = history(PROJECT, &id)
        .expect("历史清单")
        .entries
        .first()
        .expect("有快照")
        .stamp
        .clone();

    // 把线束名字和第一个孔都改掉
    let mut doc = load(PROJECT, &id).expect("读线束");
    doc.name = "改坏的名字".to_string();
    save(PROJECT, doc).expect("存名字");
    let mut set = pins(PROJECT, &id, &first).expect("读孔位");
    set.configs
        .get_mut("标准")
        .expect("标准配置")
        .first_mut()
        .expect("第一孔")
        .signal = "KL15".to_string();
    save_pins(PROJECT, &id, set).expect("存孔位");

    let restored = restore_version(PROJECT, &id, &stamp).expect("恢复整束");
    assert_eq!(restored.name, "测试线束");
    assert_eq!(restored.connectors.len(), 2);
    assert_eq!(wire_doc(PROJECT, &id).expect("读导线").wires.len(), 0);
    let pin_after = pins(PROJECT, &id, &first).expect("读孔位");
    assert_eq!(
        pin_after.configs["标准"][0].signal, "KL30",
        "孔位也要回到快照里那一版"
    );

    let history_after = history(PROJECT, &id).expect("恢复后的历史");
    assert!(
        history_after
            .entries
            .iter()
            .any(|item| item.name == "改坏的名字"),
        "恢复前那一版必须先留快照，不能丢"
    );
}

#[test]
fn saving_without_changes_does_not_add_duplicate_snapshot() {
    let _guard = root();
    let (id, _, _) = wired_harness("T-HIST-003");
    let count = history(PROJECT, &id).expect("历史").entries.len();
    let current = load(PROJECT, &id).expect("读回来");
    save(PROJECT, current).expect("原样再存一次");
    assert_eq!(
        history(PROJECT, &id).expect("历史").entries.len(),
        count,
        "内容没变不应增加版本"
    );
}
