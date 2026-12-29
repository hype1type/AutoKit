//! 导线表：读、存、恢复历史（§3）。
//!
//! 从 `commands/harness.rs` 拆出来的：那个文件既要放整束、孔位、物料、走向、
//! 线组，已经贴着 800 行上限（AGENTS §1.2），而导线这一段自己还在长
//! （并接点、以后的分支段归属）。
//!
//! 三条业务约束全在 core（`wire_problems`），这里只做「补 id → 校验 → 落盘」。

use tauri::State;

use carre_core::harness::{self, Device, Harness, Node, PinSet, PowerSet, Wire};

use crate::error::{invalid, CmdResult};
use crate::state::AppState;

use super::{
    invalid_owned, problems_message, SpliceRow, WireDoc, WireHistoryRow, WireRow, WireStatsRow,
};

/// `n-0007` → `7`：只为了算序号水位。
fn id_number(id: &str, prefix: &str) -> u32 {
    id.strip_prefix(prefix)
        .and_then(|rest| rest.parse::<u32>().ok())
        .unwrap_or(0)
}

/// 打开导线页：全表 + 统计 + 历史清单。
pub fn wire_doc(project: &str, harness_id: &str) -> CmdResult<WireDoc> {
    let harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let power = harness::load_power(project.trim());
    let devices = harness::load_devices(project.trim());
    Ok(collect_wire_doc(&harness, &power, &devices))
}

/// 组装导线页：表从分片读，统计与历史都是现算的（**不落盘**）。
///
/// 统计必须带上搭铁点：`gnd:` 端点不在本束接插件里，少了它就会把一根
/// 正常压到车身螺栓上的地线一直报成「端点失效」。
pub(super) fn collect_wire_doc(
    harness: &Harness,
    power: &PowerSet,
    devices: &[Device],
) -> WireDoc {
    let wires = harness.load_wires();
    let sets: Vec<PinSet> = harness
        .connectors
        .iter()
        .map(|connector| harness.load_pins(&connector.id))
        .collect();
    let stats = harness::wire_stats(
        &wires,
        &harness.connectors,
        &sets,
        &harness.nodes,
        &power.grounds,
        devices,
        &power.fuses,
    );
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
    let before = harness.clone();
    let before_wires = before.load_wires();
    let mut wires: Vec<Wire> = rows.into_iter().map(WireRow::into_wire).collect();

    // 并接点：先补 id（前端不可能知道 `n-0007` 有没有被用掉）
    let mut splice_nodes: Vec<Node> = splices.into_iter().map(SpliceRow::into_node).collect();

    // **并接点和结构节点共用 `n-` 号池，两边必须互相避让。**
    //
    // 以前这里只按「现存节点的最大号」补空 id，而两条写入路径互不知情：
    // 先存导线（树还是空的，并接点拿到 `n-0001`）、后铺走向（`node_seq` 仍是 0，
    // 结构节点也从 `n-0001` 起）—— 同一个 id 既是接插件又是并接点，并接点于是
    // 「指向自己」，图上算不出压接位置、彻底不显示（h-0003 就是这么坏的）。
    //
    // 现在：空 id 按水位补；**撞号的换号**（老数据自愈），并把指向它的导线端点
    // 一起改过去；存完把水位抬到已用最大号，后面铺走向不会再捡到同一个号。
    let mut node_ids: Vec<String> = harness
        .nodes
        .iter()
        .filter(|node| harness::NodeKind::parse(&node.kind) != harness::NodeKind::Splice)
        .map(|node| node.id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect();
    let mut floor = harness.node_seq;
    let mut renames: Vec<(String, String)> = Vec::new();
    for node in splice_nodes.iter_mut() {
        let old = node.id.trim().to_string();
        if !old.is_empty() && !node_ids.contains(&old) {
            node_ids.push(old);
            continue;
        }
        let fresh = harness::next_id_after(node_ids.iter().map(String::as_str), "n-", floor);
        floor = floor.max(id_number(&fresh, "n-"));
        node.id = fresh.clone();
        node_ids.push(fresh.clone());
        if !old.is_empty() {
            renames.push((old, fresh));
        }
    }
    // 端点存的是并接点 id：换号之后导线要跟着改，否则线指着刚腾出来的旧号
    for (old, fresh) in &renames {
        for wire in wires.iter_mut() {
            if wire.from_node.trim() == old {
                wire.from_node = fresh.clone();
            }
            if wire.to_node.trim() == old {
                wire.to_node = fresh.clone();
            }
        }
    }
    let used_max = node_ids
        .iter()
        .map(|id| id_number(id, "n-"))
        .max()
        .unwrap_or(0);
    harness.node_seq = harness.node_seq.max(floor).max(used_max);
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
    // 端点可以直接压在搭铁螺栓上（§48）：搭铁点不在本束的接插件里，在项目的
    // `power.json`（`load_power` 读不出来就当没有，和孔位表同一个处理）
    let power = harness::load_power(project.trim());
    let devices = harness::load_devices(project.trim());
    let problems = harness::wire_problems(
        &wires,
        &harness.connectors,
        &sets,
        &all_nodes,
        &power.grounds,
        &devices,
        &power.fuses,
    );
    if !problems.is_empty() {
        return Err(invalid(&problems_message(&problems)));
    }

    harness.nodes = all_nodes;
    if before != harness || before_wires != wires {
        before.snapshot_before_change().map_err(invalid_owned)?;
    }
    harness.save().map_err(invalid_owned)?;
    harness.save_wires(&wires).map_err(invalid_owned)?;
    Ok(collect_wire_doc(&harness, &power, &devices))
}

/// 恢复到某份历史快照。
///
/// 恢复**本身也是一次保存**：当前内容会先被存成一份新快照，所以「恢复错了」
/// 还能再恢复回来。
pub fn restore_wires(project: &str, harness_id: &str, stamp: &str) -> CmdResult<WireDoc> {
    let harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let wires = harness.snapshot(stamp.trim()).map_err(invalid_owned)?;
    if harness.load_wires() != wires {
        harness.snapshot_before_change().map_err(invalid_owned)?;
    }
    harness.save_wires(&wires).map_err(invalid_owned)?;
    let power = harness::load_power(project.trim());
    let devices = harness::load_devices(project.trim());
    Ok(collect_wire_doc(&harness, &power, &devices))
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
