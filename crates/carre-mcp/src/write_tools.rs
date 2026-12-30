//! MCP 受控写入：变更计划（plan_*）→ 提交（apply_change_plan）→ 变更集与撤销。
//!
//! 安全边界：
//! - 默认关闭，只有本机注册有效且 `carre/config/mcp/settings.json` 中 `allowWrites=true`
//!   才会暴露和允许这些工具；
//! - `plan_*` 不落盘，只在内存生成 diff / 校验 / 影响摘要，带过期时间；
//! - 提交时锁内重读数据并比对内容指纹，过期计划返回 STALE_PLAN；
//! - 写入前自动留整束历史快照（复用 `snapshot_before_change`），撤销前比对写入后的指纹，
//!   发现后续有人改过就拒绝覆盖（UNDO_CONFLICT）。

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use carre_core::harness::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::args::{limit, offset, opt_str, paginate, require_str};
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
}

#[derive(Clone)]
pub(crate) struct PendingPlan {
    pub(crate) id: String,
    pub(crate) tool: String,
    project_id: String,
    harness_id: Option<String>,
    op: ChangeOp,
    before_fingerprint: String,
    after_fingerprint: Option<String>,
    pub(crate) expires_at_ms: u64,
    expires_at: String,
    summary: String,
    diff: Value,
    result: Value,
    validation: Value,
    impact: Value,
    note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChangeRecord {
    id: String,
    at: String,
    tool: String,
    #[serde(default)]
    note: String,
    project_id: String,
    harness_id: String,
    summary: String,
    #[serde(default)]
    before_version: Option<String>,
    after_fingerprint: String,
    #[serde(default)]
    created: bool,
    #[serde(default)]
    undone_at: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct ChangeLog {
    #[serde(default)]
    changes: Vec<ChangeRecord>,
}

struct Prepared {
    before_fp: String,
    after_fp: String,
    summary: String,
    diff: Value,
    result: Value,
    validation: Value,
    impact: Value,
}

pub fn call(name: &str, args: &Value, state: &mut WriteState) -> Result<Value, ServiceError> {
    match name {
        "plan_create_harness" => plan_create_harness(args, state),
        "plan_update_harness" => plan_update_harness(args, state),
        "plan_add_tree_node" => plan_add_tree_node(args, state),
        "plan_update_tree_node" => plan_update_tree_node(args, state),
        "plan_update_tree_segment" => plan_update_tree_segment(args, state),
        "apply_change_plan" => apply_change_plan(args, state),
        "list_change_sets" => list_change_sets(args),
        "undo_change_set" => undo_change_set(args),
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

fn now_text() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn expires_text(ms: u64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(ms as i64)
        .map(|dt| dt.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_default()
}

fn next_id(prefix: &str) -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    format!("{prefix}-{:x}-{:x}", now_ms(), SEQ.fetch_add(1, Ordering::Relaxed))
}

fn hash_text(text: &str) -> String {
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
    }
}

fn validate_after(op: &ChangeOp, before: &Harness, after: &Harness) -> Result<(), ServiceError> {
    if before == after {
        return Err(ServiceError::invalid("没有产生任何实际修改"));
    }
    if matches!(op, ChangeOp::AddTreeNode { .. } | ChangeOp::UpdateTreeSegment { .. }) {
        let before_problems = tree_problem_set(before);
        let mut new_problems: Vec<String> = tree_problem_set(after)
            .into_iter()
            .filter(|problem| !before_problems.contains(problem))
            .collect();
        if !new_problems.is_empty() {
            new_problems.sort();
            return Err(ServiceError::validation(new_problems.join("；")));
        }
    }
    Ok(())
}

fn prepare_existing(
    project_id: &str,
    harness: &Harness,
    op: &ChangeOp,
) -> Result<Prepared, ServiceError> {
    let before_checks = harness_tools::checks_for(project_id, harness);
    let (after, summary, diff, result) = mutate_existing(op, harness)?;
    validate_after(op, harness, &after)?;
    let after_checks = harness_tools::checks_for(project_id, &after);
    let impact = impact_json(Some(&before_checks), &after_checks, 0);
    let new_warnings = impact.get("newIssues").cloned().unwrap_or_else(|| json!([]));
    let validation = json!({
        "errors": [],
        "warnings": new_warnings,
    });
    Ok(Prepared {
        before_fp: harness.content_fingerprint(),
        after_fp: after.content_fingerprint(),
        summary,
        diff,
        result,
        validation,
        impact,
    })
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

fn plan_note(args: &Value) -> String {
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
    state.plans.remove(&plan_id);
    if state.applied.len() >= 100 {
        state.applied.clear();
    }
    state.applied.insert(plan_id, result.clone());
    Ok(result)
}

fn commit_plan(plan: &PendingPlan) -> Result<Value, ServiceError> {
    match &plan.op {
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
            };
            append_change(record.clone())?;
            Ok(json!({
                "status": "applied",
                "planId": plan.id,
                "changeSetId": record.id,
                "summary": plan.summary,
                "result": { "harnessId": created.id, "code": created.code, "name": created.name, "remark": created.remark },
                "undo": { "available": true, "changeSetId": record.id },
            }))
        }
        _ => {
            let harness_id = plan
                .harness_id
                .as_deref()
                .ok_or_else(|| ServiceError::internal("计划缺少 harnessId"))?;
            let current = load_harness(&plan.project_id, harness_id)?;
            if current.content_fingerprint() != plan.before_fingerprint {
                return Err(ServiceError::new(
                    "STALE_PLAN",
                    format!(
                        "线束 {harness_id} 在预览后已被修改，请重新调用 {} 生成计划",
                        plan.tool
                    ),
                ));
            }
            let (after, summary, diff, result) = mutate_existing(&plan.op, &current)?;
            validate_after(&plan.op, &current, &after)?;
            if let Some(expected) = &plan.after_fingerprint {
                if after.content_fingerprint() != *expected {
                    return Err(ServiceError::new(
                        "STALE_PLAN",
                        "数据在预览后发生变化，请重新生成计划",
                    ));
                }
            }
            let before_version = ensure_before_snapshot(&current)?;
            carre_core::harness::save(&plan.project_id, &after)
                .map_err(|e| ServiceError::internal(format!("保存线束失败：{e}")))?;
            let after_fp = after.content_fingerprint();
            let record = ChangeRecord {
                id: next_id("c"),
                at: now_text(),
                tool: plan.tool.clone(),
                note: plan.note.clone(),
                project_id: plan.project_id.clone(),
                harness_id: after.id.clone(),
                summary: summary.clone(),
                before_version,
                after_fingerprint: after_fp,
                created: false,
                undone_at: None,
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

fn append_change(record: ChangeRecord) -> Result<(), ServiceError> {
    let mut log = read_log()?;
    log.changes.push(record);
    if log.changes.len() > MAX_CHANGES {
        let overflow = log.changes.len() - MAX_CHANGES;
        log.changes.drain(0..overflow);
    }
    write_log(&log)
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
        "undoable": record.undone_at.is_none()
            && (record.created || record.before_version.is_some()),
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
    if record.created {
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
    Ok(json!({
        "status": "undone",
        "changeSetId": record.id,
        "summary": record.summary,
        "harnessId": record.harness_id,
        "undo": { "available": false },
        "changeSet": change_json(record),
    }))
}
