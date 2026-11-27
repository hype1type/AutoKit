//! 「BOM 清单」：读 CATIA 当前激活产品的件，按零件号合并数量。
//!
//! `expand` 决定读法：`false` 只看顶层一层，`true` 钻到子装配里（默认）。
//! 合并规则在 `carre_core::bom`（纯逻辑，有单测）；这里只做三件事：
//! 把 COM 调用挪到后台线程、调 core 合并、把结果序列化给界面。
//!
//! **必须 `async` + `spawn_blocking`**：同步命令跑在主线程，几百个 COM 调用
//! 会把窗口钉住（AGENTS §0 第 2 条，闪退就是这么来的）。

use serde::Serialize;

use crate::error::{CmdResult, context};

/// 合并后的一行。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BomRow {
    pub part_number: String,
    pub name: String,
    pub quantity: usize,
    /// 这一行是装配（下面还有子件）。界面上标一下，合计零件数时不算它。
    pub assembly: bool,
    /// 这一行由哪些实例合来的（界面放在数量的悬停里，不占列）。
    pub instances: Vec<String>,
}

/// 一次读取的结果。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BomRead {
    /// 读的是哪个产品（激活文档的文件名）。
    pub product: String,
    pub rows: Vec<BomRow>,
    /// 读的过程中发现的问题（读不出名字的实例、同一零件号两种名称…）。
    pub warnings: Vec<String>,
}

#[tauri::command]
pub async fn bom_read(expand: Option<bool>) -> CmdResult<BomRead> {
    let expand = expand.unwrap_or(true);
    let snapshot = tauri::async_runtime::spawn_blocking(move || crate::catia::read_bom(expand))
        .await
        .map_err(|err| context("读取 BOM 的后台线程异常退出", err))??;
    Ok(merge_read(snapshot.product, &snapshot.instances, snapshot.warnings))
}

/// 原始实例 → 按零件号合并后的结果。
///
/// 单独拎出来是因为**合并结果本身要能单测**：`bom_read` 一进来就要连 CATIA，
/// 测试机上没有 CATIA，测不到这一层就等于没测。
fn merge_read(
    product: String,
    instances: &[carre_core::bom::Instance],
    read_warnings: Vec<String>,
) -> BomRead {
    let (rows, merge_warnings) = carre_core::bom::merge(instances);
    // 读阶段的警告（读不出的实例）在前，合并阶段的（同名不同件）在后
    let mut warnings = read_warnings;
    warnings.extend(merge_warnings);
    BomRead {
        product,
        rows: rows
            .into_iter()
            .map(|row| BomRow {
                part_number: row.part_number,
                name: row.name,
                quantity: row.quantity,
                assembly: row.assembly,
                instances: row.instances,
            })
            .collect(),
        warnings,
    }
}

#[cfg(test)]
#[path = "bom_tests.rs"]
mod tests;
