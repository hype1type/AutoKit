//! 工具页导出 / 再导入。
//!
//! 两种出口，各管一件事：
//!
//! - **Markdown**（`export_markdown`）：给人看。一条数据有文字、长文本、图片、
//!   链接、表，Markdown 全都能表达（图片落成 `![](相对路径)`，表落成管道表），
//!   用 Typora / VS Code / Word 都能看，纯文本进 git 也不丑。**看得到，回不来**。
//! - **JSON**（`export_json` / `read_import` / `save_import`）：给机器看，也为了
//!   「导出去、改一批、再导回来」。里面带一份模板快照，换台机器导回来字段也认得。
//!
//! 导入永远**另存成新页**（同名就加后缀），绝不覆盖本机已有数据。

use std::path::Path;

use serde_json::{json, Value};

use crate::block::{as_text, BlockKind};
use crate::export_group::{render_block_table, render_group};
use crate::media;
use crate::page::{self, Entry, Page};
use crate::template::Template;

/// 数据交换文件的标记（`{"格式": "carre-page", …}`）。
pub const DATA_FORMAT: &str = "carre-page";
/// 数据交换文件的版本。加字段不算升版，改语义才升。
pub const DATA_VERSION: u32 = 1;

/// 把一整页导成 Markdown 文本。`export_dir` = `.md` 打算落在哪个目录（算图片相对路径用）。
pub fn export_markdown(page: &Page, template: Option<&Template>, export_dir: &Path) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", page.title()));

    let mut meta = Vec::new();
    if !page.template.trim().is_empty() {
        meta.push(format!("模板：{}", page.template));
    }
    meta.push(format!("条目：{} 条", page.entries.len()));
    meta.push(format!("导出时间：{}", crate::page::now_text()));
    out.push_str(&format!("{}\n\n", meta.join(" · ")));
    if !page.note.trim().is_empty() {
        out.push_str(&format!("> {}\n\n", page.note.trim()));
    }

    if page.entries.is_empty() {
        out.push_str("_（这一页还没有条目）_\n");
        return out;
    }

    for (index, entry) in page.entries.iter().enumerate() {
        out.push_str(&format!(
            "## {}. {}\n\n",
            index + 1,
            entry.display_title(template)
        ));
        export_entry(&mut out, entry, template, export_dir);
    }

    // 末尾留一条水平线，粘到别的文档里不会跟下一段黏住
    out.push_str("---\n");
    out
}

fn export_entry(out: &mut String, entry: &Entry, template: Option<&Template>, dir: &Path) {
    let mut written_any = false;

    if let Some(template) = template {
        for block in &template.blocks {
            let value = entry.value(&block.key);
            match block.kind {
                BlockKind::Heading => {
                    out.push_str(&format!("\n### {}\n\n", block.title()));
                    continue;
                }
                BlockKind::Divider => {
                    out.push_str("\n---\n\n");
                    continue;
                }
                // 组是一张卡片：当「一段话」写会变成「**选型**：- 件号：…」，
                // 所以单独起个小标题，字段一行一条。
                BlockKind::Group(_) => {
                    if let Some(body) = render_group(block, value) {
                        written_any = true;
                        out.push_str(&format!("\n### {}\n\n{body}\n", block.title()));
                    }
                    continue;
                }
                // 表格块自带列定义，导出稿里就是一张表（和页面的表同一种排法）
                BlockKind::Table => {
                    if let Some(body) = render_block_table(value) {
                        written_any = true;
                        out.push_str(&format!("\n### {}\n\n{body}\n", block.title()));
                    }
                    continue;
                }
                _ => {}
            }
            let body = render_value(block.kind.clone(), value, dir);
            let Some(body) = body else { continue };
            written_any = true;
            let unit = if block.unit.trim().is_empty() {
                String::new()
            } else {
                format!("（{}）", block.unit.trim())
            };
            out.push_str(&format!("**{}{unit}**：{body}\n\n", block.title()));
        }
        // 模板里没了、但数据里还留着的键：别默默丢掉
        let orphans: Vec<(&String, &Value)> = entry
            .blocks
            .iter()
            .filter(|(key, _)| !template.blocks.iter().any(|b| &b.key == *key))
            .filter(|(_, value)| !crate::block::is_empty_value(Some(value)))
            .collect();
        if !orphans.is_empty() {
            out.push_str("**（模板里没有的字段）**\n\n");
            for (key, value) in orphans {
                written_any = true;
                out.push_str(&format!("- {key}：{}\n", as_text(Some(value))));
            }
            out.push('\n');
        }
    } else {
        // 模板丢了也别导出一个空壳：按文件里的键原样列
        for (key, value) in &entry.blocks {
            if let Some(body) = render_value(BlockKind::Text, Some(value), dir) {
                written_any = true;
                out.push_str(&format!("**{key}**：{body}\n\n"));
            }
        }
    }

    if let (Some(table), Some(template)) = (entry.table.as_ref(), template) {
        if let Some(def) = template.table.as_ref() {
            if let Some(body) = render_table(table, def) {
                written_any = true;
                out.push_str(&body);
            }
        }
    }

    if !written_any {
        out.push_str("_（这条是空的）_\n\n");
    }
}

