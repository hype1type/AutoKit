//! 受控写入第三批：器件 / 电源分配与接地 / 代号册 / 符号库 / 接插件库。
//!
//! 这些对象不是按线束整束存盘，而是项目级或应用级数据，所以撤销不能复用
//! `Harness::restore_harness_version`：每条变更在 `changes.json` 里保存目标对象的
//! 写入前 / 写入后快照，撤销时先确认当前对象仍是该次写入后的值，再恢复前快照。

use std::collections::{BTreeMap, BTreeSet};

use carre_core::connector_library::{
    validate_part, ConnectorLibrary, ConnectorPart, PartFields, PartKind,
};
use carre_core::harness::{
    self, Device, DeviceFunctional, DistributionBox, Fuse, GroundPoint, PowerSet,
};
use carre_core::symbol_library::{SymbolLibrary, SymbolRecord};
use carre_core::{connector_code, harness_code, symbol_library_builtins, terminal};
use serde::Serialize;
use serde_json::{json, Value};

use crate::service::{ServiceError, WriteState};
use crate::write_tools::{self, ChangeRecord, PendingPlan, Prepared};

#[derive(Clone)]
pub(crate) enum DataOp {
    SaveDevice { device: Device, create: bool },
    DeleteDevice { device_id: String },
    SaveFuse { fuse: Fuse, create: bool },
    DeleteFuse { id: String },
    SaveGround { ground: GroundPoint, create: bool },
    DeleteGround { id: String },
    SaveBox { box_: DistributionBox, create: bool },
    DeleteBox { id: String },
    SaveCodeBook { kind: String, book: Value, create: bool },
    DeleteCodeBook { kind: String, id: String },
    SetCurrentCodeBook { kind: String, id: String },
    SaveSymbol { record: SymbolRecord, create: bool },
    DeleteSymbol { id: String },
    SaveConnectorPart { part: ConnectorPart, create: bool },
    DeleteConnectorPart { code: String },
}

const TOOLS: &[&str] = &[
    "plan_create_device",
    "plan_update_device",
    "plan_delete_device",
    "plan_save_fuse",
    "plan_delete_fuse",
    "plan_save_ground",
    "plan_delete_ground",
    "plan_save_box",
    "plan_delete_box",
    "plan_save_code_book",
    "plan_delete_code_book",
    "plan_set_current_code_book",
    "plan_save_symbol",
    "plan_delete_symbol",
    "plan_save_housing",
    "plan_save_terminal",
    "plan_save_seal",
    "plan_save_plug",
    "plan_save_other_connector_part",
    "plan_delete_connector_part",
];

pub(crate) fn is_tool(name: &str) -> bool {
    TOOLS.contains(&name)
}

pub(crate) fn plan(
    name: &str,
    args: &Value,
    state: &mut WriteState,
) -> Result<Value, ServiceError> {
    match name {
        "plan_create_device" => plan_save_device(args, state, true),
        "plan_update_device" => plan_save_device(args, state, false),
        "plan_delete_device" => plan_delete_device(args, state),
        "plan_save_fuse" => plan_save_fuse(args, state),
        "plan_delete_fuse" => plan_delete_power(args, state, PowerKind::Fuse),
        "plan_save_ground" => plan_save_ground(args, state),
        "plan_delete_ground" => plan_delete_power(args, state, PowerKind::Ground),
        "plan_save_box" => plan_save_box(args, state),
        "plan_delete_box" => plan_delete_power(args, state, PowerKind::Box),
        "plan_save_code_book" => plan_save_code_book(args, state),
        "plan_delete_code_book" => plan_delete_code_book(args, state),
        "plan_set_current_code_book" => plan_set_current_code_book(args, state),
        "plan_save_symbol" => plan_save_symbol(args, state),
        "plan_delete_symbol" => plan_delete_symbol(args, state),
        "plan_save_housing" => plan_save_connector_part_kind(args, state, PartKind::Sheath, "plan_save_housing"),
        "plan_save_terminal" => plan_save_connector_part_kind(args, state, PartKind::Terminal, "plan_save_terminal"),
        "plan_save_seal" => plan_save_connector_part_kind(args, state, PartKind::Seal, "plan_save_seal"),
        "plan_save_plug" => plan_save_connector_part_kind(args, state, PartKind::Plug, "plan_save_plug"),
        "plan_save_other_connector_part" => {
            plan_save_connector_part_kind(args, state, PartKind::Other, "plan_save_other_connector_part")
        }
        "plan_delete_connector_part" => plan_delete_connector_part(args, state),
        other => Err(ServiceError::new(
            "TOOL_NOT_FOUND",
            format!("未知工具：{other}"),
        )),
    }
}

// ───────────────────────────── 参数与通用工具 ─────────────────────────────

fn require(args: &Value, key: &str) -> Result<String, ServiceError> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
        .ok_or_else(|| ServiceError::invalid(format!("缺少必填参数 {key}")))
}

fn opt_string(args: &Value, key: &str) -> Result<Option<Option<String>>, ServiceError> {
    match args.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(text)) => Ok(Some(Some(text.trim().to_string()))),
        Some(_) => Err(ServiceError::invalid(format!("{key} 必须是字符串或 null"))),
    }
}

fn present_string(args: &Value, key: &str) -> Result<Option<String>, ServiceError> {
    Ok(opt_string(args, key)?.map(|value| value.unwrap_or_default()))
}

fn arg_string(args: &Value, key: &str) -> Result<String, ServiceError> {
    Ok(present_string(args, key)?.unwrap_or_default())
}

fn opt_u32(args: &Value, key: &str) -> Result<Option<Option<u32>>, ServiceError> {
    match args.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::Number(num)) => {
            let value = num
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| ServiceError::invalid(format!("{key} 必须是非负整数")))?;
            Ok(Some(Some(value)))
        }
        Some(_) => Err(ServiceError::invalid(format!("{key} 必须是非负整数或 null"))),
    }
}

fn require_project(project_id: &str) -> Result<(), ServiceError> {
    if harness::find_project(project_id).is_none() {
        return Err(ServiceError::not_found(format!(
            "项目 {project_id} 不存在；先用 list_projects 查可用项目"
        )));
    }
    Ok(())
}

fn json_hash(value: &Value) -> String {
    write_tools::hash_text(&serde_json::to_string(value).unwrap_or_default())
}

fn to_value<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

fn prepared(
    before_fp: String,
    after_fp: String,
    summary: String,
    diff: Value,
    result: Value,
    warnings: Vec<String>,
) -> Prepared {
    Prepared {
        before_fp,
        after_fp,
        summary,
        diff,
        result,
        validation: json!({ "errors": [], "warnings": warnings }),
        impact: json!({ "newIssues": [], "resolvedIssues": [] }),
    }
}

fn finish(
    state: &mut WriteState,
    tool: &str,
    project_id: &str,
    op: DataOp,
    prepared: Prepared,
    args: &Value,
) -> Value {
    write_tools::make_data_plan(
        state,
        tool,
        project_id,
        op,
        prepared,
        write_tools::plan_note(args),
    )
}

fn stale(message: impl Into<String>) -> ServiceError {
    ServiceError::new("STALE_PLAN", message)
}

fn conflict(message: impl Into<String>) -> ServiceError {
    ServiceError::new("UNDO_CONFLICT", message)
}

fn load_harnesses(project_id: &str) -> Vec<harness::Harness> {
    let mut out = Vec::new();
    for head in harness::load_index(project_id) {
        if let Ok(harness) = harness::load_in(project_id, &head.id) {
            out.push(harness);
        }
    }
    out
}

// ───────────────────────────── 器件 ─────────────────────────────

fn parse_functional(
    args: &Value,
    existing: Option<&DeviceFunctional>,
) -> Result<DeviceFunctional, ServiceError> {
    let mut functional = match args.get("functional") {
        None => existing.cloned().unwrap_or_default(),
        Some(Value::Null) => DeviceFunctional::default(),
        Some(value) => serde_json::from_value::<DeviceFunctional>(value.clone())
            .map_err(|err| ServiceError::invalid(format!("functional 格式不对：{err}")))?,
    };
    functional.normalize();
    let problems = functional.problems();
    if !problems.is_empty() {
        return Err(ServiceError::validation(problems.join("；")));
    }
    Ok(functional)
}

fn check_symbol_id(symbol_id: &str) -> Result<(), ServiceError> {
    let id = symbol_id.trim();
    if id.is_empty() {
        return Ok(());
    }
    if SymbolLibrary::load_default().get(id).is_some()
        || symbol_library_builtins::get(id).is_some()
    {
        return Ok(());
    }
    Err(ServiceError::validation(format!(
        "符号 {id} 不存在；先用 list_symbols 查可用符号 id，或留空自动匹配"
    )))
}

fn devices_fp(devices: &[Device]) -> String {
    write_tools::hash_text(&serde_json::to_string(devices).unwrap_or_default())
}

fn device_value(device: &Device) -> Value {
    to_value(device)
}

fn harness_label(h: &harness::Harness) -> String {
    if h.code.trim().is_empty() {
        h.id.clone()
    } else {
        h.code.trim().to_string()
    }
}

fn device_label(device: &Device) -> String {
    if device.tag.trim().is_empty() {
        device.id.trim().to_string()
    } else {
        device.tag.trim().to_string()
    }
}

fn is_ascii_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

/// 把旧问题文案里“改名前后的显示名”换成新显示名，再和写入后的文案比对。
///
/// 只用于「改名不算新增问题」：问题本身的结构没变，只是器件位号 / 保险丝编号这类
/// 可改字段出现在文案里。替换时要求前后不是 ASCII 标识符字符，避免把 X1 误换进 X10。
fn apply_renames(text: &str, renames: &[(String, String)]) -> String {
    let mut list: Vec<(&str, &str)> = renames
        .iter()
        .filter(|(old, new)| !old.is_empty() && old != new)
        .map(|(old, new)| (old.as_str(), new.as_str()))
        .collect();
    if list.is_empty() {
        return text.to_string();
    }
    list.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut index = 0;
    while index < text.len() {
        let mut matched: Option<(&str, usize)> = None;
        for (old, new) in &list {
            if text[index..].starts_with(old) {
                let before_ok = index == 0 || !is_ascii_word_byte(bytes[index - 1]);
                let end = index + old.len();
                let after_ok = end >= text.len() || !is_ascii_word_byte(bytes[end]);
                if before_ok && after_ok {
                    matched = Some((new, end));
                    break;
                }
            }
        }
        if let Some((new, end)) = matched {
            out.push_str(new);
            index = end;
        } else {
            let ch = text[index..].chars().next().unwrap_or('\0');
            if ch == '\0' {
                break;
            }
            out.push(ch);
            index += ch.len_utf8();
        }
    }
    out
}

#[derive(Default)]
struct IssueBuckets {
    /// 带稳定 key 的问题（物理导线端点 / 导线表规则）。
    keyed: BTreeMap<String, String>,
    /// 文案不随本批对象显示字段变化的问题（例如接插件挂的器件不存在）。
    stable: BTreeSet<String>,
    /// 文案里含器件位号 / 电源编号、改显示名时文案会跟着变的问题。
    mutable: BTreeSet<String>,
}

fn wire_issue_map(
    harnesses: &[harness::Harness],
    devices: &[Device],
    power: &PowerSet,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for h in harnesses {
        let wires = h.load_wires();
        let sets: Vec<_> = h.load_all_pins().into_values().collect();
        for problem in harness::wire_problem_items(
            &wires,
            &h.connectors,
            &sets,
            &h.nodes,
            &power.grounds,
            devices,
            &power.fuses,
        ) {
            out.insert(
                format!("{}|{}", h.id, problem.key),
                format!("线束 {}：{}", harness_label(h), problem.message),
            );
        }
    }
    out
}

fn device_issue_buckets(
    harnesses: &[harness::Harness],
    devices: &[Device],
    power: &PowerSet,
    logical_wires: &[harness::LogicalWire],
) -> IssueBuckets {
    let book = harness::MateCatalog::of(harnesses);
    let mut buckets = IssueBuckets {
        keyed: wire_issue_map(harnesses, devices, power),
        ..Default::default()
    };
    buckets
        .stable
        .extend(harness::device_problems(&book, devices));
    buckets
        .mutable
        .extend(harness::box_binding_problems(devices, &power.boxes));
    buckets
        .mutable
        .extend(harness::fuse_binding_problems(devices, &power.fuses));
    buckets
        .mutable
        .extend(harness::ground_binding_problems(devices, &power.grounds));
    buckets
        .mutable
        .extend(harness::upstream_port_problems(&power.fuses, &power.boxes, devices));
    buckets
        .mutable
        .extend(harness::logical_wire_problems(logical_wires, devices));
    buckets
}

