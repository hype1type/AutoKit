//! 线束 / 器件 / 电源 / 节点 / 校验的只读工具实现。
//!
//! 这里不直接碰 SQLite：全部通过 `carre_core::harness::*` 的读取入口拿领域对象，
//! 再映射成稳定的 camelCase JSON，避免把 core 内部字段名（中文键）暴露给 MCP 客户端。

use std::collections::BTreeMap;

use carre_core::electric::Electric;
use carre_core::harness::*;
use serde_json::{json, Value};

use crate::args::{limit, offset, opt_str, paginate, require_str};
use crate::service::ServiceError;

pub fn call(name: &str, args: &Value) -> Result<Value, ServiceError> {
    match name {
        "list_projects" => list_projects(),
        "get_project_summary" => get_project_summary(args),
        "list_harnesses" => list_harnesses(args),
        "get_harness_overview" => get_harness_overview(args),
        "check_harness" => check_harness(args),
        "list_connectors" => list_connectors(args),
        "list_pins" => list_pins(args),
        "list_wires" => list_wires(args),
        "get_wire_bom" => get_wire_bom(args),
        "list_devices" => list_devices(args),
        "get_device_detail" => get_device_detail(args),
        "list_logical_wires" => list_logical_wires(args),
        "get_power_summary" => get_power_summary(args),
        "list_nodes" => list_nodes(args),
        "get_node_detail" => get_node_detail(args),
        other => Err(ServiceError::new(
            "TOOL_NOT_FOUND",
            format!("未知工具：{other}"),
        )),
    }
}

fn project_json(project: &Project) -> Value {
    json!({
        "id": project.id,
        "code": project.code,
        "name": project.name,
        "label": project.label(),
        "note": project.note,
        "created": project.created,
    })
}

fn require_project(project_id: &str) -> Result<Project, ServiceError> {
    find_project(project_id).ok_or_else(|| {
        ServiceError::not_found(format!(
            "项目 {project_id} 不存在；先用 list_projects 查可用项目"
        ))
    })
}

fn load_harness(project: &str, harness_id: &str) -> Result<Harness, ServiceError> {
    load_in(project, harness_id).map_err(|err| {
        ServiceError::not_found(format!(
            "在项目 {project} 里读不到线束 {harness_id}：{err}；先用 list_harnesses 确认 id"
        ))
    })
}

fn project_and_harness(args: &Value) -> Result<(String, Harness), ServiceError> {
    let project = require_str(args, "projectId")?;
    let harness_id = require_str(args, "harnessId")?;
    require_project(&project)?;
    let harness = load_harness(&project, &harness_id)?;
    Ok((project, harness))
}

fn list_projects() -> Result<Value, ServiceError> {
    let items: Vec<Value> = load_projects().iter().map(project_json).collect();
    Ok(json!({ "total": items.len(), "items": items }))
}

fn get_project_summary(args: &Value) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    let project = require_project(&project_id)?;
    let heads = load_index(&project_id);
    let devices = load_devices(&project_id);
    let logical = load_logical_wires(&project_id);
    let power = load_power(&project_id);
    let harnesses: Vec<Value> = heads
        .iter()
        .map(|head| {
            json!({
                "id": head.id,
                "code": head.code,
                "name": head.name,
                "connectorCount": head.connector_count,
                "remark": head.remark,
            })
        })
        .collect();
    Ok(json!({
        "project": project_json(&project),
        "harnessCount": heads.len(),
        "harnesses": harnesses,
        "deviceCount": devices.len(),
        "logicalWireCount": logical.len(),
        "powerCounts": {
            "fuses": power.fuses.len(),
            "grounds": power.grounds.len(),
            "boxes": power.boxes.len(),
        },
    }))
}

fn list_harnesses(args: &Value) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let items: Vec<Value> = load_index(&project_id)
        .iter()
        .map(|head| {
            json!({
                "id": head.id,
                "code": head.code,
                "name": head.name,
                "connectorCount": head.connector_count,
                "remark": head.remark,
            })
        })
        .collect();
    Ok(json!({ "projectId": project_id, "total": items.len(), "items": items }))
}

