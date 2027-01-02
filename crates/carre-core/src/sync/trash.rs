//! `data/.trash/` 的同步快照与历史遗留条目管理。
//!
//! 同步覆盖不改动数据库以外的旧文件时会先把它们挪到 `data/.trash/sync-<模式>-<时间>/`。
//! 这些快照由本模块统一列出 / 还原 / 清理；`.trash/` 根部另外一些既不是 `sync-*`
//! 也不属于原理图 `schematic/` 的迁移、恢复遗留条目，也由这里单独列出并允许彻底删除，
//! 避免它们在回收站界面里完全不可见。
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

/// `data/.trash/` 根部**不属于同步快照、也不属于原理图回收站**的历史遗留条目。
///
/// 目录结构迁移（`storage-legacy-*`）、旧版 JSON 迁移（`legacy-json-*`）、手动恢复数据库
/// 前留下的旧库（`manual-db-restore-*`）、备份还原挪出的 SQLite 侧车（`db-sidecars-*`）
/// 以及手工丢进来的零散文件，以前在全局回收站里完全看不到，用户只能看到磁盘上有一个
/// `.trash` 文件夹却“回收站里什么也没有”。这里把它们单独列出来，至少能看清是什么、
/// 占了多少空间，并支持彻底删除。
///
/// 这些条目的内部路径并不都相对当前 `data/` 布局（例如 `legacy-json-*` 里还是旧版
/// `harness/...` 路径），自动还原容易放错位置，所以只提供查看清单与彻底删除，不做还原。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leftover {
    /// `.trash/` 下的条目名（目录名或文件名）。
    pub name: String,
    /// 来源说明，如「旧版 JSON 迁移备份」。
    pub label: String,
    /// `2026-12-27 22:30`，认不出时间戳时为空。
    pub time: String,
    pub is_dir: bool,
    pub files: usize,
    pub bytes: u64,
    /// 条目内文件的相对路径（已排序，最多 [`MAX_PATHS`] 条）。
    pub paths: Vec<String>,
}

/// 从条目名尾部识别 `YYYYMMDD-HHMMSS` 时间戳。
fn trailing_time(name: &str) -> String {
    let bytes = name.as_bytes();
    if bytes.len() < 15 {
        return String::new();
    }
    for start in (0..=bytes.len() - 15).rev() {
        let window = &bytes[start..start + 15];
        let ok = window[8] == b'-'
            && window[..8].iter().all(u8::is_ascii_digit)
            && window[9..].iter().all(u8::is_ascii_digit);
        if !ok {
            continue;
        }
        // 时间戳前必须是分隔符或字符串开头，避免把纯数字文件名中间的一段误认成时间。
        if start > 0
            && bytes[start - 1] != b'-'
            && bytes[start - 1] != b'.'
            && bytes[start - 1] != b'_'
        {
            continue;
        }
        let day = &name[start..start + 8];
        let hm = &name[start + 9..start + 15];
        return format!(
            "{}-{}-{} {}:{}",
            &day[0..4],
            &day[4..6],
            &day[6..8],
            &hm[0..2],
            &hm[2..4]
        );
    }
    String::new()
}

fn leftover_label(name: &str) -> String {
    if name.starts_with("legacy-json-") {
        "旧版 JSON 迁移备份".to_string()
    } else if name.starts_with("storage-legacy-") {
        "目录结构迁移备份".to_string()
    } else if name.starts_with("manual-db-restore-") {
        "手动恢复数据库备份".to_string()
    } else if name.starts_with("db-sidecars-") {
        "数据库侧车文件备份".to_string()
    } else {
        "其他历史文件".to_string()
    }
}

fn safe_entry_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(['/', '\\', ':'])
        || name.contains("..")
        || name.contains('\0')
    {
        return Err("回收站条目名不合法".to_string());
    }
    Ok(())
}

fn is_managed_elsewhere(name: &str, is_dir: bool) -> bool {
    is_dir && (name == "schematic" || name == "records" || valid_name(name))
}

fn leftover_path(data_dir: &Path, name: &str) -> Result<PathBuf, String> {
    safe_entry_name(name)?;
    let path = trash_root(data_dir).join(name);
    if is_managed_elsewhere(name, path.is_dir()) {
        return Err("这一条由其他回收站分类管理".to_string());
    }
    if !path.exists() {
        return Err("回收站里这一份已经不在了".to_string());
    }
    Ok(path)
}

/// 列出 `data/.trash/` 根部未被其他分类接管的历史遗留条目，新的排前面。
pub fn list_leftovers_in(data_dir: &Path) -> Vec<Leftover> {
    let root = trash_root(data_dir);
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Ok(ty) = entry.file_type() else {
            continue;
        };
        let (is_dir, files) = if ty.is_dir() {
            let mut files = Vec::new();
            if walk_files(&entry.path(), &entry.path(), &mut files).is_err() {
                continue;
            }
            (true, files)
        } else if ty.is_file() {
            let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
            (false, vec![(PathBuf::from(&name), len)])
        } else {
            continue;
        };
        if is_managed_elsewhere(&name, is_dir) {
            continue;
        }
        let mut paths: Vec<String> = files
            .iter()
            .map(|(rel, _)| rel.to_string_lossy().replace('\\', "/"))
            .collect();
        paths.sort();
        paths.truncate(MAX_PATHS);
        let bytes = files.iter().map(|(_, len)| *len).sum();
        let count = files.len();
        out.push(Leftover {
            name: name.clone(),
            label: leftover_label(&name),
            time: trailing_time(&name),
            is_dir,
            files: count,
            bytes,
            paths,
        });
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

/// 彻底删掉一条历史遗留条目（目录或单文件）。
pub fn purge_leftover_in(data_dir: &Path, name: &str) -> Result<(), String> {
    let path = leftover_path(data_dir, name)?;
    if path.is_dir() {
        fs::remove_dir_all(&path).map_err(|e| format!("删不掉 {}：{e}", path.display()))
    } else {
        fs::remove_file(&path).map_err(|e| format!("删不掉 {}：{e}", path.display()))
    }
}

/// 清空全部历史遗留条目，返回 `(条数, 字节)`；其他分类的目录不受影响。
pub fn empty_leftovers_in(data_dir: &Path) -> Result<(usize, u64), String> {
    let rows = list_leftovers_in(data_dir);
    let mut count = 0usize;
    let mut bytes = 0u64;
    let mut first_err: Option<String> = None;
    for row in &rows {
        match purge_leftover_in(data_dir, &row.name) {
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
        Some(err) => Err(format!("删掉 {count} 条，还有删不掉的：{err}")),
        None => Ok((count, bytes)),
    }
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
