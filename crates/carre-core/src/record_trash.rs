//! 记录型回收站：给「整份文件里的一条记录」留快照。
//!
//! 接插件物料、器件、自定义符号都住在各自的大文件 / 数据库表里，删除是覆盖整份
//! 文件的。所以先把**这一条**序列化成一个带元信息的小 JSON，放进
//! `data/.trash/records/`，再让调用方去改原数据。
//!
//! 文件名用 `{kind}-{YYYYMMDD-HHMMSS.mmm}-{序号}.json`，元信息（类型 / 名称 /
//! 删除时间 / 原始 payload）都写在文件里。列表和还原只认这份带信封的快照，
//! 不放任前端传任意路径 —— 还原 / 彻底删除时都按 `file` 在本目录里重新查一遍。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::paths;

const DIR_NAME: &str = "records";

/// 一条记录快照（磁盘格式）。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    #[serde(default = "default_version")]
    pub version: u32,
    pub kind: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub note: String,
    /// 列表展示用，`2026-10-31 13:20`。
    #[serde(default)]
    pub time: String,
    /// 排序用完整时间戳 `YYYYMMDD-HHMMSS.mmm`。
    #[serde(default)]
    pub stamp: String,
    /// 被删记录的原始 JSON。
    #[serde(default)]
    pub payload: Value,
}

fn default_version() -> u32 {
    1
}

/// 回收站里列出的一条快照。
#[derive(Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    pub file: String,
    pub kind: String,
    pub id: String,
    pub name: String,
    pub note: String,
    pub time: String,
    pub stamp: String,
    pub bytes: u64,
}

impl Item {
    pub fn size_text(&self) -> String {
        size_text(self.bytes)
    }
}

fn size_text(bytes: u64) -> String {
    let kb = bytes as f64 / 1024.0;
    if kb < 1024.0 {
        format!("{kb:.0} KB")
    } else {
        format!("{:.1} MB", kb / 1024.0)
    }
}

/// `data/.trash/records/`。
pub fn dir() -> PathBuf {
    paths::data_dir().join(".trash").join(DIR_NAME)
}

fn now_stamp() -> (String, String) {
    let now = Local::now();
    (
        now.format("%Y%m%d-%H%M%S%.3f").to_string(),
        now.format("%Y-%m-%d %H:%M").to_string(),
    )
}

/// 写一份快照，返回它在 `records/` 里的真实路径。
pub fn push(
    kind: &str,
    id: &str,
    name: &str,
    note: &str,
    payload: Value,
) -> Result<PathBuf, String> {
    push_in(&dir(), kind, id, name, note, payload)
}

pub fn push_in(
    root: &Path,
    kind: &str,
    id: &str,
    name: &str,
    note: &str,
    payload: Value,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(root).map_err(|e| format!("记录回收目录建不出来：{e}"))?;
    let (stamp, time) = now_stamp();
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let target = loop {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = root.join(format!("{kind}-{stamp}-{seq:03}.json"));
        if !candidate.exists() {
            break candidate;
        }
    };
    let snapshot = Snapshot {
        version: 1,
        kind: kind.to_string(),
        id: id.to_string(),
        name: name.to_string(),
        note: note.to_string(),
        time,
        stamp,
        payload,
    };
    let text =
        serde_json::to_string_pretty(&snapshot).map_err(|e| format!("记录快照序列化失败：{e}"))?;
    crate::catalog::write_atomic(&target, text.as_bytes())?;
    Ok(target)
}

/// 列出全部快照（新的排前面）。损坏的快照跳过，不因此把整栏打不开。
pub fn list() -> Vec<Item> {
    list_in(&dir())
}

pub fn list_in(root: &Path) -> Vec<Item> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Some(file) = path.file_name().and_then(|s| s.to_str()).map(str::to_string) else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(snapshot) = serde_json::from_str::<Snapshot>(text.trim_start_matches('\u{feff}'))
        else {
            continue;
        };
        if snapshot.kind.trim().is_empty() {
            continue;
        }
        let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        out.push(Item {
            path,
            file,
            kind: snapshot.kind,
            id: snapshot.id,
            name: snapshot.name,
            note: snapshot.note,
            time: snapshot.time,
            stamp: snapshot.stamp,
            bytes,
        });
    }
    out.sort_by(|a, b| b.stamp.cmp(&a.stamp).then_with(|| b.file.cmp(&a.file)));
    out
}