fn new_issue_messages(
    old: &IssueBuckets,
    new: &IssueBuckets,
    renames: &[(String, String)],
) -> Vec<String> {
    let mut out = Vec::new();
    for (key, message) in &new.keyed {
        if !old.keyed.contains_key(key) {
            out.push(message.clone());
        }
    }
    for message in &new.stable {
        if !old.stable.contains(message) {
            out.push(message.clone());
        }
    }
    let old_mutable: BTreeSet<String> = old
        .mutable
        .iter()
        .map(|message| apply_renames(message, renames))
        .collect();
    for message in &new.mutable {
        if !old_mutable.contains(message) {
            out.push(message.clone());
        }
    }
    out
}

fn device_renames(before: &[Device], after: &[Device]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for new in after {
        if let Some(old) = before.iter().find(|item| item.id == new.id) {
            let old_label = device_label(old);
            let new_label = device_label(new);
            if old_label != new_label {
                out.push((old_label, new_label));
            }
        }
    }
    out
}

fn power_renames(old: &PowerSet, new: &PowerSet) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for new_fuse in &new.fuses {
        if let Some(old_fuse) = old.fuses.iter().find(|item| item.id == new_fuse.id) {
            let old_label = harness::fuse_label(old_fuse);
            let new_label = harness::fuse_label(new_fuse);
            if old_label != new_label {
                out.push((old_label, new_label));
            }
        }
    }
    for new_ground in &new.grounds {
        if let Some(old_ground) = old.grounds.iter().find(|item| item.id == new_ground.id) {
            let old_label = harness::ground_label(old_ground);
            let new_label = harness::ground_label(new_ground);
            if old_label != new_label {
                out.push((old_label, new_label));
            }
        }
    }
    for new_box in &new.boxes {
        if let Some(old_box) = old.boxes.iter().find(|item| item.id == new_box.id) {
            let old_code = old_box.code.trim();
            let new_code = new_box.code.trim();
            if !old_code.is_empty() && !new_code.is_empty() && old_code != new_code {
                out.push((old_code.to_string(), new_code.to_string()));
            }
            let old_feeds = old_box.effective_feeds();
            let new_feeds = new_box.effective_feeds();
            for (old_feed, new_feed) in old_feeds.iter().zip(new_feeds.iter()) {
                let old_feed_code = old_feed.code.trim();
                let new_feed_code = new_feed.code.trim();
                if !old_feed_code.is_empty()
                    && !new_feed_code.is_empty()
                    && old_feed_code != new_feed_code
                {
                    out.push((old_feed_code.to_string(), new_feed_code.to_string()));
                }
            }
        }
    }
    out
}

fn validate_device_candidate(
    project_id: &str,
    before: &[Device],
    after: &[Device],
) -> Result<(), ServiceError> {
    let power = harness::load_power(project_id);
    let harnesses = load_harnesses(project_id);
    let logical_wires = harness::load_logical_wires(project_id);
    let old = device_issue_buckets(&harnesses, before, &power, &logical_wires);
    let new = device_issue_buckets(&harnesses, after, &power, &logical_wires);
    let mut problems = new_issue_messages(&old, &new, &device_renames(before, after));
    let duplicate_tags = |devices: &[Device]| -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        let mut dup = BTreeSet::new();
        for device in devices {
            let tag = device.tag.trim();
            if tag.is_empty() {
                continue;
            }
            if !seen.insert(tag.to_string()) {
                dup.insert(tag.to_string());
            }
        }
        dup
    };
    let old_dups = duplicate_tags(before);
    for tag in duplicate_tags(after) {
        if !old_dups.contains(&tag) {
            problems.push(format!("器件位号「{tag}」重复"));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(ServiceError::validation(problems.join("；")))
    }
}

fn port_ref_is_device(raw: &str, device_id: &str) -> bool {
    let Some(rest) = raw.trim().strip_prefix("port:") else {
        return false;
    };
    let Some((id, port)) = rest.split_once(':') else {
        return false;
    };
    !port.trim().is_empty() && id.trim() == device_id
}

fn device_references(project_id: &str, device_id: &str) -> Vec<String> {
    let id = device_id.trim();
    let mut refs = Vec::new();
    for h in load_harnesses(project_id) {
        let h_label = if h.code.trim().is_empty() {
            h.id.clone()
        } else {
            h.code.clone()
        };
        for connector in &h.connectors {
            if connector.device_id.trim() == id {
                refs.push(format!(
                    "接插件 {}（{}）",
                    if connector.code.trim().is_empty() {
                        connector.id.as_str()
                    } else {
                        connector.code.as_str()
                    },
                    h_label
                ));
            }
        }
        for set in h.load_all_pins().values() {
            let config = set.active_config();
            for pin in set.pins(&config) {
                if pin.device_id.trim() == id {
                    refs.push(format!(
                        "线束 {h_label} 孔位 {}（器件端口 {}{}）",
                        pin.no,
                        pin.device_id,
                        if pin.device_port.trim().is_empty() {
                            String::new()
                        } else {
                            format!(":{}", pin.device_port)
                        }
                    ));
                }
            }
        }
        for wire in h.load_wires() {
            for endpoint in [&wire.from_node, &wire.to_node] {
                if port_ref_is_device(endpoint, id) {
                    refs.push(format!("线束 {h_label} 导线 {}（端点 {endpoint}）", wire.no));
                }
            }
        }
    }
    for wire in harness::load_logical_wires(project_id) {
        if wire.from_device.trim() == id || wire.to_device.trim() == id {
            refs.push(format!("逻辑导线 {}（端点 {}:{} → {}:{}）", wire.label(), wire.from_device, wire.from_port, wire.to_device, wire.to_port));
        }
    }
    let power = harness::load_power(project_id);
    for fuse in &power.fuses {
        if fuse.upstream_port.trim().split(':').next().map(str::trim) == Some(id) {
            refs.push(format!("保险丝 {} 的上游端口 {}", fuse.code, fuse.upstream_port));
        }
    }
    for box_ in &power.boxes {
        for feed in box_.effective_feeds() {
            if feed.upstream_port.trim().split(':').next().map(str::trim) == Some(id) {
                refs.push(format!("配电盒 {} 馈电 {} 的上游端口 {}", box_.code, feed.code, feed.upstream_port));
            }
        }
    }
    refs
}

fn plan_save_device(
    args: &Value,
    state: &mut WriteState,
    create: bool,
) -> Result<Value, ServiceError> {
    let project_id = require(args, "projectId")?;
    require_project(&project_id)?;
    let all = harness::load_devices(&project_id);
    let device_id = if create {
        match present_string(args, "id")? {
            Some(id) if !id.is_empty() => {
                if all.iter().any(|item| item.id == id) {
                    return Err(ServiceError::validation(format!("器件 id {id} 已存在")));
                }
                id
            }
            _ => harness::next_id(all.iter().map(|item| item.id.as_str()), "d-"),
        }
    } else {
        require(args, "deviceId")?
    };
    let existing = all.iter().find(|item| item.id == device_id).cloned();
    if create && existing.is_some() {
        return Err(ServiceError::validation(format!("器件 {device_id} 已存在")));
    }
    if !create && existing.is_none() {
        return Err(ServiceError::not_found(format!(
            "项目 {project_id} 里没有器件 {device_id}；先用 list_devices 确认 id"
        )));
    }
    let mut device = if let Some(old) = &existing {
        old.clone()
    } else {
        Device {
            id: device_id.clone(),
            ..Default::default()
        }
    };
    let mut changed: Vec<&str> = Vec::new();
    if create {
        device.tag = arg_string(args, "tag")?;
        device.name = arg_string(args, "name")?;
        device.category = arg_string(args, "category")?;
        device.system_tag = arg_string(args, "systemTag")?;
        device.location = arg_string(args, "location")?;
        device.coord = arg_string(args, "coord")?;
        device.symbol_id = arg_string(args, "symbolId")?;
        device.remark = arg_string(args, "remark")?;
        changed.extend(["tag", "name", "category", "systemTag", "location", "coord", "symbolId", "remark"]);
    } else {
        if let Some(value) = opt_string(args, "tag")? {
            let tag = value.unwrap_or_default();
            if tag.is_empty() {
                return Err(ServiceError::validation("tag 不能为空"));
            }
            device.tag = tag;
            changed.push("tag");
        }
        if let Some(value) = opt_string(args, "name")? {
            device.name = value.unwrap_or_default();
            changed.push("name");
        }
        if let Some(value) = opt_string(args, "category")? {
            device.category = value.unwrap_or_default();
            changed.push("category");
        }
        if let Some(value) = opt_string(args, "systemTag")? {
            device.system_tag = value.unwrap_or_default();
            changed.push("systemTag");
        }
        if let Some(value) = opt_string(args, "location")? {
            device.location = value.unwrap_or_default();
            changed.push("location");
        }
        if let Some(value) = opt_string(args, "coord")? {
            device.coord = value.unwrap_or_default();
            changed.push("coord");
        }
        if let Some(value) = opt_string(args, "symbolId")? {
            device.symbol_id = value.unwrap_or_default();
            changed.push("symbolId");
        }
        if let Some(value) = opt_string(args, "remark")? {
            device.remark = value.unwrap_or_default();
            changed.push("remark");
        }
        if args.get("functional").is_some() {
            changed.push("functional");
        }
    }
    let functional = parse_functional(args, if create { None } else { Some(&device.functional) })?;
    device.functional = functional;
    if create && device.tag.is_empty() {
        device.tag = harness::next_device_tag(
            all.iter().map(|item| item.tag.as_str()),
            &device.functional.kind,
        );
    }
    if !create && changed.is_empty() && args.get("functional").is_none() {
        return Err(ServiceError::invalid(
            "至少要传 tag / name / category / systemTag / location / coord / functional / symbolId / remark 之一",
        ));
    }
    if !device.tag.is_empty() {
        if let Some(other) = all
            .iter()
            .find(|item| item.id != device.id && item.tag == device.tag)
        {
            return Err(ServiceError::validation(format!(
                "本项目已经有位号「{}」的器件了（{}），换个位号",
                device.tag,
                if other.name.trim().is_empty() {
                    other.id.as_str()
                } else {
                    other.name.as_str()
                }
            )));
        }
    }
    check_symbol_id(&device.symbol_id)?;
    if !create {
        if let Some(old) = &existing {
            if *old == device {
                return Err(ServiceError::invalid("没有产生任何实际修改"));
            }
        }
    }
    let mut after = all.clone();
    match after.iter_mut().find(|item| item.id == device.id) {
        Some(slot) => *slot = device.clone(),
        None => after.push(device.clone()),
    }
    validate_device_candidate(&project_id, &all, &after)?;
    let label = if device.tag.trim().is_empty() {
        device.id.clone()
    } else {
        format!("{} {}", device.tag, device.name).trim().to_string()
    };
    let summary = if create {
        format!("新增器件 {label}")
    } else {
        format!("修改器件 {label} 的 {}", changed.join(" / "))
    };
    let before_val = existing.as_ref().map(device_value).unwrap_or(Value::Null);
    let after_val = device_value(&device);
    let diff = json!({
        "scope": "device",
        "deviceId": device.id,
        "before": before_val,
        "after": after_val,
        "changedFields": changed,
    });
    let result = json!({ "device": after_val });
    let prepared = prepared(
        devices_fp(&all),
        devices_fp(&after),
        summary,
        diff,
        result,
        Vec::new(),
    );
    Ok(finish(
        state,
        if create { "plan_create_device" } else { "plan_update_device" },
        &project_id,
        DataOp::SaveDevice {
            device,
            create,
        },
        prepared,
        args,
    ))
}

