//! 「孤儿图片」回收站（这一轮补的）。
//!
//! 为什么单独一份：core 里其实有**两个**图片回收目录 ——
//!   * 挂图移除走的 `specs::trash_dir()`（`carre/data/specs/.trash/`，带索引与缩略图）；
//!   * 清理孤儿图走的 `media::trash_dir_for()`（`specs/images/.trash/` 与
//!     `pages/media/.trash/`，只是把文件改名挪走）。
//!
//! 回收站以前只列第一种，所以「孤儿图片移入回收站」之后界面上什么都看不到。
//! 这里把第二种也登记下来（原路径 + 时间），回收站里就能一起列出来、还原、彻底删。
//! core 是冻结的迁移基线，所以登记表放在 command 层。

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// 一条孤儿图片回收记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanTrashItem {
    /// 现在在回收目录里的绝对路径。
    pub file: String,
    /// 挪进来之前它在哪（还原就放回去）。
    pub original: String,
    /// 什么时候挪的。
    pub at: String,
}

const MAX_ITEMS: usize = 5000;

pub fn file_path() -> PathBuf {
    carre_core::paths::data_dir().join("trash_orphans.json")
}

/// 两个「只挪文件」的回收目录。
pub fn scan_dirs() -> Vec<PathBuf> {
    vec![
        carre_core::paths::images_dir().join(".trash"),
        carre_core::paths::pages_dir().join("media").join(".trash"),
    ]
}

pub fn load() -> Vec<OrphanTrashItem> {
    let Ok(text) = std::fs::read_to_string(file_path()) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save(items: &[OrphanTrashItem]) -> Result<(), String> {
    let path = file_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("建目录失败：{e}"))?;
    }
    let text = serde_json::to_string_pretty(items).map_err(|e| format!("序列化失败：{e}"))?;
    std::fs::write(&path, text).map_err(|e| format!("写 {} 失败：{e}", path.display()))
}

pub fn record(file: &Path, original: &Path) -> Result<(), String> {
    let mut items = load();
    let file_text = file.display().to_string();
    items.retain(|item| item.file != file_text);
    items.push(OrphanTrashItem {
        file: file_text,
        original: original.display().to_string(),
        at: now(),
    });
    if items.len() > MAX_ITEMS {
        let drop = items.len() - MAX_ITEMS;
        items.drain(0..drop);
    }
    save(&items)
}

pub fn forget(file: &str) -> Result<(), String> {
    let mut items = load();
    let before = items.len();
    items.retain(|item| item.file != file);
    if items.len() != before {
        save(&items)?;
    }
    Ok(())
}

/// 现在回收站里有哪些孤儿图片：登记过的（还在盘上的）+ 目录里翻出来没登记的旧文件。
pub fn list() -> Vec<OrphanTrashItem> {
    let mut items: Vec<OrphanTrashItem> = load()
        .into_iter()
        .filter(|item| Path::new(&item.file).is_file())
        .collect();
    let known: std::collections::BTreeSet<String> =
        items.iter().map(|item| item.file.clone()).collect();

    for dir in scan_dirs() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            // 缩略图 / 索引 / 临时文件不是图片本身
            if name.ends_with(".thumb.png") || name.ends_with(".json") || name.ends_with(".tmp") {
                continue;
            }
            let text = path.display().to_string();
            if known.contains(&text) {
                continue;
            }
            items.push(OrphanTrashItem {
                file: text,
                // 老文件没有登记：只能按名字猜原来的位置（还原时退到 images/）
                original: String::new(),
                at: String::new(),
            });
        }
    }
    items.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.file.cmp(&b.file)));
    items
}

/// 还原：有原路径就放回原处；没有就放回 `images/`（名字去掉时间戳前缀）。
pub fn restore(file: &str) -> Result<String, String> {
    let source = PathBuf::from(file);
    if !source.is_file() {
        return Err(format!("回收站里没有这个文件：{file}"));
    }
    let recorded = load().into_iter().find(|item| item.file == file);
    let target = match recorded.as_ref().map(|item| item.original.clone()) {
        Some(original) if !original.is_empty() => PathBuf::from(original),
        _ => carre_core::paths::images_dir().join(strip_stamp(&source)),
    };
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("建不了目标目录：{e}"))?;
    }
    std::fs::rename(&source, &target).map_err(|e| format!("还原失败：{e}"))?;
    forget(file)?;
    Ok(target.display().to_string())
}

pub fn purge(file: &str) -> Result<(), String> {
    let path = PathBuf::from(file);
    if path.is_file() {
        std::fs::remove_file(&path).map_err(|e| format!("删除失败：{e}"))?;
    }
    // 顺手删掉缩略图（有就删）
    let thumb = PathBuf::from(format!("{file}.thumb.png"));
    if thumb.is_file() {
        let _ = std::fs::remove_file(&thumb);
    }
    forget(file)
}

pub fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// `20261102-204512.123-名字.png` → `名字.png`。
///
/// `media::trash_file` 的前缀是 `%Y%m%d-%H%M%S%.3f-`（20 个字符，含毫秒的小数点），
/// 手工丢进 `.trash/` 的文件可能是 `%Y%m%d-%H%M%S-`（17 个字符），两种都认。
fn strip_stamp(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "图片.png".to_string());
    let bytes = name.as_bytes();
    let digits = |from: usize, to: usize| bytes[from..to].iter().all(u8::is_ascii_digit);
    // 带毫秒：20261102-204512.123-
    if name.len() > 20
        && bytes[8] == b'-'
        && bytes[15] == b'.'
        && bytes[19] == b'-'
        && digits(0, 8)
        && digits(9, 15)
        && digits(16, 19)
    {
        return name[20..].to_string();
    }
    // 不带毫秒：20261102-204512-（16 个字符，分隔符在下标 15）
    if name.len() > 16
        && bytes[8] == b'-'
        && bytes[15] == b'-'
        && digits(0, 8)
        && digits(9, 15)
    {
        return name[16..].to_string();
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_the_timestamp_prefix() {
        let name = strip_stamp(Path::new("20261102-204512.123-零件图.png"));
        assert_eq!(name, "零件图.png");
    }

    #[test]
    fn strips_the_prefix_without_millis() {
        let name = strip_stamp(Path::new("20261102-204512-零件图.png"));
        assert_eq!(name, "零件图.png");
    }

    #[test]
    fn leaves_plain_names_alone() {
        assert_eq!(strip_stamp(Path::new("Q110-规格.png")), "Q110-规格.png");
    }
}