/// 列表型块（图片 / 链接）的值 → 一条一条的文本。
///
/// **不能直接 `as_text`**：它对数组是「用、连起来」的（界面上一行显示用），
/// 导出时那样会把两张图拼成一个路径，结果既找不到文件、也没法当图片链接。
pub(crate) fn list_items(value: &Value) -> Vec<String> {
    crate::block::as_texts(Some(value))
        .into_iter()
        .flat_map(|item| {
            item.lines()
                .map(|line| line.trim().to_string())
                .collect::<Vec<_>>()
        })
        .filter(|line| !line.is_empty())
        .collect()
}

/// 一个块的值 → Markdown 行内内容。空值返回 `None`（这一行整个不写）。
///
/// **对象值不往正文里塞**。以前这里对没专门处理的类型一律落到 `as_text`，
/// 而 `as_text` 对对象是 `Value::to_string()` —— 于是「复制」「脚本」块在条目里
/// 存的那份覆盖配置（`{"复制":["名称"]}` / `{"脚本":"出图.py"}`）会原样出现在
/// 导出的 Markdown 里。这类值要么是配置、要么走专门的渲染（见 `render_kb`）。
fn render_value(kind: BlockKind, value: Option<&Value>, dir: &Path) -> Option<String> {
    let value = value?;
    if crate::block::is_empty_value(Some(value)) {
        return None;
    }
    match kind {
        BlockKind::Image => {
            let entries: Vec<String> = list_items(value)
                .into_iter()
                .map(|path| {
                    let real = media::resolve(&path);
                    let link = if real.is_file() {
                        media::relative_from(dir, &real)
                    } else {
                        // 文件已经不在了：留个痕迹，别假装有图
                        format!("{}（文件不在）", real.to_string_lossy().replace('\\', "/"))
                    };
                    let name = real
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "图片".to_string());
                    format!("![{name}]({link})")
                })
                .collect();
            if entries.is_empty() {
                None
            } else {
                Some(format!("\n\n{}\n", entries.join("\n\n")))
            }
        }
        BlockKind::Link => {
            let links: Vec<String> = list_items(value)
                .into_iter()
                .map(|line| {
                    if line.contains(' ') {
                        line
                    } else {
                        format!("<{line}>")
                    }
                })
                .collect();
            if links.is_empty() {
                None
            } else {
                Some(links.join("  \n"))
            }
        }
        // 知识工程是唯一一个**值本身是结构化数据**的块（参数清单），
        // 专用渲染：导出稿里要能一行行核对参数名和值。
        BlockKind::Kb => render_kb(value),
        // BOM 清单也是结构化值（零件行），导出成表比糊成一段文字有用得多
        BlockKind::Bom => render_bom(value),
        BlockKind::Harness3D => render_harness3d(value),
        // 交叉引用：导出稿要写**当时读到的那段字**（不是「见某条目」——
        // 纸上没有链接可点，写个指路的话等于没写）
        BlockKind::Ref => {
            let text = value
                .get("文本")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if text.is_empty() {
                None
            } else {
                Some(text)
            }
        }
        // 剩下的动作块（复制 / 脚本 / 宏 / 判断）的值是配置或结论，不是正文。
        // 判断块本来就不写数据，其余几个在导出里没有意义。
        kind if kind.is_action() => None,
        _ => {
            // 兜底：认不出的类型只接受纯量，对象/数组原样拼出来是给机器看的，
            // 放进 Word 里只会是一坨括号（见上面 `render_value` 的注释）。
            if value.is_object() {
                return None;
            }
            let text = as_text(Some(value));
            let text = text.trim();
            if text.is_empty() {
                None
            } else if text.lines().count() > 1 {
                // 长文本：保住换行
                Some(format!("\n\n{}\n", text.replace("\r\n", "\n")))
            } else {
                Some(text.to_string())
            }
        }
    }
}

