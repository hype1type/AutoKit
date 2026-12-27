//! 同步覆盖时留在 `data/.trash/sync-<模式>-<时间>/` 的本机旧文件快照。
//!
//! 覆盖同步不改动数据库以外的旧文件时会先把它们挪到这里（不是直接删）。
//! 这些快照原先在文件管理器里只能手改，现在由回收站统一列出 / 还原 / 清理。
//!
//! 还原规则：**只补回当前不存在的路径**。同名文件还在（共享端刚写回来的那份）
//! 就跳过并计入 `skipped`，绝不覆盖当前正在用的数据；涉及数据库的行由同步前
//! 备份负责，本模块只搬文件。

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// `data/.trash/` 下的目录名，如 `sync-overwrite-20261227-203000`。
    pub dir: String,
    /// 覆盖同步 / 增量同步（认不出就原样显示前缀）。
    pub mode: String,
    /// `2026-12-27 20:30`，认不出时间戳时为空。
    pub time: String,
    pub files: usize,
    pub bytes: u64,
    /// 快照里文件的相对 `data/` 路径（已排序，最多 [`MAX_PATHS`] 条），
    /// 给界面展开查看「里面到底放了什么」。
    pub paths: Vec<String>,
}

/// 列出到界面上的路径条数上限，避免一次同步移走成百上千文件时列表数据过大。
pub const MAX_PATHS: usize = 100;

/// 同步快照大小文案：0 字节 / 小文件按 B 显示，不再把几百字节四舍五入成「0 KB」。
pub fn size_label(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    let b = bytes as f64;
    if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn trash_root(data_dir: &Path) -> PathBuf {
    data_dir.join(".trash")
}

fn valid_name(name: &str) -> bool {
    name.starts_with("sync-")
        && !name.contains(['/', '\\', ':'])
        && !name.contains("..")
        && name.len() > "sync-".len()
}

fn parse_meta(name: &str) -> (String, String) {
    let rest = name.strip_prefix("sync-").unwrap_or(name);
    let mut parts = rest.split('-');
    let mode_raw = parts.next().unwrap_or("");
    let day = parts.next().unwrap_or("");
    let stamp = parts.next().unwrap_or("");
    let mode = match mode_raw {
        "overwrite" => "覆盖同步".to_string(),
        "incremental" => "增量同步".to_string(),
        other if other.is_empty() => "同步".to_string(),
        other => other.to_string(),
    };
    if day.len() == 8
        && day.bytes().all(|b| b.is_ascii_digit())
        && stamp.len() >= 6
        && stamp.as_bytes()[..6].iter().all(|b| b.is_ascii_digit())
    {
        let time = format!(
            "{}-{}-{} {}:{}",
            &day[0..4],
            &day[4..6],
            &day[6..8],
            &stamp[0..2],
            &stamp[2..4]
        );
        return (mode, time);
    }
    (mode, String::new())
}

fn walk_files(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, u64)>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("读取同步回收目录失败：{e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let ty = entry
            .file_type()
            .map_err(|e| format!("读取文件类型失败：{e}"))?;
        if ty.is_dir() {
            walk_files(root, &path, out)?;
        } else if ty.is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|_| "计算相对路径失败".to_string())?
                .to_path_buf();
            let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
            out.push((rel, len));
        }
    }
    Ok(())
}

/// 列出 `data/.trash/` 下所有同步快照，新的排前面。
pub fn list_in(data_dir: &Path) -> Vec<Snapshot> {
    let root = trash_root(data_dir);
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        if !entry.file_type().map(|ty| ty.is_dir()).unwrap_or(false) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !valid_name(&name) {
            continue;
        }
        let mut files = Vec::new();
        if walk_files(&entry.path(), &entry.path(), &mut files).is_err() {
            continue;
        }
        // 没有任何文件的空目录不是有效快照（比如上次还原已把文件搬空、只剩空壳）。
        // 跳过而不删除，避免列表里出现「0 份 · 0 B」的无效行。
        if files.is_empty() {
            continue;
        }
        let mut paths: Vec<String> = files
            .iter()
            .map(|(rel, _)| rel.to_string_lossy().replace('\\', "/"))
            .collect();
        paths.sort();
        paths.truncate(MAX_PATHS);
        let (mode, time) = parse_meta(&name);
        out.push(Snapshot {
            dir: name,
            mode,
            time,
            files: files.len(),
            bytes: files.iter().map(|(_, len)| *len).sum(),
            paths,
        });
    }
    out.sort_by(|a, b| b.dir.cmp(&a.dir));
    out
}

fn snapshot_dir(data_dir: &Path, name: &str) -> Result<PathBuf, String> {
    if !valid_name(name) {
        return Err("同步回收站里没有这一条".to_string());
    }
    let dir = trash_root(data_dir).join(name);
    if !dir.is_dir() {
        return Err("同步回收站里这一份已经不在了".to_string());
    }
    Ok(dir)
}

fn prune_empty_dirs(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    let mut empty = true;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if !prune_empty_dirs(&path) {
                empty = false;
            }
        } else {
            empty = false;
        }
    }
    if empty {
        let _ = fs::remove_dir(dir);
    }
    empty
}

/// 把一份同步快照里的文件搬回 `data/`；当前已存在同名文件时跳过。
/// 返回 `(还原份数, 跳过份数)`。
pub fn restore_in(data_dir: &Path, name: &str) -> Result<(usize, usize), String> {
    let snapshot = snapshot_dir(data_dir, name)?;
    let mut files = Vec::new();
    walk_files(&snapshot, &snapshot, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut restored = 0usize;
    let mut skipped = 0usize;
    for (rel, _) in files {
        let dest = data_dir.join(&rel);
        if dest.exists() {
            skipped += 1;
            continue;
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
        }
        fs::rename(snapshot.join(&rel), &dest)
            .map_err(|e| format!("还原 {} 失败：{e}", rel.display()))?;
        restored += 1;
    }
    prune_empty_dirs(&snapshot);
    Ok((restored, skipped))
}

/// 彻底删掉一份同步快照。
pub fn purge_in(data_dir: &Path, name: &str) -> Result<(), String> {
    let snapshot = snapshot_dir(data_dir, name)?;
    fs::remove_dir_all(&snapshot).map_err(|e| format!("删不掉 {}：{e}", snapshot.display()))
}

/// 清空全部同步快照，返回 `(份数, 字节)`。
pub fn empty_in(data_dir: &Path) -> Result<(usize, u64), String> {
    let rows = list_in(data_dir);
    let mut count = 0usize;
    let mut bytes = 0u64;
    let mut first_err: Option<String> = None;
    for row in &rows {
        match purge_in(data_dir, &row.dir) {
            Ok(()) => {
                count += 1;
                bytes += row.bytes;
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

#[cfg(test)]
#[path = "trash_tests.rs"]
mod tests;