//! 原理图绘制模式（独立 A3 绘图 + 回写现有器件 / 显式逻辑导线）。
//!
//! 第一版只回写逻辑数据：器件、功能类型与端口、显式逻辑导线和稳定绑定；
//! 不生成接插件孔位、线径、保险丝盒槽位、搭铁孔位等物理线束数据。

pub mod geometry;
pub mod model;
pub mod nets;
pub mod store;
pub mod writeback;

#[cfg(test)]
mod tests;

pub use geometry::{pin_anchor, wire_polyline};
pub use model::{
    Point, SchematicAnnotation, SchematicBindings, SchematicJunction, SchematicNetLabel,
    SchematicNode, SchematicPage, SchematicPageSummary, SchematicWire, TitleBlock, WireEnd,
    PAPER_A3_LANDSCAPE, PAPER_A3_PORTRAIT,
};
pub use nets::{
    derive_nets, endpoint_key, unconnected_pins, validate_page, DerivedNet, NetDerivation,
    ValidationReport,
};
pub use store::{delete, list, load, save};
pub use writeback::{plan_writeback, WritebackDeviceChange, WritebackPlan, WritebackPreview, WritebackWireChange};

/// 回写前检查目标线束（为空表示仅挂项目，不校验线束）。
fn check_target(project: &str, harness_id: &str) -> Result<(), String> {
    if harness_id.trim().is_empty() {
        return Ok(());
    }
    crate::harness::load_in(project, harness_id.trim())
        .map(|_| ())
        .map_err(|_| format!("回写目标线束不存在：{}", harness_id.trim()))
}

pub fn preview_writeback(
    project: &str,
    page: &SchematicPage,
) -> Result<WritebackPreview, String> {
    check_target(project, &page.harness_id)?;
    let devices = crate::harness::load_devices(project);
    let wires = crate::harness::load_logical_wires(project);
    Ok(plan_writeback(page, &devices, &wires).preview)
}

/// 事务回写器件与逻辑导线，并把最新绑定写回图纸文件。
pub fn apply_writeback(
    project: &str,
    page: &SchematicPage,
) -> Result<SchematicPage, String> {
    if page.id.trim().is_empty() {
        return Err("请先保存图纸再回写数据".to_string());
    }
    check_target(project, &page.harness_id)?;
    let devices = crate::harness::load_devices(project);
    let wires = crate::harness::load_logical_wires(project);
    let mut plan = plan_writeback(page, &devices, &wires);
    if !plan.preview.errors.is_empty() {
        return Err(format!("回写前仍有错误：{}", plan.preview.errors.join("；")));
    }
    check_planned_devices(page, &plan)?;
    let wire_problems = crate::harness::logical_wire_problems(&plan.wires, &plan.devices);
    if !wire_problems.is_empty() {
        return Err(format!("逻辑导线校验失败：{}", wire_problems.join("；")));
    }
    let previous = page.clone();
    let mut document = page.clone();
    document.bindings = plan.bindings;
    let saved = store::save(project, document)?;
    if let Err(err) = crate::harness::save_devices_and_logical_wires(project, &mut plan.devices, &mut plan.wires) {
        // 数据库事务失败时把图纸绑定恢复，避免图纸指向未写入的器件 / 逻辑导线。
        let _ = store::save(project, previous);
        return Err(err);
    }
    Ok(saved)
}

fn check_planned_devices(page: &SchematicPage, plan: &WritebackPlan) -> Result<(), String> {
    let mut problems = Vec::new();
    for node in &page.nodes {
        if node.is_ground() {
            continue;
        }
        let Some(device_id) = plan.bindings.nodes.get(&node.id) else {
            continue;
        };
        let Some(device) = plan.devices.iter().find(|item| &item.id == device_id) else {
            continue;
        };
        for problem in device.functional.problems() {
            problems.push(format!("节点 {}：{problem}", node.label()));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("器件功能校验失败：{}", problems.join("；")))
    }
}