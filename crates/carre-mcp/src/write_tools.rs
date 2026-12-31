//! MCP 受控写入：变更计划（plan_*）→ 提交（apply_change_plan）→ 变更集与撤销。
//!
//! 安全边界：
//! - 默认关闭，只有本机注册有效且 `carre/config/mcp/settings.json` 中 `allowWrites=true`
//!   才会暴露和允许这些工具；
//! - `plan_*` 不落盘，只在内存生成 diff / 校验 / 影响摘要，带过期时间；
//! - 提交时锁内重读数据并比对内容指纹，过期计划返回 STALE_PLAN；
//! - 写入前自动留整束历史快照（复用 `snapshot_before_change`），撤销前比对写入后的指纹，
//!   发现后续有人改过就拒绝覆盖（UNDO_CONFLICT）。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use carre_core::harness::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::args::{limit, offset, opt_str, paginate, require_str};
use crate::data_write::{self, DataOp};
use crate::harness_tools;
use crate::service::{ServiceError, WriteState};
use crate::settings;

const PLAN_TTL_MS: u64 = 10 * 60 * 1000;
const MAX_CHANGES: usize = 200;
const MAX_TEXT: usize = 4000;

#[derive(Clone)]
enum ChangeOp {
    CreateHarness {
        code: String,
        name: String,
        remark: String,
    },
    UpdateHarness {
        code: Option<String>,
        name: Option<String>,
        remark: Option<String>,
    },
    AddTreeNode {
        parent_node_id: String,
        kind: String,
        name: String,
        remark: String,
        length_mm: Option<u32>,
        length_src: String,
        dir: String,
        wrap: String,
    },
    UpdateTreeNode {
        node_id: String,
        name: Option<String>,
        remark: Option<String>,
    },
    UpdateTreeSegment {
        segment_id: String,
        length_mm: Option<Option<u32>>,
        length_src: Option<Option<String>>,
        dir: Option<String>,
        wrap: Option<String>,
    },
    CreateConnector {
        code: Option<String>,
        name: String,
        model: String,
        role: String,
        cavities: u32,
        device_id: String,
        remark: String,
        sheets: Vec<String>,
    },
    UpdateConnector {
        connector_id: String,
        code: Option<Option<String>>,
        name: Option<Option<String>>,
        model: Option<Option<String>>,
        role: Option<Option<String>>,
        cavities: Option<u32>,
        device_id: Option<Option<String>>,
        remark: Option<Option<String>>,
        sheets: Option<Vec<String>>,
    },
    AddPin {
        connector_id: String,
        pin_no: String,
        patch: PinPatch,
    },
    UpdatePin {
        connector_id: String,
        pin_no: String,
        patch: PinPatch,
    },
    CreateWire {
        wire_no: Option<String>,
        from_connector: String,
        from_pin: String,
        from_node: String,
        to_connector: String,
        to_pin: String,
        to_node: String,
        wire: Option<u32>,
        color: String,
        color2: String,
        length_mm: Option<u32>,
        length_src: String,
        group: String,
        segments: Vec<String>,
        remark: String,
    },
    UpdateWire {
        wire_id: String,
        patch: WirePatch,
    },
    Data(DataOp),
}

impl ChangeOp {
    fn is_design(&self) -> bool {
        matches!(
            self,
            ChangeOp::CreateConnector { .. }
                | ChangeOp::UpdateConnector { .. }
                | ChangeOp::AddPin { .. }
                | ChangeOp::UpdatePin { .. }
                | ChangeOp::CreateWire { .. }
                | ChangeOp::UpdateWire { .. }
        )
    }
}

/// 孔位字段补丁：`None` = 没传（保持不变），`Some(None)` = 传 null 或空串（清空），
/// `Some(Some(v))` = 新值。
#[derive(Clone, Default)]
struct PinPatch {
    state: Option<String>,
    signal: Option<Option<String>>,
    code: Option<Option<String>>,
    desc: Option<Option<String>>,
    kind: Option<Option<String>>,
    dir: Option<Option<String>>,
    current_ma: Option<Option<u32>>,
    wire: Option<Option<u32>>,
    terminal: Option<Option<String>>,
    fuse: Option<Option<String>>,
    fuse_terminal: Option<Option<String>>,
    ground: Option<Option<String>>,
    device_id: Option<Option<String>>,
    device_port: Option<Option<String>>,
    remark: Option<Option<String>>,
}

impl PinPatch {
    fn is_empty(&self) -> bool {
        self.state.is_none()
            && self.signal.is_none()
            && self.code.is_none()
            && self.desc.is_none()
            && self.kind.is_none()
            && self.dir.is_none()
            && self.current_ma.is_none()
            && self.wire.is_none()
            && self.terminal.is_none()
            && self.fuse.is_none()
            && self.fuse_terminal.is_none()
            && self.ground.is_none()
            && self.device_id.is_none()
            && self.device_port.is_none()
            && self.remark.is_none()
    }
}

#[derive(Clone, Default)]
struct WirePatch {
    wire_no: Option<String>,
    from_connector: Option<Option<String>>,
    from_pin: Option<Option<String>>,
    from_node: Option<Option<String>>,
    to_connector: Option<Option<String>>,
    to_pin: Option<Option<String>>,
    to_node: Option<Option<String>>,
    wire: Option<Option<u32>>,
    color: Option<Option<String>>,
    color2: Option<Option<String>>,
    length_mm: Option<Option<u32>>,
    length_src: Option<Option<String>>,
    group: Option<Option<String>>,
    segments: Option<Vec<String>>,
    remark: Option<Option<String>>,
}

impl WirePatch {
    fn is_empty(&self) -> bool {
        self.wire_no.is_none()
            && self.from_connector.is_none()
            && self.from_pin.is_none()
            && self.from_node.is_none()
            && self.to_connector.is_none()
            && self.to_pin.is_none()
            && self.to_node.is_none()
            && self.wire.is_none()
            && self.color.is_none()
            && self.color2.is_none()
            && self.length_mm.is_none()
            && self.length_src.is_none()
            && self.group.is_none()
            && self.segments.is_none()
            && self.remark.is_none()
    }
}

#[derive(Clone)]
pub(crate) struct PendingPlan {
    pub(crate) id: String,
    pub(crate) tool: String,
    pub(crate) project_id: String,
    pub(crate) harness_id: Option<String>,
    op: ChangeOp,
    pub(crate) before_fingerprint: String,
    pub(crate) after_fingerprint: Option<String>,
    pub(crate) expires_at_ms: u64,
    pub(crate) expires_at: String,
    pub(crate) summary: String,
    pub(crate) diff: Value,
    pub(crate) result: Value,
    pub(crate) validation: Value,
    pub(crate) impact: Value,
    pub(crate) note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChangeRecord {
    pub(crate) id: String,
    pub(crate) at: String,
    pub(crate) tool: String,
    #[serde(default)]
    pub(crate) note: String,
    pub(crate) project_id: String,
    pub(crate) harness_id: String,
    pub(crate) summary: String,
    #[serde(default)]
    pub(crate) before_version: Option<String>,
    pub(crate) after_fingerprint: String,
    #[serde(default)]
    pub(crate) created: bool,
    #[serde(default)]
    pub(crate) undone_at: Option<String>,
    /// 提交时的修改结果（旧记录没有这个字段，反序列化为 null）。
    #[serde(default)]
    pub(crate) result: Value,
    /// 提交时的前后差异（旧记录没有这个字段，反序列化为 null）。
    #[serde(default)]
    pub(crate) diff: Value,
    /// 非线束数据的写入范围：空 / harness = 原有整束快照；device / power / codebook / symbol / connector_library = 数据对象快照。
    #[serde(default)]
    pub(crate) scope: String,
    /// 范围内的定位信息（如 kind + id），撤销时用来找回对象。
    #[serde(default)]
    pub(crate) target: Value,
    /// 写入前对象快照（JSON；不存在为 null）。
    #[serde(default)]
    pub(crate) before: Value,
    /// 写入后对象快照（JSON；删除后为 null）。
    #[serde(default)]
    pub(crate) after: Value,
}

#[derive(Default, Serialize, Deserialize)]
struct ChangeLog {
    #[serde(default)]
    changes: Vec<ChangeRecord>,
}

pub(crate) struct Prepared {
    pub(crate) before_fp: String,
    pub(crate) after_fp: String,
    pub(crate) summary: String,
    pub(crate) diff: Value,
    pub(crate) result: Value,
    pub(crate) validation: Value,
    pub(crate) impact: Value,
}

pub fn call(name: &str, args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    match name {
        "plan_create_harness" => plan_create_harness(args, state),
        "plan_update_harness" => plan_update_harness(args, state),
        "plan_add_tree_node" => plan_add_tree_node(args, state),
        "plan_update_tree_node" => plan_update_tree_node(args, state),
        "plan_update_tree_segment" => plan_update_tree_segment(args, state),
        "plan_create_connector" => plan_create_connector(args, state),
        "plan_update_connector" => plan_update_connector(args, state),
        "plan_add_pin" => plan_add_pin(args, state),
        "plan_update_pin" => plan_update_pin(args, state),
        "plan_create_wire" => plan_create_wire(args, state),
        "plan_update_wire" => plan_update_wire(args, state),
        "apply_change_plan" => apply_change_plan(args, state),
        "list_change_sets" => list_change_sets(args),
        "undo_change_set" => undo_change_set(args),
        other if data_write::is_tool(other) => data_write::plan(other, args, state),
        other => Err(ServiceError::new(
            "TOOL_NOT_FOUND",
            format!("未知工具：{other}"),
        )),
    }
}

// ───────────────────────────── 参数 / 基础工具 ─────────────────────────────

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub(crate) fn now_text() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn expires_text(ms: u64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(ms as i64)
        .map(|dt| dt.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_default()
}

pub(crate) fn next_id(prefix: &str) -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    format!("{prefix}-{:x}-{:x}", now_ms(), SEQ.fetch_add(1, Ordering::Relaxed))
}

pub(crate) fn hash_text(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn check_text(value: &str, field: &str) -> Result<String, ServiceError> {
    let trimmed = value.trim();
    if trimmed.chars().count() > MAX_TEXT {
        return Err(ServiceError::invalid(format!("{field} 太长")));
    }
    Ok(trimmed.to_string())
}

/// 可选字段：`None` = 没传（保持不变），`Some(None)` = 传了 null（清空），`Some(Some(v))` = 新值。
fn field_text(args: &Value, key: &str) -> Result<Option<Option<String>>, ServiceError> {
    match args.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(text)) => Ok(Some(Some(check_text(text, key)?))),
        Some(_) => Err(ServiceError::invalid(format!("{key} 必须是字符串或 null"))),
    }
}

fn field_u32(args: &Value, key: &str, nullable: bool) -> Result<Option<Option<u32>>, ServiceError> {
    match args.get(key) {
        None => Ok(None),
        Some(Value::Null) if nullable => Ok(Some(None)),
        Some(Value::Number(num)) => {
            let value = num
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| ServiceError::invalid(format!("{key} 必须是 0 到 4294967295 的整数")))?;
            Ok(Some(Some(value)))
        }
        Some(_) => Err(ServiceError::invalid(format!("{key} 必须是非负整数"))),
    }
}

