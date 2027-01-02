//! 工具页：页面与它锁定的模板一起建、一起删。

use super::*;

/// 新建一个工具页：**页面 + 它会锁定的模板一起写**。
///
/// 两件事必须一起成功：只写了页面而模板没写成，那一页打开就是一片空白，
/// 用户还得自己去猜原因。所以先写模板、再写页面，任一步失败都把已写的挪回去。
///
/// 模板名默认跟页面同名（`页名.json`），重名就加序号，绝不覆盖已有的模板文件。
pub fn create_tool_page(
    page_name: &str,
    note: &str,
    blocks: Vec<crate::block::BlockDef>,
    table: Option<crate::template::TableDef>,
) -> Result<Page, String> {
    let page_name = page_name.trim();
    if page_name.is_empty() {
        return Err("页面名不能为空".to_string());
    }
    if page_path(page_name)?.exists() {
        return Err(format!("已经有一个叫「{page_name}」的页面了"));
    }
    // 模板名跟着页面走，撞了就加 2、3……
    let base = page_name.to_string();
    let mut n = 1;
    let template_name = loop {
        let candidate = if n == 1 {
            base.clone()
        } else {
            format!("{base}{n}")
        };
        let taken = crate::template::template_path(&candidate)
            .map(|p| p.exists())
            .unwrap_or(true);
        if !taken {
            break candidate;
        }
        n += 1;
    };

    let mut template = crate::template::Template::blank(&template_name);
    template.note = format!("工具页「{page_name}」的字段（随页面锁定）");
    template.blocks = blocks;
    template.table = table;
    template.locked = true;
    crate::template::save_template(&template)?;

    let mut page = Page::new(page_name, &template_name);
    page.template_id = template.id.clone();
    page.note = note.trim().to_string();
    page.icon = page_name
        .chars()
        .next()
        .map(|c| c.to_string())
        .unwrap_or_default();
    if let Err(err) = save_page(&page) {
        // 页面没写成，把刚建的模板也撤回去，别留一个没人用的孤儿文件
        let _ = crate::template::delete_template(&template_name);
        return Err(err);
    }
    Ok(page)
}

/// 删工具页：页面连同它锁定的模板一起挪进各自的 `.trash`。
///
/// 解锁的模板（「数据模板」里手工建的）不动 —— 可能还有别的页在用它。
/// **这一页的图片目录也一起挪走**：页面没了，`pages/media/<页名>/` 里的图没人
/// 再引用，留着只是白占磁盘（以前就是这么攒下一堆没人用的图）。
/// 返回一句给人看的说明。
pub fn delete_tool_page(name: &str) -> Result<String, String> {
    let page = load_page(name)?;
    let template = page.template.clone();
    // 页面 json、图片目录、锁定模板共用同一个时间戳：回收站还原 / 彻底删除时才配得上一批。
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let trashed = delete_page_with_stamp(name, &stamp)?;
    let stem = trashed
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_string();
    let images = crate::media::trash_page_dir(name, Some(&stem)).unwrap_or(None);
    let template_trash = if template.trim().is_empty() {
        None
    } else {
        match crate::template::load_template(&template) {
            Ok(t) if t.locked => crate::template::delete_template_with_stamp(&template, &stamp).ok(),
            _ => None,
        }
    };
    let mut extras = Vec::new();
    if images.is_some() {
        extras.push("图片目录一起挪进 pages/media/.trash");
    }
    if template_trash.is_some() {
        extras.push("锁定的模板也一起挪走了");
    }
    Ok(format!(
        "「{}」和它的 {} 条数据一起挪进回收目录{}",
        page.title(),
        page.entries.len(),
        if extras.is_empty() {
            String::new()
        } else {
            format!("（{}）", extras.join("；"))
        }
    ))
}