fn plan_delete_device(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let project_id = require(args, "projectId")?;
    require_project(&project_id)?;
    let device_id = require(args, "deviceId")?;
    let all = harness::load_devices(&project_id);
    let existing = all
        .iter()
        .find(|item| item.id == device_id)
        .cloned()
        .ok_or_else(|| {
            ServiceError::not_found(format!(
                "项目 {project_id} 里没有器件 {device_id}；先用 list_devices 确认 id"
            ))
        })?;
    let refs = device_references(&project_id, &device_id);
    if !refs.is_empty() {
        return Err(ServiceError::validation(format!(
            "器件 {} 仍被引用，不能删除：{}；请先解除这些引用",
            if existing.tag.trim().is_empty() {
                existing.id.as_str()
            } else {
                existing.tag.as_str()
            },
            refs.join("；")
        )));
    }
    let after: Vec<Device> = all
        .iter()
        .filter(|item| item.id != device_id)
        .cloned()
        .collect();
    validate_device_candidate(&project_id, &all, &after)?;
    let before_val = device_value(&existing);
    let label = if existing.tag.trim().is_empty() {
        existing.id.clone()
    } else {
        format!("{} {}", existing.tag, existing.name).trim().to_string()
    };
    let prepared = prepared(
        devices_fp(&all),
        devices_fp(&after),
        format!("删除器件 {label}"),
        json!({ "scope": "device", "deviceId": device_id, "before": before_val, "after": null }),
        json!({ "deviceId": device_id, "deleted": true }),
        Vec::new(),
    );
    Ok(finish(
        state,
        "plan_delete_device",
        &project_id,
        DataOp::DeleteDevice { device_id },
        prepared,
        args,
    ))
}

// ───────────────────────────── 电源分配与接地 ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
enum PowerKind {
    Fuse,
    Ground,
    Box,
}

impl PowerKind {
    fn label(self) -> &'static str {
        match self {
            PowerKind::Fuse => "保险丝",
            PowerKind::Ground => "接地点",
            PowerKind::Box => "配电盒",
        }
    }

    fn key(self) -> &'static str {
        match self {
            PowerKind::Fuse => "fuse",
            PowerKind::Ground => "ground",
            PowerKind::Box => "box",
        }
    }

    fn id_key(self) -> &'static str {
        match self {
            PowerKind::Fuse => "fuseId",
            PowerKind::Ground => "groundId",
            PowerKind::Box => "boxId",
        }
    }
}

fn power_fp(power: &PowerSet) -> String {
    write_tools::hash_text(&serde_json::to_string(power).unwrap_or_default())
}

fn power_issue_buckets(
    harnesses: &[harness::Harness],
    devices: &[Device],
    power: &PowerSet,
) -> IssueBuckets {
    let mut buckets = IssueBuckets {
        keyed: wire_issue_map(harnesses, devices, power),
        ..Default::default()
    };
    buckets
        .mutable
        .extend(harness::power_problems_with_boxes(&power.fuses, &power.grounds, &power.boxes));
    buckets
        .mutable
        .extend(harness::box_binding_problems(devices, &power.boxes));
    buckets
        .mutable
        .extend(harness::fuse_binding_problems(devices, &power.fuses));
    buckets
        .mutable
        .extend(harness::ground_binding_problems(devices, &power.grounds));
    buckets
        .mutable
        .extend(harness::upstream_port_problems(&power.fuses, &power.boxes, devices));
    buckets
}

fn wire_endpoint_refs(harnesses: &[harness::Harness], prefix: &str, target: &str) -> Vec<String> {
    let mut out = Vec::new();
    for h in harnesses {
        for wire in h.load_wires() {
            let hit = [&wire.from_node, &wire.to_node].into_iter().any(|endpoint| {
                endpoint
                    .trim()
                    .strip_prefix(prefix)
                    .and_then(|rest| rest.split(':').next())
                    .is_some_and(|id| id.trim() == target.trim())
            });
            if hit {
                let label = if wire.no.trim().is_empty() {
                    wire.id.clone()
                } else {
                    wire.no.trim().to_string()
                };
                out.push(format!("线束 {} 导线 {label}", harness_label(h)));
            }
        }
    }
    out
}

fn brief_refs(refs: &[String]) -> String {
    let mut text = refs.iter().take(3).cloned().collect::<Vec<_>>().join("、");
    if refs.len() > 3 {
        text.push_str(&format!(" 等 {} 处", refs.len()));
    }
    text
}

fn power_delete_blockers(
    devices: &[Device],
    harnesses: &[harness::Harness],
    old: &PowerSet,
    next: &PowerSet,
) -> Vec<String> {
    let uses = harness::pin_uses(harnesses);
    let mut blockers = Vec::new();
    for gone in &old.fuses {
        if next.fuses.iter().any(|item| item.id == gone.id) {
            continue;
        }
        let bound: Vec<String> = devices
            .iter()
            .filter(|device| {
                device.functional.kind.trim() == "fuse"
                    && device.functional.fuse_id.trim() == gone.id.trim()
            })
            .map(|device| device_label(device))
            .collect();
        if !bound.is_empty() {
            blockers.push(format!(
                "保险丝 {} 被器件 {} 绑定",
                harness::fuse_label(gone),
                bound.join("、")
            ));
        }
        let users: Vec<String> = uses
            .iter()
            .filter(|item| {
                harness::find_fuse(&old.fuses, &item.fuse).map(|fuse| fuse.id == gone.id)
                    == Some(true)
            })
            .map(|item| format!("{}（{}）", item.title(), item.harness_code))
            .collect();
        if !users.is_empty() {
            blockers.push(format!(
                "保险丝 {} 上还挂着孔：{}",
                harness::fuse_label(gone),
                users.iter().take(3).cloned().collect::<Vec<_>>().join("、")
            ));
        }
        let wires = wire_endpoint_refs(harnesses, "fuse:", &gone.id);
        if !wires.is_empty() {
            blockers.push(format!(
                "保险丝 {} 仍被物理导线端点引用：{}",
                harness::fuse_label(gone),
                brief_refs(&wires)
            ));
        }
    }
    for gone in &old.grounds {
        if next.grounds.iter().any(|item| item.id == gone.id) {
            continue;
        }
        let bound: Vec<String> = devices
            .iter()
            .filter(|device| {
                device.functional.kind.trim() == "ground"
                    && device.functional.ground_id.trim() == gone.id.trim()
            })
            .map(|device| device_label(device))
            .collect();
        if !bound.is_empty() {
            blockers.push(format!(
                "接地点 {} 被器件 {} 绑定",
                harness::ground_label(gone),
                bound.join("、")
            ));
        }
        let users: Vec<String> = uses
            .iter()
            .filter(|item| {
                harness::find_ground(&old.grounds, &item.ground).map(|ground| ground.id == gone.id)
                    == Some(true)
            })
            .map(|item| format!("{}（{}）", item.title(), item.harness_code))
            .collect();
        if !users.is_empty() {
            blockers.push(format!(
                "接地点 {} 上还接着孔：{}",
                harness::ground_label(gone),
                users.iter().take(3).cloned().collect::<Vec<_>>().join("、")
            ));
        }
        let wires = wire_endpoint_refs(harnesses, "gnd:", &gone.id);
        if !wires.is_empty() {
            blockers.push(format!(
                "接地点 {} 仍被物理导线端点引用：{}",
                harness::ground_label(gone),
                brief_refs(&wires)
            ));
        }
    }
    blockers
}

fn validate_power_candidate(
    project_id: &str,
    old: &PowerSet,
    next: &PowerSet,
) -> Result<(), ServiceError> {
    let devices = harness::load_devices(project_id);
    let harnesses = load_harnesses(project_id);
    let mut problems = power_delete_blockers(&devices, &harnesses, old, next);
    let before = power_issue_buckets(&harnesses, &devices, old);
    let after = power_issue_buckets(&harnesses, &devices, next);
    problems.extend(new_issue_messages(&before, &after, &power_renames(old, next)));
    if problems.is_empty() {
        Ok(())
    } else {
        Err(ServiceError::validation(problems.join("；")))
    }
}

fn parse_feeds(args: &Value) -> Result<Option<Vec<harness::BoxFeed>>, ServiceError> {
    match args.get("feeds") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(Vec::new())),
        Some(value) => serde_json::from_value::<Vec<harness::BoxFeed>>(value.clone())
            .map(Some)
            .map_err(|err| ServiceError::invalid(format!("feeds 格式不对：{err}"))),
    }
}

fn plan_save_fuse(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let project_id = require(args, "projectId")?;
    require_project(&project_id)?;
    let old = harness::load_power(&project_id);
    let fuse_id = match present_string(args, "fuseId")? {
        Some(id) if !id.is_empty() => id,
        _ => harness::next_id(old.fuses.iter().map(|item| item.id.as_str()), "f-"),
    };
    let existing = old.fuses.iter().find(|item| item.id == fuse_id).cloned();
    let create = existing.is_none();
    if create && args.get("fuseId").and_then(Value::as_str).is_some_and(|id| !id.trim().is_empty()) {
        // 明确给了 id 却找不到：更新目标不存在
        return Err(ServiceError::not_found(format!(
            "项目 {project_id} 里没有保险丝 {fuse_id}；先用 get_power_summary 确认 id"
        )));
    }
    let mut fuse = existing.clone().unwrap_or_else(|| Fuse {
        id: fuse_id.clone(),
        ..Default::default()
    });
    let mut changed = Vec::new();
    if create {
        fuse.code = arg_string(args, "code")?;
        fuse.kind = arg_string(args, "kind")?;
        fuse.upstream = arg_string(args, "upstream")?;
        fuse.upstream_port = arg_string(args, "upstreamPort")?;
        fuse.place = arg_string(args, "place")?;
        fuse.box_id = arg_string(args, "boxId")?;
        fuse.feed = arg_string(args, "feed")?;
        fuse.slot = arg_string(args, "slot")?;
        fuse.remark = arg_string(args, "remark")?;
        fuse.rating_ma = opt_u32(args, "ratingMa")?.flatten();
        changed.extend(["code", "ratingMa", "kind", "upstream", "upstreamPort", "place", "boxId", "feed", "slot", "remark"]);
    } else {
        if let Some(value) = present_string(args, "code")? {
            fuse.code = value;
            changed.push("code");
        }
        if let Some(value) = opt_u32(args, "ratingMa")? {
            fuse.rating_ma = value;
            changed.push("ratingMa");
        }
        for key in [
            "kind",
            "upstream",
            "upstreamPort",
            "place",
            "boxId",
            "feed",
            "slot",
            "remark",
        ] {
            if let Some(value) = opt_string(args, key)? {
                let text = value.unwrap_or_default();
                match key {
                    "kind" => fuse.kind = text,
                    "upstream" => fuse.upstream = text,
                    "upstreamPort" => fuse.upstream_port = text,
                    "place" => fuse.place = text,
                    "boxId" => fuse.box_id = text,
                    "feed" => fuse.feed = text,
                    "slot" => fuse.slot = text,
                    "remark" => fuse.remark = text,
                    _ => {}
                }
                changed.push(key);
            }
        }
    }
    if fuse.code.trim().is_empty() {
        return Err(ServiceError::validation("保险丝编号不能为空"));
    }
    if changed.is_empty() && !create {
        return Err(ServiceError::invalid(
            "至少要传 code / ratingMa / kind / upstream / upstreamPort / place / boxId / feed / slot / remark 之一",
        ));
    }
    if existing.as_ref() == Some(&fuse) {
        return Err(ServiceError::invalid("没有产生任何实际修改"));
    }
    let mut next = old.clone();
    match next.fuses.iter_mut().find(|item| item.id == fuse.id) {
        Some(slot) => *slot = fuse.clone(),
        None => next.fuses.push(fuse.clone()),
    }
    validate_power_candidate(&project_id, &old, &next)?;
    let before_val = existing.as_ref().map(|item| to_value(item)).unwrap_or(Value::Null);
    let after_val = to_value(&fuse);
    let summary = if create {
        format!("新增保险丝 {}", harness::fuse_label(&fuse))
    } else {
        format!("修改保险丝 {} 的 {}", harness::fuse_label(&fuse), changed.join(" / "))
    };
    let prepared = prepared(
        power_fp(&old),
        power_fp(&next),
        summary,
        json!({ "scope": "power", "entity": "fuse", "id": fuse.id, "before": before_val, "after": after_val, "changedFields": changed }),
        json!({ "fuse": after_val }),
        Vec::new(),
    );
    Ok(finish(
        state,
        "plan_save_fuse",
        &project_id,
        DataOp::SaveFuse { fuse, create },
        prepared,
        args,
    ))
}