fn valid_length_src(value: &str) -> bool {
    LENGTH_SOURCES.contains(&value)
}

fn check_dir(value: &str) -> Result<String, ServiceError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || matches!(trimmed, "上" | "下" | "右") {
        Ok(trimmed.to_string())
    } else {
        Err(ServiceError::invalid(format!(
            "dir 只能是 上 / 下 / 右 或空，收到「{trimmed}」"
        )))
    }
}

fn require_project(project_id: &str) -> Result<Project, ServiceError> {
    find_project(project_id).ok_or_else(|| {
        ServiceError::not_found(format!("项目 {project_id} 不存在；先用 list_projects 查可用项目"))
    })
}

fn load_harness(project: &str, harness_id: &str) -> Result<Harness, ServiceError> {
    load_in(project, harness_id).map_err(|err| {
        ServiceError::not_found(format!(
            "在项目 {project} 里读不到线束 {harness_id}：{err}；先用 list_harnesses 确认 id"
        ))
    })
}

fn project_signature(project_id: &str) -> String {
    let rows: Vec<Value> = load_index(project_id)
        .iter()
        .map(|head| json!([head.id, head.code, head.name, head.remark]))
        .collect();
    hash_text(&serde_json::to_string(&rows).unwrap_or_default())
}

fn harness_label(harness: &Harness) -> String {
    if harness.code.trim().is_empty() {
        harness.id.clone()
    } else {
        format!("{} {}", harness.code, harness.name).trim().to_string()
    }
}

// ───────────────────────────── 变更执行与校验 ─────────────────────────────

fn node_kind_label(raw: &str) -> Result<&'static str, ServiceError> {
    match raw.trim() {
        "分支点" | "branch" | "junction" => Ok("分支点"),
        "过孔" | "grommet" => Ok("过孔"),
        "固定点" | "fixed" => Ok("固定点"),
        other => Err(ServiceError::invalid(format!(
            "kind 只支持 分支点 / 过孔 / 固定点，收到「{other}」"
        ))),
    }
}

fn tree_problem_set(harness: &Harness) -> BTreeSet<String> {
    tree_problems(&harness.nodes, &harness.segments, &harness.connectors)
        .into_iter()
        .collect()
}

fn issue_pairs(checks: &Value) -> Vec<(String, String)> {
    checks
        .get("issues")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    (
                        item.get("category").and_then(Value::as_str).unwrap_or("").to_string(),
                        item.get("message").and_then(Value::as_str).unwrap_or("").to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn issue_diff(before: &Value, after: &Value) -> (Vec<Value>, Vec<Value>) {
    let before_set: BTreeSet<(String, String)> = issue_pairs(before).into_iter().collect();
    let after_pairs = issue_pairs(after);
    let after_set: BTreeSet<(String, String)> = after_pairs.iter().cloned().collect();
    let new_issues: Vec<Value> = after_pairs
        .iter()
        .filter(|pair| !before_set.contains(*pair))
        .map(|(category, message)| json!({ "category": category, "message": message }))
        .collect();
    let resolved_issues: Vec<Value> = before_set
        .iter()
        .filter(|pair| !after_set.contains(*pair))
        .map(|(category, message)| json!({ "category": category, "message": message }))
        .collect();
    (new_issues, resolved_issues)
}

fn impact_json(before_checks: Option<&Value>, after_checks: &Value, extra_error_count: usize) -> Value {
    let (new_issues, resolved_issues) = match before_checks {
        Some(before) => issue_diff(before, after_checks),
        None => (
            after_checks
                .get("issues")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            Vec::new(),
        ),
    };
    json!({
        "newIssues": new_issues,
        "resolvedIssues": resolved_issues,
        "wireStats": after_checks.get("wireStats").cloned().unwrap_or(Value::Null),
        "progress": after_checks.get("progress").cloned().unwrap_or(Value::Null),
        "bom": after_checks.get("bom").cloned().unwrap_or(Value::Null),
        "errorCount": extra_error_count,
    })
}

fn mutate_existing(op: &ChangeOp, current: &Harness) -> Result<(Harness, String, Value, Value), ServiceError> {
    let mut after = current.clone();
    match op {
        ChangeOp::UpdateHarness {
            code,
            name,
            remark,
        } => {
            let before_meta = json!({
                "code": after.code, "name": after.name, "remark": after.remark
            });
            if let Some(value) = code {
                after.code = value.clone();
            }
            if let Some(value) = name {
                after.name = value.clone();
            }
            if let Some(value) = remark {
                after.remark = value.clone();
            }
            let changed: Vec<&str> = [
                code.as_ref().map(|_| "code"),
                name.as_ref().map(|_| "name"),
                remark.as_ref().map(|_| "remark"),
            ]
            .into_iter()
            .flatten()
            .collect();
            let summary = format!("修改线束 {} 的字段：{}", harness_label(&after), changed.join(" / "));
            let diff = json!({
                "before": before_meta,
                "after": { "code": after.code, "name": after.name, "remark": after.remark },
                "changedFields": changed,
            });
            let result = json!({
                "harnessId": after.id,
                "code": after.code,
                "name": after.name,
                "remark": after.remark,
            });
            Ok((after, summary, diff, result))
        }
        ChangeOp::AddTreeNode {
            parent_node_id,
            kind,
            name,
            remark,
            length_mm,
            length_src,
            dir,
            wrap,
            ..
        } => {
            let parent = after
                .nodes
                .iter()
                .find(|node| node.id == *parent_node_id)
                .ok_or_else(|| {
                    ServiceError::not_found(format!(
                        "线束 {} 里没有上级节点 {parent_node_id}；先用 list_nodes 查",
                        after.id
                    ))
                })?;
            if NodeKind::parse(&parent.kind) == NodeKind::Splice {
                return Err(ServiceError::invalid("并接点不属于走向树，不能作为父节点"));
            }
            let node_index = after.nodes.len();
            let segment_index = after.segments.len();
            after.nodes.push(Node {
                id: "new-node".to_string(),
                kind: kind.clone(),
                connector: String::new(),
                name: name.clone(),
                remark: remark.clone(),
                coord: String::new(),
            });
            after.segments.push(Segment {
                id: "new-segment".to_string(),
                from: parent_node_id.clone(),
                to: "new-node".to_string(),
                length_mm: *length_mm,
                length_src: length_src.clone(),
                wrap: wrap.clone(),
                dir: dir.clone(),
            });
            let (node_seq, segment_seq) =
                assign_ids(&mut after.nodes, &mut after.segments, (after.node_seq, after.segment_seq));
            after.node_seq = node_seq;
            after.segment_seq = segment_seq;
            let created_node = after.nodes[node_index].clone();
            let created_segment = after.segments[segment_index].clone();
            let summary = format!(
                "在节点 {parent_node_id} 下新增{}「{}」",
                node_kind_label(&created_node.kind)?,
                if created_node.name.is_empty() { &created_node.id } else { &created_node.name }
            );
            let diff = json!({
                "addedNode": {
                    "id": created_node.id, "kind": created_node.kind, "name": created_node.name,
                    "remark": created_node.remark, "parentId": parent_node_id,
                },
                "addedSegment": {
                    "id": created_segment.id, "from": created_segment.from, "to": created_segment.to,
                    "lengthMm": created_segment.length_mm, "lengthSource": created_segment.length_src,
                    "wrap": created_segment.wrap, "dir": created_segment.dir,
                }
            });
            let result = json!({
                "harnessId": after.id,
                "nodeId": created_node.id,
                "segmentId": created_segment.id,
            });
            Ok((after, summary, diff, result))
        }
        ChangeOp::UpdateTreeNode {
            node_id,
            name,
            remark,
            ..
        } => {
            let node = after
                .nodes
                .iter_mut()
                .find(|node| node.id == *node_id)
                .ok_or_else(|| {
                    ServiceError::not_found(format!(
                        "线束 {} 里没有节点 {node_id}；先用 list_nodes 确认 id",
                        after.id
                    ))
                })?;
            if NodeKind::parse(&node.kind) == NodeKind::Splice {
                return Err(ServiceError::invalid("并接点不属于走向树，不能用走向工具修改"));
            }
            let before_node = json!({ "name": node.name, "remark": node.remark });
            let mut changed: Vec<&str> = Vec::new();
            if let Some(value) = name {
                node.name = value.clone();
                changed.push("name");
            }
            if let Some(value) = remark {
                node.remark = value.clone();
                changed.push("remark");
            }
            let label = if node.name.is_empty() { node.id.clone() } else { node.name.clone() };
            let summary = format!("修改节点 {} 的 {}", node.id, changed.join(" / "));
            let diff = json!({
                "nodeId": node.id,
                "label": label,
                "before": before_node,
                "after": { "name": node.name, "remark": node.remark },
                "changedFields": changed,
            });
            let result = json!({
                "harnessId": after.id, "nodeId": node.id, "name": node.name, "remark": node.remark
            });
            Ok((after, summary, diff, result))
        }
        ChangeOp::UpdateTreeSegment {
            segment_id,
            length_mm,
            length_src,
            dir,
            wrap,
            ..
        } => {
            let segment = after
                .segments
                .iter_mut()
                .find(|segment| segment.id == *segment_id)
                .ok_or_else(|| {
                    ServiceError::not_found(format!(
                        "线束 {} 里没有分支段 {segment_id}；先用 list_nodes 查",
                        after.id
                    ))
                })?;
            let before_segment = json!({
                "lengthMm": segment.length_mm.clone(), "lengthSource": segment.length_src.clone(),
                "dir": segment.dir.clone(), "wrap": segment.wrap.clone(),
            });
            let mut changed: Vec<&str> = Vec::new();
            let touched_length = length_mm.is_some() || length_src.is_some();
            if let Some(value) = length_mm {
                segment.length_mm = *value;
                changed.push("lengthMm");
            }
            if let Some(value) = length_src {
                segment.length_src = value.clone().unwrap_or_default();
                changed.push("lengthSource");
            }
            if segment.length_mm.is_none() && touched_length {
                segment.length_src.clear();
            }
            if touched_length {
                if let Some(length) = segment.length_mm {
                    if !valid_length_src(&segment.length_src) {
                        return Err(ServiceError::validation(format!(
                            "分支段长度 {} mm 需要合法来源（实测 / 计算 / 估算）",
                            length
                        )));
                    }
                }
            }
            if let Some(value) = dir {
                segment.dir = check_dir(value)?;
                changed.push("dir");
            }
            if let Some(value) = wrap {
                segment.wrap = value.clone();
                changed.push("wrap");
            }
            let summary = format!(
                "修改分支段 {}→{} 的 {}",
                segment.from,
                segment.to,
                changed.join(" / ")
            );
            let diff = json!({
                "segmentId": segment.id,
                "from": segment.from,
                "to": segment.to,
                "before": before_segment,
                "after": {
                    "lengthMm": segment.length_mm, "lengthSource": segment.length_src,
                    "dir": segment.dir, "wrap": segment.wrap,
                },
                "changedFields": changed,
            });
            let result = json!({
                "harnessId": after.id,
                "segmentId": segment.id,
                "lengthMm": segment.length_mm,
                "lengthSource": segment.length_src,
                "dir": segment.dir,
                "wrap": segment.wrap,
            });
            Ok((after, summary, diff, result))
        }
        ChangeOp::CreateHarness { .. } => Err(ServiceError::internal("新建线束不走现有线束变更路径")),
        _ => Err(ServiceError::internal("设计类操作不能走现有线束变更路径")),
    }
}

// ───────────────────────────── 接插件 / 孔位 / 导线（第二批） ─────────────────────────────

/// 内存工作态：线束 meta/接插件/走向树 + 孔位表 + 导线表。
///
/// MCP 的预览必须在不落盘的前提下同时改这三层，并算出与磁盘 `content_fingerprint`
/// 完全一致的指纹（见 `Harness::fingerprint_with`）。
#[derive(Clone)]
struct WorkState {
    harness: Harness,
    tables: HarnessTables,
}

impl WorkState {
    fn load(project_id: &str, harness_id: &str) -> Result<Self, ServiceError> {
        let harness = load_harness(project_id, harness_id)?;
        let tables = harness.load_tables();
        Ok(Self { harness, tables })
    }

    fn from_harness(harness: Harness) -> Self {
        let tables = harness.load_tables();
        Self { harness, tables }
    }

    fn ordered_pin_sets(&self) -> Vec<PinSet> {
        self.harness
            .connectors
            .iter()
            .filter_map(|connector| self.tables.pins.get(&connector.id))
            .filter(|set| !set.configs.is_empty())
            .cloned()
            .collect()
    }

    fn fingerprint(&self) -> String {
        self.harness
            .fingerprint_with(&self.ordered_pin_sets(), &self.tables.wires)
    }

    fn same_data(&self, other: &Self) -> bool {
        self.harness == other.harness
            && self.tables.pins == other.tables.pins
            && self.tables.wires == other.tables.wires
    }
}

fn load_work(project_id: &str, harness_id: &str) -> Result<WorkState, ServiceError> {
    WorkState::load(project_id, harness_id)
}

fn check_connector_code(
    connectors: &[Connector],
    exclude_id: Option<&str>,
    code: &str,
) -> Result<(), ServiceError> {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return Err(ServiceError::invalid("code 不能为空"));
    }
    if connectors.iter().any(|item| {
        Some(item.id.as_str()) != exclude_id && item.code.trim().eq_ignore_ascii_case(trimmed)
    }) {
        return Err(ServiceError::validation(format!(
            "接插件编号 {trimmed} 已存在，请换一个编号或留空自动生成"
        )));
    }
    Ok(())
}

fn check_connector_device(project_id: &str, device_id: &str) -> Result<(), ServiceError> {
    let trimmed = device_id.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if load_devices(project_id).iter().any(|item| item.id == trimmed) {
        return Ok(());
    }
    Err(ServiceError::validation(format!(
        "器件 {trimmed} 不存在；先用 list_devices 查可用器件，或留空"
    )))
}

fn check_connector_sheets(connector: &Connector) -> Result<(), ServiceError> {
    let problems = connector_sheet_problems(connector);
    if problems.is_empty() {
        Ok(())
    } else {
        Err(ServiceError::validation(problems.join("；")))
    }
}

fn parse_connector_role(raw: &str) -> Result<String, ServiceError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || matches!(trimmed, "插头" | "插座" | "无线") {
        Ok(trimmed.to_string())
    } else {
        Err(ServiceError::invalid(format!(
            "role 只能是 插头 / 插座 / 无线 或空，收到「{trimmed}」"
        )))
    }
}

