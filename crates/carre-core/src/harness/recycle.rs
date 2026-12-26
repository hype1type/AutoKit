//! 目录型回收站：删掉的**项目**与**线束**。
//!
//! 别的模块删的是「一份 json」，`core/trash.rs` 那套按文件还原就够了。线束和项目删的是
//! **一整个目录**（`h-0002/meta.json` + `pins/` + `wires/`，项目还有 `index.json`、
//! `devices.json`、`power.json`），所以单独一套：
//!
//! ```text
//! carre/data/harness/.trash/p-0002-20261214-195039.367/     ← 删掉的项目
//! carre/data/harness/p-0002/.trash/h-0002-20261214-195039.367/ ← 删掉的线束
//! ```
//!
//! 目录名是 `{原 id}-{%Y%m%d}-{%H%M%S%.3f}` —— id 本身带 `-`（`h-0002`），
//! 所以只能**从右往左**切两刀。
//!
//! 以前这里什么都不做：删了就只是一次 `rename`，界面上没有入口，想还原得进文件夹捞、
//! 想清掉得自己 `rm -rf`。现在补上「列 / 还原 / 彻底删 / 清空」四件事。
//!
//! 还原有一条硬规矩：**不覆盖**。目标 id 已被新线束（新项目）占用时另给一个号，
//! 并把 `meta.json` 里的 `id` 一起改过去 —— 否则两条线束同 id，配对件、导线端点
//! 全都会指错人，而且表面上一条错都不报。

use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use super::*;
use crate::catalog::write_atomic;

/// 项目快照里那行的元信息（删除时写进去的）。
///
/// 项目清单里那一行在删除的同时就被移掉了，快照里不存一份，还原出来就只剩目录名 ——
/// 「P02 · 某某车型」变成「p-0002」，人不敢认。
pub const META: &str = ".project.json";

pub const KIND_PROJECT: &str = "project";
pub const KIND_HARNESS: &str = "harness";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashEntry {
    /// `project` / `harness`
    pub kind: String,
    /// 快照目录名 —— 还原、彻底删都按它定位（不是 id：同一个 id 可能删过好几版）
    pub dir: String,
    /// 线束所属项目；项目快照本身为空串
    pub project: String,
    /// 原内部 id（`h-0002` / `p-0002`）
    pub id: String,
    /// 线束号 / 项目代号
    pub code: String,
    pub name: String,
    /// `2026-12-14 19:50`（认不出来就是空）
    pub time: String,
    /// 目录名里的原始时间戳，排序用
    pub stamp: String,
    pub bytes: u64,
    /// 项目快照里有几条线束；线束快照为 0
    pub harnesses: usize,
}

/// `h-0002-20261214-195039.367` → (`h-0002`, `2026-12-14 19:50`, `20261214-195039.367`)
///
/// 认不出来时 id 退回整串、时间为空：手工丢进 `.trash/` 的目录也照样列得出来。
pub fn split_dir(name: &str) -> (String, String, String) {
    let mut parts = name.rsplitn(3, '-');
    let clock = parts.next().unwrap_or_default();
    let day = parts.next().unwrap_or_default();
    let id = parts.next().unwrap_or_default();
    let digits = |text: &str, len: usize| {
        text.len() >= len && text[..len].bytes().all(|b| b.is_ascii_digit())
    };
    if id.is_empty() || day.len() != 8 || !digits(day, 8) || !digits(clock, 4) {
        return (name.to_string(), String::new(), String::new());
    }
    let time = format!(
        "{}-{}-{} {}:{}",
        &day[0..4],
        &day[4..6],
        &day[6..8],
        &clock[0..2],
        &clock[2..4]
    );
    (id.to_string(), time, format!("{day}-{clock}"))
}

fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        total += if meta.is_dir() {
            dir_size(&entry.path())
        } else {
            meta.len()
        };
    }
    total
}

/// 快照目录名只许是一层名字：不许 `..`、不许分隔符（防止清空时删到别处）。
fn safe_dir(dir: &str) -> Result<String, String> {
    let dir = dir.trim();
    if dir.is_empty() || dir.contains('/') || dir.contains('\\') || dir.contains("..") {
        return Err(format!("不像一个回收站目录名：{dir}"));
    }
    Ok(dir.to_string())
}

