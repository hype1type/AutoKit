//! 阶段 3：固定点 / 包覆 / 手工附件的保存命令与段表导出（3.1 / 3.2 / 3.3 / 3.5）。
//!
//! 单独成文件：`commands/harness.rs` 已压着 800 行的线。

use tauri::State;

use carre_core::harness::{self, Attachment, FixedPoint, Harness, Protection, SegmentTableRow};

use crate::error::CmdResult;
use crate::state::AppState;

use super::{invalid_owned, problems_message};

/// 保存工艺 / 附件后的返回：重新归一化过的三张表 + 段表 + 校验问题。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeExtrasDoc {
    pub fixed_points: Vec<FixedPoint>,
    pub protections: Vec<Protection>,
    pub attachments: Vec<Attachment>,
    pub segment_table: Vec<SegmentTableRow>,
    pub problems: Vec<String>,
}

fn extras_doc(harness: &Harness) -> TreeExtrasDoc {
    let wires = harness.load_wires();
    TreeExtrasDoc {
        fixed_points: harness.fixed_points.clone(),
        protections: harness.protections.clone(),
        attachments: harness.attachments.clone(),
        segment_table: harness::segment_table(harness, &wires),
        problems: harness::extras_problems(
            &harness.fixed_points,
            &harness.protections,
            &harness.attachments,
            &harness.segments,
        ),
    }
}

/// 存固定点 / 包覆 / 附件。空 id 先补 `fp-` / `pr-` / `at-` 正式编号，再校验；
/// 校验失败不写盘。只动这三个数组，不覆盖走向树（两个页面可以各自保存）。
pub fn save_extras(
    project: &str,
    harness_id: &str,
    mut fixed_points: Vec<FixedPoint>,
    mut protections: Vec<Protection>,
    mut attachments: Vec<Attachment>,
) -> CmdResult<TreeExtrasDoc> {
    let mut harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let before = harness.clone();
    harness::normalize_extras(&mut fixed_points, &mut protections, &mut attachments);
    harness::assign_extra_ids(&mut fixed_points, &mut protections, &mut attachments);
    let problems =
        harness::extras_problems(&fixed_points, &protections, &attachments, &harness.segments);
    if !problems.is_empty() {
        return Err(crate::error::invalid(&problems_message(&problems)));
    }
    harness.fixed_points = fixed_points;
    harness.protections = protections;
    harness.attachments = attachments;
    if before != harness {
        before.snapshot_before_change().map_err(invalid_owned)?;
    }
    harness::save(project.trim(), &harness).map_err(invalid_owned)?;
    Ok(extras_doc(&harness))
}

/// `harness_save_extras`（Tauri 命令壳）。
#[tauri::command]
pub fn harness_save_extras(
    state: State<'_, AppState>,
    project: String,
    harness_id: String,
    fixed_points: Vec<FixedPoint>,
    protections: Vec<Protection>,
    attachments: Vec<Attachment>,
) -> CmdResult<TreeExtrasDoc> {
    let _ = &state;
    save_extras(
        &project,
        &harness_id,
        fixed_points,
        protections,
        attachments,
    )
}

/// 段表 CSV 文本（前端拿「另存为」路径写盘，带 BOM）。
pub fn segment_table_csv(project: &str, harness_id: &str) -> CmdResult<String> {
    let harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let wires = harness.load_wires();
    Ok(harness::segment_table_csv(&harness::segment_table(
        &harness, &wires,
    )))
}

/// `harness_segment_table_csv`（Tauri 命令壳）。
#[tauri::command]
pub fn harness_segment_table_csv(project: String, harness_id: String) -> CmdResult<String> {
    segment_table_csv(&project, &harness_id)
}
