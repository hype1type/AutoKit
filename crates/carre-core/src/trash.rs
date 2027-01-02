//! 文件型回收站：模板与工具页的 `.trash/` 都是「整份 json 挪走」，
//! 这里把「列出 / 还原」两件事收成一套，界面上的回收站按功能开 tab 都读它。
//!
//! 文件名约定：`<原名>-YYYYMMDD-HHMMSS.mmm.json`（`template::delete_template` /
//! `page::delete_page` 造出来的就是这样）。原名自己可能带 `-`，所以从**右边**
//! 找时间戳，别从头切。

use std::path::{Path, PathBuf};

/// 回收站里的一份文件（模板 / 页面 / 别的整份 json）。
#[derive(Clone, Debug)]
pub struct FileItem {
    /// 它在 `.trash/` 里的真实路径。
    pub path: PathBuf,
    /// 删之前的名字（不带时间戳、不带扩展名）。
    pub name: String,
    /// 删除时间，`2026-10-31 13:20`；解析不出来就留空。
    pub time: String,
    /// 文件大小（字节）。
    pub size: u64,
    /// 一句话摘要（「3 块 · 带表」「12 条数据」），列表上直接显示。
    pub note: String,
}

impl FileItem {
    pub fn size_text(&self) -> String {
        let kb = self.size as f64 / 1024.0;
        if kb < 1024.0 {
            format!("{kb:.0} KB")
        } else {
            format!("{:.1} MB", kb / 1024.0)
        }
    }
}

/// 列出某个回收目录里的 json（新的排前面）。
pub fn list(dir: &Path) -> Vec<FileItem> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let file = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        if file.is_empty() {
            continue;
        }
        let (name, time) = split_stamp(&file);
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        out.push(FileItem {
            path,
            name,
            time,
            size,
            note: String::new(),
        });
    }
    // 时间戳在同一格式里就是字典序：倒序即「最新删的在最上面」
    out.sort_by(|a, b| b.time.cmp(&a.time));
    out
}

/// 取出文件名主干末尾完整时间戳 `YYYYMMDD-HHMMSS.mmm`（没有就返回 `None`）。
///
/// 工具页和锁定模板一起删时共用同一个时间戳，还原 / 彻底删除靠它配对。
pub fn trailing_stamp(stem: &str) -> Option<String> {
    let (head, time) = stem.rsplit_once('-')?;
    let (_, day) = head.rsplit_once('-')?;
    if day.len() != 8 || !day.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (hms, ms) = time.split_once('.')?;
    if hms.len() != 6
        || ms.len() != 3
        || !hms.bytes().all(|b| b.is_ascii_digit())
        || !ms.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some(format!("{day}-{time}"))
}

/// `名称-20261031-132033.123` → (`名称`, `2026-10-31 13:20`)
///
/// 认不出来就把整串当名字、时间留空 —— 手工丢进 `.trash/` 的文件也照样能列出来。
pub fn split_stamp(stem: &str) -> (String, String) {
    let Some((head, stamp)) = stem.rsplit_once('-') else {
        return (stem.to_string(), String::new());
    };
    // stamp 形如 `132033.123`，head 以 `-20261031` 结尾
    let Some((head, day)) = head.rsplit_once('-') else {
        return (stem.to_string(), String::new());
    };
    if day.len() != 8 || !day.bytes().all(|b| b.is_ascii_digit()) {
        return (stem.to_string(), String::new());
    }
    let time = format!(
        "{}-{}-{} {}:{}",
        &day[0..4],
        &day[4..6],
        &day[6..8],
        stamp.get(0..2).unwrap_or("00"),
        stamp.get(2..4).unwrap_or("00"),
    );
    let name = head.trim().to_string();
    if name.is_empty() {
        return (stem.to_string(), time);
    }
    (name, time)
}

