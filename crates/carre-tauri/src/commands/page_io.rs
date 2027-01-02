//! 数据页的导入 / 导出、条目回收站、页面列表。
//!
//! 从 `pages.rs` 拆出来的：那一个文件原来同时管「页面 / 条目 / 模板 / 导入导出 /
//! 回收站」，已经 1200 多行，加一个功能就得翻半天。这里只放**跟外部文件打交道**
//! 的那批命令（Markdown / JSON / 填写用 JSON / 回收站），不碰模板结构。

use serde::Serialize;
use serde_json::{json, Value};

use carre_core::page::{self, Entry};
use carre_core::template;

use crate::error::{context, invalid, CmdResult};
use crate::state::AppState;

// 导入 / 导出
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn export_page_markdown(page_name: String) -> CmdResult<String> {
    let page = page::load_page(&page_name)?;
    let template = if page.template.trim().is_empty() {
        None
    } else {
        template::load_template(&page.template).ok()
    };
    Ok(carre_core::export::export_markdown(
        &page,
        template.as_ref(),
        &carre_core::paths::data_dir(),
    ))
}

#[tauri::command]
pub fn export_page_json(page_name: String) -> CmdResult<String> {
    let page = page::load_page(&page_name)?;
    let template = if page.template.trim().is_empty() {
        None
    } else {
        template::load_template(&page.template).ok()
    };
    carre_core::export::export_json(&page, template.as_ref())
}

/// 只导出某一条（旧版条目右键菜单的「导出这一条…」）。
#[tauri::command]
pub fn export_single_entry(page_name: String, entry_id: String, path: String) -> CmdResult<usize> {
    let page = page::load_page(&page_name)?;
    let entry = page
        .entry(&entry_id)
        .cloned()
        .ok_or_else(|| format!("这一页里没有条目 {entry_id}"))?;
    let template = if page.template.trim().is_empty() {
        None
    } else {
        template::load_template(&page.template).ok()
    };
    let text = carre_core::export::export_single_entry(&entry, template.as_ref())?;
    std::fs::write(&path, &text).map_err(|e| context(&format!("写 {path} 失败"), e))?;
    crate::log_info!("导出条目：{page_name} / {} → {path}", entry.title);
    Ok(text.len())
}

/// 从文件导入一页数据（`carre-page` 格式），落盘后返回新页面名。
#[tauri::command]
pub fn import_page_file(path: String) -> CmdResult<String> {
    let text =
        std::fs::read_to_string(&path).map_err(|e| context(&format!("读 {path} 失败"), e))?;
    let imported = carre_core::export::read_import(&text)?;
    let (page, notes) = carre_core::export::save_import(imported)?;
    crate::log_info!("导入页面：{} → {notes:?}", page.name);
    Ok(page.name)
}

// ---------------------------------------------------------------------------
// 「填写用」JSON：导出字段骨架 + 现有数据，交给人工填写，再导回来
// ---------------------------------------------------------------------------
//
// 两种现有交换格式各缺一半：
//   * 整页导出（`carre-page`）能再导入，但导入是**另存新页**，改完回不来本页；
//   * 单条导出（`carre-entry`）根本没有导入口。
// 所以这里加一套「填写用」：导出时把模板的字段/列解释成给人看的样子，
// 导入时按条目 id（没有 id 就按标题）**就地写回**，不另存新页。

/// 填写用文件里的一条字段说明。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FillField {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub required: bool,
    pub unit: String,
    pub options: Vec<String>,
    pub hint: String,
}

/// 填写用文件里的一列说明。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FillColumn {
    pub key: String,
    pub header: String,
    pub unit: String,
    pub kind: String,
}

