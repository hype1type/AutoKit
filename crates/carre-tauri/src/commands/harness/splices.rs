//! 只存并接点（不动导线）。
//!
//! 为什么需要一条单独的写路径：并接点和导线**本来是同一份数据**（导线的端点存的是
//! 并接点 id），所以「保存并接点」一直走的是 `save_wires` —— 那份保存会做**整张导线
//! 表**的硬校验。于是在并接点页改一个名字，也会因为某根导线「终点不在已用孔上」
//! 被整体拒掉：人在修压接点，报的却是导线的问题。
//!
//! 这里的口径：**保存只管并接点自己的对错**，导线一根都不改。
//!
//! - 并接点重名 → 拒（图上分不清是哪一个）；
//! - 删一个还接着线的点 → 拒（那几根线的端点会指向不存在的节点）；
//! - 撞号、空 id 照旧在这里分配（并接点和结构节点共用 `n-` 号池），撞号自愈时顺手
//!   把**盘上导线**里指向旧号的端点改过去 —— 那不是「改导线内容」，是同一件事换了个号。
//!
//! 导线自己的问题（孔不在已用、线号重复、填了长度没写来源）留给导线页保存时拦。

use carre_core::harness::{self, Node};
use tauri::State;

use super::invalid_owned;
use super::wires::collect_wire_doc;
use super::{SpliceRow, WireDoc};
use crate::error::{invalid, CmdResult};
use crate::state::AppState;

/// 把 `n-0012` 里的 12 取出来（认不出就是 0）。
fn id_number(id: &str, prefix: &str) -> u32 {
    id.trim()
        .strip_prefix(prefix)
        .and_then(|rest| rest.parse::<u32>().ok())
        .unwrap_or(0)
}

fn is_splice(node: &Node) -> bool {
    harness::NodeKind::parse(node.kind.trim()) == harness::NodeKind::Splice
}

/// 只存并接点：节点表换掉，导线文件**只在撞号自愈时才重写**。
pub fn save_splices(
    project: &str,
    harness_id: &str,
    splices: Vec<SpliceRow>,
) -> CmdResult<WireDoc> {
    let mut harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let before = harness.clone();

    // ① 结构节点（接插件 / 分支点 / 过孔…）原样留着，只把并接点换掉
    let mut all_nodes: Vec<Node> = harness
        .nodes
        .iter()
        .filter(|node| !is_splice(node))
        .cloned()
        .collect();
    let mut node_ids: Vec<String> = all_nodes
        .iter()
        .map(|node| node.id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect();

    let mut splice_nodes: Vec<Node> = splices.into_iter().map(SpliceRow::into_node).collect();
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

    // ② 并接点自己的对错（重名）。挡保存：两个点叫一个名字，图上分不出
    let problems = harness::splice_problems(&splice_nodes);
    if !problems.is_empty() {
        return Err(invalid(&problems.join("；")));
    }

    // ③ 删掉的点如果还被导线接着，拒 —— 否则那几根线的端点会指向不存在的节点
    let mut wires = harness.load_wires();
    let alive: Vec<String> = splice_nodes
        .iter()
        .map(|node| node.id.trim().to_string())
        .collect();
    let gone: Vec<String> = harness
        .nodes
        .iter()
        .filter(|node| is_splice(node))
        .map(|node| node.id.trim().to_string())
        .filter(|id| !id.is_empty() && !alive.contains(id))
        .collect();
    if !gone.is_empty() {
        let mut blocked: Vec<String> = Vec::new();
        for wire in &wires {
            for side in [wire.from_node.trim(), wire.to_node.trim()] {
                if !side.is_empty() && gone.iter().any(|id| id == side) {
                    let no = wire.no.trim();
                    blocked.push(if no.is_empty() {
                        "（未编号）".to_string()
                    } else {
                        no.to_string()
                    });
                }
            }
        }
        if !blocked.is_empty() {
            blocked.sort();
            blocked.dedup();
            return Err(invalid(&format!(
                "这个并接点还接着线（{}）：先把这些线的端点改到别处，再删它",
                blocked.join("、")
            )));
        }
    }

    // ④ 撞号自愈：导线端点跟着换号。只改这一处，别的导线内容一个字不动
    if !renames.is_empty() {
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
    }

    let used_max = node_ids
        .iter()
        .map(|id| id_number(id, "n-"))
        .max()
        .unwrap_or(0);
    harness.node_seq = harness.node_seq.max(floor).max(used_max);

    all_nodes.extend(splice_nodes);
    harness.nodes = all_nodes;
    if before != harness || !renames.is_empty() {
        before.snapshot_before_change().map_err(invalid_owned)?;
    }
    harness.save().map_err(invalid_owned)?;
    // 只有换过号才需要重写导线文件（否则导线文件保持原样，一次都不碰）
    if !renames.is_empty() {
        harness.save_wires(&wires).map_err(invalid_owned)?;
    }
    let power = harness::load_power(project.trim());
    let devices = harness::load_devices(project.trim());
    Ok(collect_wire_doc(&harness, &power, &devices))
}

#[tauri::command]
pub fn harness_save_splices(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    splices: Vec<SpliceRow>,
) -> CmdResult<WireDoc> {
    save_splices(&project, &harness_id, splices)
}