fn plan_save_ground(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let project_id = require(args, "projectId")?;
    require_project(&project_id)?;
    let old = harness::load_power(&project_id);
    let ground_id = match present_string(args, "groundId")? {
        Some(id) if !id.is_empty() => id,
        _ => harness::next_id(old.grounds.iter().map(|item| item.id.as_str()), "gp-"),
    };
    let existing = old.grounds.iter().find(|item| item.id == ground_id).cloned();
    let create = existing.is_none();
    if create && args.get("groundId").and_then(Value::as_str).is_some_and(|id| !id.trim().is_empty()) {
        return Err(ServiceError::not_found(format!(
            "项目 {project_id} 里没有接地点 {ground_id}；先用 get_ground_allocation 确认 id"
        )));
    }
    let mut ground = existing.clone().unwrap_or_else(|| GroundPoint {
        id: ground_id.clone(),
        ..Default::default()
    });
    let mut changed = Vec::new();
    if create {
        ground.code = arg_string(args, "code")?;
        ground.place = arg_string(args, "place")?;
        ground.kind = arg_string(args, "kind")?;
        ground.mount = arg_string(args, "mount")?;
        ground.remark = arg_string(args, "remark")?;
        changed.extend(["code", "place", "kind", "mount", "remark"]);
    } else {
        for key in ["code", "place", "kind", "mount", "remark"] {
            if let Some(value) = opt_string(args, key)? {
                let text = value.unwrap_or_default();
                match key {
                    "code" => ground.code = text,
                    "place" => ground.place = text,
                    "kind" => ground.kind = text,
                    "mount" => ground.mount = text,
                    "remark" => ground.remark = text,
                    _ => {}
                }
                changed.push(key);
            }
        }
    }
    if ground.code.trim().is_empty() {
        return Err(ServiceError::validation("接地点编号不能为空"));
    }
    if changed.is_empty() && !create {
        return Err(ServiceError::invalid(
            "至少要传 code / place / kind / mount / remark 之一",
        ));
    }
    if existing.as_ref() == Some(&ground) {
        return Err(ServiceError::invalid("没有产生任何实际修改"));
    }
    let mut next = old.clone();
    match next.grounds.iter_mut().find(|item| item.id == ground.id) {
        Some(slot) => *slot = ground.clone(),
        None => next.grounds.push(ground.clone()),
    }
    validate_power_candidate(&project_id, &old, &next)?;
    let before_val = existing.as_ref().map(|item| to_value(item)).unwrap_or(Value::Null);
    let after_val = to_value(&ground);
    let summary = if create {
        format!("新增接地点 {}", harness::ground_label(&ground))
    } else {
        format!("修改接地点 {} 的 {}", harness::ground_label(&ground), changed.join(" / "))
    };
    let prepared = prepared(
        power_fp(&old),
        power_fp(&next),
        summary,
        json!({ "scope": "power", "entity": "ground", "id": ground.id, "before": before_val, "after": after_val, "changedFields": changed }),
        json!({ "ground": after_val }),
        Vec::new(),
    );
    Ok(finish(
        state,
        "plan_save_ground",
        &project_id,
        DataOp::SaveGround { ground, create },
        prepared,
        args,
    ))
}

fn plan_save_box(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let project_id = require(args, "projectId")?;
    require_project(&project_id)?;
    let old = harness::load_power(&project_id);
    let box_id = match present_string(args, "boxId")? {
        Some(id) if !id.is_empty() => id,
        _ => harness::next_box_id(&old.boxes),
    };
    let existing = old.boxes.iter().find(|item| item.id == box_id).cloned();
    let create = existing.is_none();
    if create && args.get("boxId").and_then(Value::as_str).is_some_and(|id| !id.trim().is_empty()) {
        return Err(ServiceError::not_found(format!(
            "项目 {project_id} 里没有配电盒 {box_id}"
        )));
    }
    let mut box_ = existing.clone().unwrap_or_else(|| DistributionBox {
        id: box_id.clone(),
        ..Default::default()
    });
    let mut changed = Vec::new();
    if create {
        box_.code = arg_string(args, "code")?;
        box_.name = arg_string(args, "name")?;
        box_.supply = arg_string(args, "supply")?;
        box_.remark = arg_string(args, "remark")?;
        box_.slot_count = opt_u32(args, "slotCount")?.flatten().unwrap_or(0);
        if let Some(feeds) = parse_feeds(args)? {
            box_.feeds = feeds;
        }
        changed.extend(["code", "name", "supply", "feeds", "slotCount", "remark"]);
    } else {
        for key in ["code", "name", "supply", "remark"] {
            if let Some(value) = opt_string(args, key)? {
                let text = value.unwrap_or_default();
                match key {
                    "code" => box_.code = text,
                    "name" => box_.name = text,
                    "supply" => box_.supply = text,
                    "remark" => box_.remark = text,
                    _ => {}
                }
                changed.push(key);
            }
        }
        if let Some(value) = opt_u32(args, "slotCount")? {
            box_.slot_count = value.unwrap_or(0);
            changed.push("slotCount");
        }
        if let Some(feeds) = parse_feeds(args)? {
            box_.feeds = feeds;
            changed.push("feeds");
        }
    }
    box_.normalize();
    if box_.code.trim().is_empty() {
        return Err(ServiceError::validation("配电盒代号不能为空"));
    }
    if changed.is_empty() && !create {
        return Err(ServiceError::invalid(
            "至少要传 code / name / supply / feeds / slotCount / remark 之一",
        ));
    }
    if existing.as_ref() == Some(&box_) {
        return Err(ServiceError::invalid("没有产生任何实际修改"));
    }
    let mut next = old.clone();
    match next.boxes.iter_mut().find(|item| item.id == box_.id) {
        Some(slot) => *slot = box_.clone(),
        None => next.boxes.push(box_.clone()),
    }
    validate_power_candidate(&project_id, &old, &next)?;
    let before_val = existing.as_ref().map(|item| to_value(item)).unwrap_or(Value::Null);
    let after_val = to_value(&box_);
    let label = if box_.code.trim().is_empty() { box_.id.clone() } else { box_.code.clone() };
    let summary = if create {
        format!("新增配电盒 {label}")
    } else {
        format!("修改配电盒 {label} 的 {}", changed.join(" / "))
    };
    let prepared = prepared(
        power_fp(&old),
        power_fp(&next),
        summary,
        json!({ "scope": "power", "entity": "box", "id": box_.id, "before": before_val, "after": after_val, "changedFields": changed }),
        json!({ "box": after_val }),
        Vec::new(),
    );
    Ok(finish(
        state,
        "plan_save_box",
        &project_id,
        DataOp::SaveBox { box_, create },
        prepared,
        args,
    ))
}

fn plan_delete_power(
    args: &Value,
    state: &mut WriteState,
    kind: PowerKind,
) -> Result<Value, ServiceError> {
    let project_id = require(args, "projectId")?;
    require_project(&project_id)?;
    let id = require(args, kind.id_key())?;
    let old = harness::load_power(&project_id);
    let (label, before_val) = match kind {
        PowerKind::Fuse => {
            let item = old.fuses.iter().find(|item| item.id == id).cloned().ok_or_else(|| {
                ServiceError::not_found(format!("项目 {project_id} 里没有保险丝 {id}"))
            })?;
            (harness::fuse_label(&item), to_value(&item))
        }
        PowerKind::Ground => {
            let item = old.grounds.iter().find(|item| item.id == id).cloned().ok_or_else(|| {
                ServiceError::not_found(format!("项目 {project_id} 里没有接地点 {id}"))
            })?;
            (harness::ground_label(&item), to_value(&item))
        }
        PowerKind::Box => {
            let item = old.boxes.iter().find(|item| item.id == id).cloned().ok_or_else(|| {
                ServiceError::not_found(format!("项目 {project_id} 里没有配电盒 {id}"))
            })?;
            (
                if item.code.trim().is_empty() { item.id.clone() } else { item.code.clone() },
                to_value(&item),
            )
        }
    };
    let mut next = old.clone();
    match kind {
        PowerKind::Fuse => next.fuses.retain(|item| item.id != id),
        PowerKind::Ground => next.grounds.retain(|item| item.id != id),
        PowerKind::Box => next.boxes.retain(|item| item.id != id),
    }
    validate_power_candidate(&project_id, &old, &next)?;
    let op = match kind {
        PowerKind::Fuse => DataOp::DeleteFuse { id: id.clone() },
        PowerKind::Ground => DataOp::DeleteGround { id: id.clone() },
        PowerKind::Box => DataOp::DeleteBox { id: id.clone() },
    };
    let prepared = prepared(
        power_fp(&old),
        power_fp(&next),
        format!("删除{} {label}", kind.label()),
        json!({ "scope": "power", "entity": kind.key(), "id": id, "before": before_val, "after": null }),
        json!({ "entity": kind.key(), "id": id, "deleted": true }),
        Vec::new(),
    );
    Ok(finish(
        state,
        match kind {
            PowerKind::Fuse => "plan_delete_fuse",
            PowerKind::Ground => "plan_delete_ground",
            PowerKind::Box => "plan_delete_box",
        },
        &project_id,
        op,
        prepared,
        args,
    ))
}

// ───────────────────────────── 代号册 ─────────────────────────────

fn codebook_kind(kind: &str) -> Result<&'static str, ServiceError> {
    match kind.trim() {
        "terminal" => Ok("terminal"),
        "harness" => Ok("harness"),
        "connector" => Ok("connector"),
        other => Err(ServiceError::invalid(format!(
            "kind 只能是 terminal / harness / connector，收到 {other}"
        ))),
    }
}

fn codebook_exists(kind: &str, id: &str) -> Result<bool, String> {
    let ids: Vec<String> = match kind {
        "terminal" => terminal::list_readonly()

            .map_err(|err| err.to_string())?
            .into_iter()
            .map(|book| book.id)
            .collect(),
        "harness" => harness_code::list_readonly()
            .map_err(|err| err.to_string())?
            .into_iter()
            .map(|book| book.id)
            .collect(),
        "connector" => connector_code::list_readonly()
            .map_err(|err| err.to_string())?
            .into_iter()
            .map(|book| book.id)
            .collect(),
        _ => return Err("未知代号册类型".to_string()),
    };
    Ok(ids.iter().any(|item| item == id))
}

fn codebook_load_opt(kind: &str, id: &str) -> Result<Option<Value>, ServiceError> {
    if !codebook_exists(kind, id).map_err(ServiceError::internal)? {
        return Ok(None);
    }
    let value = match kind {
        "terminal" => terminal::load_readonly(id)
            .and_then(|book| serde_json::to_value(&book).map_err(|e| e.to_string())),
        "harness" => harness_code::load_readonly(id)
            .and_then(|book| serde_json::to_value(&book).map_err(|e| e.to_string())),
        "connector" => connector_code::load_readonly(id)
            .and_then(|book| serde_json::to_value(&book).map_err(|e| e.to_string())),
        _ => Err("未知代号册类型".to_string()),
    }
    .map_err(ServiceError::internal)?;
    Ok(Some(value))
}

fn codebook_current(kind: &str) -> String {
    match kind {
        "terminal" => terminal::current_id(),
        "harness" => harness_code::current_id(),
        _ => connector_code::current_id(),
    }
}

fn codebook_save_value(kind: &str, book: &Value) -> Result<(String, Vec<String>), String> {
    match kind {
        "terminal" => {
            let book: terminal::CodeBook = serde_json::from_value(book.clone())
                .map_err(|err| format!("代号册格式不对：{err}"))?;
            terminal::save(&book)
        }
        "harness" => {
            let book: harness_code::CodeBook = serde_json::from_value(book.clone())
                .map_err(|err| format!("代号册格式不对：{err}"))?;
            harness_code::save(&book)
        }
        "connector" => {
            let book: connector_code::CodeBook = serde_json::from_value(book.clone())
                .map_err(|err| format!("代号册格式不对：{err}"))?;
            connector_code::save(&book)
        }
        _ => Err("未知代号册类型".to_string()),
    }
}

fn codebook_delete_value(kind: &str, id: &str) -> Result<(), String> {
    match kind {
        "terminal" => terminal::delete(id).map(|_| ()),
        "harness" => harness_code::delete(id).map(|_| ()),
        "connector" => connector_code::delete(id).map(|_| ()),
        _ => Err("未知代号册类型".to_string()),
    }
}

fn codebook_set_current_value(kind: &str, id: &str) -> Result<String, String> {
    match kind {
        "terminal" => terminal::set_current(id),
        "harness" => harness_code::set_current(id),
        "connector" => connector_code::set_current(id),
        _ => Err("未知代号册类型".to_string()),
    }
}