fn safe_file(file: &str) -> Result<(), String> {
    if file.is_empty()
        || file == "."
        || file == ".."
        || file.contains(['/', '\\', ':'])
        || file.contains("..")
        || std::path::Path::new(file).components().count() != 1
    {
        return Err("回收站条目名不合法".to_string());
    }
    Ok(())
}

/// 按文件名读一份快照（只允许本目录里的单个文件名）。
pub fn load(file: &str) -> Result<(Snapshot, PathBuf), String> {
    load_in(&dir(), file)
}

pub fn load_in(root: &Path, file: &str) -> Result<(Snapshot, PathBuf), String> {
    safe_file(file)?;
    let path = root.join(file);
    if !path.is_file() {
        return Err(format!("回收站里这份快照已经不在了：{file}"));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("读记录快照失败：{e}"))?;
    let snapshot = serde_json::from_str::<Snapshot>(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("记录快照格式不对：{e}"))?;
    Ok((snapshot, path))
}

/// 还原成功后删掉这份快照。
pub fn discard(path: &Path) -> Result<(), String> {
    if path.exists() {
        std::fs::remove_file(path)
            .map_err(|e| format!("删掉回收快照失败（{}）：{e}", path.display()))?;
    }
    Ok(())
}

/// 彻底删除一份快照（不在回收站清单里的文件名直接拒绝）。
pub fn purge_file(file: &str) -> Result<(), String> {
    safe_file(file)?;
    let path = dir().join(file);
    if path.exists() {
        std::fs::remove_file(&path)
            .map_err(|e| format!("删不掉 {}：{e}", path.display()))?;
    }
    Ok(())
}

/// 清空记录回收站，返回（份数, 字节）。只删 `.json`，不碰其他文件。
pub fn empty() -> Result<(usize, u64), String> {
    empty_in(&dir())
}

pub fn empty_in(root: &Path) -> Result<(usize, u64), String> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Ok((0, 0));
    };
    let mut count = 0;
    let mut bytes = 0;
    let mut failed: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        match std::fs::remove_file(&path) {
            Ok(()) => {
                count += 1;
                bytes += size;
            }
            Err(err) => failed.push(format!("{}：{err}", path.display())),
        }
    }
    if failed.is_empty() {
        Ok((count, bytes))
    } else if count == 0 {
        Err(format!("删不掉记录回收快照：{}", failed.join("；")))
    } else {
        Err(format!(
            "删掉 {count} 份，还有删不掉的：{}",
            failed.join("；")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "carre-record-trash-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn roundtrips_snapshot_and_empty_only_touches_json() {
        let root = temp("roundtrip");
        let path = push_in(
            &root,
            "symbol",
            "s-1",
            "测试符号",
            "自定义符号",
            json!({ "id": "s-1" }),
        )
        .unwrap();
        std::fs::write(root.join("keep.txt"), b"note").unwrap();

        let items = list_in(&root);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, "symbol");
        assert_eq!(items[0].id, "s-1");
        assert_eq!(items[0].name, "测试符号");
        assert!(items[0].note.contains("自定义符号"));
        assert!(items[0].path.is_file());

        let file = path.file_name().unwrap().to_str().unwrap().to_string();
        let (snapshot, loaded) = load_in(&root, &file).unwrap();
        assert_eq!(snapshot.payload["id"], "s-1");
        assert_eq!(loaded, path);

        let (count, _) = empty_in(&root).unwrap();
        assert_eq!(count, 1);
        assert!(list_in(&root).is_empty());
        assert!(root.join("keep.txt").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_path_escape() {
        let root = temp("safe");
        assert!(load_in(&root, "../outside.json").is_err());
        assert!(purge_file("../outside").is_err());
        assert!(safe_file("a/b.json").is_err());
        assert!(safe_file("ok.json").is_ok());
    }
}