fn pin_counts(pins: &[Pin]) -> Value {
    let mut used = 0usize;
    let mut blank = 0usize;
    let mut reserved = 0usize;
    for pin in pins {
        match PinState::parse(&pin.state) {
            PinState::Used => used += 1,
            PinState::Blank => blank += 1,
            PinState::Reserved => reserved += 1,
        }
    }
    json!({
        "total": pins.len(),
        "used": used,
        "blank": blank,
        "reserved": reserved,
    })
}

fn connector_json(connector: &Connector, pins: &[Pin]) -> Value {
    json!({
        "id": connector.id,
        "code": connector.code,
        "name": connector.name,
        "deviceId": connector.device_id,
        "role": connector.role,
        "model": connector.model,
        "cavities": connector.cavities,
        "mate": connector.mate,
        "pinMap": connector.pin_map,
        "sheets": connector.sheets,
        "viewSide": connector.view_side,
        "pinStart": connector.pin_start,
        "latch": connector.latch,
        "remark": connector.remark,
        "pinCounts": pin_counts(pins),
    })
}

fn connector_pins<'a>(tables: &'a HarnessTables, connector_id: &str) -> &'a [Pin] {
    match tables.pins.get(connector_id) {
        Some(set) => {
            let config = set.active_config();
            set.pins(&config)
        }
        None => &[],
    }
}

fn list_connectors(args: &Value) -> Result<Value, ServiceError> {
    let (_, harness) = project_and_harness(args)?;
    let tables = harness.load_tables();
    let items: Vec<Value> = harness
        .connectors
        .iter()
        .map(|connector| connector_json(connector, connector_pins(&tables, &connector.id)))
        .collect();
    Ok(json!({
        "projectId": require_str(args, "projectId")?,
        "harnessId": harness.id,
        "total": items.len(),
        "items": items,
    }))
}

fn pin_json(connector: &Connector, pin: &Pin) -> Value {
    json!({
        "connectorId": connector.id,
        "connectorCode": connector.code,
        "connectorName": connector.name,
        "pin": pin.no,
        "state": pin.state,
        "signal": pin.signal,
        "code": pin.code,
        "desc": pin.desc,
        "descSource": pin.desc_src,
        "kind": pin.kind,
        "dir": pin.dir,
        "currentMa": pin.current_ma,
        "wireGauge": pin.wire,
        "wireMm2": pin.wire.map(|w| w as f64 / 100.0),
        "terminalSeries": pin.terminal,
        "fuse": pin.fuse,
        "fuseTerminal": pin.fuse_terminal,
        "ground": pin.ground,
        "deviceId": pin.device_id,
        "devicePort": pin.device_port,
        "remark": pin.remark,
    })
}

fn list_pins(args: &Value) -> Result<Value, ServiceError> {
    let (_, harness) = project_and_harness(args)?;
    let connector_filter = opt_str(args, "connectorId");
    let state_filter = opt_str(args, "state");
    let signal_filter = opt_str(args, "signal").map(|text| text.to_lowercase());
    let tables = harness.load_tables();
    let mut rows = Vec::new();
    for connector in &harness.connectors {
        if let Some(filter) = connector_filter.as_deref() {
            if connector.id != filter {
                continue;
            }
        }
        for pin in connector_pins(&tables, &connector.id) {
            if let Some(state) = state_filter.as_deref() {
                if PinState::parse(&pin.state).as_str() != PinState::parse(state).as_str() {
                    continue;
                }
            }
            if let Some(keyword) = signal_filter.as_deref() {
                let haystack = format!(
                    "{} {} {} {}",
                    pin.no, pin.signal, pin.code, pin.desc
                )
                .to_lowercase();
                if !haystack.contains(keyword) {
                    continue;
                }
            }
            rows.push(pin_json(connector, pin));
        }
    }
    let page = paginate(rows, offset(args)?, limit(args)?, |value| value.clone());
    Ok(page)
}

fn wire_json(wire: &Wire) -> Value {
    json!({
        "id": wire.id,
        "code": wire.no,
        "from": wire_endpoint(&wire.from_connector, &wire.from_pin, &wire.from_node),
        "to": wire_endpoint(&wire.to_connector, &wire.to_pin, &wire.to_node),
        "wireGauge": wire.wire,
        "wireMm2": wire.wire.map(|w| w as f64 / 100.0),
        "color": wire.color,
        "color2": wire.color2,
        "lengthMm": wire.length_mm,
        "lengthSource": wire.length_src,
        "group": wire.group,
        "segments": wire.segments,
        "remark": wire.remark,
    })
}

