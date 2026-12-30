//! 电源分配 / 接地的只读专题查询（跨线束汇总，口径全部来自 `carre_core::harness::power`）。
//!
//! 已有 `get_power_summary` 只列保险丝 / 配电盒 / 接地点原始字段；这里补上页面实际使用的
//! 分配关系：每条保险丝下挂了哪些孔、负载合计 / 是否过载 / 上游链路 / 所属馈电，
//! 以及每个搭铁点压了哪些孔、固定形式容量与是否超限。

use carre_core::harness::*;
use serde_json::{json, Value};

use crate::args::{opt_str, require_str};
use crate::service::ServiceError;

pub fn call(name: &str, args: &Value) -> Result<Value, ServiceError> {
    match name {
        "get_power_allocation" => get_power_allocation(args),
        "get_ground_allocation" => get_ground_allocation(args),
        other => Err(ServiceError::new(
            "TOOL_NOT_FOUND",
            format!("未知工具：{other}"),
        )),
    }
}

fn require_project(project_id: &str) -> Result<(), ServiceError> {
    if find_project(project_id).is_some() {
        Ok(())
    } else {
        Err(ServiceError::not_found(format!(
            "项目 {project_id} 不存在；先用 list_projects 查可用项目"
        )))
    }
}

fn project_harnesses(project_id: &str) -> (Vec<Harness>, Vec<String>) {
    let mut harnesses = Vec::new();
    let mut unreadable = Vec::new();
    for head in load_index(project_id) {
        match load_in(project_id, &head.id) {
            Ok(harness) => harnesses.push(harness),
            Err(err) => unreadable.push(format!("线束 {}（{}）读取失败：{err}", head.code, head.id)),
        }
    }
    (harnesses, unreadable)
}

fn pin_use_json(item: &PinUse) -> Value {
    json!({
        "harnessId": item.harness,
        "harnessCode": item.harness_code,
        "connectorId": item.connector,
        "connectorCode": item.connector_code,
        "pin": item.pin,
        "signal": item.signal,
        "desc": item.desc,
        "kind": item.kind,
        "currentMa": item.current_ma,
        "fuse": item.fuse,
        "fuseTerminal": item.fuse_terminal,
        "ground": item.ground,
        "title": item.title(),
    })
}

fn fuse_json(fuse: &Fuse) -> Value {
    json!({
        "id": fuse.id,
        "code": fuse.code,
        "ratingMa": fuse.rating_ma,
        "kind": fuse.kind,
        "upstream": fuse.upstream,
        "upstreamPort": fuse.upstream_port,
        "place": fuse.place,
        "boxId": fuse.box_id,
        "feed": fuse.feed,
        "slot": fuse.slot,
        "remark": fuse.remark,
    })
}

fn ground_json(ground: &GroundPoint) -> Value {
    json!({
        "id": ground.id,
        "code": ground.code,
        "place": ground.place,
        "kind": ground.kind,
        "mount": ground.mount,
        "remark": ground.remark,
    })
}