fn field_mm2(args: &Value, key: &str) -> Result<Option<Option<u32>>, ServiceError> {
    match args.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::Number(num)) => {
            let value = num.as_f64().filter(|value| {
                value.is_finite() && *value >= 0.0 && *value <= 1000.0
            });
            let Some(value) = value else {
                return Err(ServiceError::invalid(format!(
                    "{key} 必须是 0 到 1000 之间的数值（mm²）"
                )));
            };
            Ok(Some(Some((value * 100.0).round() as u32)))
        }
        Some(_) => Err(ServiceError::invalid(format!(
            "{key} 必须是数值（mm²）或 null"
        ))),
    }
}

fn field_string_list(args: &Value, key: &str) -> Result<Option<Vec<String>>, ServiceError> {
    match args.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(Vec::new())),
        Some(Value::Array(items)) => {
            let mut out = Vec::new();
            for item in items {
                let Some(text) = item.as_str() else {
                    return Err(ServiceError::invalid(format!("{key} 必须是字符串数组")));
                };
                let trimmed = check_text(text, key)?;
                if !trimmed.is_empty() {
                    out.push(trimmed);
                }
            }
            Ok(Some(out))
        }
        Some(_) => Err(ServiceError::invalid(format!("{key} 必须是字符串数组或 null"))),
    }
}

fn parse_pin_state(raw: &str) -> Result<String, ServiceError> {
    match raw.trim() {
        "已用" | "空置" | "预留" => Ok(raw.trim().to_string()),
        other => Err(ServiceError::invalid(format!(
            "state 只能是 已用 / 空置 / 预留，收到「{other}」"
        ))),
    }
}

fn parse_pin_patch(args: &Value) -> Result<PinPatch, ServiceError> {
    let state = match field_text(args, "state")? {
        None => None,
        Some(Some(value)) => Some(parse_pin_state(&value)?),
        Some(None) => {
            return Err(ServiceError::invalid(
                "state 不能为空，可选 已用 / 空置 / 预留",
            ))
        }
    };
    let fuse_terminal = match field_text(args, "fuseTerminal")? {
        None => None,
        Some(value) => {
            let raw = value.unwrap_or_default();
            if raw.is_empty() {
                Some(None)
            } else {
                let normalized = Pin::normalize_fuse_terminal(&raw);
                if normalized.is_empty() {
                    return Err(ServiceError::invalid("fuseTerminal 只能是 IN / OUT 或 null"));
                }
                Some(Some(normalized))
            }
        }
    };
    Ok(PinPatch {
        state,
        signal: field_text(args, "signal")?,
        code: field_text(args, "code")?,
        desc: field_text(args, "desc")?,
        kind: field_text(args, "kind")?,
        dir: field_text(args, "dir")?,
        current_ma: field_u32(args, "currentMa", true)?,
        wire: field_mm2(args, "wireMm2")?,
        terminal: field_text(args, "terminalSeries")?,
        fuse: field_text(args, "fuse")?,
        fuse_terminal,
        ground: field_text(args, "ground")?,
        device_id: field_text(args, "deviceId")?,
        device_port: field_text(args, "devicePort")?,
        remark: field_text(args, "remark")?,
    })
}