fn read_project_meta(snapshot: &Path, id: &str) -> Project {
    let fallback = || Project {
        id: id.to_string(),
        code: id.to_string(),
        name: String::new(),
        note: String::new(),
        created: String::new(),
    };
    let Ok(text) = std::fs::read_to_string(snapshot.join(META)) else {
        return fallback();
    };
    let Ok(doc) = serde_json::from_str::<Value>(&text) else {
        return fallback();
    };
    let mut project = Project::from_json(&doc).unwrap_or_else(fallback);
    project.id = id.to_string();
    project
}

/// 回收站里的全部快照：项目一批、每个项目下的线束一批。
pub fn list() -> Vec<TrashEntry> {
    let mut out = Vec::new();

    let root_trash = harness_root().join(".trash");
    for entry in std::fs::read_dir(&root_trash)
        .into_iter()
        .flatten()
        .flatten()
    {
        if !entry.path().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let (id, time, stamp) = split_dir(&name);
        let project = read_project_meta(&entry.path(), &id);
        out.push(TrashEntry {
            kind: KIND_PROJECT.to_string(),
            dir: name,
            project: String::new(),
            id: id.clone(),
            code: project.code,
            name: project.name,
            time,
            stamp,
            bytes: dir_size(&entry.path()),
            harnesses: load_index_in(&entry.path()).len(),
        });
    }

    for project in load_projects() {
        let trash = project_dir(&project.id).join(".trash");
        for entry in std::fs::read_dir(&trash).into_iter().flatten().flatten() {
            if !entry.path().is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let (id, time, stamp) = split_dir(&name);
            let head = Harness::load_at(&entry.path(), &id).ok();
            out.push(TrashEntry {
                kind: KIND_HARNESS.to_string(),
                dir: name,
                project: project.id.clone(),
                id: id.clone(),
                code: head
                    .as_ref()
                    .map(|item| item.code.clone())
                    .unwrap_or_default(),
                name: head
                    .as_ref()
                    .map(|item| item.name.clone())
                    .unwrap_or_default(),
                time,
                stamp,
                bytes: dir_size(&entry.path()),
                harnesses: 0,
            });
        }
    }

    // 新删的排前面；时间戳认不出来的（手工放进来的）垫底，按名字排
    out.sort_by(|a, b| b.stamp.cmp(&a.stamp).then(a.dir.cmp(&b.dir)));
    out
}