fn wire_endpoint(connector: &str, pin: &str, node: &str) -> Value {
    json!({
        "connectorId": connector,
        "pin": pin,
        "node": node,
        "isNodeEndpoint": !node.trim().is_empty(),
    })
}

fn list_wires(args: &Value) -> Result<Value, ServiceError> {
    let (_, harness) = project_and_harness(args)?;
    let keyword = opt_str(args, "keyword").map(|text| text.to_lowercase());
    let connector_filter = opt_str(args, "connectorId");
    let tables = harness.load_tables();
    let mut rows: Vec<&Wire> = Vec::new();
    for wire in &tables.wires {
        if let Some(connector) = connector_filter.as_deref() {
            if wire.from_connector != connector && wire.to_connector != connector {
                continue;
            }
        }
        if let Some(keyword) = keyword.as_deref() {
            let haystack = format!(
                "{} {} {} {}",
                wire.no, wire.color, wire.color2, wire.remark
            )
            .to_lowercase();
            if !haystack.contains(keyword) {
                continue;
            }
        }
        rows.push(wire);
    }
    let page = paginate(rows, offset(args)?, limit(args)?, |wire| wire_json(wire));
    Ok(page)
}

pub(crate) fn checks_json(harness: &Harness, tables: &HarnessTables, devices: &[Device], power: &PowerSet) -> Value {
    let sets: Vec<PinSet> = tables.pins.values().cloned().collect();
    let progress = progress_of(&harness.connectors, &sets);
    let stats = wire_stats(
        &tables.wires,
        &harness.connectors,
        &sets,
        &harness.nodes,
        &power.grounds,
        devices,
        &power.fuses,
    );
    let electric = Electric::load_default();
    let bom = bom_of_with_extras(
        &harness.connectors,
        &sets,
        &tables.wires,
        &electric,
        &harness.fixed_points,
        &harness.protections,
        &harness.attachments,
    );
    let mut issues: Vec<Value> = Vec::new();
    let mut push = |category: &str, message: String| {
        issues.push(json!({ "category": category, "message": message }));
    };
    for message in wire_problems(
        &tables.wires,
        &harness.connectors,
        &sets,
        &harness.nodes,
        &power.grounds,
        devices,
        &power.fuses,
    ) {
        push("wires", message);
    }
    for connector in &harness.connectors {
        for pin in connector_pins(tables, &connector.id) {
            for message in pin_ref_problems(pin, &power.fuses, &power.grounds) {
                push(
                    "power",
                    format!(
                        "{} 孔 {}：{}",
                        if connector.code.trim().is_empty() {
                            connector.id.as_str()
                        } else {
                            connector.code.as_str()
                        },
                        pin.no,
                        message
                    ),
                );
            }
        }
    }
    for message in tree_problems(&harness.nodes, &harness.segments, &harness.connectors) {
        push("nodes", message);
    }
    for message in &bom.gaps {
        push("bom", message.clone());
    }
    for message in power_problems_with_boxes(&power.fuses, &power.grounds, &power.boxes) {
        push("power", message);
    }
    for connector in &harness.connectors {
        if connector.cavities > 0 {
            let pins = connector_pins(tables, &connector.id);
            if !pins.is_empty() {
                for message in pin_trim_problems(connector, pins, &tables.wires, connector.cavities) {
                    push("pins", message);
                }
            }
        }
    }
    json!({
        "ok": issues.is_empty(),
        "issueCount": issues.len(),
        "issues": issues,
        "progress": {
            "connectors": progress.connectors,
            "missingPinSets": progress.missing_pins,
            "pinsWithoutSignal": progress.pins_without_signal,
            "blankPins": progress.blank_pins,
            "reservedPins": progress.reserved_pins,
        },
        "wireStats": {
            "total": stats.total,
            "noWireGauge": stats.no_wire,
            "noLength": stats.no_length,
            "noLengthSource": stats.no_length_src,
            "dangling": stats.dangling,
            "duplicateNo": stats.duplicate_no,
        },
        "bom": {
            "wireCount": bom.wire_count,
            "wireLengthMm": bom.wire_length_mm,
            "wireNoLength": bom.wire_no_length,
            "wireNoSource": bom.wire_no_src,
            "gapCount": bom.gaps.len(),
        }
    })
}