/// 导出「填写用」JSON：字段说明 + 表列说明 + 现有条目（原样带 id）。
#[tauri::command]
pub fn export_page_fill(name: String, path: String) -> CmdResult<usize> {
    let page = page::load_page(&name)?;
    let template = if page.template.trim().is_empty() {
        None
    } else {
        template::load_template(&page.template).ok()
    };

    let fields: Vec<FillField> = template
        .as_ref()
        .map(|t| {
            t.blocks
                .iter()
                .map(|block| FillField {
                    key: block.key.clone(),
                    label: block.label.clone(),
                    kind: block.kind.as_str().to_string(),
                    required: block.required,
                    unit: block.unit.clone(),
                    options: block.options.clone(),
                    hint: block.hint.clone(),
                })
                .collect()
        })
        .unwrap_or_default();

    let table = template.as_ref().and_then(|t| t.table.as_ref());
    let columns: Vec<FillColumn> = table
        .map(|def| {
            def.columns
                .iter()
                .map(|column| FillColumn {
                    key: column.key.clone(),
                    header: column.header_text(),
                    unit: column.unit.clone(),
                    kind: column.kind.clone(),
                })
                .collect()
        })
        .unwrap_or_default();

    let entries: Vec<Value> = page
        .entries
        .iter()
        .map(|entry| {
            json!({
                "id": entry.id,
                "标题": entry.title,
                "块": entry.blocks,
                "表": entry.table,
            })
        })
        .collect();

    let value = json!({
        "格式": FILL_FORMAT,
        "版本": 1,
        "说明": [
            "改「条目」数组：块里按「字段」的 key 填值；表按「表列」的 key 填每行的格子。",
            "id 不要删也不要改（导回时靠它对上是哪一条）；想新增一条就把 id 留空、写个标题。",
            "字段 / 表列里没有的 key 会被忽略；填完用「导入填写结果…」导回本页。",
            "块类型：文字 / 长文本 / 数值 / 日期 / 下拉 / 链接 / 图片 / 标准件（一组编号）/ 小标题 / 分隔线。",
        ],
        "页面": page.name,
        "模板": page.template,
        "字段": fields,
        "表列": columns,
        "行键列": table.map(|def| def.key_column.clone()).unwrap_or_default(),
        "条目": entries,
    });
    let text = serde_json::to_string_pretty(&value).map_err(|e| format!("序列化失败：{e}"))?;
    std::fs::write(&path, format!("{text}\n"))
        .map_err(|e| context(&format!("写 {path} 失败"), e))?;
    crate::log_info!("导出填写用 JSON：{name} → {path}");
    Ok(text.len() + 1)
}

/// 填写用文件的格式标记。
const FILL_FORMAT: &str = "carre-fill";