/// 组块 → 一行一个字段的小列表。
///
/// 只写有内容的子字段：空着的「替代料」在导出稿里留一行空标题毫无意义，
/// 还会让人以为「这一项要填但没填」。标签值原样写（空格分隔），
/// 附件写文件名（导出稿里点不开，写全路径反而占一行）。
/// 「BOM 清单」块 → 一张四列表 + 合计行。
///
/// 值是 `{读取时间, 产品, 零件: [{零件号, 名称, 数量, 实例名}]}`；读取时间和实例名
/// 不进导出稿 —— 核对 BOM 时要的是「什么件、几个」，其余是现场信息。
fn render_bom(value: &Value) -> Option<String> {
    let map = value.as_object()?;
    let parts = map.get("零件").and_then(Value::as_array)?;
    if parts.is_empty() {
        return None;
    }
    let product = map.get("产品").and_then(Value::as_str).unwrap_or("").trim();
    let mut out = String::from("### 物料清单\n\n");
    if !product.is_empty() {
        out.push_str(&format!("_{product}_\n\n"));
    }
    out.push_str("| 序号 | 零件号 | 名称 | 数量 |\n| --- | --- | --- | --- |\n");
    let mut total = 0usize;
    for (index, part) in parts.iter().enumerate() {
        let number = cell_text(part.get("零件号"));
        let name = cell_text(part.get("名称"));
        let quantity = part.get("数量").and_then(Value::as_u64).unwrap_or(0);
        total += quantity as usize;
        out.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            index + 1,
            number,
            name,
            quantity
        ));
    }
    out.push_str(&format!(
        "\n**合计：{} 个品种 · {} 件**\n\n",
        parts.len(),
        total
    ));
    Some(out)
}

/// 「三维线束」块 → 层级缩进表。
///
/// 值是 `{读取时间, 产品, 结构: [节点], 警告}`；节点是
/// `{层级, 零件号, 名称, 直径, 创造模式, 弯曲半径, 长度, 灵活度, 子项}`。
/// 树按深度压平成表，名称前用 `└` 标层级；空属性写空（父级只显示汇总长度）。
fn render_harness3d(value: &Value) -> Option<String> {
    let map = value.as_object()?;
    let roots = map.get("结构").and_then(Value::as_array)?;
    if roots.is_empty() {
        return None;
    }
    let product = map.get("产品").and_then(Value::as_str).unwrap_or("").trim();
    let mut rows: Vec<String> = Vec::new();
    flatten_harness3d(roots, 0, &mut rows);
    if rows.is_empty() {
        return None;
    }
    let mut out = String::from("### 三维线束\n\n");
    if !product.is_empty() {
        out.push_str(&format!("_{product}_\n\n"));
    }
    out.push_str(
        "| 层级 | 层级缩进 | 零件号 | 名称 | 直径 | 创造模式 | 弯曲半径 | 长度 | 灵活度 |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
    );
    for row in rows {
        out.push_str(&row);
        out.push('\n');
    }
    out.push('\n');
    Some(out)
}

fn flatten_harness3d(nodes: &[Value], depth: usize, rows: &mut Vec<String>) {
    for node in nodes {
        let level = cell_text(node.get("层级"));
        let indent = if depth == 0 {
            String::new()
        } else {
            format!("{}└ ", "&nbsp;&nbsp;".repeat(depth - 1))
        };
        rows.push(format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            level,
            indent,
            cell_text(node.get("零件号")),
            cell_text(node.get("名称")),
            cell_text(node.get("直径")),
            cell_text(node.get("创造模式")),
            cell_text(node.get("弯曲半径")),
            cell_text(node.get("长度")),
            cell_text(node.get("灵活度")),
        ));
        if let Some(children) = node.get("子项").and_then(Value::as_array) {
            flatten_harness3d(children, depth + 1, rows);
        }
    }
}