/// 读一个项目快照里的 `index.json`（只用来数「几条线束」）。
fn load_index_in(snapshot: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(snapshot.join("index.json")) else {
        return Vec::new();
    };
    let Ok(doc) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    doc.get("线束")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.get("id").and_then(Value::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// 还原一份快照，返回落地后的 id（撞号时会是一个新号）。
pub fn restore(kind: &str, project: &str, dir: &str) -> Result<String, String> {
    let dir = safe_dir(dir)?;
    match kind {
        KIND_PROJECT => restore_project(&dir),
        KIND_HARNESS => restore_harness(project, &dir),
        other => Err(format!("不认识的回收站类型：{other}")),
    }
}

fn restore_project(dir: &str) -> Result<String, String> {
    let trash = harness_root().join(".trash");
    let snapshot = trash.join(dir);
    if !snapshot.is_dir() {
        return Err(format!("回收站里已经没有 {dir} 了"));
    }
    let (original, _, _) = split_dir(dir);
    let all = load_projects();
    let taken: Vec<String> = all.iter().map(|item| item.id.clone()).collect();
    let id =
        if taken.iter().any(|item| item == &original) || harness_root().join(&original).is_dir() {
            next_id(taken.iter().map(String::as_str), "p-")
        } else {
            original
        };

    let target = harness_root().join(&id);
    if target.exists() {
        return Err(format!("{id} 目录已经存在，先手工确认一下再还原"));
    }
    std::fs::rename(&snapshot, &target).map_err(|e| format!("项目挪回来失败：{e}"))?;
    // 先读再删：代号与名称就在这份元信息里，删早了还原出来就只剩目录名
    let mut project = read_project_meta(&target, &id);
    // 它是给自己还原用的，不该留在项目目录里冒充业务文件
    let _ = std::fs::remove_file(target.join(META));

    project.id = id.clone();
    if let Err(err) = db::restore_project_snapshot(&project, &target) {
        let _ = std::fs::rename(&target, &snapshot);
        return Err(err);
    }
    Ok(id)
}

fn restore_harness(project: &str, dir: &str) -> Result<String, String> {
    if find_project(project).is_none() {
        return Err(format!("项目 {project} 不在清单里，线束没处放"));
    }
    let snapshot = project_dir(project).join(".trash").join(dir);
    if !snapshot.is_dir() {
        return Err(format!("回收站里已经没有 {dir} 了"));
    }
    let (original, _, _) = split_dir(dir);
    let target_dir = project_dir(project);
    // 线束 id 全局唯一：宁可换个号，也不能和别的项目里那条撞上
    let reused = target_dir.join(&original).exists()
        || all_harness_ids().iter().any(|item| item == &original);
    let id = if reused {
        next_id(all_harness_ids().iter().map(String::as_str), "h-")
    } else {
        original
    };

    let target = target_dir.join(&id);
    if target.exists() {
        return Err(format!("{project} 里已经有 {id} 了，先手工确认一下再还原"));
    }
    std::fs::rename(&snapshot, &target).map_err(|e| format!("线束挪回来失败：{e}"))?;

    let meta_path = target.join("meta.json");
    if reused {
        // 换号了：meta 里的 id 必须跟着改，否则目录叫 h-0007、文件里写 h-0002
        let text =
            std::fs::read_to_string(&meta_path).map_err(|e| format!("读不到 meta.json：{e}"))?;
        let mut doc: Value =
            serde_json::from_str(&text).map_err(|e| format!("meta.json 坏了：{e}"))?;
        doc["id"] = Value::String(id.clone());
        let out = serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化失败：{e}"))?;
        write_atomic(&meta_path, out.as_bytes())?;
    }

    let harness = Harness::load_at(&target, &id)?;
    if let Err(err) = db::restore_harness_snapshot(project, &harness, &target) {
        let _ = std::fs::rename(&target, &snapshot);
        return Err(err);
    }
    Ok(id)
}

/// 彻底删掉一份快照（**不可恢复**，界面上必须先确认）。
pub fn purge(kind: &str, project: &str, dir: &str) -> Result<(), String> {
    let dir = safe_dir(dir)?;
    let path = match kind {
        KIND_PROJECT => harness_root().join(".trash").join(&dir),
        KIND_HARNESS => project_dir(project).join(".trash").join(&dir),
        other => return Err(format!("不认识的回收站类型：{other}")),
    };
    if !path.exists() {
        return Ok(());
    }
    std::fs::remove_dir_all(&path).map_err(|e| format!("删不掉 {}：{e}", path.display()))
}

/// 清空一栏：`project` 为空串 = 不按项目过滤（全部项目一起清）。
///
/// 只删**目录**（本模块认的那种），`.trash/` 里手工放的说明文件不碰。
pub fn empty(kind: &str, project: &str) -> Result<(usize, u64), String> {
    let entries: Vec<TrashEntry> = list()
        .into_iter()
        .filter(|item| item.kind == kind && (project.is_empty() || item.project == project))
        .collect();
    let mut count = 0;
    let mut bytes = 0;
    let mut first_err: Option<String> = None;
    for item in &entries {
        match purge(&item.kind, &item.project, &item.dir) {
            Ok(()) => {
                count += 1;
                bytes += item.bytes;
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
        Some(err) => Err(format!("清掉 {count} 份，还有删不掉的：{err}")),
        None => Ok((count, bytes)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_dir_cuts_from_the_right() {
        // id 里本身带 `-`，只能从右往左切两刀
        let (id, time, stamp) = split_dir("h-0002-20261214-195039.367");
        expect_eq(id, "h-0002");
        expect_eq(time, "2026-12-14 19:50");
        expect_eq(stamp, "20261214-195039.367");
    }

    #[test]
    fn split_dir_falls_back_for_hand_made_dirs() {
        let (id, time, stamp) = split_dir("随便放的一个目录");
        expect_eq(id, "随便放的一个目录");
        expect_eq(time, "");
        expect_eq(stamp, "");
    }

    fn expect_eq(actual: String, expected: &str) {
        assert_eq!(actual, expected);
    }

    #[test]
    fn safe_dir_rejects_escapes() {
        assert!(safe_dir("../..").is_err());
        assert!(safe_dir("a/b").is_err());
        assert!(safe_dir("").is_err());
        assert!(safe_dir("h-0002-20261214-195039.367").is_ok());
    }
}