fn codebook_state_fp(kind: &str, id: &str, book: Option<&Value>, current: &str) -> String {
    json_hash(&json!({
        "kind": kind,
        "id": id,
        "book": book.cloned().unwrap_or(Value::Null),
        "current": current,
    }))
}

fn codebook_normalize(kind: &str, mut book_value: Value) -> Result<(Value, Vec<String>), ServiceError> {
    let warnings = match kind {
        "terminal" => {
            let mut book: terminal::CodeBook = serde_json::from_value(book_value)
                .map_err(|err| ServiceError::invalid(format!("代号册条目格式不对：{err}")))?;
            book.version = terminal::BOOK_VERSION;
            let warnings = terminal::normalize(&mut book);
            if book.entries.is_empty() {
                return Err(ServiceError::validation("这册一条代号都没有，存下去没有意义"));
            }
            if book.name.trim().is_empty() {
                book.name = book.id.clone();
            }
            book_value = to_value(&book);
            warnings
        }
        "harness" => {
            let mut book: harness_code::CodeBook = serde_json::from_value(book_value)
                .map_err(|err| ServiceError::invalid(format!("代号册条目格式不对：{err}")))?;
            book.version = harness_code::BOOK_VERSION;
            let warnings = harness_code::normalize(&mut book);
            if book.entries.is_empty() {
                return Err(ServiceError::validation("这册一条线束代号都没有，存下去没有意义"));
            }
            if book.name.trim().is_empty() {
                book.name = book.id.clone();
            }
            book_value = to_value(&book);
            warnings
        }
        _ => {
            let mut book: connector_code::CodeBook = serde_json::from_value(book_value)
                .map_err(|err| ServiceError::invalid(format!("代号册条目格式不对：{err}")))?;
            book.version = connector_code::BOOK_VERSION;
            let warnings = connector_code::normalize(&mut book);
            if book.entries.is_empty() {
                return Err(ServiceError::validation("这册一条接插件代号都没有，存下去没有意义"));
            }
            if book.name.trim().is_empty() {
                book.name = book.id.clone();
            }
            book_value = to_value(&book);
            warnings
        }
    };
    Ok((book_value, warnings))
}

fn plan_save_code_book(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let kind = codebook_kind(&require(args, "kind")?)?;
    let id_arg = present_string(args, "id")?;
    let existing = if let Some(id) = id_arg.as_deref().filter(|id| !id.is_empty()) {
        codebook_load_opt(kind, id)?
    } else {
        None
    };
    let create = existing.is_none();
    if !create && id_arg.as_deref().unwrap_or_default().is_empty() {
        return Err(ServiceError::internal("代号册更新缺少 id"));
    }
    if create {
        if let Some(id) = id_arg.as_deref().filter(|id| !id.is_empty()) {
            return Err(ServiceError::not_found(format!(
                "找不到代号册 {kind}/{id}；新建请省略 id"
            )));
        }
    }
    let entries = args
        .get("entries")
        .cloned()
        .ok_or_else(|| ServiceError::invalid("缺少必填参数 entries（整册条目数组）"))?;
    if !entries.is_array() {
        return Err(ServiceError::invalid("entries 必须是数组"));
    }
    let id = if create {
        write_tools::next_id("cb")
    } else {
        id_arg.unwrap_or_default()
    };
    let name_input = present_string(args, "name")?;
    let note_input = present_string(args, "remark")?;
    let mut book_value = if let Some(old) = &existing {
        let mut map = old.as_object().cloned().unwrap_or_default();
        if let Some(name) = name_input {
            map.insert("名称".into(), Value::String(name));
        }
        if let Some(note) = note_input {
            map.insert("备注".into(), Value::String(note));
        }
        map.insert("条目".into(), entries);
        Value::Object(map)
    } else {
        json!({
            "格式版本": 1,
            "id": id,
            "名称": name_input.unwrap_or_default(),
            "来源": "自定义",
            "备注": note_input.unwrap_or_default(),
            "条目": entries,
        })
    };
    if let Value::Object(map) = &mut book_value {
        map.entry("id").or_insert_with(|| Value::String(id.clone()));
    }
    let (book_value, warnings) = codebook_normalize(kind, book_value)?;
    if existing.as_ref() == Some(&book_value) {
        return Err(ServiceError::invalid("没有产生任何实际修改"));
    }
    let current = codebook_current(kind);
    let before_fp = codebook_state_fp(kind, &id, existing.as_ref(), &current);
    let after_fp = codebook_state_fp(kind, &id, Some(&book_value), &current);
    let book_name = book_value.get("名称").and_then(Value::as_str).unwrap_or(&id);
    let entry_count = book_value
        .get("条目")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    let before_val = existing.clone().unwrap_or(Value::Null);
    let summary = if create {
        format!("新增代号册 {kind}/{id}「{book_name}」（{entry_count} 条）")
    } else {
        format!("修改代号册 {kind}/{id}「{book_name}」（{entry_count} 条）")
    };
    let prepared = prepared(
        before_fp,
        after_fp,
        summary,
        json!({ "scope": "codebook", "kind": kind, "id": id, "before": before_val, "after": book_value }),
        json!({ "kind": kind, "id": id, "name": book_name, "entryCount": entry_count, "warnings": warnings }),
        warnings.clone(),
    );
    Ok(finish(
        state,
        "plan_save_code_book",
        "",
        DataOp::SaveCodeBook {
            kind: kind.to_string(),
            book: book_value,
            create,
        },
        prepared,
        args,
    ))
}

fn plan_delete_code_book(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let kind = codebook_kind(&require(args, "kind")?)?;
    let id = require(args, "id")?;
    let existing = codebook_load_opt(kind, &id)?.ok_or_else(|| {
        ServiceError::not_found(format!("找不到代号册 {kind}/{id}"))
    })?;
    let current = codebook_current(kind);
    if id == current {
        return Err(ServiceError::validation(
            "这一册正在用，先切到别的册子再删",
        ));
    }
    let book_name = existing.get("名称").and_then(Value::as_str).unwrap_or(&id);
    let prepared = prepared(
        codebook_state_fp(kind, &id, Some(&existing), &current),
        codebook_state_fp(kind, &id, None, &current),
        format!("删除代号册 {kind}/{id}「{book_name}」"),
        json!({ "scope": "codebook", "kind": kind, "id": id, "before": existing, "after": null }),
        json!({ "kind": kind, "id": id, "deleted": true }),
        Vec::new(),
    );
    Ok(finish(
        state,
        "plan_delete_code_book",
        "",
        DataOp::DeleteCodeBook {
            kind: kind.to_string(),
            id,
        },
        prepared,
        args,
    ))
}

fn plan_set_current_code_book(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let kind = codebook_kind(&require(args, "kind")?)?;
    let id = require(args, "id")?;
    let existing = codebook_load_opt(kind, &id)?.ok_or_else(|| {
        ServiceError::not_found(format!("找不到代号册 {kind}/{id}"))
    })?;
    let current = codebook_current(kind);
    if current == id {
        return Err(ServiceError::invalid(format!("代号册 {kind}/{id} 已经是当前册")));
    }
    let book_name = existing.get("名称").and_then(Value::as_str).unwrap_or(&id);
    let prepared = prepared(
        codebook_state_fp(kind, &id, Some(&existing), &current),
        codebook_state_fp(kind, &id, Some(&existing), &id),
        format!("切换当前代号册：{kind}/{current} → {kind}/{id}「{book_name}」"),
        json!({ "scope": "codebook", "kind": kind, "id": id, "before": current, "after": id }),
        json!({ "kind": kind, "current": id, "previous": current }),
        Vec::new(),
    );
    Ok(finish(
        state,
        "plan_set_current_code_book",
        "",
        DataOp::SetCurrentCodeBook {
            kind: kind.to_string(),
            id,
        },
        prepared,
        args,
    ))
}

// ───────────────────────────── 符号库 ─────────────────────────────

fn empty_symbol(id: String) -> SymbolRecord {
    SymbolRecord {
        id,
        name: String::new(),
        en: String::new(),
        category: String::new(),
        standard: String::new(),
        clause: String::new(),
        status: "草稿".to_string(),
        source: "项目自定义".to_string(),
        usage: 0,
        version: "v0.1".to_string(),
        description: String::new(),
        keywords: Vec::new(),
        pins: Vec::new(),
        template: String::new(),
        elements: Vec::new(),
        created_at: String::new(),
        updated_at: String::new(),
    }
}

fn symbol_fp(value: Option<&Value>) -> String {
    json_hash(value.unwrap_or(&Value::Null))
}

fn symbol_content(record: &SymbolRecord) -> Value {
    let mut value = to_value(record);
    if let Value::Object(map) = &mut value {
        map.remove("createdAt");
        map.remove("updatedAt");
    }
    value
}

fn parse_string_list(args: &Value, key: &str) -> Result<Option<Vec<String>>, ServiceError> {
    match args.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(Vec::new())),
        Some(value) => serde_json::from_value::<Vec<String>>(value.clone())
            .map(Some)
            .map_err(|err| ServiceError::invalid(format!("{key} 必须是字符串数组：{err}"))),
    }
}

fn plan_save_symbol(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let library = SymbolLibrary::load_default();
    let id_input = present_string(args, "id")?;
    let create_id = id_input.as_deref().filter(|id| !id.is_empty()).is_none();
    let id = if create_id {
        write_tools::next_id("sym")
    } else {
        id_input.unwrap_or_default()
    };
    let existing = library.get(&id).cloned();
    let create = existing.is_none();
    if create && args.get("name").is_none() {
        return Err(ServiceError::invalid("新建符号必须填 name"));
    }
    if create && args.get("elements").is_none() {
        return Err(ServiceError::invalid("新建符号必须填 elements（至少一个图元）"));
    }
    let mut record = existing.clone().unwrap_or_else(|| empty_symbol(id.clone()));
    let mut changed = Vec::new();
    if let Some(value) = opt_string(args, "name")? {
        record.name = value.unwrap_or_default();
        changed.push("name");
    }
    for key in [
        "en",
        "category",
        "standard",
        "clause",
        "status",
        "source",
        "version",
        "description",
        "template",
    ] {
        if let Some(value) = opt_string(args, key)? {
            let text = value.unwrap_or_default();
            match key {
                "en" => record.en = text,
                "category" => record.category = text,
                "standard" => record.standard = text,
                "clause" => record.clause = text,
                "status" => record.status = text,
                "source" => record.source = text,
                "version" => record.version = text,
                "description" => record.description = text,
                "template" => record.template = text,
                _ => {}
            }
            changed.push(key);
        }
    }
    if let Some(keywords) = parse_string_list(args, "keywords")? {
        record.keywords = keywords;
        changed.push("keywords");
    }
    if let Some(value) = args.get("pins") {
        record.pins = if value.is_null() {
            Vec::new()
        } else {
            serde_json::from_value(value.clone())
                .map_err(|err| ServiceError::invalid(format!("pins 格式不对：{err}")))?
        };
        changed.push("pins");
    }
    if let Some(value) = args.get("elements") {
        record.elements = if value.is_null() {
            Vec::new()
        } else {
            serde_json::from_value(value.clone())
                .map_err(|err| ServiceError::invalid(format!("elements 格式不对：{err}")))?
        };
        changed.push("elements");
    }
    if !create && changed.is_empty() {
        return Err(ServiceError::invalid(
            "至少要传 name / en / category / standard / clause / status / source / version / description / keywords / pins / template / elements 之一",
        ));
    }
    // 在内存副本上跑一遍核心 upsert（规范化 + 校验），不落盘。
    let mut probe = library.clone();
    let normalized = probe
        .upsert(record)
        .map_err(|err| ServiceError::validation(err))?;
    if let Some(old) = &existing {
        if symbol_content(old) == symbol_content(&normalized) {
            return Err(ServiceError::invalid("没有产生任何实际修改"));
        }
    }
    let before_val = existing.as_ref().map(to_value).unwrap_or(Value::Null);
    let after_val = to_value(&normalized);
    let summary = if create {
        format!("新增符号 {}「{}」", normalized.id, normalized.name)
    } else {
        format!(
            "修改符号 {}「{}」的 {}",
            normalized.id,
            normalized.name,
            changed.join(" / ")
        )
    };
    let prepared = prepared(
        symbol_fp(existing.as_ref().map(to_value).as_ref()),
        symbol_fp(Some(&after_val)),
        summary,
        json!({ "scope": "symbol", "id": normalized.id, "before": before_val, "after": after_val, "changedFields": changed }),
        json!({ "symbol": after_val }),
        Vec::new(),
    );
    Ok(finish(
        state,
        "plan_save_symbol",
        "",
        DataOp::SaveSymbol {
            record: normalized,
            create,
        },
        prepared,
        args,
    ))
}