fn apply_pin_patch(pin: &mut Pin, patch: &PinPatch) -> Vec<&'static str> {
    let before = pin.clone();
    if let Some(value) = &patch.state {
        pin.state = value.clone();
    }
    if let Some(value) = &patch.signal {
        pin.signal = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.code {
        pin.code = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.desc {
        pin.desc = value.clone().unwrap_or_default();
        pin.desc_src = if pin.desc.is_empty() {
            String::new()
        } else {
            "手动".to_string()
        };
    }
    if let Some(value) = &patch.kind {
        pin.kind = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.dir {
        pin.dir = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.current_ma {
        pin.current_ma = *value;
    }
    if let Some(value) = &patch.wire {
        pin.wire = *value;
    }
    if let Some(value) = &patch.terminal {
        pin.terminal = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.fuse {
        pin.fuse = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.fuse_terminal {
        pin.fuse_terminal = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.ground {
        pin.ground = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.device_id {
        pin.device_id = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.device_port {
        pin.device_port = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.remark {
        pin.remark = value.clone().unwrap_or_default();
    }
    let mut changed = Vec::new();
    for (name, differs) in [
        ("state", before.state != pin.state),
        ("signal", before.signal != pin.signal),
        ("code", before.code != pin.code),
        ("desc", before.desc != pin.desc),
        ("descSource", before.desc_src != pin.desc_src),
        ("kind", before.kind != pin.kind),
        ("dir", before.dir != pin.dir),
        ("currentMa", before.current_ma != pin.current_ma),
        ("wireMm2", before.wire != pin.wire),
        ("terminalSeries", before.terminal != pin.terminal),
        ("fuse", before.fuse != pin.fuse),
        ("fuseTerminal", before.fuse_terminal != pin.fuse_terminal),
        ("ground", before.ground != pin.ground),
        ("deviceId", before.device_id != pin.device_id),
        ("devicePort", before.device_port != pin.device_port),
        ("remark", before.remark != pin.remark),
    ] {
        if differs {
            changed.push(name);
        }
    }
    changed
}

fn parse_wire_patch(args: &Value) -> Result<WirePatch, ServiceError> {
    let wire_no = match field_text(args, "wireNo")? {
        None => None,
        Some(Some(value)) if !value.is_empty() => Some(value),
        Some(_) => return Err(ServiceError::invalid("wireNo 不能为空")),
    };
    let length_src = field_text(args, "lengthSource")?
        .map(|value| value.filter(|text| !text.is_empty()));
    if let Some(Some(source)) = &length_src {
        if !valid_length_src(source) {
            return Err(ServiceError::invalid(format!(
                "lengthSource 只能是 实测 / 计算 / 估算，收到「{source}」"
            )));
        }
    }
    let length_mm = field_u32(args, "lengthMm", true)?;
    if matches!(length_mm, Some(None))
        && matches!(&length_src, Some(Some(text)) if !text.is_empty())
    {
        return Err(ServiceError::invalid(
            "清空 lengthMm 时不能同时设置 lengthSource",
        ));
    }
    Ok(WirePatch {
        wire_no,
        from_connector: field_text(args, "fromConnectorId")?,
        from_pin: field_text(args, "fromPin")?,
        from_node: field_text(args, "fromNode")?,
        to_connector: field_text(args, "toConnectorId")?,
        to_pin: field_text(args, "toPin")?,
        to_node: field_text(args, "toNode")?,
        wire: field_mm2(args, "wireMm2")?,
        color: field_text(args, "color")?,
        color2: field_text(args, "color2")?,
        length_mm,
        length_src,
        group: field_text(args, "group")?,
        segments: field_string_list(args, "segments")?,
        remark: field_text(args, "remark")?,
    })
}

fn apply_wire_patch(wire: &mut Wire, patch: &WirePatch) -> Vec<&'static str> {
    let before = wire.clone();
    if let Some(value) = &patch.wire_no {
        wire.no = value.clone();
    }
    if let Some(value) = &patch.from_connector {
        wire.from_connector = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.from_pin {
        wire.from_pin = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.from_node {
        wire.from_node = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.to_connector {
        wire.to_connector = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.to_pin {
        wire.to_pin = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.to_node {
        wire.to_node = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.wire {
        wire.wire = *value;
    }
    if let Some(value) = &patch.color {
        wire.color = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.color2 {
        wire.color2 = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.length_mm {
        wire.length_mm = *value;
    }
    if let Some(value) = &patch.length_src {
        wire.length_src = value.clone().unwrap_or_default();
    }
    if wire.length_mm.is_none() && (patch.length_mm.is_some() || patch.length_src.is_some()) {
        wire.length_src.clear();
    }
    if let Some(value) = &patch.group {
        wire.group = value.clone().unwrap_or_default();
    }
    if let Some(value) = &patch.segments {
        wire.segments = value.clone();
    }
    if let Some(value) = &patch.remark {
        wire.remark = value.clone().unwrap_or_default();
    }
    let mut changed = Vec::new();
    for (name, differs) in [
        ("wireNo", before.no != wire.no),
        ("fromConnectorId", before.from_connector != wire.from_connector),
        ("fromPin", before.from_pin != wire.from_pin),
        ("fromNode", before.from_node != wire.from_node),
        ("toConnectorId", before.to_connector != wire.to_connector),
        ("toPin", before.to_pin != wire.to_pin),
        ("toNode", before.to_node != wire.to_node),
        ("wireMm2", before.wire != wire.wire),
        ("color", before.color != wire.color),
        ("color2", before.color2 != wire.color2),
        ("lengthMm", before.length_mm != wire.length_mm),
        ("lengthSource", before.length_src != wire.length_src),
        ("group", before.group != wire.group),
        ("segments", before.segments != wire.segments),
        ("remark", before.remark != wire.remark),
    ] {
        if differs {
            changed.push(name);
        }
    }
    changed
}

fn connector_label(connector: &Connector) -> String {
    let code = connector.code.trim();
    let name = connector.name.trim();
    match (code.is_empty(), name.is_empty()) {
        (false, false) => format!("{code} {name}"),
        (false, true) => code.to_string(),
        (true, false) => name.to_string(),
        (true, true) => connector.id.clone(),
    }
}

fn wire_endpoint_label(connector: &str, pin: &str, node: &str) -> String {
    if !node.trim().is_empty() {
        node.trim().to_string()
    } else if !connector.trim().is_empty() {
        if pin.trim().is_empty() {
            connector.trim().to_string()
        } else {
            format!("{}:{}", connector.trim(), pin.trim())
        }
    } else {
        "（空）".to_string()
    }
}

/// 设计类数据（接插件 / 孔位 / 导线）的硬校验集合，用于「只拦本次新增问题」。
///
/// 返回 `稳定 key -> 给人看的文案`：key 用内部 id / 规则类型组成，不随接插件编号、
/// 导线线号、并接点名称这类显示字段变化，所以改名不会被误判成新增问题；展示仍用文案。
fn design_problem_map(project_id: &str, work: &WorkState) -> BTreeMap<String, String> {
    let harness = &work.harness;
    let sets = work.ordered_pin_sets();
    let devices = load_devices(project_id);
    let power = load_power(project_id);
    let mut out = BTreeMap::new();
    for problem in wire_problem_items(
        &work.tables.wires,
        &harness.connectors,
        &sets,
        &harness.nodes,
        &power.grounds,
        &devices,
        &power.fuses,
    ) {
        out.insert(problem.key, problem.message);
    }
    let stable_wires: Vec<Wire> = work
        .tables
        .wires
        .iter()
        .map(|wire| {
            let mut stable = wire.clone();
            stable.no = wire.id.clone();
            stable
        })
        .collect();
    for connector in &harness.connectors {
        let mut stable_connector = connector.clone();
        stable_connector.code = connector.id.clone();
        stable_connector.name.clear();
        for (stable, message) in connector_sheet_problems(&stable_connector)
            .into_iter()
            .zip(connector_sheet_problems(connector))
        {
            out.insert(
                format!("connector-sheet|{}|{stable}", connector.id),
                message,
            );
        }
        let Some(set) = work.tables.pins.get(&connector.id) else {
            continue;
        };
        let config = set.active_config();
        let pins = set.pins(&config);
        let label = if connector.code.trim().is_empty() {
            connector.id.clone()
        } else {
            connector.code.trim().to_string()
        };
        let mut bindings: Vec<(String, String, String)> = Vec::new();
        let mut stable_bindings: Vec<(String, String, String)> = Vec::new();
        for pin in pins {
            for message in pin_ref_problems(pin, &power.fuses, &power.grounds) {
                out.insert(
                    format!("pin-ref|{}|{}|{message}", connector.id, pin.no),
                    format!("{label} 孔 {}：{message}", pin.no),
                );
            }
            if !pin.device_id.trim().is_empty() || !pin.device_port.trim().is_empty() {
                bindings.push((
                    format!("{label} {} 号孔", pin.no),
                    pin.device_id.clone(),
                    pin.device_port.clone(),
                ));
                stable_bindings.push((
                    format!("{} {} 号孔", connector.id, pin.no),
                    pin.device_id.clone(),
                    pin.device_port.clone(),
                ));
            }
        }
        if !bindings.is_empty() {
            for (stable, message) in pin_binding_problems(&devices, &stable_bindings)
                .into_iter()
                .zip(pin_binding_problems(&devices, &bindings))
            {
                out.insert(format!("pin-binding|{stable}"), message);
            }
        }
        if connector.cavities > 0 && !pins.is_empty() {
            for (stable, message) in pin_trim_problems(
                &stable_connector,
                pins,
                &stable_wires,
                connector.cavities,
            )
            .into_iter()
            .zip(pin_trim_problems(
                connector,
                pins,
                &work.tables.wires,
                connector.cavities,
            )) {
                out.insert(format!("pin-trim|{stable}"), message);
            }
        }
    }
    for (index, wire) in work.tables.wires.iter().enumerate() {
        let wire_key = {
            let id = wire.id.trim();
            if id.is_empty() {
                format!("row-{}", index + 1)
            } else {
                id.to_string()
            }
        };
        let name = if wire.no.trim().is_empty() {
            wire.id.clone()
        } else {
            wire.no.trim().to_string()
        };
        for segment in &wire.segments {
            let target = segment.trim();
            if !target.is_empty()
                && !harness.segments.iter().any(|item| item.id.trim() == target)
            {
                out.insert(
                    format!("wire-segment|{wire_key}|{target}"),
                    format!("{name}：经过的分支段 {target} 不存在"),
                );
            }
        }
    }
    out
}

fn connector_snapshot_json(connector: &Connector) -> Value {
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
    })
}

fn mutate_design(
    project_id: &str,
    op: &ChangeOp,
    current: &WorkState,
) -> Result<(WorkState, String, Value, Value), ServiceError> {
    let mut after = current.clone();
    match op {
        ChangeOp::CreateConnector {
            code,
            name,
            model,
            role,
            cavities,
            device_id,
            remark,
            sheets,
        } => {
            if *cavities == 0 || *cavities > 1000 {
                return Err(ServiceError::invalid("cavities 必须在 1 到 1000 之间"));
            }
            if name.trim().is_empty() {
                return Err(ServiceError::invalid("name 不能为空"));
            }
            check_connector_device(project_id, device_id)?;
            let mut connector = Connector {
                id: String::new(),
                code: code.clone().unwrap_or_default(),
                name: name.clone(),
                device_id: device_id.clone(),
                role: role.clone(),
                model: model.clone(),
                cavities: *cavities,
                mate: String::new(),
                pin_map: String::new(),
                sheets: sheets.clone(),
                remark: remark.clone(),
                view_side: String::new(),
                pin_start: String::new(),
                latch: String::new(),
            };
            if !connector.code.trim().is_empty() {
                connector.code = connector.code.trim().to_string();
                check_connector_code(&after.harness.connectors, None, &connector.code)?;
            }
            check_connector_sheets(&connector)?;
            let created = after.harness.add_connector(connector);
            after.harness.sync_connector_nodes();
            let mut set = PinSet {
                connector: created.id.clone(),
                configs: BTreeMap::new(),
            };
            set.ensure_pins(PinSet::DEFAULT_CONFIG, created.cavities);
            let pin_count = set.pins(PinSet::DEFAULT_CONFIG).len();
            after.tables.pins.insert(created.id.clone(), set);
            let summary = format!(
                "新增接插件 {}（{} 孔）",
                connector_label(&created),
                created.cavities
            );
            let snapshot = connector_snapshot_json(&created);
            let diff = json!({
                "addedConnector": snapshot,
                "initializedPins": {
                    "connectorId": created.id,
                    "count": pin_count,
                    "config": PinSet::DEFAULT_CONFIG,
                },
            });
            let mut result = snapshot;
            if let Value::Object(map) = &mut result {
                map.insert("harnessId".into(), json!(after.harness.id));
                map.insert("pinCount".into(), json!(pin_count));
            }
            Ok((after, summary, diff, result))
        }
        ChangeOp::UpdateConnector {
            connector_id,
            code,
            name,
            model,
            role,
            cavities,
            device_id,
            remark,
            sheets,
        } => {
            let index = after
                .harness
                .connectors
                .iter()
                .position(|item| item.id == *connector_id)
                .ok_or_else(|| {
                    ServiceError::not_found(format!(
                        "线束 {} 里没有接插件 {connector_id}；先用 list_connectors 确认 id",
                        after.harness.id
                    ))
                })?;
            let before_connector = after.harness.connectors[index].clone();
            {
                let connector = &mut after.harness.connectors[index];
                if let Some(value) = code {
                    let Some(text) = value else {
                        return Err(ServiceError::invalid("code 不能为空"));
                    };
                    if text.trim().is_empty() {
                        return Err(ServiceError::invalid("code 不能为空"));
                    }
                    connector.code = text.trim().to_string();
                }
                if let Some(value) = name {
                    connector.name = value.clone().unwrap_or_default();
                }
                if let Some(value) = model {
                    connector.model = value.clone().unwrap_or_default();
                }
                if let Some(value) = role {
                    connector.role = value.clone().unwrap_or_default();
                }
                if let Some(value) = device_id {
                    connector.device_id = value.clone().unwrap_or_default();
                }
                if let Some(value) = remark {
                    connector.remark = value.clone().unwrap_or_default();
                }
                if let Some(value) = sheets {
                    connector.sheets = value.clone();
                }
                if let Some(value) = cavities {
                    connector.cavities = *value;
                }
            }
            let after_connector = after.harness.connectors[index].clone();
            if after_connector.cavities == 0 || after_connector.cavities > 1000 {
                return Err(ServiceError::invalid("cavities 必须在 1 到 1000 之间"));
            }
            if code.is_some() {
                check_connector_code(
                    &after.harness.connectors,
                    Some(&after_connector.id),
                    &after_connector.code,
                )?;
            }
            check_connector_device(project_id, &after_connector.device_id)?;
            check_connector_sheets(&after_connector)?;
            let mut pins_updated: Option<Value> = None;
            if after_connector.cavities != before_connector.cavities {
                let mut set = after
                    .tables
                    .pins
                    .get(&after_connector.id)
                    .cloned()
                    .unwrap_or(PinSet {
                        connector: after_connector.id.clone(),
                        configs: BTreeMap::new(),
                    });
                let config = set.active_config();
                let current_pins = set.pins(&config).to_vec();
                if !current_pins.is_empty()
                    && current_pins.len() as u32 > after_connector.cavities
                {
                    let problems = pin_trim_problems(
                        &after_connector,
                        &current_pins,
                        &after.tables.wires,
                        after_connector.cavities,
                    );
                    if !problems.is_empty() {
                        return Err(ServiceError::validation(format!(
                            "接插件 {} 孔数从 {} 改成 {}，但多余孔位还在使用：{}",
                            connector_label(&after_connector),
                            before_connector.cavities,
                            after_connector.cavities,
                            problems.join("；")
                        )));
                    }
                }
                let old_cavities = before_connector.cavities;
                set.ensure_pins(&config, after_connector.cavities);
                let pin_count = set.pins(&config).len();
                after.tables.pins.insert(after_connector.id.clone(), set);
                pins_updated = Some(json!({
                    "connectorId": after_connector.id,
                    "fromCavities": old_cavities,
                    "toCavities": after_connector.cavities,
                    "pinCount": pin_count,
                }));
            }
            let mut changed: Vec<&str> = Vec::new();
            if before_connector.code != after_connector.code {
                changed.push("code");
            }
            if before_connector.name != after_connector.name {
                changed.push("name");
            }
            if before_connector.model != after_connector.model {
                changed.push("model");
            }
            if before_connector.role != after_connector.role {
                changed.push("role");
            }
            if before_connector.cavities != after_connector.cavities {
                changed.push("cavities");
            }
            if before_connector.device_id != after_connector.device_id {
                changed.push("deviceId");
            }
            if before_connector.remark != after_connector.remark {
                changed.push("remark");
            }
            if before_connector.sheets != after_connector.sheets {
                changed.push("sheets");
            }
            let summary = if changed.is_empty() {
                format!("修改接插件 {}（无字段变化）", connector_label(&after_connector))
            } else {
                format!(
                    "修改接插件 {} 的 {}",
                    connector_label(&after_connector),
                    changed.join(" / ")
                )
            };
            let diff = json!({
                "connectorId": after_connector.id,
                "before": connector_snapshot_json(&before_connector),
                "after": connector_snapshot_json(&after_connector),
                "changedFields": changed,
                "pinsUpdated": pins_updated,
            });
            let pins_slice = after
                .tables
                .pins
                .get(&after_connector.id)
                .map(|set| {
                    let config = set.active_config();
                    set.pins(&config).to_vec()
                })
                .unwrap_or_default();
            let mut result =
                harness_tools::connector_json(&after_connector, &pins_slice);
            if let Value::Object(map) = &mut result {
                map.insert("harnessId".into(), json!(after.harness.id));
            }
            Ok((after, summary, diff, result))
        }
        ChangeOp::AddPin {
            connector_id,
            pin_no,
            patch,
        } => {
            let connector = after
                .harness
                .connectors
                .iter()
                .find(|item| item.id == *connector_id)
                .cloned()
                .ok_or_else(|| {
                    ServiceError::not_found(format!(
                        "线束 {} 里没有接插件 {connector_id}；先用 list_connectors 确认 id",
                        after.harness.id
                    ))
                })?;
            let number: u32 = pin_no.trim().parse().map_err(|_| {
                ServiceError::validation(format!(
                    "孔号必须是从 1 开始的数字，收到「{pin_no}」"
                ))
            })?;
            if number == 0 || number > connector.cavities {
                return Err(ServiceError::validation(format!(
                    "孔号 {pin_no} 超出接插件 {} 的孔数 {}；先 plan_update_connector 调整 cavities",
                    connector_label(&connector),
                    connector.cavities
                )));
            }
            let canonical = number.to_string();
            if pin_no.trim() != canonical {
                return Err(ServiceError::invalid(format!(
                    "pin 请写成标准孔号 {canonical}"
                )));
            }
            let set = after
                .tables
                .pins
                .entry(connector.id.clone())
                .or_insert_with(|| PinSet {
                    connector: connector.id.clone(),
                    configs: BTreeMap::new(),
                });
            let config = set.active_config();
            let initialized = set.pins(&config).is_empty();
            if initialized {
                set.ensure_pins(&config, connector.cavities);
            } else if set.pins(&config).iter().any(|pin| pin.no == canonical) {
                return Err(ServiceError::validation(format!(
                    "接插件 {} 已经有 {} 号孔；修改请用 plan_update_pin",
                    connector_label(&connector),
                    canonical
                )));
            }
            let table = set.configs.get_mut(&config).ok_or_else(|| {
                ServiceError::internal(format!(
                    "接插件 {} 的孔位表缺少配置 {config}",
                    connector.id
                ))
            })?;
            let pin = table
                .iter_mut()
                .find(|pin| pin.no == canonical)
                .ok_or_else(|| {
                    ServiceError::internal(format!(
                        "接插件 {} 的孔位表里没有 {} 号孔",
                        connector.id, canonical
                    ))
                })?;
            let changed = apply_pin_patch(pin, patch);
            let snapshot = harness_tools::pin_json(&connector, pin);
            let summary = if initialized {
                format!(
                    "初始化接插件 {} 的孔位表（{} 孔），并新增 {} 号孔",
                    connector_label(&connector),
                    connector.cavities,
                    canonical
                )
            } else {
                format!(
                    "新增接插件 {} 的 {} 号孔",
                    connector_label(&connector),
                    canonical
                )
            };
            let diff = json!({
                "connectorId": connector.id,
                "pin": canonical,
                "initializedTable": initialized,
                "changedFields": changed,
                "addedPin": snapshot,
            });
            let result = json!({
                "harnessId": after.harness.id,
                "pin": snapshot,
            });
            Ok((after, summary, diff, result))
        }
        ChangeOp::UpdatePin {
            connector_id,
            pin_no,
            patch,
        } => {
            let connector = after
                .harness
                .connectors
                .iter()
                .find(|item| item.id == *connector_id)
                .cloned()
                .ok_or_else(|| {
                    ServiceError::not_found(format!(
                        "线束 {} 里没有接插件 {connector_id}；先用 list_connectors 确认 id",
                        after.harness.id
                    ))
                })?;
            let set = after.tables.pins.get_mut(&connector.id).ok_or_else(|| {
                ServiceError::not_found(format!(
                    "接插件 {} 还没有孔位表；先用 list_pins 查，或 plan_add_pin 初始化",
                    connector_label(&connector)
                ))
            })?;
            let config = set.active_config();
            let table = set.configs.get_mut(&config).ok_or_else(|| {
                ServiceError::not_found(format!(
                    "接插件 {} 还没有孔位表（配置 {config} 为空）",
                    connector_label(&connector)
                ))
            })?;
            let pin = table
                .iter_mut()
                .find(|pin| pin.no == pin_no.trim())
                .ok_or_else(|| {
                    ServiceError::not_found(format!(
                        "接插件 {} 里没有 {} 号孔；先用 list_pins 确认孔号",
                        connector_label(&connector),
                        pin_no
                    ))
                })?;
            let before_pin = pin.clone();
            let changed = apply_pin_patch(pin, patch);
            let after_pin = pin.clone();
            let summary = format!(
                "修改接插件 {} 的 {} 号孔：{}",
                connector_label(&connector),
                after_pin.no,
                if changed.is_empty() {
                    "无字段变化".to_string()
                } else {
                    changed.join(" / ")
                }
            );
            let diff = json!({
                "connectorId": connector.id,
                "pin": after_pin.no,
                "before": harness_tools::pin_json(&connector, &before_pin),
                "after": harness_tools::pin_json(&connector, &after_pin),
                "changedFields": changed,
            });
            let snapshot = harness_tools::pin_json(&connector, &after_pin);
            let result = json!({
                "harnessId": after.harness.id,
                "pin": snapshot,
            });
            Ok((after, summary, diff, result))
        }
        ChangeOp::CreateWire {
            wire_no,
            from_connector,
            from_pin,
            from_node,
            to_connector,
            to_pin,
            to_node,
            wire,
            color,
            color2,
            length_mm,
            length_src,
            group,
            segments,
            remark,
        } => {
            if length_mm.is_some() && !valid_length_src(length_src) {
                return Err(ServiceError::validation(format!(
                    "填了 lengthMm 就必须把 lengthSource 填成 实测 / 计算 / 估算，收到「{length_src}」"
                )));
            }
            if length_mm.is_none() && !length_src.trim().is_empty() {
                return Err(ServiceError::invalid(
                    "填了 lengthSource 就必须同时填 lengthMm",
                ));
            }
            let no = wire_no
                .clone()
                .filter(|text| !text.trim().is_empty())
                .unwrap_or_else(|| carre_core::harness::wire_no(&after.tables.wires));
            let id = carre_core::harness::next_id(
                after.tables.wires.iter().map(|item| item.id.as_str()),
                "w-",
            );
            let created = Wire {
                id,
                no,
                from_connector: from_connector.clone(),
                from_pin: from_pin.clone(),
                from_node: from_node.clone(),
                to_connector: to_connector.clone(),
                to_pin: to_pin.clone(),
                to_node: to_node.clone(),
                wire: *wire,
                color: color.clone(),
                color2: color2.clone(),
                length_mm: *length_mm,
                length_src: length_src.clone(),
                group: group.clone(),
                segments: segments.clone(),
                remark: remark.clone(),
            };
            let snapshot = harness_tools::wire_json(&created);
            after.tables.wires.push(created.clone());
            let summary = format!(
                "新增导线 {}（{} → {}）",
                created.no,
                wire_endpoint_label(from_connector, from_pin, from_node),
                wire_endpoint_label(to_connector, to_pin, to_node)
            );
            let diff = json!({
                "addedWire": snapshot,
            });
            let mut result = snapshot;
            if let Value::Object(map) = &mut result {
                map.insert("harnessId".into(), json!(after.harness.id));
                map.insert("wireNo".into(), json!(created.no));
            }
            Ok((after, summary, diff, result))
        }
        ChangeOp::UpdateWire { wire_id, patch } => {
            let index = after
                .tables
                .wires
                .iter()
                .position(|item| item.id == *wire_id)
                .ok_or_else(|| {
                    ServiceError::not_found(format!(
                        "线束 {} 里没有导线 {wire_id}；先用 list_wires 确认 id",
                        after.harness.id
                    ))
                })?;
            let before_wire = after.tables.wires[index].clone();
            let changed = apply_wire_patch(&mut after.tables.wires[index], patch);
            let after_wire = after.tables.wires[index].clone();
            if patch.length_mm.is_none()
                && after_wire.length_mm.is_none()
                && matches!(&patch.length_src, Some(Some(text)) if !text.is_empty())
            {
                return Err(ServiceError::invalid(
                    "这根导线当前没有长度，不能单独设置 lengthSource；请同时传 lengthMm",
                ));
            }
            if after_wire.length_mm.is_some() && !valid_length_src(&after_wire.length_src) {
                return Err(ServiceError::validation(format!(
                    "填了 lengthMm 就必须把 lengthSource 填成 实测 / 计算 / 估算，当前是「{}」",
                    after_wire.length_src
                )));
            }
            let summary = format!(
                "修改导线 {}：{}",
                after_wire.no,
                if changed.is_empty() {
                    "无字段变化".to_string()
                } else {
                    changed.join(" / ")
                }
            );
            let diff = json!({
                "wireId": after_wire.id,
                "wireNo": after_wire.no,
                "before": harness_tools::wire_json(&before_wire),
                "after": harness_tools::wire_json(&after_wire),
                "changedFields": changed,
            });
            let snapshot = harness_tools::wire_json(&after_wire);
            let mut result = snapshot;
            if let Value::Object(map) = &mut result {
                map.insert("harnessId".into(), json!(after.harness.id));
                map.insert("wireNo".into(), json!(after_wire.no));
            }
            Ok((after, summary, diff, result))
        }
        _ => Err(ServiceError::internal("非设计类操作不能走设计变更路径")),
    }
}

fn mutate_work(
    project_id: &str,
    op: &ChangeOp,
    current: &WorkState,
) -> Result<(WorkState, String, Value, Value), ServiceError> {
    if op.is_design() {
        return mutate_design(project_id, op, current);
    }
    let (harness, summary, diff, result) = mutate_existing(op, &current.harness)?;
    Ok((
        WorkState {
            harness,
            tables: current.tables.clone(),
        },
        summary,
        diff,
        result,
    ))
}

fn persist_work(
    project_id: &str,
    before: &WorkState,
    after: &WorkState,
) -> Result<(), ServiceError> {
    if before.harness != after.harness {
        carre_core::harness::save(project_id, &after.harness)
            .map_err(|e| ServiceError::internal(format!("保存线束失败：{e}")))?;
    }
    for (connector_id, set) in &after.tables.pins {
        if before.tables.pins.get(connector_id) != Some(set) {
            after.harness.save_pins(set).map_err(|e| {
                ServiceError::internal(format!("保存接插件 {connector_id} 的孔位失败：{e}"))
            })?;
        }
    }
    if before.tables.wires != after.tables.wires {
        after
            .harness
            .save_wires(&after.tables.wires)
            .map_err(|e| ServiceError::internal(format!("保存导线失败：{e}")))?;
    }
    Ok(())
}

fn validate_after(
    project_id: &str,
    op: &ChangeOp,
    before: &WorkState,
    after: &WorkState,
) -> Result<(), ServiceError> {
    if before.same_data(after) {
        return Err(ServiceError::invalid("没有产生任何实际修改"));
    }
    if matches!(op, ChangeOp::AddTreeNode { .. } | ChangeOp::UpdateTreeSegment { .. }) {
        let before_problems = tree_problem_set(&before.harness);
        let mut new_problems: Vec<String> = tree_problem_set(&after.harness)
            .into_iter()
            .filter(|problem| !before_problems.contains(problem))
            .collect();
        if !new_problems.is_empty() {
            new_problems.sort();
            return Err(ServiceError::validation(new_problems.join("；")));
        }
    }
    if op.is_design() {
        let before_problems = design_problem_map(project_id, before);
        let new_problems: BTreeSet<String> = design_problem_map(project_id, after)
            .into_iter()
            .filter(|(key, _)| !before_problems.contains_key(key))
            .map(|(_, message)| message)
            .collect();
        if !new_problems.is_empty() {
            return Err(ServiceError::validation(
                new_problems.into_iter().collect::<Vec<_>>().join("；"),
            ));
        }
    }
    Ok(())
}

fn prepare_existing(
    project_id: &str,
    harness: &Harness,
    op: &ChangeOp,
) -> Result<Prepared, ServiceError> {
    let before = WorkState::from_harness(harness.clone());
    let before_checks =
        harness_tools::checks_for_tables(project_id, &before.harness, &before.tables);
    let (after, summary, diff, result) = mutate_work(project_id, op, &before)?;
    validate_after(project_id, op, &before, &after)?;
    let after_checks =
        harness_tools::checks_for_tables(project_id, &after.harness, &after.tables);
    let impact = impact_json(Some(&before_checks), &after_checks, 0);
    let new_warnings = impact.get("newIssues").cloned().unwrap_or_else(|| json!([]));
    let validation = json!({
        "errors": [],
        "warnings": new_warnings,
    });
    Ok(Prepared {
        before_fp: before.fingerprint(),
        after_fp: after.fingerprint(),
        summary,
        diff,
        result,
        validation,
        impact,
    })
}

pub(crate) fn make_data_plan(
    state: &mut WriteState,
    tool: &str,
    project_id: &str,
    op: DataOp,
    prepared: Prepared,
    note: String,
) -> Value {
    make_plan(state, tool, project_id, None, ChangeOp::Data(op), prepared, note)
}

fn make_plan(
    state: &mut WriteState,
    tool: &str,
    project_id: &str,
    harness_id: Option<String>,
    op: ChangeOp,
    prepared: Prepared,
    note: String,
) -> Value {
    let now = now_ms();
    let expires_ms = now + PLAN_TTL_MS;
    let plan = PendingPlan {
        id: next_id("p"),
        tool: tool.to_string(),
        project_id: project_id.to_string(),
        harness_id,
        op,
        before_fingerprint: prepared.before_fp,
        after_fingerprint: Some(prepared.after_fp),
        expires_at_ms: expires_ms,
        expires_at: expires_text(expires_ms),
        summary: prepared.summary,
        diff: prepared.diff,
        result: prepared.result,
        validation: prepared.validation,
        impact: prepared.impact,
        note,
    };
    let out = plan_json(&plan);
    state.plans.retain(|_, item| item.expires_at_ms > now);
    state.plans.insert(plan.id.clone(), plan);
    out
}

fn plan_json(plan: &PendingPlan) -> Value {
    json!({
        "status": "planned",
        "planId": plan.id,
        "tool": plan.tool,
        "projectId": plan.project_id,
        "harnessId": plan.harness_id,
        "summary": plan.summary,
        "expiresAt": plan.expires_at,
        "ttlSeconds": PLAN_TTL_MS / 1000,
        "diff": plan.diff,
        "result": plan.result,
        "validation": plan.validation,
        "impact": plan.impact,
        "note": plan.note,
        "nextStep": "确认无阻塞后调用 apply_change_plan(planId) 提交；计划过期或数据变化需要重新 plan",
    })
}

pub(crate) fn plan_note(args: &Value) -> String {
    args.get("note")
        .and_then(Value::as_str)
        .map(|s| s.trim().chars().take(500).collect())
        .unwrap_or_default()
}

// ───────────────────────────── plan_* 工具 ─────────────────────────────

fn plan_create_harness(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let name = check_text(&require_str(args, "name")?, "name")?;
    if name.is_empty() {
        return Err(ServiceError::invalid("name 不能为空"));
    }
    let remark = field_text(args, "remark")?
        .flatten()
        .unwrap_or_default();
    let heads = load_index(&project_id);
    let code = match field_text(args, "code")? {
        Some(Some(value)) if !value.is_empty() => value,
        Some(_) => return Err(ServiceError::invalid("code 不能为空；要自动生成请不传 code")),
        None => auto_harness_code(&heads)?,
    };
    if heads
        .iter()
        .any(|head| head.code.trim().eq_ignore_ascii_case(code.trim()))
    {
        return Err(ServiceError::validation(format!(
            "线束号 {code} 已存在，请换一个编号"
        )));
    }
    let mut preview = Harness::new("h-preview", &code);
    preview.name = name.clone();
    preview.remark = remark.clone();
    let after_checks = harness_tools::checks_for(&project_id, &preview);
    let impact = impact_json(None, &after_checks, 0);
    let validation = json!({
        "errors": [],
        "warnings": impact.get("newIssues").cloned().unwrap_or_else(|| json!([])),
    });
    let op = ChangeOp::CreateHarness {
        code: code.clone(),
        name: name.clone(),
        remark: remark.clone(),
    };
    let prepared = Prepared {
        before_fp: project_signature(&project_id),
        after_fp: String::new(),
        summary: format!("新建线束 {code}（{name}）"),
        diff: json!({ "created": { "code": code, "name": name, "remark": remark } }),
        result: json!({ "code": code, "name": name, "remark": remark }),
        validation,
        impact,
    };
    Ok(make_plan(
        state,
        "plan_create_harness",
        &project_id,
        None,
        op,
        prepared,
        plan_note(args),
    ))
}

fn auto_harness_code(heads: &[HarnessHead]) -> Result<String, ServiceError> {
    for number in 1..=9999u32 {
        let candidate = format!("HX-{number:04}");
        if !heads
            .iter()
            .any(|head| head.code.trim().eq_ignore_ascii_case(&candidate))
        {
            return Ok(candidate);
        }
    }
    Err(ServiceError::validation("自动生成线束号失败：已有 9999 条同格式线束"))
}

fn plan_update_harness(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let harness_id = require_str(args, "harnessId")?;
    let harness = load_harness(&project_id, &harness_id)?;
    let code_raw = field_text(args, "code")?;
    let name_raw = field_text(args, "name")?;
    let remark_raw = field_text(args, "remark")?;
    if code_raw.is_none() && name_raw.is_none() && remark_raw.is_none() {
        return Err(ServiceError::invalid("至少要传 code / name / remark 之一"));
    }
    let code = match code_raw {
        Some(Some(value)) if !value.is_empty() => {
            if load_index(&project_id).iter().any(|head| {
                head.id != harness.id && head.code.trim().eq_ignore_ascii_case(value.trim())
            }) {
                return Err(ServiceError::validation(format!(
                    "线束号 {value} 已被其他线束使用"
                )));
            }
            Some(value)
        }
        Some(_) => return Err(ServiceError::invalid("code 不能为空")),
        None => None,
    };
    let name = match name_raw {
        Some(Some(value)) if !value.is_empty() => Some(value),
        Some(_) => return Err(ServiceError::invalid("name 不能为空")),
        None => None,
    };
    let remark = remark_raw.map(|value| value.unwrap_or_default());
    let op = ChangeOp::UpdateHarness {
        code,
        name,
        remark,
    };
    let prepared = prepare_existing(&project_id, &harness, &op)?;
    Ok(make_plan(
        state,
        "plan_update_harness",
        &project_id,
        Some(harness.id.clone()),
        op,
        prepared,
        plan_note(args),
    ))
}

fn plan_add_tree_node(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let harness_id = require_str(args, "harnessId")?;
    let harness = load_harness(&project_id, &harness_id)?;
    let parent_node_id = require_str(args, "parentNodeId")?;
    let kind_raw = require_str(args, "kind")?;
    let kind = node_kind_label(&kind_raw)?.to_string();
    let name = field_text(args, "name")?.flatten().unwrap_or_default();
    let remark = field_text(args, "remark")?.flatten().unwrap_or_default();
    let wrap = field_text(args, "wrap")?.flatten().unwrap_or_default();
    let length_mm = field_u32(args, "lengthMm", false)?.flatten();
    let length_src = field_text(args, "lengthSrc")?.flatten().unwrap_or_default();
    match (length_mm, length_src.is_empty()) {
        (Some(_), true) => {
            return Err(ServiceError::invalid(
                "填了 lengthMm 就必须同时填 lengthSrc（实测 / 计算 / 估算）",
            ))
        }
        (None, false) => {
            return Err(ServiceError::invalid("填了 lengthSrc 就必须同时填 lengthMm"))
        }
        (Some(_), false) if !valid_length_src(&length_src) => {
            return Err(ServiceError::invalid(format!(
                "lengthSrc 只能是 实测 / 计算 / 估算，收到「{length_src}」"
            )))
        }
        _ => {}
    }
    let dir = check_dir(&field_text(args, "dir")?.flatten().unwrap_or_default())?;
    let op = ChangeOp::AddTreeNode {
        parent_node_id,
        kind,
        name,
        remark,
        length_mm,
        length_src,
        dir,
        wrap,
    };
    let prepared = prepare_existing(&project_id, &harness, &op)?;
    Ok(make_plan(
        state,
        "plan_add_tree_node",
        &project_id,
        Some(harness.id.clone()),
        op,
        prepared,
        plan_note(args),
    ))
}

fn plan_update_tree_node(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let harness_id = require_str(args, "harnessId")?;
    let harness = load_harness(&project_id, &harness_id)?;
    let node_id = require_str(args, "nodeId")?;
    let name_raw = field_text(args, "name")?;
    let remark_raw = field_text(args, "remark")?;
    if name_raw.is_none() && remark_raw.is_none() {
        return Err(ServiceError::invalid("至少要传 name / remark 之一"));
    }
    let op = ChangeOp::UpdateTreeNode {
        node_id,
        name: name_raw.map(|value| value.unwrap_or_default()),
        remark: remark_raw.map(|value| value.unwrap_or_default()),
    };
    let prepared = prepare_existing(&project_id, &harness, &op)?;
    Ok(make_plan(
        state,
        "plan_update_tree_node",
        &project_id,
        Some(harness.id.clone()),
        op,
        prepared,
        plan_note(args),
    ))
}

fn plan_update_tree_segment(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let harness_id = require_str(args, "harnessId")?;
    let harness = load_harness(&project_id, &harness_id)?;
    let segment_id = require_str(args, "segmentId")?;
    let length_mm = field_u32(args, "lengthMm", true)?;
    let length_src = field_text(args, "lengthSrc")?.map(|value| value.filter(|v| !v.is_empty()));
    if let Some(Some(src)) = &length_src {
        if !valid_length_src(src) {
            return Err(ServiceError::invalid(format!(
                "lengthSrc 只能是 实测 / 计算 / 估算，收到「{src}」"
            )));
        }
    }
    let dir = match field_text(args, "dir")? {
        Some(value) => Some(check_dir(&value.unwrap_or_default())?),
        None => None,
    };
    let wrap = field_text(args, "wrap")?.map(|value| value.unwrap_or_default());
    if length_mm.is_none() && length_src.is_none() && dir.is_none() && wrap.is_none() {
        return Err(ServiceError::invalid(
            "至少要传 lengthMm / lengthSrc / dir / wrap 之一",
        ));
    }
    let op = ChangeOp::UpdateTreeSegment {
        segment_id,
        length_mm,
        length_src,
        dir,
        wrap,
    };
    let prepared = prepare_existing(&project_id, &harness, &op)?;
    Ok(make_plan(
        state,
        "plan_update_tree_segment",
        &project_id,
        Some(harness.id.clone()),
        op,
        prepared,
        plan_note(args),
    ))
}

fn project_harness_work(args: &Value) -> Result<(String, WorkState), ServiceError> {
    let project_id = require_str(args, "projectId")?;
    require_project(&project_id)?;
    let harness_id = require_str(args, "harnessId")?;
    let work = load_work(&project_id, &harness_id)?;
    Ok((project_id, work))
}

fn plan_create_connector(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let (project_id, work) = project_harness_work(args)?;
    let name = check_text(&require_str(args, "name")?, "name")?;
    let cavities = field_u32(args, "cavities", false)?
        .flatten()
        .ok_or_else(|| ServiceError::invalid("缺少必填参数 cavities"))?;
    if cavities == 0 || cavities > 1000 {
        return Err(ServiceError::invalid("cavities 必须在 1 到 1000 之间"));
    }
    let code = match field_text(args, "code")? {
        None => None,
        Some(Some(value)) if !value.is_empty() => Some(value),
        Some(_) => {
            return Err(ServiceError::invalid(
                "code 不能为空；要自动生成请不传 code",
            ))
        }
    };
    let model = field_text(args, "model")?.flatten().unwrap_or_default();
    let role = parse_connector_role(&field_text(args, "role")?.flatten().unwrap_or_default())?;
    let device_id = field_text(args, "deviceId")?.flatten().unwrap_or_default();
    let remark = field_text(args, "remark")?.flatten().unwrap_or_default();
    let sheets = field_string_list(args, "sheets")?.unwrap_or_default();
    let op = ChangeOp::CreateConnector {
        code,
        name,
        model,
        role,
        cavities,
        device_id,
        remark,
        sheets,
    };
    let prepared = prepare_existing(&project_id, &work.harness, &op)?;
    Ok(make_plan(
        state,
        "plan_create_connector",
        &project_id,
        Some(work.harness.id.clone()),
        op,
        prepared,
        plan_note(args),
    ))
}

fn plan_update_connector(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let (project_id, work) = project_harness_work(args)?;
    let connector_id = require_str(args, "connectorId")?;
    let code = match field_text(args, "code")? {
        None => None,
        Some(Some(value)) if !value.is_empty() => Some(Some(value)),
        Some(_) => return Err(ServiceError::invalid("code 不能为空")),
    };
    let name = field_text(args, "name")?;
    let model = field_text(args, "model")?;
    let role = match field_text(args, "role")? {
        None => None,
        Some(value) => Some(Some(parse_connector_role(&value.unwrap_or_default())?)),
    };
    let cavities = field_u32(args, "cavities", false)?.flatten();
    if let Some(value) = cavities {
        if value == 0 || value > 1000 {
            return Err(ServiceError::invalid("cavities 必须在 1 到 1000 之间"));
        }
    }
    let device_id = field_text(args, "deviceId")?;
    let remark = field_text(args, "remark")?;
    let sheets = field_string_list(args, "sheets")?;
    if code.is_none()
        && name.is_none()
        && model.is_none()
        && role.is_none()
        && cavities.is_none()
        && device_id.is_none()
        && remark.is_none()
        && sheets.is_none()
    {
        return Err(ServiceError::invalid(
            "至少要传 code / name / model / role / cavities / deviceId / remark / sheets 之一",
        ));
    }
    let op = ChangeOp::UpdateConnector {
        connector_id,
        code,
        name,
        model,
        role,
        cavities,
        device_id,
        remark,
        sheets,
    };
    let prepared = prepare_existing(&project_id, &work.harness, &op)?;
    Ok(make_plan(
        state,
        "plan_update_connector",
        &project_id,
        Some(work.harness.id.clone()),
        op,
        prepared,
        plan_note(args),
    ))
}

fn plan_add_pin(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let (project_id, work) = project_harness_work(args)?;
    let connector_id = require_str(args, "connectorId")?;
    let pin_no = require_str(args, "pin")?;
    let patch = parse_pin_patch(args)?;
    if patch.is_empty() {
        return Err(ServiceError::invalid(
            "至少要传 state / signal / code / desc / kind / dir / currentMa / wireMm2 / terminalSeries / fuse / fuseTerminal / ground / deviceId / devicePort / remark 之一",
        ));
    }
    let op = ChangeOp::AddPin {
        connector_id,
        pin_no,
        patch,
    };
    let prepared = prepare_existing(&project_id, &work.harness, &op)?;
    Ok(make_plan(
        state,
        "plan_add_pin",
        &project_id,
        Some(work.harness.id.clone()),
        op,
        prepared,
        plan_note(args),
    ))
}

fn plan_update_pin(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let (project_id, work) = project_harness_work(args)?;
    let connector_id = require_str(args, "connectorId")?;
    let pin_no = require_str(args, "pin")?;
    let patch = parse_pin_patch(args)?;
    if patch.is_empty() {
        return Err(ServiceError::invalid(
            "至少要传 state / signal / code / desc / kind / dir / currentMa / wireMm2 / terminalSeries / fuse / fuseTerminal / ground / deviceId / devicePort / remark 之一",
        ));
    }
    let op = ChangeOp::UpdatePin {
        connector_id,
        pin_no,
        patch,
    };
    let prepared = prepare_existing(&project_id, &work.harness, &op)?;
    Ok(make_plan(
        state,
        "plan_update_pin",
        &project_id,
        Some(work.harness.id.clone()),
        op,
        prepared,
        plan_note(args),
    ))
}

fn plan_create_wire(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let (project_id, work) = project_harness_work(args)?;
    let wire_no = field_text(args, "wireNo")?
        .flatten()
        .filter(|text| !text.is_empty());
    let from_connector = field_text(args, "fromConnectorId")?
        .flatten()
        .unwrap_or_default();
    let from_pin = field_text(args, "fromPin")?.flatten().unwrap_or_default();
    let from_node = field_text(args, "fromNode")?.flatten().unwrap_or_default();
    let to_connector = field_text(args, "toConnectorId")?
        .flatten()
        .unwrap_or_default();
    let to_pin = field_text(args, "toPin")?.flatten().unwrap_or_default();
    let to_node = field_text(args, "toNode")?.flatten().unwrap_or_default();
    let wire = field_mm2(args, "wireMm2")?.flatten();
    let color = field_text(args, "color")?.flatten().unwrap_or_default();
    let color2 = field_text(args, "color2")?.flatten().unwrap_or_default();
    let length_mm = field_u32(args, "lengthMm", true)?.flatten();
    let length_src = field_text(args, "lengthSource")?
        .flatten()
        .unwrap_or_default();
    if length_mm.is_some() && !valid_length_src(&length_src) {
        return Err(ServiceError::invalid(format!(
            "填了 lengthMm 就必须同时填 lengthSource（实测 / 计算 / 估算），收到「{length_src}」"
        )));
    }
    if length_mm.is_none() && !length_src.trim().is_empty() {
        return Err(ServiceError::invalid(
            "填了 lengthSource 就必须同时填 lengthMm",
        ));
    }
    let group = field_text(args, "group")?.flatten().unwrap_or_default();
    let segments = field_string_list(args, "segments")?.unwrap_or_default();
    let remark = field_text(args, "remark")?.flatten().unwrap_or_default();
    let op = ChangeOp::CreateWire {
        wire_no,
        from_connector,
        from_pin,
        from_node,
        to_connector,
        to_pin,
        to_node,
        wire,
        color,
        color2,
        length_mm,
        length_src,
        group,
        segments,
        remark,
    };
    let prepared = prepare_existing(&project_id, &work.harness, &op)?;
    Ok(make_plan(
        state,
        "plan_create_wire",
        &project_id,
        Some(work.harness.id.clone()),
        op,
        prepared,
        plan_note(args),
    ))
}

fn plan_update_wire(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let (project_id, work) = project_harness_work(args)?;
    let wire_id = require_str(args, "wireId")?;
    let patch = parse_wire_patch(args)?;
    if patch.is_empty() {
        return Err(ServiceError::invalid(
            "至少要传 wireNo / fromConnectorId / fromPin / fromNode / toConnectorId / toPin / toNode / wireMm2 / color / color2 / lengthMm / lengthSource / group / segments / remark 之一",
        ));
    }
    let op = ChangeOp::UpdateWire { wire_id, patch };
    let prepared = prepare_existing(&project_id, &work.harness, &op)?;
    Ok(make_plan(
        state,
        "plan_update_wire",
        &project_id,
        Some(work.harness.id.clone()),
        op,
        prepared,
        plan_note(args),
    ))
}

// ───────────────────────────── 提交 ─────────────────────────────

fn apply_change_plan(args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    let plan_id = require_str(args, "planId")?;
    if let Some(done) = state.applied.get(&plan_id) {
        return Ok(done.clone());
    }
    let plan = state
        .plans
        .get(&plan_id)
        .cloned()
        .ok_or_else(|| {
            ServiceError::not_found(format!(
                "找不到变更计划 {plan_id}（可能已提交、已过期或服务重启）；请重新生成计划"
            ))
        })?;
    if plan.expires_at_ms <= now_ms() {
        state.plans.remove(&plan_id);
        return Err(ServiceError::new(
            "PLAN_EXPIRED",
            format!("变更计划 {plan_id} 已过期，请重新调用 {} 生成计划", plan.tool),
        ));
    }
    let result = commit_plan(&plan)?;
    if let Some(change_set_id) = result.get("changeSetId").and_then(Value::as_str) {
        // 通知文件只给宿主刷新用，写失败不能把已经落库的提交变成失败。
        publish_notice(change_set_id, "applied");
    }
    state.plans.remove(&plan_id);
    if state.applied.len() >= 100 {
        state.applied.clear();
    }
    state.applied.insert(plan_id, result.clone());
    Ok(result)
}

fn commit_plan(plan: &PendingPlan) -> Result<Value, ServiceError> {
    match &plan.op {
        ChangeOp::Data(op) => data_write::commit(plan, op),
        ChangeOp::CreateHarness { code, name, remark } => {
            require_project(&plan.project_id)?;
            if project_signature(&plan.project_id) != plan.before_fingerprint {
                return Err(ServiceError::new(
                    "STALE_PLAN",
                    "项目线束列表在预览后发生了变化，请重新生成计划",
                ));
            }
            if load_index(&plan.project_id)
                .iter()
                .any(|head| head.code.trim().eq_ignore_ascii_case(code.trim()))
            {
                return Err(ServiceError::validation(format!(
                    "线束号 {code} 已存在，请重新生成计划"
                )));
            }
            let created = carre_core::harness::create_with_remark(&plan.project_id, code, name, remark)
                .map_err(|e| ServiceError::validation(e))?;
            let created = load_harness(&plan.project_id, &created.id)?;
            let applied_result = json!({ "harnessId": created.id, "code": created.code, "name": created.name, "remark": created.remark });
            let record = ChangeRecord {
                id: next_id("c"),
                at: now_text(),
                tool: plan.tool.clone(),
                note: plan.note.clone(),
                project_id: plan.project_id.clone(),
                harness_id: created.id.clone(),
                summary: plan.summary.clone(),
                before_version: None,
                after_fingerprint: created.content_fingerprint(),
                created: true,
                undone_at: None,
                result: applied_result.clone(),
                diff: plan.diff.clone(),
                scope: String::new(),
                target: Value::Null,
                before: Value::Null,
                after: Value::Null,
            };
            append_change(record.clone())?;
            Ok(json!({
                "status": "applied",
                "planId": plan.id,
                "changeSetId": record.id,
                "summary": plan.summary,
                "result": applied_result,
                "diff": plan.diff,
                "undo": { "available": true, "changeSetId": record.id },
            }))
        }
        _ => {
            let harness_id = plan
                .harness_id
                .as_deref()
                .ok_or_else(|| ServiceError::internal("计划缺少 harnessId"))?;
            let current_harness = load_harness(&plan.project_id, harness_id)?;
            if current_harness.content_fingerprint() != plan.before_fingerprint {
                return Err(ServiceError::new(
                    "STALE_PLAN",
                    format!(
                        "线束 {harness_id} 在预览后已被修改，请重新调用 {} 生成计划",
                        plan.tool
                    ),
                ));
            }
            let before = WorkState::from_harness(current_harness);
            let (after, summary, diff, result) = mutate_work(&plan.project_id, &plan.op, &before)?;
            validate_after(&plan.project_id, &plan.op, &before, &after)?;
            if let Some(expected) = &plan.after_fingerprint {
                if after.fingerprint() != *expected {
                    return Err(ServiceError::new(
                        "STALE_PLAN",
                        "数据在预览后发生变化，请重新生成计划",
                    ));
                }
            }
            let before_version = ensure_before_snapshot(&before.harness)?;
            persist_work(&plan.project_id, &before, &after)?;
            // 以落盘后重新读出的指纹为准，确保撤销时能与磁盘现状严格对上。
            let saved = load_harness(&plan.project_id, harness_id)?;
            let after_fp = saved.content_fingerprint();
            let record = ChangeRecord {
                id: next_id("c"),
                at: now_text(),
                tool: plan.tool.clone(),
                note: plan.note.clone(),
                project_id: plan.project_id.clone(),
                harness_id: after.harness.id.clone(),
                summary: summary.clone(),
                before_version,
                after_fingerprint: after_fp,
                created: false,
                undone_at: None,
                result: result.clone(),
                diff: diff.clone(),
                scope: String::new(),
                target: Value::Null,
                before: Value::Null,
                after: Value::Null,
            };
            append_change(record.clone())?;
            Ok(json!({
                "status": "applied",
                "planId": plan.id,
                "changeSetId": record.id,
                "summary": summary,
                "result": result,
                "diff": diff,
                "undo": { "available": true, "changeSetId": record.id },
            }))
        }
    }
}

fn ensure_before_snapshot(harness: &Harness) -> Result<Option<String>, ServiceError> {
    match harness
        .snapshot_before_change()
        .map_err(|e| ServiceError::internal(format!("保存写入前快照失败：{e}")))?
    {
        Some(stamp) => Ok(Some(stamp)),
        None => Ok(harness
            .harness_history()
            .entries
            .first()
            .map(|entry| entry.stamp.clone())),
    }
}

// ───────────────────────────── 变更集持久化 / 撤销 ─────────────────────────────

fn read_log() -> Result<ChangeLog, ServiceError> {
    let path = settings::changes_path();
    if !path.is_file() {
        return Ok(ChangeLog::default());
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| ServiceError::internal(format!("读取 MCP 变更记录失败：{e}")))?;
    serde_json::from_str(&text)
        .map_err(|e| ServiceError::internal(format!("MCP 变更记录格式损坏：{e}")))
}

fn write_log(log: &ChangeLog) -> Result<(), ServiceError> {
    let path = settings::changes_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| ServiceError::internal(format!("创建 MCP 记录目录失败：{e}")))?;
    }
    let text = serde_json::to_string_pretty(log)
        .map_err(|e| ServiceError::internal(format!("序列化 MCP 变更记录失败：{e}")))?;
    carre_core::catalog::write_atomic(&path, format!("{text}\n").as_bytes())
        .map_err(|e| ServiceError::internal(format!("写入 MCP 变更记录失败：{e}")))
}

pub(crate) fn append_change(record: ChangeRecord) -> Result<(), ServiceError> {
    let mut log = read_log()?;
    log.changes.push(record);
    if log.changes.len() > MAX_CHANGES {
        let overflow = log.changes.len() - MAX_CHANGES;
        log.changes.drain(0..overflow);
    }
    write_log(&log)
}

/// 提交成功后按变更集 id 找回记录并发布刷新通知（含范围 / 项目 / 线束）。
fn publish_notice(change_set_id: &str, action: &str) {
    if let Ok(log) = read_log() {
        if let Some(record) = log.changes.iter().find(|record| record.id == change_set_id) {
            crate::notify::publish(record, action);
        }
    }
}

fn change_json(record: &ChangeRecord) -> Value {
    json!({
        "id": record.id,
        "at": record.at,
        "tool": record.tool,
        "note": record.note,
        "projectId": record.project_id,
        "harnessId": record.harness_id,
        "summary": record.summary,
        "beforeVersion": record.before_version,
        "created": record.created,
        "undoneAt": record.undone_at,
        "result": record.result,
        "diff": record.diff,
        "undoable": record.undone_at.is_none()
            && (record.created || record.before_version.is_some() || !record.scope.is_empty()),
    })
}

fn list_change_sets(args: &Value) -> Result<Value, ServiceError> {
    let log = read_log()?;
    let project_id = opt_str(args, "projectId");
    let harness_id = opt_str(args, "harnessId");
    let rows: Vec<ChangeRecord> = log
        .changes
        .into_iter()
        .rev()
        .filter(|record| project_id.as_deref().is_none_or(|id| record.project_id == id))
        .filter(|record| harness_id.as_deref().is_none_or(|id| record.harness_id == id))
        .collect();
    Ok(paginate(rows, offset(args)?, limit(args)?, |record| change_json(record)))
}

fn undo_change_set(args: &Value) -> Result<Value, ServiceError> {
    let change_set_id = require_str(args, "changeSetId")?;
    let mut log = read_log()?;
    let index = log
        .changes
        .iter()
        .position(|record| record.id == change_set_id)
        .ok_or_else(|| ServiceError::not_found(format!("找不到变更集 {change_set_id}")))?;
    if log.changes[index].undone_at.is_some() {
        return Err(ServiceError::new(
            "ALREADY_UNDONE",
            format!("变更集 {change_set_id} 已经撤销过了"),
        ));
    }
    let record = log.changes[index].clone();
    if !record.scope.is_empty() {
        data_write::undo(&record)?;
    } else if record.created {
        let harness = load_harness(&record.project_id, &record.harness_id).map_err(|_| {
            ServiceError::new(
                "UNDO_CONFLICT",
                format!("线束 {} 已不存在，无法撤销新建操作", record.harness_id),
            )
        })?;
        if harness.content_fingerprint() != record.after_fingerprint {
            return Err(ServiceError::new(
                "UNDO_CONFLICT",
                "这条线束在新建之后又有改动，不能直接撤销新建；请先处理后续修改",
            ));
        }
        carre_core::harness::delete(&record.project_id, &record.harness_id)
            .map_err(|e| ServiceError::internal(format!("撤销新建线束失败：{e}")))?;
    } else {
        let current = load_harness(&record.project_id, &record.harness_id)?;
        if current.content_fingerprint() != record.after_fingerprint {
            return Err(ServiceError::new(
                "UNDO_CONFLICT",
                "这条线束在这次变更之后又有修改，不能直接撤销覆盖；请重新预览后修改",
            ));
        }
        let stamp = record.before_version.as_deref().ok_or_else(|| {
            ServiceError::new("UNDO_UNAVAILABLE", "这条变更记录缺少写入前快照，无法撤销")
        })?;
        current
            .restore_harness_version(stamp)
            .map_err(|e| ServiceError::new("UNDO_UNAVAILABLE", format!("恢复写入前快照失败：{e}")))?;
    }
    log.changes[index].undone_at = Some(now_text());
    write_log(&log)?;
    let record = &log.changes[index];
    crate::notify::publish(record, "undone");
    Ok(json!({
        "status": "undone",
        "changeSetId": record.id,
        "summary": record.summary,
        "harnessId": record.harness_id,
        "undo": { "available": false },
        "changeSet": change_json(record),
    }))
}