/// 对一份内存中的线束执行完整校验（含孔位、导线、电源、BOM 与走向树），
/// 给 MCP 变更计划做写入前/写入后对比。
pub(crate) fn checks_for(project_id: &str, harness: &Harness) -> Value {
    let tables = harness.load_tables();
    let devices = load_devices(project_id);
    let power = load_power(project_id);
    checks_json(harness, &tables, &devices, &power)
}

fn get_harness_overview(args: &Value) -> Result<Value, ServiceError> {
    let (project_id, harness) = project_and_harness(args)?;
    let tables = harness.load_tables();
    let devices = load_devices(&project_id);
    let power = load_power(&project_id);
    let checks = checks_json(&harness, &tables, &devices, &power);
    let connector_rows: Vec<Value> = harness
        .connectors
        .iter()
        .map(|connector| {
            json!({
                "id": connector.id,
                "code": connector.code,
                "name": connector.name,
                "deviceId": connector.device_id,
                "role": connector.role,
                "model": connector.model,
                "cavities": connector.cavities,
                "model": connector.model,
                "pinCounts": pin_counts(connector_pins(&tables, &connector.id)),
            })
        })
        .collect();
    let device_refs: Vec<Value> = devices
        .iter()
        .filter(|device| {
            harness.connectors.iter().any(|connector| connector.device_id == device.id)
        })
        .map(|device| json!({ "id": device.id, "tag": device.tag, "name": device.name }))
        .collect();
    Ok(json!({
        "projectId": project_id,
        "harness": {
            "id": harness.id,
            "code": harness.code,
            "name": harness.name,
            "remark": harness.remark,
            "drawings": harness.drawings,
        },
        "counts": {
            "connectors": harness.connectors.len(),
            "pins": tables.pins.values().map(|set| set.pins(&set.active_config()).len()).sum::<usize>(),
            "wires": tables.wires.len(),
            "nodes": harness.nodes.len(),
            "segments": harness.segments.len(),
            "groups": harness.groups.len(),
        },
        "connectors": connector_rows,
        "devices": device_refs,
        "checks": checks,
    }))
}

fn check_harness(args: &Value) -> Result<Value, ServiceError> {
    let (project_id, harness) = project_and_harness(args)?;
    let tables = harness.load_tables();
    let devices = load_devices(&project_id);
    let power = load_power(&project_id);
    let mut out = checks_json(&harness, &tables, &devices, &power);
    out["projectId"] = Value::String(project_id);
    out["harnessId"] = Value::String(harness.id);
    Ok(out)
}

fn bom_json(bom: &Bom) -> Value {
    let materials: Vec<Value> = bom
        .materials
        .iter()
        .map(|item| {
            json!({
                "kind": item.kind,
                "code": item.code,
                "name": item.name,
                "quantity": item.qty,
                "unit": item.unit,
                "lengthMm": item.length_mm,
                "usedIn": item.used_in,
                "remark": item.remark,
            })
        })
        .collect();
    json!({
        "materials": materials,
        "gaps": bom.gaps,
        "wireCount": bom.wire_count,
        "wireLengthMm": bom.wire_length_mm,
        "wireNoLength": bom.wire_no_length,
        "wireNoSource": bom.wire_no_src,
    })
}

fn get_wire_bom(args: &Value) -> Result<Value, ServiceError> {
    let (_, harness) = project_and_harness(args)?;
    let tables = harness.load_tables();
    let electric = Electric::load_default();
    let bom = bom_of_with_extras(
        &harness.connectors,
        &tables.pins.values().cloned().collect::<Vec<_>>(),
        &tables.wires,
        &electric,
        &harness.fixed_points,
        &harness.protections,
        &harness.attachments,
    );
    Ok(json!({ "projectId": require_str(args, "projectId")?, "harnessId": harness.id, "bom": bom_json(&bom) }))
}

fn device_json(device: &Device) -> Value {
    json!({
        "id": device.id,
        "tag": device.tag,
        "name": device.name,
        "category": device.category,
        "systemTag": device.system_tag,
        "location": device.location,
        "coord": device.coord,
        "symbolId": device.symbol_id,
        "functionalKind": device.functional.kind,
        "remark": device.remark,
    })
}

