//! 「BOM 清单」：读 CATIA 当前激活产品的件，交出**结构树**和**汇总表**两种看法。
//!
//! `expand` 决定读法：`false` 只看顶层一层，`true` 钻到子装配里（默认）。
//! 合并规则在 `carre_core::bom`（纯逻辑，有单测）；这里只做三件事：
//! 把 COM 调用挪到后台线程、调 core 建树、把结果序列化给界面。
//!
//! 两种看法是**一次读取算出来的**，不是两次读：树是主数据，汇总表由树展平而来
//! （`flatten` 用的是累计用量），所以「结构里看到的」和「汇总里加出来的」永远一致。
//!
//! 树节点还各带一条**磁盘文件全路径**：界面上的「路径」页按它核对件指到哪个目录
//! （那一页是前端拿树摊平出来的，不另算一份数据）。`bom_open_dir` 是它右边那个按钮。
//!
//! **必须 `async` + `spawn_blocking`**：同步命令跑在主线程，几百个 COM 调用
//! 会把窗口钉住（AGENTS §0 第 2 条，闪退就是这么来的）。

use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Runtime};
use tauri_plugin_opener::OpenerExt;

use crate::error::{context, invalid, CmdResult};

/// 结构树的一个节点（同一父装配下同零件号的实例已合并）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BomNode {
    pub part_number: String,
    pub name: String,
    /// 本层用量：一个父件下装几个（装子装配时按这个备料）。
    pub quantity: usize,
    /// 累计用量：乘上祖先链上每一层的用量（整台总成实际要几个）。
    pub total: usize,
    /// 这一行是装配（下面还有子件）。界面上标一下，合计零件数时不算它。
    pub assembly: bool,
    /// 这一行由哪些实例合来的（界面放在数量的悬停里，不占列）。
    pub instances: Vec<String>,
    /// 这些实例指向的磁盘文件全路径（去重、保序）。路径页按它核对「件指到哪个目录」；
    /// 正常一条，同一零件号指向两个不同文件时才会有多条。
    pub paths: Vec<String>,
    pub children: Vec<BomNode>,
}

/// 汇总表的一行（全树按零件号合并，`quantity` 是整台总成的总用量）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BomRow {
    pub part_number: String,
    pub name: String,
    pub quantity: usize,
    /// 这一行是装配（下面还有子件）。
    pub assembly: bool,
    pub instances: Vec<String>,
}

/// 一次读取的结果。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BomRead {
    /// 读的是哪个产品（激活文档的文件名）。
    pub product: String,
    /// 结构树（按父装配分组，可折叠）。
    pub tree: Vec<BomNode>,
    /// 全展平汇总（按零件号合并，看总量）。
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
    Ok(merge_read(
        snapshot.product,
        &snapshot.nodes,
        snapshot.warnings,
    ))
}

/// 原始树 → 合并树 + 汇总表。
///
/// 单独拎出来是因为**合并结果本身要能单测**：`bom_read` 一进来就要连 CATIA，
/// 测试机上没有 CATIA，测不到这一层就等于没测。
fn merge_read(
    product: String,
    raw: &[carre_core::bom::RawNode],
    read_warnings: Vec<String>,
) -> BomRead {
    let (tree, merge_warnings) = carre_core::bom::build(raw);
    let rows = carre_core::bom::flatten(&tree);
    // 读阶段的警告（读不出的实例）在前，合并阶段的（同名不同件）在后
    let mut warnings = read_warnings;
    warnings.extend(merge_warnings);
    BomRead {
        product,
        tree: tree.iter().map(node_to_wire).collect(),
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

/// 在资源管理器里打开这个零件**所在的文件夹**（路径页每行右边那个按钮）。
///
/// 为什么不是「选中这个文件」（`attach_reveal` 干的事）：路径页是用来**核对**路径的，
/// 而核对的对象经常是「这个件根本不在它应该在的目录里」甚至「文件已经不在了」——
/// 那种时候选中文件会直接失败，连文件夹都打不开，正好把要查的事情挡住。
/// 所以这里只认目录，文件在不在都不影响。
///
/// 只接受**绝对路径**：CATPart 的值是 CATIA 给的，万一是个相对路径，拿当前工作目录
/// 去解析会打开一个完全无关的地方，比什么都不做更糟。
#[tauri::command]
pub fn bom_open_dir<R: Runtime>(app: AppHandle<R>, path: String) -> CmdResult<()> {
    let dir = folder_of(&path)?;
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|err| context("打开零件文件夹失败", err))?;
    crate::log_info!("打开零件文件夹：{}", dir.display());
    Ok(())
}

/// 路径 → 要打开的那个文件夹。
///
/// 单独拎出来是因为**校验规则本身要能单测**（command 要 `AppHandle`，测不到），
/// 而这里每条错误都是用户能看见的那句话：路径空、不是绝对路径、文件夹不在了。
fn folder_of(path: &str) -> Result<std::path::PathBuf, String> {
    let text = path.trim();
    if text.is_empty() {
        return Err(invalid("这一行没有路径"));
    }
    let file = Path::new(text);
    if !file.is_absolute() {
        return Err(invalid(&format!("路径不是绝对路径：{text}")));
    }
    let Some(dir) = file.parent() else {
        return Err(invalid(&format!("这个路径没有上级文件夹：{text}")));
    };
    // 文件夹本身没了就直说 —— 路径页看到的东西就是线索，别让它变成「点了没反应」
    if !dir.is_dir() {
        return Err(format!("文件夹不在了：{}", dir.display()));
    }
    Ok(dir.to_path_buf())
}

fn node_to_wire(node: &carre_core::bom::Node) -> BomNode {
    BomNode {
        part_number: node.part_number.clone(),
        name: node.name.clone(),
        quantity: node.quantity,
        total: node.total,
        assembly: node.assembly,
        instances: node.instances.clone(),
        paths: node.paths.clone(),
        children: node.children.iter().map(node_to_wire).collect(),
    }
}

#[cfg(test)]
#[path = "bom_tests.rs"]
mod tests;