/// 导入填写结果：按 id（其次标题）就地写回条目，多出来的追加，返回（改了, 新增, 跳过）。
#[tauri::command]
pub fn import_page_fill(
    state: tauri::State<'_, AppState>,
    name: String,
    path: String,
) -> CmdResult<(usize, usize, usize)> {
    let text =
        std::fs::read_to_string(&path).map_err(|e| context(&format!("读 {path} 失败"), e))?;
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("这个文件不是 JSON：{e}"))?;
    if let Some(mark) = value.get("格式").and_then(Value::as_str) {
        if !mark.trim().is_empty() && mark.trim() != FILL_FORMAT {
            return Err(format!(
                "这个文件是「{}」，不是填写用 JSON（先用「导出填写用 JSON」生成）",
                mark.trim()
            ));
        }
    }
    // 页面名对不上就拦下来：填错页再导回本页，会把别的页数据塞进来
    if let Some(target) = value.get("页面").and_then(Value::as_str) {
        if !target.trim().is_empty() && target.trim() != name.trim() {
            return Err(format!(
                "这份填写文件是「{target}」的，当前页是「{name}」—— 先切到那一页再导入"
            ));
        }
    }
    let items = value
        .get("条目")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| "文件里没有「条目」数组".to_string())?;

    // 整段导入是一次读改写：包进 update，别让「导入」把同时进行的单条保存盖掉
    let (updated, added, skipped) = page::update(&name, move |page| {
        let mut updated = 0usize;
        let mut added = 0usize;
        let mut skipped = 0usize;

        for item in items {
            let id = item
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let title = item
                .get("标题")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let blocks = item.get("块").cloned().unwrap_or_else(|| json!({}));
            let table = item.get("表").cloned().unwrap_or(Value::Null);

            let target = if !id.is_empty() {
                page.entries.iter().position(|entry| entry.id == id)
            } else if !title.is_empty() {
                page.entries
                    .iter()
                    .position(|entry| entry.title.trim() == title)
            } else {
                None
            };

            match target {
                Some(index) => {
                    // 就地写回：块与表整份替换（这就是「填写」的意思）
                    let entry = &mut page.entries[index];
                    if let Some(map) = blocks.as_object() {
                        let mut next = carre_core::page::Entry::new(&entry.title).blocks;
                        for (key, value) in map {
                            next.insert(key.clone(), value.clone());
                        }
                        entry.blocks = next;
                    }
                    if !table.is_null() {
                        entry.table = Some(table);
                    }
                    if !title.is_empty() {
                        entry.title = title;
                    }
                    entry.updated = page::now_text();
                    updated += 1;
                }
                None => {
                    if blocks.as_object().map(|map| map.is_empty()).unwrap_or(true)
                        && table.is_null()
                    {
                        // 一行空骨架（导出模板时预填的那种）不算数据
                        skipped += 1;
                        continue;
                    }
                    let mut entry = Entry::new(if title.is_empty() {
                        "新条目"
                    } else {
                        &title
                    });
                    if let Some(map) = blocks.as_object() {
                        for (key, value) in map {
                            entry.blocks.insert(key.clone(), value.clone());
                        }
                    }
                    if !table.is_null() {
                        entry.table = Some(table);
                    }
                    page.add(entry);
                    added += 1;
                }
            }
        }

        if updated == 0 && added == 0 {
            return Ok((0, 0, skipped));
        }
        // 校验一遍再落盘：填错类型（比如数值里写汉字）要拦在写盘之前
        let problems = page.validate();
        if let Some(first) = problems.iter().find(|problem| problem.is_error()) {
            return Err(format!("没导入：{}", first.text));
        }
        Ok((updated, added, skipped))
    })?;
    state.reload();
    crate::log_info!("导入填写结果：{name}（改 {updated} · 新 {added} · 跳过 {skipped}）");
    Ok((updated, added, skipped))
}

/// 导入一条条目文件（`carre-entry` 格式）：同 id / 同内容就写回，否则追加。
#[tauri::command]
pub fn import_entry_file(
    state: tauri::State<'_, AppState>,
    page_name: String,
    path: String,
) -> CmdResult<String> {
    let text =
        std::fs::read_to_string(&path).map_err(|e| context(&format!("读 {path} 失败"), e))?;
    let (entry, _template) = carre_core::export::read_entry_import(&text)?;
    let message = page::update(&page_name, move |page| {
        let duplicates = carre_core::export::duplicate_positions(page, &entry);
        Ok(if let Some(index) = duplicates.first().copied() {
            let mut fresh = entry.clone();
            fresh.id = page.entries[index].id.clone();
            page.entries[index] = fresh;
            format!("已覆盖「{}」", page.entries[index].title)
        } else {
            let title = entry.title.clone();
            page.add(entry);
            format!("已新增「{title}」")
        })
    })?;
    state.reload();
    crate::log_info!("导入条目：{page_name} ← {path}");
    Ok(message)
}

/// 把一张图片拷进某个页面的 `media/` 目录（块里的 `image` 值用它）。
#[tauri::command]
pub fn import_media(page_name: String, source: String) -> CmdResult<String> {
    let source = std::path::PathBuf::from(&source);
    if !source.is_file() {
        return Err(invalid(&format!("文件不存在：{}", source.display())));
    }
    let stored = carre_core::media::import(&page_name, &source)?;
    crate::log_info!("导入图片：{page_name} ← {}", source.display());
    Ok(stored)
}

/// 导出 Markdown 到文件（前端只给路径，内容由 core 生成）。
#[tauri::command]
pub fn export_page_markdown_file(page_name: String, path: String) -> CmdResult<usize> {
    let text = export_page_markdown(page_name)?;
    std::fs::write(&path, &text).map_err(|e| context(&format!("写 {path} 失败"), e))?;
    crate::log_info!("导出 Markdown：{path}（{} 字节）", text.len());
    Ok(text.len())
}

