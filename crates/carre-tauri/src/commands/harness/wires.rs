//! 导线表：读、存、恢复历史（§3）。
//!
//! 从 `commands/harness.rs` 拆出来的：那个文件既要放整束、孔位、物料、走向、
//! 线组，已经贴着 800 行上限（AGENTS §1.2），而导线这一段自己还在长
//! （并接点、以后的分支段归属）。
//!
//! 三条业务约束全在 core（`wire_problems`），这里只做「补 id → 校验 → 落盘」。

use tauri::State;

use carre_core::harness::{self, Harness, Node, PinSet, Wire};

use crate::error::{invalid, CmdResult};
use crate::state::AppState;

use super::{
    invalid_owned, problems_message, SpliceRow, WireDoc, WireHistoryRow, WireRow, WireStatsRow,
};

/// 打开导线页：全表 + 统计 + 历史清单。
pub fn wire_doc(project: &str, harness_id: &str) -> CmdResult<WireDoc> {
    let harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    Ok(collect_wire_doc(&harness))
}

/// 组装导线页：表从分片读，统计与历史都是现算的（**不落盘**）。
fn collect_wire_doc(harness: &Harness) -> WireDoc {
    let wires = harness.load_wires();
    let sets: Vec<PinSet> = harness
        .connectors
        .iter()
        .map(|connector| harness.load_pins(&connector.id))
        .collect();
    let stats = harness::wire_stats(&wires, &harness.connectors, &sets, &harness.nodes);
    WireDoc {
        wires: wires.iter().map(WireRow::of).collect(),
        splices: harness::splices(&harness.nodes)
            .iter()
            .map(|node| SpliceRow::of(node))
            .collect(),
        stats: WireStatsRow::of(&stats),
        history: harness
            .wire_history()
            .iter()
            .map(|item| WireHistoryRow {
                stamp: item.stamp.clone(),
                at: item.at.clone(),
                rows: item.wires.len(),
            })
            .collect(),
    }
}

/// 存导线表。
///
/// 顺序很重要：**先补 id 与线号，再校验**。反过来的话「新加的那根没线号」
/// 会被当成错误报出来，人看到的是「你自己没填」——其实是后端还没分配。
///
/// **并接点跟着一次存**（`splices`）：它是在导线表里点「加一个」造出来的，
/// 分两次写就会出现「并接点存了、导线没存」或者反过来 —— 而反过来那半，
/// 导线指向的节点根本不存在。
pub fn save_wires(
    project: &str,
    harness_id: &str,
    rows: Vec<WireRow>,
    splices: Vec<SpliceRow>,
) -> CmdResult<WireDoc> {
    let mut harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let mut wires: Vec<Wire> = rows.into_iter().map(WireRow::into_wire).collect();

    // 并接点：先补 id（前端不可能知道 `n-0007` 有没有被用掉）
    let mut splice_nodes: Vec<Node> = splices.into_iter().map(SpliceRow::into_node).collect();
    let mut node_ids: Vec<String> = harness
        .nodes
        .iter()
        .map(|node| node.id.clone())
        .filter(|id| !id.trim().is_empty())
        .collect();
    for node in splice_nodes.iter_mut() {
        if node.id.trim().is_empty() {
            node.id = harness::next_id(node_ids.iter().map(String::as_str), "n-");
            node_ids.push(node.id.clone());
        }
    }
    // 校验用的是「这棵树的节点 + 这次提交的并接点」——并接点换了名字，
    // 重名要在存盘之前就挡住
    let mut all_nodes: Vec<Node> = harness
        .nodes
        .iter()
        .filter(|node| harness::NodeKind::parse(&node.kind) != harness::NodeKind::Splice)
        .cloned()
        .collect();
    all_nodes.extend(splice_nodes.iter().cloned());

    // 边走边分配：后面那根要能看到前面刚占用的号，否则一次加十根会全是 W0001
    let mut taken: Vec<Wire> = wires
        .iter()
        .filter(|wire| !wire.no.trim().is_empty())
        .cloned()
        .collect();
    let mut ids: Vec<String> = wires
        .iter()
        .map(|wire| wire.id.clone())
        .filter(|id| !id.trim().is_empty())
        .collect();
    for wire in wires.iter_mut() {
        if wire.no.trim().is_empty() {
            wire.no = harness::wire_no(&taken);
            taken.push(wire.clone());
        }
        if wire.id.trim().is_empty() {
            wire.id = harness::next_id(ids.iter().map(String::as_str), "w-");
            ids.push(wire.id.clone());
        }
    }

    let sets: Vec<PinSet> = harness
        .connectors
        .iter()
        .map(|connector| harness.load_pins(&connector.id))
        .collect();
    let problems = harness::wire_problems(&wires, &harness.connectors, &sets, &all_nodes);
    if !problems.is_empty() {
        return Err(invalid(&problems_message(&problems)));
    }

    harness.nodes = all_nodes;
    harness.save().map_err(invalid_owned)?;
    harness.save_wires(&wires).map_err(invalid_owned)?;
    Ok(collect_wire_doc(&harness))
}

/// 恢复到某份历史快照。
///
/// 恢复**本身也是一次保存**：当前内容会先被存成一份新快照，所以「恢复错了」
/// 还能再恢复回来。
pub fn restore_wires(project: &str, harness_id: &str, stamp: &str) -> CmdResult<WireDoc> {
    let harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let wires = harness.snapshot(stamp.trim()).map_err(invalid_owned)?;
    harness.save_wires(&wires).map_err(invalid_owned)?;
    Ok(collect_wire_doc(&harness))
}

#[tauri::command]
pub fn harness_wires(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
) -> CmdResult<WireDoc> {
    wire_doc(&project, &harness_id)
}

#[tauri::command]
pub fn harness_save_wires(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    wires: Vec<WireRow>,
    splices: Vec<SpliceRow>,
) -> CmdResult<WireDoc> {
    save_wires(&project, &harness_id, wires, splices)
}

#[tauri::command]
pub fn harness_restore_wires(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    stamp: String,
) -> CmdResult<WireDoc> {
    restore_wires(&project, &harness_id, &stamp)
}
