//! 「三维线束」：读 CATIA 当前激活产品的电气线束结构树（几何线束 → 多分支 →
//! 分支 → 束段），由 `carre_core::harness3d` 汇总长度。
//!
//! **必须 `async` + `spawn_blocking`**：同步 COM 跑主线程会把窗口钉住甚至闪退
//! （AGENTS §0 第 2 条）。读数和结构整理分开，`build_read` 可单测。

use serde::Serialize;

use crate::error::{context, CmdResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Harness3DNode {
    /// `geometricalBundle` / `multiBranch` / `branch` / `segment`
    pub level: String,
    pub part_number: String,
    pub name: String,
    /// 界面显示名：有零件号时「零件号 名称」，否则示例名称。
    pub title: String,
    pub diameter_mm: Option<f64>,
    pub creation_mode: Option<String>,
    pub bend_radius_mm: Option<f64>,
    pub length_mm: Option<f64>,
    pub flexibility: Option<String>,
    pub children: Vec<Harness3DNode>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Harness3DRead {
    pub product: String,
    pub tree: Vec<Harness3DNode>,
    pub warnings: Vec<String>,
    /// 整棵树所有几何线束的合计长度（mm）；界面点选页显示合计用。
    pub total_length_mm: Option<f64>,
}

#[tauri::command]
pub async fn harness3d_read() -> CmdResult<Harness3DRead> {
    let snapshot = tauri::async_runtime::spawn_blocking(crate::catia::read_harness3d)
        .await
        .map_err(|err| context("读取三维线束的后台线程异常退出", err))??;
    Ok(build_read(
        snapshot.product,
        &snapshot.roots,
        snapshot.warnings,
    ))
}

/// 点选读取：读 CATIA 当前选择集里选中的分支 / 束段，并汇总长度。
#[tauri::command]
pub async fn harness3d_read_selected() -> CmdResult<Harness3DRead> {
    let snapshot =
        tauri::async_runtime::spawn_blocking(crate::catia::read_harness3d_selected)
            .await
            .map_err(|err| context("读取选中三维线束的后台线程异常退出", err))??;
    Ok(build_read(
        snapshot.product,
        &snapshot.roots,
        snapshot.warnings,
    ))
}

fn build_read(
    product: String,
    raw: &[carre_core::harness3d::RawNode],
    read_warnings: Vec<String>,
) -> Harness3DRead {
    let (tree, build_warnings) = carre_core::harness3d::build(raw);
    let mut warnings = read_warnings;
    warnings.extend(build_warnings);
    let total_length_mm = if tree.is_empty() {
        None
    } else {
        let values: Vec<f64> = tree.iter().filter_map(|node| node.length_mm).collect();
        if values.is_empty() {
            None
        } else {
            Some(values.into_iter().sum())
        }
    };
    Harness3DRead {
        product,
        tree: tree.iter().map(node_to_wire).collect(),
        warnings,
        total_length_mm,
    }
}

fn node_to_wire(node: &carre_core::harness3d::Node) -> Harness3DNode {
    Harness3DNode {
        level: level_key(node.level).to_string(),
        part_number: node.part_number.clone(),
        name: node.name.clone(),
        title: node.title(),
        diameter_mm: node.diameter_mm,
        creation_mode: node.creation_mode.clone(),
        bend_radius_mm: node.bend_radius_mm,
        length_mm: node.length_mm,
        flexibility: node.flexibility.clone(),
        children: node.children.iter().map(node_to_wire).collect(),
    }
}

fn level_key(level: carre_core::harness3d::Level) -> &'static str {
    use carre_core::harness3d::Level;
    match level {
        Level::GeometricalBundle => "geometricalBundle",
        Level::MultiBranch => "multiBranch",
        Level::Branch => "branch",
        Level::Segment => "segment",
    }
}

#[cfg(test)]
#[path = "harness3d_tests.rs"]
mod tests;