fn plan_delete_symbol(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let id = require(args, "id")?;
    let existing = SymbolLibrary::load_default()
        .get(&id)
        .cloned()
        .ok_or_else(|| {
            ServiceError::not_found(format!(
                "自定义符号 {id} 不存在（内置符号不可删除；自定义同 id 覆盖可删除以恢复内置）"
            ))
        })?;
    let mut warnings = Vec::new();
    if symbol_library_builtins::get(&id).is_none() {
        let mut users = Vec::new();
        for project in harness::load_projects() {
            for device in harness::load_devices(&project.id) {
                if device.symbol_id.trim() == existing.id.trim() {
                    let project_label = if project.code.trim().is_empty() {
                        project.id.as_str()
                    } else {
                        project.code.as_str()
                    };
                    users.push(format!("{}（{}）", device_label(&device), project_label));
                }
            }
        }
        if !users.is_empty() {
            warnings.push(format!(
                "还有 {} 台器件引用了这个符号（{}）；删除后它们不会跟着改，将按功能/类别自动匹配符号",
                users.len(),
                brief_refs(&users)
            ));
        }
    }
    let before_val = to_value(&existing);
    let prepared = prepared(
        symbol_fp(Some(&before_val)),
        symbol_fp(None),
        format!("删除符号 {}「{}」", existing.id, existing.name),
        json!({ "scope": "symbol", "id": existing.id, "before": before_val, "after": null }),
        json!({ "id": existing.id, "deleted": true }),
        warnings,
    );
    Ok(finish(
        state,
        "plan_delete_symbol",
        "",
        DataOp::DeleteSymbol { id },
        prepared,
        args,
    ))
}

// ───────────────────────────── 接插件库 ─────────────────────────────

fn connector_library_fp(value: Option<&Value>) -> String {
    json_hash(value.unwrap_or(&Value::Null))
}

/// 每种接插件物料允许通过 MCP 写入的字段（公共字段 + 该类别专属字段）。
///
/// 传入不属于该类别的字段（例如给护套写 wireMin、给防水栓写 cavities）直接报错，
/// 不静默忽略 —— 否则 AI 会以为写进去了，实际库里没有。
fn connector_part_allowed_keys(kind: PartKind) -> &'static [&'static str] {
    match kind {
        PartKind::Sheath => &[
            "code", "group", "name", "series", "cavities", "gender", "sealing", "remark", "note",
        ],
        PartKind::Terminal => &[
            "code",
            "group",
            "name",
            "series",
            "gender",
            "wireMin",
            "wireMax",
            "ratedCurrentMa",
            "fits",
            "remark",
            "note",
        ],
        PartKind::Seal => &[
            "code", "group", "name", "series", "wireMin", "wireMax", "fits", "remark", "note",
        ],
        PartKind::Plug => &["code", "group", "name", "series", "fits", "remark", "note"],
        PartKind::Other => &["code", "group", "name", "series", "remark", "note"],
    }
}

fn reject_unsupported_part_fields(args: &Value, kind: PartKind) -> Result<(), ServiceError> {
    let Some(object) = args.as_object() else {
        return Ok(());
    };
    let allowed = connector_part_allowed_keys(kind);
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(ServiceError::validation(format!(
                "{}不使用字段 {key}；{}可用字段：{}",
                kind.as_str(),
                kind.as_str(),
                allowed.join(" / ")
            )));
        }
    }
    Ok(())
}

fn plan_save_connector_part_kind(
    args: &Value,
    state: &mut WriteState,
    kind: PartKind,
    tool_name: &str,
) -> Result<Value, ServiceError> {
    reject_unsupported_part_fields(args, kind)?;
    let code = require(args, "code")?;
    let library = ConnectorLibrary::load_default();
    let existing = library.get(&code).cloned();
    if let Some(current) = existing.as_ref() {
        if current.kind() != kind {
            return Err(ServiceError::validation(format!(
                "件号 {} 在库里是{}，不能用「{}」工具修改；请改用对应的{}工具，或先删除再新建",
                current.code,
                current.kind().as_str(),
                tool_name,
                current.kind().as_str()
            )));
        }
    }
    let create = existing.is_none();
    let mut fields = existing
        .as_ref()
        .map(|part| part.to_fields())
        .unwrap_or_else(|| PartFields {
            kind,
            ..PartFields::default()
        });
    fields.kind = kind;
    if create {
        fields.code = code.clone();
    }
    let mut changed: Vec<&'static str> = Vec::new();

    // 公共字段
    if let Some(value) = opt_string(args, "group")? {
        fields.group = value.unwrap_or_default();
        changed.push("group");
    }
    if let Some(value) = opt_string(args, "name")? {
        fields.name = value.unwrap_or_default();
        changed.push("name");
    }
    if let Some(value) = opt_string(args, "series")? {
        fields.series = value.unwrap_or_default();
        changed.push("series");
    }
    if let Some(value) = opt_string(args, "remark")? {
        fields.remark = value.unwrap_or_default();
        changed.push("remark");
    }

    // 类别专属字段
    match kind {
        PartKind::Sheath => {
            if let Some(value) = opt_u32(args, "cavities")? {
                fields.cavities = value;
                changed.push("cavities");
            }
            if let Some(value) = opt_string(args, "gender")? {
                fields.gender = value.unwrap_or_default();
                changed.push("gender");
            }
            if let Some(value) = opt_string(args, "sealing")? {
                fields.sealing = value.unwrap_or_default();
                changed.push("sealing");
            }
        }
        PartKind::Terminal => {
            if let Some(value) = opt_string(args, "gender")? {
                fields.gender = value.unwrap_or_default();
                changed.push("gender");
            }
            if let Some(value) = opt_u32(args, "wireMin")? {
                fields.wire_lo = value;
                changed.push("wireMin");
            }
            if let Some(value) = opt_u32(args, "wireMax")? {
                fields.wire_hi = value;
                changed.push("wireMax");
            }
            if let Some(value) = opt_u32(args, "ratedCurrentMa")? {
                fields.rated_current_ma = value;
                changed.push("ratedCurrentMa");
            }
            if let Some(fits) = parse_string_list(args, "fits")? {
                fields.fits = fits;
                changed.push("fits");
            }
        }
        PartKind::Seal => {
            if let Some(value) = opt_u32(args, "wireMin")? {
                fields.wire_lo = value;
                changed.push("wireMin");
            }
            if let Some(value) = opt_u32(args, "wireMax")? {
                fields.wire_hi = value;
                changed.push("wireMax");
            }
            if let Some(fits) = parse_string_list(args, "fits")? {
                fields.fits = fits;
                changed.push("fits");
            }
        }
        PartKind::Plug => {
            if let Some(fits) = parse_string_list(args, "fits")? {
                fields.fits = fits;
                changed.push("fits");
            }
        }
        PartKind::Other => {}
    }

    let part = ConnectorPart::from_fields(fields);
    validate_part(&part).map_err(ServiceError::validation)?;
    if !create && changed.is_empty() {
        return Err(ServiceError::invalid(format!(
            "至少要传 {} 允许的字段之一",
            kind.as_str()
        )));
    }
    if existing.as_ref() == Some(&part) {
        return Err(ServiceError::invalid("没有产生任何实际修改"));
    }
    let before_val = existing.as_ref().map(to_value).unwrap_or(Value::Null);
    let after_val = to_value(&part);
    let summary = if create {
        format!("新增{} {}「{}」", kind.as_str(), part.code, part.name)
    } else {
        format!(
            "修改{} {}「{}」的 {}",
            kind.as_str(),
            part.code,
            part.name,
            changed.join(" / ")
        )
    };
    let prepared = prepared(
        connector_library_fp(existing.as_ref().map(to_value).as_ref()),
        connector_library_fp(Some(&after_val)),
        summary,
        json!({ "scope": "connector_library", "kind": kind.as_str(), "code": part.code, "before": before_val, "after": after_val, "changedFields": changed }),
        json!({ "part": after_val }),
        Vec::new(),
    );
    Ok(finish(
        state,
        tool_name,
        "",
        DataOp::SaveConnectorPart { part, create },
        prepared,
        args,
    ))
}

fn plan_delete_connector_part(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let code = require(args, "code")?;
    let existing = ConnectorLibrary::load_default()
        .get(&code)
        .cloned()
        .ok_or_else(|| ServiceError::not_found(format!("接插件库中没有件号 {code}")))?;
    let mut warnings = Vec::new();
    let mut all_harnesses = Vec::new();
    for project in harness::load_projects() {
        for head in harness::load_index(&project.id) {
            if let Ok(harness) = harness::load_in(&project.id, &head.id) {
                all_harnesses.push(harness);
            }
        }
    }
    let catalog = harness::MateCatalog::of(&all_harnesses);
    let impact = harness::part_impact(&existing.code, &catalog);
    if !impact.is_clear() {
        let places: Vec<String> = impact
            .items
            .iter()
            .take(3)
            .map(|item| item.place.clone())
            .collect();
        warnings.push(format!(
            "还有 {} 处接插件/孔位引用了这个型号（{}）；删除后这些引用会变成「接插件库里没有这个件号」，物料清单也会缺一组护套",
            impact.items.len(),
            brief_refs(&places)
        ));
    }
    let before_val = to_value(&existing);
    let prepared = prepared(
        connector_library_fp(Some(&before_val)),
        connector_library_fp(None),
        format!("删除接插件物料 {}「{}」", existing.code, existing.name),
        json!({ "scope": "connector_library", "code": existing.code, "before": before_val, "after": null }),
        json!({ "code": existing.code, "deleted": true }),
        warnings,
    );
    Ok(finish(
        state,
        "plan_delete_connector_part",
        "",
        DataOp::DeleteConnectorPart { code },
        prepared,
        args,
    ))
}

// ───────────────────────────── 提交 ─────────────────────────────

fn apply_record(
    plan: &PendingPlan,
    scope: &str,
    target: Value,
    before: Value,
    after: Value,
    result: Value,
) -> Result<Value, ServiceError> {
    let record = ChangeRecord {
        id: write_tools::next_id("c"),
        at: write_tools::now_text(),
        tool: plan.tool.clone(),
        note: plan.note.clone(),
        project_id: plan.project_id.clone(),
        harness_id: String::new(),
        summary: plan.summary.clone(),
        before_version: None,
        after_fingerprint: json_hash(&after),
        created: false,
        undone_at: None,
        result: result.clone(),
        diff: plan.diff.clone(),
        scope: scope.to_string(),
        target,
        before,
        after,
    };
    write_tools::append_change(record.clone())?;
    Ok(json!({
        "status": "applied",
        "planId": plan.id,
        "changeSetId": record.id,
        "summary": plan.summary,
        "result": result,
        "diff": plan.diff,
        "undo": { "available": true, "changeSetId": record.id },
    }))
}

fn device_result(device: &Device) -> Value {
    json!({ "deviceId": device.id, "tag": device.tag, "name": device.name, "device": device_value(device) })
}