fn list_devices(args: &Value) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let items: Vec<Value> = load_devices(&project_id).iter().map(device_json).collect();
    Ok(json!({ "projectId": project_id, "total": items.len(), "items": items }))
}

fn binding_json(binding: &DeviceBinding) -> Value {
    json!({
        "port": binding.port,
        "harnessId": binding.harness_id,
        "harnessCode": binding.harness_code,
        "connectorId": binding.connector_id,
        "connectorCode": binding.connector_code,
        "connectorName": binding.connector_name,
        "pin": binding.pin,
        "signal": binding.signal,
        "code": binding.code,
        "pinKind": binding.pin_kind,
        "currentMa": binding.current_ma,
        "fuse": binding.fuse,
        "fuseTerminal": binding.fuse_terminal,
        "ground": binding.ground,
        "wireNo": binding.wire_no,
        "wireColor": binding.wire_color,
        "wireColor2": binding.wire_color2,
        "wireGauge": binding.wire_gauge,
        "peer": binding.peer,
    })
}

fn get_device_detail(args: &Value) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    let device_id = require_str(args, "deviceId")?;
    require_project(&project_id)?;
    let devices = load_devices(&project_id);
    let device = devices
        .iter()
        .find(|item| item.id == device_id)
        .ok_or_else(|| {
            ServiceError::not_found(format!(
                "项目 {project_id} 里没有器件 {device_id}；先用 list_devices 确认 id"
            ))
        })?;
    let heads = load_index(&project_id);
    let mut harnesses = Vec::new();
    for head in &heads {
        if let Ok(harness) = load_in(&project_id, &head.id) {
            harnesses.push(harness);
        }
    }
    let bindings = device_bindings(&harnesses, &device_id);
    let power = load_power(&project_id);
    let electrical = device_electrical_info(
        device,
        &bindings,
        &devices,
        &power.fuses,
        &power.grounds,
        &power.boxes,
    );
    Ok(json!({
        "projectId": project_id,
        "device": device_json(device),
        "functional": serde_json::to_value(&device.functional).unwrap_or(Value::Null),
        "bindings": bindings.iter().map(binding_json).collect::<Vec<_>>(),
        "electrical": electrical,
    }))
}

fn list_logical_wires(args: &Value) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let items: Vec<Value> = load_logical_wires(&project_id)
        .iter()
        .map(|wire| {
            json!({
                "id": wire.id,
                "code": wire.code,
                "fromDevice": wire.from_device,
                "fromPort": wire.from_port,
                "toDevice": wire.to_device,
                "toPort": wire.to_port,
                "remark": wire.remark,
            })
        })
        .collect();
    Ok(json!({ "projectId": project_id, "total": items.len(), "items": items }))
}

fn get_power_summary(args: &Value) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let power = load_power(&project_id);
    let fuses: Vec<Value> = power
        .fuses
        .iter()
        .map(|fuse| {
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
        })
        .collect();
    let grounds: Vec<Value> = power
        .grounds
        .iter()
        .map(|ground| {
            json!({
                "id": ground.id,
                "code": ground.code,
                "place": ground.place,
                "kind": ground.kind,
                "mount": ground.mount,
                "remark": ground.remark,
            })
        })
        .collect();
    let boxes: Vec<Value> = power
        .boxes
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
        .collect();
    Ok(json!({
        "projectId": project_id,
        "fuses": fuses,
        "grounds": grounds,
        "boxes": boxes,
        "problems": power_problems_with_boxes(&power.fuses, &power.grounds, &power.boxes),
    }))
}

fn connector_lookup(harness: &Harness) -> BTreeMap<&str, &Connector> {
    harness
        .connectors
        .iter()
        .map(|connector| (connector.id.as_str(), connector))
        .collect()
}

fn node_label(node: &Node, connectors: &BTreeMap<&str, &Connector>) -> String {
    if !node.name.trim().is_empty() {
        return node.name.trim().to_string();
    }
    connectors
        .get(node.connector.as_str())
        .map(|connector| connector.code.clone())
        .filter(|code| !code.trim().is_empty())
        .unwrap_or_else(|| node.id.clone())
}