fn boxes_json(boxes: &[DistributionBox]) -> Vec<Value> {
    boxes
        .iter()
        .map(|box_| {
            json!({
                "id": box_.id,
                "code": box_.code,
                "name": box_.name,
                "supply": box_.supply,
                "slotCount": box_.slot_count,
                "remark": box_.remark,
                "feeds": box_.effective_feeds().iter().map(|feed| json!({
                    "code": feed.code,
                    "upstream": feed.upstream,
                    "upstreamPort": feed.upstream_port,
                })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

fn fuse_use_json(item: &FuseUse, fuses: &[Fuse]) -> Value {
    let status = if item.overload() {
        "overload"
    } else if item.members.is_empty() {
        "no_load"
    } else if item.fuse.rating_ma.is_none() {
        "unrated"
    } else {
        "ok"
    };
    json!({
        "id": item.fuse.id,
        "code": item.fuse.code,
        "fuse": fuse_json(&item.fuse),
        "sourceText": source_text(&item.fuse.upstream, fuses),
        "chain": item.chain,
        "feedCode": item.feed_code,
        "feedUpstream": item.feed_upstream,
        "members": item.members.iter().map(pin_use_json).collect::<Vec<_>>(),
        "memberCount": item.members.len(),
        "loadMa": item.load_ma,
        "ratingMa": item.fuse.rating_ma,
        "overload": item.overload(),
        "status": status,
    })
}

fn get_power_allocation(args: &Value) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let (harnesses, unreadable) = project_harnesses(&project_id);
    let saved = load_power(&project_id);
    let doc = build_power_with_boxes(&harnesses, &saved.fuses, &saved.grounds, &saved.boxes);
    let filter = opt_str(args, "fuse").map(|text| text.to_lowercase());

    let fuses: Vec<Value> = doc
        .fuses
        .iter()
        .filter(|item| {
            filter
                .as_deref()
                .map(|key| {
                    item.fuse.id.to_lowercase() == key
                        || item.fuse.code.trim().to_lowercase() == key
                })
                .unwrap_or(true)
        })
        .map(|item| fuse_use_json(item, &saved.fuses))
        .collect();
    let total_load_ma: u64 = doc.fuses.iter().map(|item| item.load_ma).sum();
    let overload_count = doc.fuses.iter().filter(|item| item.overload()).count();
    let unloaded_count = doc.fuses.iter().filter(|item| item.members.is_empty()).count();

    Ok(json!({
        "projectId": project_id,
        "totalFuses": doc.fuses.len(),
        "returnedFuses": fuses.len(),
        "totalLoadMa": total_load_ma,
        "overloadCount": overload_count,
        "unloadedCount": unloaded_count,
        "fuses": fuses,
        "boxes": boxes_json(&saved.boxes),
        "barePower": doc.bare_power.iter().map(pin_use_json).collect::<Vec<_>>(),
        "problems": doc.problems,
        "notes": doc.notes,
        "unreadable": unreadable,
    }))
}

fn ground_use_json(item: &GroundUse) -> Value {
    let capacity = ground_capacity(&item.ground.mount);
    let current_ma: u64 = item
        .members
        .iter()
        .filter_map(|member| member.current_ma)
        .map(u64::from)
        .sum();
    json!({
        "id": item.ground.id,
        "code": item.ground.code,
        "ground": ground_json(&item.ground),
        "members": item.members.iter().map(pin_use_json).collect::<Vec<_>>(),
        "memberCount": item.members.len(),
        "capacity": capacity,
        "crowded": item.members.len() > capacity,
        "currentMa": current_ma,
    })
}

fn get_ground_allocation(args: &Value) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let (harnesses, unreadable) = project_harnesses(&project_id);
    let saved = load_power(&project_id);
    let doc = build_power_with_boxes(&harnesses, &saved.fuses, &saved.grounds, &saved.boxes);
    let filter = opt_str(args, "ground").map(|text| text.to_lowercase());

    let grounds: Vec<Value> = doc
        .grounds
        .iter()
        .filter(|item| {
            filter
                .as_deref()
                .map(|key| {
                    item.ground.id.to_lowercase() == key
                        || item.ground.code.trim().to_lowercase() == key
                })
                .unwrap_or(true)
        })
        .map(ground_use_json)
        .collect();
    let crowded_count = doc
        .grounds
        .iter()
        .filter(|item| item.members.len() > ground_capacity(&item.ground.mount))
        .count();
    let unloaded_count = doc
        .grounds
        .iter()
        .filter(|item| item.members.is_empty())
        .count();

    Ok(json!({
        "projectId": project_id,
        "totalGrounds": doc.grounds.len(),
        "returnedGrounds": grounds.len(),
        "crowdedCount": crowded_count,
        "unloadedCount": unloaded_count,
        "grounds": grounds,
        "bareGround": doc.bare_ground.iter().map(pin_use_json).collect::<Vec<_>>(),
        "problems": doc.problems,
        "notes": doc.notes,
        "unreadable": unreadable,
    }))
}