/// 表格单元格：空值写空，竖线转义（否则整张表会错位）。
pub(crate) fn cell_text(value: Option<&Value>) -> String {
    let text = as_text(value).replace('\n', " ");
    text.trim().replace('|', "\\|")
}

/// 「知识工程」块 → 零件 + 参数的小列表。
///
/// 值是 `{读取时间, 零件: [{文件名, 路径, 参数: {名: 值}}]}`；第一版的老数据是
/// 单零件平铺（`{文件名, 路径, 参数}`），两种都认。只列有内容的东西：
/// 读取时间、路径、空参数都不进导出稿（核对时要的是名字和值）。
fn render_kb(value: &Value) -> Option<String> {
    let map = value.as_object()?;
    let parts: Vec<&Value> = match map.get("零件").and_then(Value::as_array) {
        Some(list) if !list.is_empty() => list.iter().collect(),
        _ => vec![value],
    };
    let mut out = String::new();
    for part in parts {
        let file = part
            .get("文件名")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let mut lines: Vec<String> = Vec::new();
        if let Some(params) = part.get("参数").and_then(Value::as_object) {
            for (name, raw) in params {
                let text = as_text(Some(raw));
                let text = text.trim();
                if text.is_empty() {
                    continue;
                }
                lines.push(format!("- {name}：{text}"));
            }
        }
        if file.is_empty() && lines.is_empty() {
            continue;
        }
        if !file.is_empty() {
            out.push_str(&format!("\n\n**{file}**\n\n"));
        }
        if !lines.is_empty() {
            out.push_str(&lines.join("\n"));
            out.push('\n');
        }
    }
    let text = out.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

/// 表 → 管道表（`entry.table` 的形状是 `{"行": [ {列键: 值}, … ]}`）。
fn render_table(table: &Value, def: &crate::template::TableDef) -> Option<String> {
    let rows = table.get("行").and_then(Value::as_array)?;
    if rows.is_empty() || def.columns.is_empty() {
        return None;
    }
    let mut out = String::new();
    out.push_str(&format!(
        "### {}\n\n",
        if def.key.trim().is_empty() {
            "表"
        } else {
            &def.key
        }
    ));
    out.push('|');
    for column in &def.columns {
        let mut head = column.header_text();
        if !column.unit.trim().is_empty() {
            head = format!("{head}（{}）", column.unit.trim());
        }
        out.push_str(&format!(" {} |", head.replace('|', "\\|")));
    }
    out.push('\n');
    out.push('|');
    for _ in &def.columns {
        out.push_str(" --- |");
    }
    out.push('\n');
    for row in rows {
        out.push('|');
        for column in &def.columns {
            let cell = row
                .get(&column.key)
                .map(|value| as_text(Some(value)))
                .unwrap_or_default();
            let cell = cell.replace('\n', " ").replace('|', "\\|");
            out.push_str(&format!(" {} |", cell.trim()));
        }
        out.push('\n');
    }
    out.push('\n');
    Some(out)
}

// ---------------------------------------------------------------------------
// JSON 数据交换（导出 → 改 → 再导入）
// ---------------------------------------------------------------------------

/// 把一整页连模板快照导成 JSON 文本。
///
/// 和 `data/pages/<页名>.json` 内容很像，但包了一层：外面有格式标记和导出时间，
/// 里面**多一份模板**。模板是页面意义的全部（键 → 显示名/类型/单位/列），
/// 不带它的话导到别的机器上就只剩一堆英文字段名。
///
/// 图片路径原样写：`pages/media/...` 是相对的，把 `data` 目录一起拷走就能用。
pub fn export_json(page: &Page, template: Option<&Template>) -> Result<String, String> {
    let snapshot = match template {
        Some(template) => {
            serde_json::to_value(template).map_err(|e| format!("模板序列化失败：{e}"))?
        }
        None => Value::Null,
    };
    let value = json!({
        "格式": DATA_FORMAT,
        "版本": DATA_VERSION,
        "导出时间": page::now_text(),
        "页面": page,
        "模板": snapshot,
    });
    let text = serde_json::to_string_pretty(&value).map_err(|e| format!("序列化失败：{e}"))?;
    Ok(format!("{text}\n"))
}

/// 从文件里读出来的东西：一页数据 + 可能带的模板快照。
#[derive(Debug)]
pub struct Imported {
    pub page: Page,
    pub template: Option<Template>,
}

/// 解析一份交换文件（也容忍直接给它一个 `data/pages/*.json`）。
///
/// 只解析、不落盘：先让用户看清「导进来几条」，再由 `save_import` 写文件。
pub fn read_import(text: &str) -> Result<Imported, String> {
    let text = text.trim_start_matches('\u{feff}');
    let value: Value = serde_json::from_str(text).map_err(|e| format!("这个文件不是 JSON：{e}"))?;
    let envelope_page = value.get("页面");
    if let Some(mark) = value.get("格式").and_then(Value::as_str) {
        if !mark.trim().is_empty() && mark.trim() != DATA_FORMAT {
            return Err(format!(
                "这个文件的格式是「{}」，不是 CarRe 页面数据",
                mark.trim()
            ));
        }
    }
    let (page_value, template_value) = match envelope_page {
        Some(page) => (
            page.clone(),
            value.get("模板").cloned().unwrap_or(Value::Null),
        ),
        None => (value.clone(), Value::Null),
    };
    let page: Page =
        serde_json::from_value(page_value).map_err(|e| format!("页面结构不对：{e}"))?;
    let template = match template_value {
        Value::Null => None,
        other => Some(
            serde_json::from_value::<Template>(other).map_err(|e| format!("模板结构不对：{e}"))?,
        ),
    };
    Ok(Imported { page, template })
}

/// 「把这份数据并进当前页」的结果。
#[derive(Debug, Default, Clone)]
pub struct Merged {
    /// 真正加进来的条数。
    pub added: usize,
    /// 已经在页里、这次跳过的条数（同一个文件导两次不会变成两份）。
    pub skipped: usize,
}

/// 把导入的条目**并进当前页**（而不是另存一个新页）。
///
/// 这是「导出一份给同事改，改完再导回来」的正常用法：另存新页只会让同一个
/// 工具页裂成两份，翻哪份都不知道哪份是最新的。
///
/// 判重两条路，先严后松：
/// 1. **同一个 id** 就是同一条记录（导出时原样带出去的）—— 直接跳过。
///    这一条专治「把上个月的备份再导一次」：本机改过的那条会被旧的覆盖掉
///    才是灾难，而重复加一条只是列表长一点；
/// 2. 没有 id（或者 id 不一样）就比**内容指纹**（标题 + 所有块 + 表）：
///    内容一样跳过，改过一个字就当新条目加进来。
///
/// 跳过的条目不覆盖原条目：导入是「补新数据」，不是「用旧文件覆盖现状」。
pub fn merge_into_page(page: &mut Page, incoming: &[Entry]) -> Merged {
    let mut seen: std::collections::HashSet<String> =
        page.entries.iter().map(fingerprint).collect();
    let mut ids: std::collections::HashSet<String> = page
        .entries
        .iter()
        .map(|entry| entry.id.clone())
        .filter(|id| !id.trim().is_empty())
        .collect();
    let mut report = Merged::default();
    for entry in incoming {
        // 同一个 id = 同一条记录：不管内容改没改都跳过（这条本机可能更新）
        if !entry.id.trim().is_empty() && ids.contains(entry.id.trim()) {
            report.skipped += 1;
            continue;
        }
        let mark = fingerprint(entry);
        if seen.contains(&mark) {
            report.skipped += 1;
            continue;
        }
        seen.insert(mark);
        let mut fresh = entry.clone();
        ids.insert(fresh.id.clone());
        // id 一定要重新分配：两台机器各自生成的 id 撞车时，页面里会出现
        // 两条同 id 的数据，列表点一条跳两条（`Page::add` 自己也会兜住撞车）
        fresh.id.clear();
        page.add(fresh);
        report.added += 1;
    }
    report
}

/// 找出页里和 `entry` **相同**的条目（同一个 id，或内容指纹一致）的下标。
///
/// 导入前拿它问一句「要不要覆盖」：单条导入时，撞了同一条（或多条重复的），
/// 用户有权选覆盖还是跳过，而不是像整页导入那样一律跳过。
pub fn duplicate_positions(page: &Page, entry: &Entry) -> Vec<usize> {
    let mark = fingerprint(entry);
    let mut out = Vec::new();
    for (index, existing) in page.entries.iter().enumerate() {
        if !entry.id.trim().is_empty() && existing.id.trim() == entry.id.trim() {
            out.push(index);
            continue;
        }
        if fingerprint(existing) == mark {
            out.push(index);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 单条目导出 / 导入
// ---------------------------------------------------------------------------
// 整页导出（`export_json`）是「换机器」「批量改」用的；单条目是「把这一条
// 摘出去给别人」「从同事那儿收一条回来补进本页」。格式单独一种标记，避免和
// 整页信封混在一起误读。

/// 单条目交换文件的格式标记。
pub const ENTRY_FORMAT: &str = "carre-entry";

/// 把**一条**条目导出成 JSON 文本。
///
/// 和整页导出不同：单条是「给同事一条」的最小单位，不带整页，只带这一条
/// 加一个可选的模板快照（让接收方字段名对得上）。
pub fn export_single_entry(entry: &Entry, template: Option<&Template>) -> Result<String, String> {
    let snapshot = match template {
        Some(template) => {
            serde_json::to_value(template).map_err(|e| format!("模板序列化失败：{e}"))?
        }
        None => Value::Null,
    };
    let value = json!({
        "格式": ENTRY_FORMAT,
        "版本": DATA_VERSION,
        "导出时间": page::now_text(),
        "条目": entry,
        "模板": snapshot,
    });
    let text = serde_json::to_string_pretty(&value).map_err(|e| format!("序列化失败：{e}"))?;
    Ok(format!("{text}\n"))
}

/// 解析一份单条目交换文件，返回（条目, 可能带的模板）。
pub fn read_entry_import(text: &str) -> Result<(Entry, Option<Template>), String> {
    let text = text.trim_start_matches('\u{feff}');
    let value: Value = serde_json::from_str(text).map_err(|e| format!("这个文件不是 JSON：{e}"))?;
    // 有信封就认「格式」标记；直接喂一条裸条目（`data/pages/*.json` 里的
    // `entries[0]` 那种）也收，方便从整页文件里抠一条出来。
    if let Some(mark) = value.get("格式").and_then(Value::as_str) {
        if !mark.trim().is_empty() && mark.trim() != ENTRY_FORMAT {
            return Err(format!(
                "这个文件的格式是「{}」，不是单条目数据",
                mark.trim()
            ));
        }
    }
    let entry_value = value.get("条目").unwrap_or(&value);
    let entry: Entry =
        serde_json::from_value(entry_value.clone()).map_err(|e| format!("条目结构不对：{e}"))?;
    let template = match value.get("模板") {
        Some(Value::Null) | None => None,
        Some(other) => Some(
            serde_json::from_value::<Template>(other.clone())
                .map_err(|e| format!("模板结构不对：{e}"))?,
        ),
    };
    Ok((entry, template))
}

/// 把一条条目并进当前页（复用整页导入的判重逻辑）。
pub fn merge_entry_into_page(page: &mut Page, entry: &Entry) -> Merged {
    merge_into_page(page, std::slice::from_ref(entry))
}

/// 条目内容的指纹：标题 + 块（键排序）+ 表。
fn fingerprint(entry: &Entry) -> String {
    let mut out = String::new();
    out.push_str(entry.title.trim());
    out.push('\u{1}');
    let mut keys: Vec<&String> = entry.blocks.keys().collect();
    keys.sort();
    for key in keys {
        out.push_str(key);
        out.push('=');
        out.push_str(&canonical(entry.blocks.get(key).unwrap_or(&Value::Null)));
        out.push('\u{1}');
    }
    if let Some(table) = entry.table.as_ref() {
        out.push('\u{2}');
        out.push_str(&canonical(table));
    }
    out
}

/// 值的规范串：对象的键排序，数组保序（数组顺序本身有意义）。
fn canonical(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let body: Vec<String> = keys
                .into_iter()
                .map(|key| format!("{key}:{}", canonical(map.get(key).unwrap_or(&Value::Null))))
                .collect();
            format!("{{{}}}", body.join(","))
        }
        Value::Array(items) => {
            let body: Vec<String> = items.iter().map(canonical).collect();
            format!("[{}]", body.join(","))
        }
        Value::Number(number) => format_number(number),
        Value::String(text) => text.trim().to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Null => String::new(),
    }
}

/// 数字按「最短写法」比较：`16` 和 `16.0` 是同一个值（存过一轮就会从
/// 整数变成浮点，按原样比会把同一条数据当成新的）。
fn format_number(number: &serde_json::Number) -> String {
    if let Some(value) = number.as_f64() {
        if value.fract() == 0.0 && value.abs() < 9.0e15 {
            return format!("{}", value as i64);
        }
    }
    number.to_string()
}

/// 把一份导入的数据存成**新页**，返回（落好的页, 给人看的说明）。
///
/// 三条硬规则：
/// 1. **不覆盖**：同名页存在就加「（导入）」后缀再往后排；
/// 2. **条目 id 重新分配**（撞车的才换）：导入两次同一份文件也不会互相顶掉；
/// 3. **模板缺了就补**：本机没有这个模板、文件里带了快照 → 顺手建一个（不锁定，
///    因为锁定的模板不让改，导进来的字段往往还得调）。
pub fn save_import(imported: Imported) -> Result<(Page, Vec<String>), String> {
    let Imported { page, template } = imported;
    let mut notes = Vec::new();

    let want = page.title();
    let name = unique_page_name(&want)?;
    if name != want {
        notes.push(format!("本机已有同名页，这一份存成「{name}」"));
    }

    let mut out = Page::new(&name, page.template.trim());
    out.note = page.note.trim().to_string();
    out.icon = if page.icon.trim().is_empty() {
        name.chars()
            .next()
            .map(|c| c.to_string())
            .unwrap_or_default()
    } else {
        page.icon.trim().to_string()
    };

    if out.template.is_empty() {
        if let Some(snapshot) = template.as_ref() {
            out.template = snapshot.name.trim().to_string();
        }
    }
    if !out.template.is_empty() {
        let known = crate::template::template_path(&out.template)
            .map(|path| path.exists())
            .unwrap_or(false);
        if !known {
            match template {
                Some(mut snapshot) => {
                    snapshot.name = out.template.clone();
                    snapshot.locked = false;
                    let path = crate::template::template_path(&snapshot.name)?;
                    crate::template::save_template_to(&snapshot, &path)?;
                    notes.push(format!(
                        "顺带导入了模板「{}」（没锁定，可在「数据模板」里改）",
                        snapshot.name
                    ));
                }
                None => notes.push(format!(
                    "模板「{}」这台机器上没有，字段先按数据里的键显示",
                    out.template
                )),
            }
        }
    }

    // 页面按模板 **ID** 认模板：导入后把盘上那份模板的 ID 记下来，
    // 下次模板改名这一页也不会「不知道自己是哪个模板的」。
    if !out.template.is_empty() {
        out.template_id = crate::template::load_template(&out.template)
            .map(|t| t.id)
            .unwrap_or_default();
    }

    let mut count = 0usize;
    for entry in page.entries {
        out.add(entry);
        count += 1;
    }
    page::save_page(&out)?;
    notes.push(format!("导入 {count} 条"));
    Ok((out, notes))
}

/// 找一个没被占用的页名：原名 → 「原名（导入）」→「原名（导入2）」…
fn unique_page_name(want: &str) -> Result<String, String> {
    let base = want.trim();
    let base = if base.is_empty() {
        "导入的页"
    } else {
        base
    };
    if !page::page_path(base)?.exists() {
        return Ok(base.to_string());
    }
    for round in 1..1000 {
        let candidate = if round == 1 {
            format!("{base}（导入）")
        } else {
            format!("{base}（导入{round}）")
        };
        if !page::page_path(&candidate)?.exists() {
            return Ok(candidate);
        }
    }
    Err("同名页面太多了，先把旧的改名再导入".to_string())
}

// 测试搬到 `export_tests.rs`：生产文件只留逻辑，行数上限才守得住
#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