/// 把一份文件还原到 `dest_dir`，保留原名；重名就加「 2」「 3」。
///
/// 返回落地后的路径。**不覆盖**已有文件：那份可能正在用。
pub fn restore(item: &FileItem, dest_dir: &Path) -> Result<PathBuf, String> {
    if !item.path.is_file() {
        return Err("回收站里这份文件已经不在了".to_string());
    }
    std::fs::create_dir_all(dest_dir).map_err(|e| format!("目标目录建不出来：{e}"))?;
    let base = if item.name.trim().is_empty() {
        "未命名".to_string()
    } else {
        item.name.trim().to_string()
    };
    let mut candidate = dest_dir.join(format!("{base}.json"));
    let mut n = 2;
    while candidate.exists() {
        candidate = dest_dir.join(format!("{base} {n}.json"));
        n += 1;
        if n > 200 {
            return Err("同名的太多了，先手动理一下".to_string());
        }
    }
    std::fs::rename(&item.path, &candidate).map_err(|e| format!("还原失败：{e}"))?;
    Ok(candidate)
}

/// 永久删掉回收站里这一份（连同它的缩略图）。
///
/// 回收站已经是最后一层了，这里是**不可恢复**的删除 —— 界面上必须先确认。
/// 文件本来就不在了也算成功（用户要的结果已经达成）。
pub fn purge(item: &FileItem) -> Result<(), String> {
    if item.path.exists() {
        std::fs::remove_file(&item.path)
            .map_err(|e| format!("删不掉 {}：{e}", item.path.display()))?;
    }
    crate::thumb::remove_thumb(&item.path);
    Ok(())
}

/// 清空一个回收目录：把 `list` 能列出来的都永久删掉，返回（份数, 字节）。
///
/// 只删 `list` 认的 `.json` —— 别的文件（用户自己放的说明、`.tmp`）不碰，
/// 免得「清空回收站」顺手删掉不相干的东西。
pub fn purge_dir(dir: &Path) -> Result<(usize, u64), String> {
    let items = list(dir);
    let mut count = 0;
    let mut bytes = 0;
    let mut first_err: Option<String> = None;
    for item in &items {
        match purge(item) {
            Ok(()) => {
                count += 1;
                bytes += item.size;
            }
            Err(err) => {
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }
    }
    match first_err {
        Some(err) if count == 0 => Err(err),
        Some(err) => Err(format!("删掉 {count} 份，还有删不掉的：{err}")),
        None => Ok((count, bytes)),
    }
}

/// 还原之后用来更新界面 / 状态栏的名字（去扩展名）。
pub fn landed_name(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 原名带 `-` 也要切对：时间戳只在最后。
    #[test]
    fn split_stamp_keeps_dashes_in_name() {
        let (name, time) = split_stamp("零件-数据-20261031-132033.123");
        assert_eq!(name, "零件-数据");
        assert_eq!(time, "2026-10-31 13:20");
    }

    /// 不带时间戳的文件原样列出，不丢东西。
    #[test]
    fn split_stamp_falls_back() {
        let (name, time) = split_stamp("手工放进来的");
        assert_eq!(name, "手工放进来的");
        assert!(time.is_empty());
    }

    /// 还原重名时加序号，绝不覆盖正在用的那份。
    #[test]
    fn restore_never_overwrites() {
        let dir = std::env::temp_dir().join("carre-test-trash-restore");
        let _ = std::fs::remove_dir_all(&dir);
        let trash = dir.join(".trash");
        std::fs::create_dir_all(&trash).unwrap();
        let src = trash.join("模板-20261031-120000.000.json");
        std::fs::write(&src, b"{}").unwrap();
        std::fs::write(dir.join("模板.json"), b"{}").unwrap();

        let items = list(&trash);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "模板");
        let landed = restore(&items[0], &dir).unwrap();
        assert_eq!(landed_name(&landed), "模板 2");
        assert!(!src.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 清空只删清单认的 `.json`：别把用户顺手放进去的说明书也删了。
    #[test]
    fn purge_dir_only_touches_listed_json() {
        let dir = std::env::temp_dir().join("carre-test-trash-purge");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("页-20261031-120000.000.json"), b"{}").unwrap();
        std::fs::write(dir.join("页-20261031-120001.000.json"), b"{}").unwrap();
        std::fs::write(dir.join("说明.txt"), b"keep me").unwrap();

        let (count, _) = purge_dir(&dir).unwrap();
        assert_eq!(count, 2);
        assert!(list(&dir).is_empty());
        assert!(dir.join("说明.txt").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