fn segment_json(segment: &Segment) -> Value {
    json!({
        "id": segment.id,
        "from": segment.from,
        "to": segment.to,
        "lengthMm": segment.length_mm,
        "lengthSource": segment.length_src,
        "wrap": segment.wrap,
        "dir": segment.dir,
    })
}

fn node_json(
    node: &Node,
    connectors: &BTreeMap<&str, &Connector>,
    parent_id: Option<&str>,
    child_edges: &[(String, &Segment)],
) -> Value {
    json!({
        "id": node.id,
        "kind": node.kind,
        "kindLabel": NodeKind::parse(&node.kind).as_str(),
        "connectorId": node.connector,
        "connectorCode": connectors.get(node.connector.as_str()).map(|c| c.code.clone()).unwrap_or_default(),
        "name": node.name,
        "label": node_label(node, connectors),
        "remark": node.remark,
        "coord": node.coord,
        "parentId": parent_id,
        "children": child_edges.iter().map(|(child, segment)| json!({
            "id": child,
            "segmentId": segment.id,
            "lengthMm": segment.length_mm,
            "dir": segment.dir,
        })).collect::<Vec<_>>(),
    })
}

fn node_tree(harness: &Harness) -> (BTreeMap<&str, Option<&str>>, BTreeMap<&str, Vec<(String, &Segment)>>) {
    let mut parents: BTreeMap<&str, Option<&str>> = BTreeMap::new();
    let mut children: BTreeMap<&str, Vec<(String, &Segment)>> = BTreeMap::new();
    for node in &harness.nodes {
        parents.insert(node.id.as_str(), None);
    }
    for segment in &harness.segments {
        parents.insert(segment.to.as_str(), Some(segment.from.as_str()));
        children
            .entry(segment.from.as_str())
            .or_default()
            .push((segment.to.clone(), segment));
    }
    (parents, children)
}

fn list_nodes(args: &Value) -> Result<Value, ServiceError> {
    let (_, harness) = project_and_harness(args)?;
    let connectors = connector_lookup(&harness);
    let (parents, children) = node_tree(&harness);
    let nodes: Vec<Value> = harness
        .nodes
        .iter()
        .map(|node| {
            let kids = children.get(node.id.as_str()).map(Vec::as_slice).unwrap_or(&[]);
            node_json(
                node,
                &connectors,
                parents.get(node.id.as_str()).and_then(|value| *value),
                kids,
            )
        })
        .collect();
    let segments: Vec<Value> = harness.segments.iter().map(segment_json).collect();
    Ok(json!({
        "projectId": require_str(args, "projectId")?,
        "harnessId": harness.id,
        "total": nodes.len(),
        "nodes": nodes,
        "segments": segments,
        "problems": tree_problems(&harness.nodes, &harness.segments, &harness.connectors),
    }))
}

fn get_node_detail(args: &Value) -> Result<Value, ServiceError> {
    let (_, harness) = project_and_harness(args)?;
    let node_id = require_str(args, "nodeId")?;
    let connectors = connector_lookup(&harness);
    let (parents, children) = node_tree(&harness);
    let node = harness
        .nodes
        .iter()
        .find(|node| node.id == node_id)
        .ok_or_else(|| {
            ServiceError::not_found(format!(
                "线束 {} 里没有节点 {node_id}；先用 list_nodes 确认 id",
                harness.id
            ))
        })?;
    let parent_id = parents.get(node.id.as_str()).and_then(|value| *value);
    let parent_edge = parent_id.and_then(|parent| {
        harness
            .segments
            .iter()
            .find(|segment| segment.from == parent && segment.to == node.id)
    });
    let kids = children.get(node.id.as_str()).map(Vec::as_slice).unwrap_or(&[]);
    let mut out = node_json(node, &connectors, parent_id, kids);
    out["incomingSegment"] = parent_edge.map(segment_json).unwrap_or(Value::Null);
    out["connector"] = if node.connector.is_empty() {
        Value::Null
    } else {
        let tables = harness.load_tables();
        connectors
            .get(node.connector.as_str())
            .map(|connector| connector_json(connector, connector_pins(&tables, &connector.id)))
            .unwrap_or(Value::Null)
    };
    Ok(json!({
        "projectId": require_str(args, "projectId")?,
        "harnessId": harness.id,
        "node": out,
    }))
}