fn commit_device(plan: &PendingPlan, op: &DataOp) -> Result<Value, ServiceError> {
    let project_id = &plan.project_id;
    require_project(project_id)?;
    let mut all = harness::load_devices(project_id);
    if devices_fp(&all) != plan.before_fingerprint {
        return Err(stale(format!(
            "项目 {project_id} 的器件列表在预览后发生了变化，请重新生成计划"
        )));
    }
    match op {
        DataOp::SaveDevice { device, create } => {
            let before = all.iter().find(|item| item.id == device.id).cloned();
            if *create && before.is_some() {
                return Err(stale(format!("器件 {} 已经存在，请重新生成计划", device.id)));
            }
            if !*create && before.is_none() {
                return Err(stale(format!("器件 {} 已不存在，请重新生成计划", device.id)));
            }
            let old = all.clone();
            let index = all.iter().position(|item| item.id == device.id);
            match all.iter_mut().find(|item| item.id == device.id) {
                Some(slot) => *slot = device.clone(),
                None => all.push(device.clone()),
            }
            validate_device_candidate(project_id, &old, &all)?;
            harness::save_devices(project_id, &mut all)
                .map_err(|err| ServiceError::internal(format!("保存器件失败：{err}")))?;
            let saved = harness::load_devices(project_id)
                .into_iter()
                .find(|item| item.id == device.id)
                .unwrap_or_else(|| device.clone());
            let before_val = before.as_ref().map(device_value).unwrap_or(Value::Null);
            let after_val = device_value(&saved);
            apply_record(
                plan,
                "device",
                json!({ "deviceId": device.id, "index": index }),
                before_val,
                after_val,
                device_result(&saved),
            )
        }
        DataOp::DeleteDevice { device_id } => {
            let before = all
                .iter()
                .find(|item| item.id == *device_id)
                .cloned()
                .ok_or_else(|| stale(format!("器件 {device_id} 已不存在，请重新生成计划")))?;
            let refs = device_references(project_id, device_id);
            if !refs.is_empty() {
                return Err(ServiceError::validation(format!(
                    "器件 {device_id} 仍被引用，不能删除：{}",
                    refs.join("；")
                )));
            }
            let old = all.clone();
            let index = all.iter().position(|item| item.id == *device_id);
            all.retain(|item| item.id != *device_id);
            validate_device_candidate(project_id, &old, &all)?;
            harness::save_devices(project_id, &mut all)
                .map_err(|err| ServiceError::internal(format!("保存器件失败：{err}")))?;
            apply_record(
                plan,
                "device",
                json!({ "deviceId": device_id, "index": index }),
                device_value(&before),
                Value::Null,
                json!({ "deviceId": device_id, "deleted": true }),
            )
        }
        _ => Err(ServiceError::internal("器件提交收到非器件操作")),
    }
}

fn find_power_entity(power: &PowerSet, kind: PowerKind, id: &str) -> Option<Value> {
    match kind {
        PowerKind::Fuse => power.fuses.iter().find(|item| item.id == id).map(to_value),
        PowerKind::Ground => power.grounds.iter().find(|item| item.id == id).map(to_value),
        PowerKind::Box => power.boxes.iter().find(|item| item.id == id).map(to_value),
    }
}

fn power_index(power: &PowerSet, kind: PowerKind, id: &str) -> Option<usize> {
    match kind {
        PowerKind::Fuse => power.fuses.iter().position(|item| item.id == id),
        PowerKind::Ground => power.grounds.iter().position(|item| item.id == id),
        PowerKind::Box => power.boxes.iter().position(|item| item.id == id),
    }
}

fn apply_power_entity(
    power: &mut PowerSet,
    kind: PowerKind,
    id: &str,
    desired: &Value,
    insert_at: Option<usize>,
) -> Result<(), ServiceError> {
    let slot = insert_at;
    match kind {
        PowerKind::Fuse => {
            if desired.is_null() {
                power.fuses.retain(|item| item.id != id);
                return Ok(());
            }
            let entity: Fuse = serde_json::from_value(desired.clone())
                .map_err(|err| ServiceError::internal(format!("保险丝快照损坏：{err}")))?;
            if let Some(existing) = power.fuses.iter_mut().find(|item| item.id == id) {
                *existing = entity;
            } else if let Some(index) = slot {
                power.fuses.insert(index.min(power.fuses.len()), entity);
            } else {
                power.fuses.push(entity);
            }
        }
        PowerKind::Ground => {
            if desired.is_null() {
                power.grounds.retain(|item| item.id != id);
                return Ok(());
            }
            let entity: GroundPoint = serde_json::from_value(desired.clone())
                .map_err(|err| ServiceError::internal(format!("接地点快照损坏：{err}")))?;
            if let Some(existing) = power.grounds.iter_mut().find(|item| item.id == id) {
                *existing = entity;
            } else if let Some(index) = slot {
                power.grounds.insert(index.min(power.grounds.len()), entity);
            } else {
                power.grounds.push(entity);
            }
        }
        PowerKind::Box => {
            if desired.is_null() {
                power.boxes.retain(|item| item.id != id);
                return Ok(());
            }
            let mut entity: DistributionBox = serde_json::from_value(desired.clone())
                .map_err(|err| ServiceError::internal(format!("配电盒快照损坏：{err}")))?;
            entity.normalize();
            if let Some(existing) = power.boxes.iter_mut().find(|item| item.id == id) {
                *existing = entity;
            } else if let Some(index) = slot {
                power.boxes.insert(index.min(power.boxes.len()), entity);
            } else {
                power.boxes.push(entity);
            }
        }
    }
    Ok(())
}

fn commit_power(plan: &PendingPlan, op: &DataOp) -> Result<Value, ServiceError> {
    let project_id = &plan.project_id;
    require_project(project_id)?;
    let old = harness::load_power(project_id);
    if power_fp(&old) != plan.before_fingerprint {
        return Err(stale(format!(
            "项目 {project_id} 的电源分配数据在预览后发生了变化，请重新生成计划"
        )));
    }
    let (kind, id, before_entity, new_entity, result) = match op {
        DataOp::SaveFuse { fuse, create } => {
            let before = old.fuses.iter().find(|item| item.id == fuse.id).cloned();
            if *create && before.is_some() {
                return Err(stale(format!("保险丝 {} 已存在，请重新生成计划", fuse.id)));
            }
            if !*create && before.is_none() {
                return Err(stale(format!("保险丝 {} 已不存在，请重新生成计划", fuse.id)));
            }
            (
                PowerKind::Fuse,
                fuse.id.clone(),
                before.map(|item| to_value(&item)),
                Some(to_value(fuse)),
                json!({ "fuseId": fuse.id, "fuse": to_value(fuse) }),
            )
        }
        DataOp::DeleteFuse { id } => {
            let before = old
                .fuses
                .iter()
                .find(|item| item.id == *id)
                .cloned()
                .ok_or_else(|| stale(format!("保险丝 {id} 已不存在，请重新生成计划")))?;
            (
                PowerKind::Fuse,
                id.clone(),
                Some(to_value(&before)),
                None,
                json!({ "fuseId": id, "deleted": true }),
            )
        }
        DataOp::SaveGround { ground, create } => {
            let before = old.grounds.iter().find(|item| item.id == ground.id).cloned();
            if *create && before.is_some() {
                return Err(stale(format!("接地点 {} 已存在，请重新生成计划", ground.id)));
            }
            if !*create && before.is_none() {
                return Err(stale(format!("接地点 {} 已不存在，请重新生成计划", ground.id)));
            }
            (
                PowerKind::Ground,
                ground.id.clone(),
                before.map(|item| to_value(&item)),
                Some(to_value(ground)),
                json!({ "groundId": ground.id, "ground": to_value(ground) }),
            )
        }
        DataOp::DeleteGround { id } => {
            let before = old
                .grounds
                .iter()
                .find(|item| item.id == *id)
                .cloned()
                .ok_or_else(|| stale(format!("接地点 {id} 已不存在，请重新生成计划")))?;
            (
                PowerKind::Ground,
                id.clone(),
                Some(to_value(&before)),
                None,
                json!({ "groundId": id, "deleted": true }),
            )
        }
        DataOp::SaveBox { box_, create } => {
            let before = old.boxes.iter().find(|item| item.id == box_.id).cloned();
            if *create && before.is_some() {
                return Err(stale(format!("配电盒 {} 已存在，请重新生成计划", box_.id)));
            }
            if !*create && before.is_none() {
                return Err(stale(format!("配电盒 {} 已不存在，请重新生成计划", box_.id)));
            }
            (
                PowerKind::Box,
                box_.id.clone(),
                before.map(|item| to_value(&item)),
                Some(to_value(box_)),
                json!({ "boxId": box_.id, "box": to_value(box_) }),
            )
        }
        DataOp::DeleteBox { id } => {
            let before = old
                .boxes
                .iter()
                .find(|item| item.id == *id)
                .cloned()
                .ok_or_else(|| stale(format!("配电盒 {id} 已不存在，请重新生成计划")))?;
            (
                PowerKind::Box,
                id.clone(),
                Some(to_value(&before)),
                None,
                json!({ "boxId": id, "deleted": true }),
            )
        }
        _ => return Err(ServiceError::internal("电源提交收到非电源操作")),
    };
    let index = power_index(&old, kind, &id);
    let mut next = old.clone();
    apply_power_entity(
        &mut next,
        kind,
        &id,
        &new_entity.clone().unwrap_or(Value::Null),
        None,
    )?;
    validate_power_candidate(project_id, &old, &next)?;
    harness::save_power(project_id, &mut next)
        .map_err(|err| ServiceError::internal(format!("保存电源分配失败：{err}")))?;
    let saved = harness::load_power(project_id);
    let after_val = find_power_entity(&saved, kind, &id).unwrap_or(Value::Null);
    let before_val = before_entity.unwrap_or(Value::Null);
    apply_record(
        plan,
        "power",
        json!({ "entity": kind.key(), "id": id, "index": index }),
        before_val,
        after_val,
        result,
    )
}

fn commit_codebook(plan: &PendingPlan, op: &DataOp) -> Result<Value, ServiceError> {
    match op {
        DataOp::SaveCodeBook { kind, book, create } => {
            let id = book
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| ServiceError::internal("代号册缺少 id"))?
                .to_string();
            let existing = codebook_load_opt(kind, &id)?;
            let current = codebook_current(kind);
            let fp = codebook_state_fp(kind, &id, existing.as_ref(), &current);
            if fp != plan.before_fingerprint {
                return Err(stale(format!(
                    "代号册 {kind}/{id} 在预览后发生了变化，请重新生成计划"
                )));
            }
            if *create && existing.is_some() {
                return Err(stale(format!("代号册 {kind}/{id} 已存在，请重新生成计划")));
            }
            if !*create && existing.is_none() {
                return Err(stale(format!("代号册 {kind}/{id} 已不存在，请重新生成计划")));
            }
            let (saved_id, warnings) = codebook_save_value(kind, book)
                .map_err(|err| ServiceError::validation(err))?;
            let after = codebook_load_opt(kind, &saved_id)?.unwrap_or(Value::Null);
            let name = after
                .get("名称")
                .and_then(Value::as_str)
                .unwrap_or(&saved_id)
                .to_string();
            let entry_count = after
                .get("条目")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            apply_record(
                plan,
                "codebook",
                json!({ "kind": kind, "id": saved_id }),
                existing.unwrap_or(Value::Null),
                after,
                json!({ "kind": kind, "id": saved_id, "name": name, "entryCount": entry_count, "warnings": warnings }),
            )
        }
        DataOp::DeleteCodeBook { kind, id } => {
            let existing = codebook_load_opt(kind, id)?;
            let current = codebook_current(kind);
            let fp = codebook_state_fp(kind, id, existing.as_ref(), &current);
            if fp != plan.before_fingerprint {
                return Err(stale(format!(
                    "代号册 {kind}/{id} 在预览后发生了变化，请重新生成计划"
                )));
            }
            let before = existing.ok_or_else(|| stale(format!("代号册 {kind}/{id} 已不存在")))?;
            codebook_delete_value(kind, id).map_err(|err| ServiceError::validation(err))?;
            apply_record(
                plan,
                "codebook",
                json!({ "kind": kind, "id": id }),
                before,
                Value::Null,
                json!({ "kind": kind, "id": id, "deleted": true }),
            )
        }
        DataOp::SetCurrentCodeBook { kind, id } => {
            let existing = codebook_load_opt(kind, id)?
                .ok_or_else(|| stale(format!("代号册 {kind}/{id} 已不存在")))?;
            let current = codebook_current(kind);
            let fp = codebook_state_fp(kind, id, Some(&existing), &current);
            if fp != plan.before_fingerprint {
                return Err(stale(format!(
                    "当前代号册在预览后发生了变化，请重新生成计划"
                )));
            }
            codebook_set_current_value(kind, id).map_err(|err| ServiceError::validation(err))?;
            apply_record(
                plan,
                "codebook",
                json!({ "kind": kind, "id": id }),
                Value::String(current.clone()),
                Value::String(id.clone()),
                json!({ "kind": kind, "current": id, "previous": current }),
            )
        }
        _ => Err(ServiceError::internal("代号册提交收到非代号册操作")),
    }
}

