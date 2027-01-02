//! 模板回收站：删模板先挪进 `templates/.trash/`。

use super::*;

/// 回收目录：`templates/.trash/`。
pub fn trash_dir() -> PathBuf {
    paths::templates_dir().join(".trash")
}

/// 回收站里的模板：带回「几块 / 有没有表」，列表上一眼看出是哪个。
pub fn trash_list() -> Vec<crate::trash::FileItem> {
    let mut items = crate::trash::list(&trash_dir());
    for item in &mut items {
        item.note = match load_template_from(&item.path) {
            Ok(t) => {
                let mut note = format!("{} 块", t.blocks.len());
                if t.table.is_some() {
                    note.push_str(" · 带表");
                }
                note
            }
            Err(_) => "读不出来".to_string(),
        };
    }
    items
}

/// 把回收站里的一份模板还原回 `templates/`，返回落地的模板名（文件名主干）。
pub fn restore_from_trash(item: &crate::trash::FileItem) -> Result<String, String> {
    let landed = crate::trash::restore(item, &paths::templates_dir())?;
    Ok(crate::trash::landed_name(&landed))
}

/// 永久删除回收站里的一份模板（不可恢复，界面先确认）。
pub fn purge_from_trash(item: &crate::trash::FileItem) -> Result<(), String> {
    crate::trash::purge(item)
}

/// 清空模板回收站：返回（份数, 字节）。
pub fn purge_all() -> Result<(usize, u64), String> {
    crate::trash::purge_dir(&trash_dir())
}

/// 删模板：挪进 `templates/.trash/` 而不是直接删 —— 模板被删了，引用它的页面
/// 只是「模板不存在」，文件还在，改回来就能接着用。
pub fn delete_template(name: &str) -> Result<PathBuf, String> {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    delete_template_with_stamp(name, &stamp)
}

/// 按指定时间戳删模板：工具页删页时页面与锁定模板共用同一个 stamp，回收站才能配对。
pub(crate) fn delete_template_with_stamp(name: &str, stamp: &str) -> Result<PathBuf, String> {
    let path = template_path(name)?;
    let dir = trash_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("回收目录建不出来：{e}"))?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("模板");
    let target = dir.join(format!("{stem}-{stamp}.json"));
    std::fs::rename(&path, &target).map_err(|e| format!("模板挪进回收目录失败：{e}"))?;
    Ok(target)
}
