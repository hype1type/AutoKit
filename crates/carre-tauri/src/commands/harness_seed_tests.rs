//! 「重铺走向」：结构节点推倒重来，**接插件节点的 id 必须原地不动**。
//!
//! 为什么单开一个文件：这条规则不是界面文案，是数据完整性 —— 导线端点存的就是节点 id
//! （`Wire.from_node` / `to_node`）。重铺时顺手给接插件换了号，`h-0001` 上立刻出现
//! 「终点不在已用孔上」成百上千条，而导线表本身一个字都没改。
//!
//! 钉三件事：
//! 1. 有走向时非 force 一律拒（这一条是老的，不能丢）；
//! 2. force 重铺后接插件 id 不变、分支点消失、并接点还在；
//! 3. 重铺之后导线照样指得着原来的并接点（悬空数仍为 0）。

use carre_core::harness::Harness as CoreHarness;

use super::*;

/// 把一节节点行指定成已有 id（`node_row` 给的是空 id＝让后端现分配）。
fn row_with_id(kind: &str, connector: &str, id: &str) -> NodeRow {
    let mut row = node_row(kind, connector);
    row.id = id.to_string();
    row
}

/// 从孔出发、落在一个并接点上的导线。
fn wire_to_node_row(from: (&str, &str), node: &str) -> WireRow {
    WireRow {
        from_connector: from.0.to_string(),
        from_pin: from.1.to_string(),
        to_node: node.to_string(),
        ..wire_row(("", ""), ("", ""))
    }
}

fn splice_named(name: &str) -> SpliceRow {
    SpliceRow {
        id: String::new(),
        name: name.to_string(),
    }
}

#[test]
fn reseed_keeps_connector_node_ids_and_splices() {
    let _guard = root();
    let (id, first, second) = wired_harness("T-SEED-001");

    // ① 先铺一版：两台接插件拿到 n-0001 / n-0002
    let tree = seed_tree(PROJECT, &id, false).expect("铺树");
    let ids: Vec<String> = tree.nodes.iter().map(|node| node.id.clone()).collect();
    assert_eq!(ids.len(), 2);

    // ② 一根线落在并接点上：并接点必须让开这两台，拿 n-0003
    let doc = save_wires(
        PROJECT,
        &id,
        vec![wire_to_node_row((&first, "1"), "n-0003")],
        vec![splice_named("466")],
    )
    .expect("存导线");
    let splice_id = doc.splices[0].id.clone();
    assert_eq!(
        splice_id, "n-0003",
        "树占了 n-0001..n-0002，并接点从下一个号起"
    );
    assert_eq!(doc.stats.dangling, 0);

    // ③ 人又在中间插了一个分支点：CN1 — 分支点 — CN2
    let junction_id = "n-0004";
    let saved = save_tree(
        PROJECT,
        &id,
        vec![
            row_with_id("接插件", &first, &ids[0]),
            node_row("分支点", ""),
            row_with_id("接插件", &second, &ids[1]),
        ],
        vec![
            segment_row(&ids[0], junction_id),
            segment_row(junction_id, &ids[1]),
        ],
    )
    .expect("存树");
    assert_eq!(saved.nodes.len(), 3);

    // ④ 已有走向：非 force 必须拒（老行为，别在改重铺时丢掉）
    let err = seed_tree(PROJECT, &id, false).unwrap_err();
    assert!(err.contains("已经有走向"), "{err}");

    // ⑤ force 重铺：接插件 id 不变、分支点没了、并接点还在
    let again = seed_tree(PROJECT, &id, true).expect("重铺");
    assert_eq!(again.nodes.len(), 2, "分支点不该被留下");
    assert!(
        again.nodes.iter().all(|node| node.kind == "接插件"),
        "重铺出来的只能是自己插件串成的链"
    );
    let mut kept: Vec<&str> = again.nodes.iter().map(|node| node.id.as_str()).collect();
    kept.sort_unstable();
    let mut wanted: Vec<&str> = ids.iter().map(String::as_str).collect();
    wanted.sort_unstable();
    assert_eq!(kept, wanted, "接插件节点的 id 换了号，导线就会全部悬空");

    let core = CoreHarness::load(&id).expect("读回来");
    assert!(
        core.nodes
            .iter()
            .any(|node| node.id == splice_id && node.kind == "并接点"),
        "重铺不能把并接点删掉"
    );

    // ⑥ 导线仍然指着原来那个并接点：再存一次不报错、悬空数还是 0
    let after =
        save_wires(PROJECT, &id, doc.wires.clone(), doc.splices.clone()).expect("重铺后再存导线");
    assert_eq!(
        after.stats.dangling, 0,
        "重铺之后导线悬空了：{:?}",
        after.stats
    );
    assert_eq!(after.wires[0].to_node, splice_id);
}