fn commit_symbol(plan: &PendingPlan, op: &DataOp) -> Result<Value, ServiceError> {
    let library = SymbolLibrary::load_default();
    match op {
        DataOp::SaveSymbol { record, create } => {
            let existing = library.get(&record.id).cloned();
            let existing_val = existing.as_ref().map(to_value);
            let fp = symbol_fp(existing_val.as_ref());
            if fp != plan.before_fingerprint {
                return Err(stale(format!(
                    "符号 {} 在预览后发生了变化，请重新生成计划",
                    record.id
                )));
            }
            if *create && existing.is_some() {
                return Err(stale(format!("符号 {} 已存在，请重新生成计划", record.id)));
            }
            if !*create && existing.is_none() {
                return Err(stale(format!("符号 {} 已不存在，请重新生成计划", record.id)));
            }
            let saved = SymbolLibrary::save_symbol(record.clone())
                .map_err(|err| ServiceError::validation(err))?;
            let after_val = to_value(&saved);
            apply_record(
                plan,
                "symbol",
                json!({ "id": saved.id }),
                existing_val.unwrap_or(Value::Null),
                after_val.clone(),
                json!({ "symbol": after_val }),
            )
        }
        DataOp::DeleteSymbol { id } => {
            let existing = library.get(id).cloned();
            let existing_val = existing.as_ref().map(to_value);
            let fp = symbol_fp(existing_val.as_ref());
            if fp != plan.before_fingerprint {
                return Err(stale(format!(
                    "符号 {id} 在预览后发生了变化，请重新生成计划"
                )));
            }
            let before = existing_val
                .ok_or_else(|| stale(format!("符号 {id} 已不存在，请重新生成计划")))?;
            let removed = SymbolLibrary::delete_symbol(id)
                .map_err(|err| ServiceError::internal(format!("删除符号失败：{err}")))?;
            if !removed {
                return Err(stale(format!("符号 {id} 已不存在，请重新生成计划")));
            }
            apply_record(
                plan,
                "symbol",
                json!({ "id": id }),
                before,
                Value::Null,
                json!({ "id": id, "deleted": true }),
            )
        }
        _ => Err(ServiceError::internal("符号提交收到非符号操作")),
    }
}

fn commit_connector_library(plan: &PendingPlan, op: &DataOp) -> Result<Value, ServiceError> {
    let library = ConnectorLibrary::load_default();
    match op {
        DataOp::SaveConnectorPart { part, create } => {
            let existing = library.get(&part.code).cloned();
            let existing_val = existing.as_ref().map(to_value);
            let fp = connector_library_fp(existing_val.as_ref());
            if fp != plan.before_fingerprint {
                return Err(stale(format!(
                    "接插件物料 {} 在预览后发生了变化，请重新生成计划",
                    part.code
                )));
            }
            if *create && existing.is_some() {
                return Err(stale(format!("接插件物料 {} 已存在，请重新生成计划", part.code)));
            }
            if !*create && existing.is_none() {
                return Err(stale(format!("接插件物料 {} 已不存在，请重新生成计划", part.code)));
            }
            let mut next = library.clone();
            next.upsert(part.clone());
            next.save()
                .map_err(|err| ServiceError::internal(format!("保存接插件库失败：{err}")))?;
            let after_val = to_value(part);
            apply_record(
                plan,
                "connector_library",
                json!({ "code": part.code }),
                existing_val.unwrap_or(Value::Null),
                after_val.clone(),
                json!({ "part": after_val }),
            )
        }
        DataOp::DeleteConnectorPart { code } => {
            let existing = library.get(code).cloned();
            let existing_val = existing.as_ref().map(to_value);
            let fp = connector_library_fp(existing_val.as_ref());
            if fp != plan.before_fingerprint {
                return Err(stale(format!(
                    "接插件物料 {code} 在预览后发生了变化，请重新生成计划"
                )));
            }
            let before = existing_val
                .ok_or_else(|| stale(format!("接插件物料 {code} 已不存在，请重新生成计划")))?;
            let mut next = library.clone();
            if !next.remove(code) {
                return Err(stale(format!("接插件物料 {code} 已不存在，请重新生成计划")));
            }
            next.save()
                .map_err(|err| ServiceError::internal(format!("保存接插件库失败：{err}")))?;
            apply_record(
                plan,
                "connector_library",
                json!({ "code": code }),
                before,
                Value::Null,
                json!({ "code": code, "deleted": true }),
            )
        }
        _ => Err(ServiceError::internal("接插件库提交收到非接插件库操作")),
    }
}

pub(crate) fn commit(plan: &PendingPlan, op: &DataOp) -> Result<Value, ServiceError> {
    match op {
        DataOp::SaveDevice { .. } | DataOp::DeleteDevice { .. } => commit_device(plan, op),
        DataOp::SaveFuse { .. }
        | DataOp::DeleteFuse { .. }
        | DataOp::SaveGround { .. }
        | DataOp::DeleteGround { .. }
        | DataOp::SaveBox { .. }
        | DataOp::DeleteBox { .. } => commit_power(plan, op),
        DataOp::SaveCodeBook { .. }
        | DataOp::DeleteCodeBook { .. }
        | DataOp::SetCurrentCodeBook { .. } => commit_codebook(plan, op),
        DataOp::SaveSymbol { .. } | DataOp::DeleteSymbol { .. } => commit_symbol(plan, op),
        DataOp::SaveConnectorPart { .. } | DataOp::DeleteConnectorPart { .. } => commit_connector_library(plan, op),
    }
}

// ───────────────────────────── 撤销 ─────────────────────────────

fn undo_device(record: &ChangeRecord) -> Result<(), ServiceError> {
    let project_id = &record.project_id;
    require_project(project_id)?;
    let device_id = record
        .target
        .get("deviceId")
        .and_then(Value::as_str)
        .ok_or_else(|| ServiceError::internal("器件变更记录缺少 deviceId"))?
        .to_string();
    let mut all = harness::load_devices(project_id);
    let current = all
        .iter()
        .find(|item| item.id == device_id)
        .cloned()
        .map(|item| device_value(&item))
        .unwrap_or(Value::Null);
    if current != record.after {
        return Err(conflict(
            "这个器件在这次变更之后又有修改，不能直接撤销；请重新预览后修改",
        ));
    }
    let old = all.clone();
    if record.before.is_null() {
        let refs = device_references(project_id, &device_id);
        if !refs.is_empty() {
            return Err(conflict(format!(
                "器件 {device_id} 已被引用，不能撤销新增：{}",
                refs.join("；")
            )));
        }
        all.retain(|item| item.id != device_id);
    } else {
        let before: Device = serde_json::from_value(record.before.clone())
            .map_err(|err| conflict(format!("器件写入前快照损坏：{err}")))?;
        match all.iter_mut().find(|item| item.id == device_id) {
            Some(slot) => *slot = before,
            None => {
                let index = record
                    .target
                    .get("index")
                    .and_then(Value::as_u64)
                    .map(|value| value as usize)
                    .unwrap_or(all.len());
                all.insert(index.min(all.len()), before);
            }
        }
    }
    validate_device_candidate(project_id, &old, &all).map_err(|err| conflict(format!("撤销前校验失败：{}", err.message)))?;
    harness::save_devices(project_id, &mut all)
        .map_err(|err| ServiceError::internal(format!("恢复器件失败：{err}")))?;
    Ok(())
}

fn undo_power(record: &ChangeRecord) -> Result<(), ServiceError> {
    let project_id = &record.project_id;
    require_project(project_id)?;
    let kind = match record.target.get("entity").and_then(Value::as_str) {
        Some("fuse") => PowerKind::Fuse,
        Some("ground") => PowerKind::Ground,
        Some("box") => PowerKind::Box,
        _ => return Err(ServiceError::internal("电源变更记录缺少实体类型")),
    };
    let id = record
        .target
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| ServiceError::internal("电源变更记录缺少 id"))?
        .to_string();
    let old = harness::load_power(project_id);
    let current = find_power_entity(&old, kind, &id).unwrap_or(Value::Null);
    if current != record.after {
        return Err(conflict(
            "这个电源对象在这次变更之后又有修改，不能直接撤销；请重新预览后修改",
        ));
    }
    let mut next = old.clone();
    let insert_at = record
        .target
        .get("index")
        .and_then(Value::as_u64)
        .map(|value| value as usize);
    apply_power_entity(&mut next, kind, &id, &record.before, insert_at)?;
    validate_power_candidate(project_id, &old, &next)
        .map_err(|err| conflict(format!("撤销前校验失败：{}", err.message)))?;
    harness::save_power(project_id, &mut next)
        .map_err(|err| ServiceError::internal(format!("恢复电源分配失败：{err}")))?;
    Ok(())
}

fn undo_codebook(record: &ChangeRecord) -> Result<(), ServiceError> {
    let kind = record
        .target
        .get("kind")
        .and_then(Value::as_str)
        .map(codebook_kind)
        .transpose()?
        .ok_or_else(|| ServiceError::internal("代号册变更记录缺少 kind"))?;
    let id = record
        .target
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| ServiceError::internal("代号册变更记录缺少 id"))?
        .to_string();
    if let (Some(before_id), Some(after_id)) = (record.before.as_str(), record.after.as_str()) {
        let current = codebook_current(kind);
        if current != after_id {
            return Err(conflict(
                "当前代号册在这次变更之后又被切换过，不能直接撤销",
            ));
        }
        if !before_id.is_empty() {
            codebook_set_current_value(kind, before_id)
                .map_err(|err| conflict(format!("恢复当前代号册失败：{err}")))?;
        }
        return Ok(());
    }
    let current = codebook_load_opt(kind, &id)?.unwrap_or(Value::Null);
    if current != record.after {
        return Err(conflict(
            "这册代号册在这次变更之后又有修改，不能直接撤销；请重新预览后修改",
        ));
    }
    if record.before.is_null() {
        codebook_delete_value(kind, &id)
            .map_err(|err| conflict(format!("撤销新增代号册失败：{err}")))?;
    } else {
        codebook_save_value(kind, &record.before)
            .map_err(|err| conflict(format!("恢复代号册失败：{err}")))?;
    }
    Ok(())
}

fn undo_symbol(record: &ChangeRecord) -> Result<(), ServiceError> {
    let id = record
        .target
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| ServiceError::internal("符号变更记录缺少 id"))?
        .to_string();
    let library = SymbolLibrary::load_default();
    let current = library.get(&id).map(to_value).unwrap_or(Value::Null);
    if current != record.after {
        return Err(conflict(
            "这个符号在这次变更之后又有修改，不能直接撤销；请重新预览后修改",
        ));
    }
    if record.before.is_null() {
        let removed = SymbolLibrary::delete_symbol(&id)
            .map_err(|err| conflict(format!("撤销新增符号失败：{err}")))?;
        if !removed {
            return Err(conflict(format!("符号 {id} 已不存在，无法撤销新增")));
        }
    } else {
        let record_before: SymbolRecord = serde_json::from_value(record.before.clone())
            .map_err(|err| conflict(format!("符号写入前快照损坏：{err}")))?;
        SymbolLibrary::save_symbol(record_before)
            .map_err(|err| conflict(format!("恢复符号失败：{err}")))?;
    }
    Ok(())
}

fn undo_connector_library(record: &ChangeRecord) -> Result<(), ServiceError> {
    let code = record
        .target
        .get("code")
        .and_then(Value::as_str)
        .ok_or_else(|| ServiceError::internal("接插件库变更记录缺少 code"))?
        .to_string();
    let library = ConnectorLibrary::load_default();
    let current = library.get(&code).map(to_value).unwrap_or(Value::Null);
    if current != record.after {
        return Err(conflict(
            "这个接插件物料在这次变更之后又有修改，不能直接撤销；请重新预览后修改",
        ));
    }
    let mut next = library.clone();
    if record.before.is_null() {
        next.remove(&code);
    } else {
        let before: ConnectorPart = serde_json::from_value(record.before.clone())
            .map_err(|err| conflict(format!("接插件物料写入前快照损坏：{err}")))?;
        next.upsert(before);
    }
    next.save()
        .map_err(|err| conflict(format!("恢复接插件库失败：{err}")))?;
    Ok(())
}

pub(crate) fn undo(record: &ChangeRecord) -> Result<(), ServiceError> {
    match record.scope.as_str() {
        "device" => undo_device(record),
        "power" => undo_power(record),
        "codebook" => undo_codebook(record),
        "symbol" => undo_symbol(record),
        // 兼容旧版写入记录：旧记录的 scope 是 electric，升级后仍能撤销。
        "connector_library" | "electric" => undo_connector_library(record),
        other => Err(ServiceError::internal(format!("未知的写入范围：{other}"))),
    }
}