/// 导出页面 JSON 到文件。
#[tauri::command]
pub fn export_page_json_file(page_name: String, path: String) -> CmdResult<usize> {
    let text = export_page_json(page_name)?;
    std::fs::write(&path, &text).map_err(|e| context(&format!("写 {path} 失败"), e))?;
    crate::log_info!("导出页面 JSON：{path}");
    Ok(text.len())
}

/// 把 `media/...` 这种**相对**存储路径解析成绝对路径（`media::resolve`）。
///
/// 前端要缩略图就得给 `read_image` 一个绝对路径；拼接规则只能来自 core，
/// 前端不许自己拼（迁移文档 §4）。
#[tauri::command]
pub fn resolve_media(stored: String) -> String {
    carre_core::media::resolve(&stored).display().to_string()
}

/// 页面 `media/` 目录里有哪些图（块选图时列出来）。
#[tauri::command]
pub fn page_media(page_name: String) -> Vec<String> {
    let dir = carre_core::media::media_dir(&page_name);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| {
            let path = e.path();
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp"
            )
            .then(|| path.display().to_string())
        })
        .collect();
    files.sort();
    files
}

/// 条目回收站（整份条目 json）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryTrashRow {
    pub file: String,
    pub note: String,
    pub time: String,
    pub size_text: String,
    pub path: String,
}

#[tauri::command]
pub fn entry_trash() -> Vec<EntryTrashRow> {
    page::entry_trash_list()
        .iter()
        .map(|item| EntryTrashRow {
            file: item.name.clone(),
            note: item.note.clone(),
            time: item.time.clone(),
            size_text: item.size_text(),
            path: item.path.display().to_string(),
        })
        .collect()
}

#[tauri::command]
pub fn restore_entry(file: String) -> CmdResult<String> {
    let items = page::entry_trash_list();
    // 优先按回收站条目路径精确匹配（同名条目可能有多份），退回到按标题匹配以兼容旧调用。
    let item = items
        .iter()
        .find(|item| item.path.display().to_string() == file)
        .cloned()
        .or_else(|| items.into_iter().find(|item| item.name == file))
        .ok_or_else(|| format!("条目回收站里没有 {file}"))?;
    page::restore_entry_from_trash(&item)
}

#[tauri::command]
pub fn purge_entry_trash() -> CmdResult<usize> {
    let items = page::entry_trash_list();
    let mut count = 0;
    for item in &items {
        carre_core::trash::purge(item)?;
        count += 1;
    }
    Ok(count)
}

/// 彻底删除一条条目快照（按回收站条目路径匹配，避免同名条目误删）。
#[tauri::command]
pub fn purge_entry(path: String) -> CmdResult<()> {
    page::purge_entry_from_trash(&path)
}

/// 数据目录里有哪几页（给「页面列表」下拉用）。
#[tauri::command]
pub fn page_titles() -> Vec<(String, String)> {
    page::list_pages()
        .into_iter()
        .map(|meta| (meta.name, meta.title))
        .collect()
}

/// 把前端 canvas 导出的 PNG 存到用户选的路径。
///
/// WebView2 里 `<a download>` 不弹框也不落盘，所以出图必须走这条命令：
/// 前端用 `plugin-dialog` 选路径，这里只管解码写盘。
#[tauri::command]
pub async fn export_png_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    data_base64: String,
    path: String,
) -> CmdResult<usize> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_base64.as_bytes())
        .map_err(|error| format!("PNG 数据解不开：{error}"))?;
    if path.starts_with("content://") {
        #[cfg(target_os = "android")]
        {
            crate::mobile::write_content_uri(&app, &path, &bytes).await?;
            crate::log_info!("导出 PNG：{path}");
            return Ok(bytes.len());
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = &app;
            return Err(format!("当前平台不能直接写入 {path}"));
        }
    }
    std::fs::write(&path, &bytes).map_err(|error| context(&format!("写 {path} 失败"), error))?;
    crate::log_info!("导出 PNG：{path}");
    Ok(bytes.len())
}
