//! 电源分配 / 接地的只读专题查询（跨线束汇总，口径全部来自 `carre_core::harness::power`）。
//!
//! 已有 `get_power_summary` 只列保险丝 / 配电盒 / 接地点原始字段；这里补上页面实际使用的
//! 分配关系：每条保险丝下挂了哪些孔、负载合计 / 是否过载 / 上游链路 / 所属馈电，
//! 以及每个搭铁点压了哪些孔、固定形式容量与是否超限。

use carre_core::connector_library::ConnectorLibrary;
use carre_core::harness::*;
use serde_json::{json, Value};

use crate::args::{opt_str, require_str};
use crate::service::ServiceError;

pub fn call(name: &str, args: &Value) -> Result<Value, ServiceError> {
    match name {
        "get_power_allocation" => get_power_allocation(args),
        "get_ground_allocation" => get_ground_allocation(args),
        "get_power_calc" => get_power_calc(args),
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
                    "ratingMa": feed.rating_ma,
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

fn ground_use_json(item: &GroundUse) -> Value {    let capacity = ground_capacity(&item.ground.mount);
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

fn calc_member_json(item: &CalcMember) -> Value {
    json!({
        "harnessId": item.harness_id,
        "harnessCode": item.harness_code,
        "connectorId": item.connector_id,
        "connectorCode": item.connector_code,
        "pin": item.pin,
        "signal": item.signal,
        "desc": item.desc,
        "kind": item.kind,
        "currentMa": item.current_ma,
        "terminal": item.terminal,
        "terminalRatingMa": item.terminal_rating_ma,
        "wire": item.wire,
        "wireAmpacityMa": item.wire_ampacity_ma,
        "recommendedWire": item.recommended_wire,
        "deviceId": item.device_id,
        "devicePort": item.device_port,
        "title": item.title,
    })
}

fn calc_issue_json(item: &CalcIssue) -> Value {
    json!({
        "key": item.key,
        "rule": item.rule,
        "severity": item.severity,
        "title": item.title,
        "detail": item.detail,
        "fuseId": item.fuse_id,
        "boxId": item.box_id,
        "feedCode": item.feed_code,
        "groundId": item.ground_id,
        "harnessId": item.harness_id,
        "connectorId": item.connector_id,
        "pin": item.pin,
        "wireId": item.wire_id,
    })
}

fn get_power_calc(args: &Value) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let (harnesses, unreadable) = project_harnesses(&project_id);
    let saved = load_power(&project_id);
    let library = ConnectorLibrary::load_default();
    let profile = load_power_profile(&project_id);
    let doc = calculate_power_with_profile(
        &harnesses,
        &saved.fuses,
        &saved.grounds,
        &saved.boxes,
        &library,
        unreadable,
        profile,
    );
    let fuses: Vec<Value> = doc
        .fuses
        .iter()
        .map(|item| {
            json!({
                "fuse": fuse_json(&item.fuse),
                "boxId": item.box_id,
                "boxCode": item.box_code,
                "boxName": item.box_name,
                "feedCode": item.feed_code,
                "feedUpstream": item.feed_upstream,
                "upstream": item.upstream,
                "members": item.members.iter().map(calc_member_json).collect::<Vec<_>>(),
                "loadMa": item.load_ma,
                "totalMa": item.total_ma,
                "childFuses": item.child_fuses,
                "missingCurrent": item.missing_current,
                "totalComplete": item.total_complete,
                "requiredMa": item.required_ma,
                "recommendedFuseMa": item.recommended_fuse_ma,
                "utilizationPermille": item.utilization_permille,
                "status": item.status.as_str(),
            })
        })
        .collect();
    let boxes: Vec<Value> = doc
        .boxes
        .iter()
        .map(|box_| {
            json!({
                "boxId": box_.box_id,
                "code": box_.code,
                "name": box_.name,
                "fuseCount": box_.fuse_count,
                "totalMa": box_.total_ma,
                "feeds": box_.feeds.iter().map(|feed| json!({
                    "boxId": feed.box_id,
                    "boxCode": feed.box_code,
                    "boxName": feed.box_name,
                    "code": feed.code,
                    "upstream": feed.upstream,
                    "upstreamPort": feed.upstream_port,
                    "ratingMa": feed.rating_ma,
                    "fuseIds": feed.fuse_ids,
                    "loadMa": feed.load_ma,
                    "totalMa": feed.total_ma,
                    "missingCurrent": feed.missing_current,
                    "requiredMa": feed.required_ma,
                    "overloaded": feed.overloaded,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let grounds: Vec<Value> = doc
        .grounds
        .iter()
        .map(|item| {
            json!({
                "ground": ground_json(&item.ground),
                "capacity": item.capacity,
                "count": item.count,
                "crowded": item.crowded,
                "members": item.members.iter().map(pin_use_json).collect::<Vec<_>>(),
            })
        })
        .collect();
    let s = &doc.summary;
    Ok(json!({
        "projectId": project_id,
        "profile": { "loadFactorPct": doc.profile.load_factor_pct },
        "summary": {
            "fuseCount": s.fuse_count,
            "loadedFuseCount": s.loaded_fuse_count,
            "spareFuseCount": s.spare_fuse_count,
            "overloadedFuses": s.overloaded_fuses,
            "missingRatingFuses": s.missing_rating_fuses,
            "unknownFuses": s.unknown_fuses,
            "feedCount": s.feed_count,
            "overloadedFeeds": s.overloaded_feeds,
            "groundCount": s.ground_count,
            "crowdedGrounds": s.crowded_grounds,
            "errorCount": s.error_count,
            "warningCount": s.warning_count,
        },
        "fuses": fuses,
        "boxes": boxes,
        "grounds": grounds,
        "issues": doc.issues.iter().map(calc_issue_json).collect::<Vec<_>>(),
        "unreadable": doc.unreadable,
    }))
}
