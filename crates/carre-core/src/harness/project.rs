//! 项目：电气数据的隔离单位。
//!
//! 一个项目 = 一次装车开发（一个车型 / 一个阶段）。**线束、器件、电源分配都属
//! 于某个项目**，项目之间不共用任何文件 —— 隔离靠目录，不靠「处处记得过滤」。
//!
//! ```text
//! carre/data/harness/
//! ├── projects.json     项目清单（**唯一的全局文件**）
//! ├── .trash/           删掉的项目（整个目录挪进来）
//! └── p-0001/           一个项目一棵子树
//!     ├── index.json    本项目线束清单
//!     ├── devices.json  本项目器件
//!     ├── power.json    本项目电源分配
//!     ├── .trash/       本项目删掉的线束
//!     └── h-0001/       线束（结构与项目化之前完全一样）
//! ```
//!
//! 三条定死的规矩（`docs/harness-architecture.md` §14）：
//!
//! 1. **项目必须先存在**。没有项目就进不到线束 / 器件 / 电源；「未归类」这个状态
//!    刻意不存在 —— 空值分支是最容易出 bug 的地方，能一次性消掉就值得改。
//! 2. **id 仍全局唯一**。`h-0001` 不按项目重置，所以 `配对件` 里的
//!    `h-0002/c-0001` 一个字节都不用改；按 id 找目录只是多扫几个项目目录。
//! 3. **复用只能派生（复制），不能共享**。两个项目引同一条线束，改一边另一边
//!    跟着变 —— 那是比缺项目更严重的污染。所以这里只有 `derive`，没有 `link`。
//!
//! 项目自己的名称 / 代号只存在 `projects.json` 里，**不在项目目录里再存一份**
//! （§6 的「能算出来的一个字节都不存」）：两份必然有一天对不上，而对不上时
//! 没人知道该信哪份。目录名只是 id，读名字一律走清单。

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::*;

/// 一个项目（`projects.json` 的一行）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Project {
    /// 内部 id（`p-0001`），**永不改** —— 目录名就是它。
    pub id: String,
    /// 代号（`P01`），显示用，可改。项目内唯一。
    pub code: String,
    pub name: String,
    pub note: String,
    /// 建立日期（`2026-12-09`），只记不判。
    pub created: String,
}

impl Project {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "id": self.id,
            "代号": self.code,
            "名称": self.name,
            "备注": self.note,
            "建立": self.created,
        })
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let id = text_at(value, "id");
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            code: text_at(value, "代号"),
            name: text_at(value, "名称"),
            note: text_at(value, "备注"),
            created: text_at(value, "建立"),
        })
    }

    /// 界面上那一行：`P01 · XX 车型 门线束`。
    pub fn label(&self) -> String {
        match (self.code.is_empty(), self.name.is_empty()) {
            (false, false) => format!("{} · {}", self.code, self.name),
            (false, true) => self.code.clone(),
            (true, false) => self.name.clone(),
            (true, true) => self.id.clone(),
        }
    }
}

/// `harness/projects.json`。
pub fn projects_path() -> PathBuf {
    harness_root().join("projects.json")
}

/// 项目目录：`harness/p-0001/`。
pub fn project_dir(project: &str) -> PathBuf {
    harness_root().join(project)
}

/// 全部项目。**读不出来就当空**（第一次用就是没有，与清单 / 器件同口径）。
pub fn load_projects() -> Vec<Project> {
    let Ok(text) = std::fs::read_to_string(projects_path()) else {
        return Vec::new();
    };
    let Ok(doc) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    list_at(&doc, "项目")
        .iter()
        .filter_map(Project::from_json)
        .collect()
}

pub fn save_projects(projects: &mut [Project]) -> Result<(), String> {
    projects.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    let doc = serde_json::json!({
        "项目": projects.iter().map(Project::to_json).collect::<Vec<_>>(),
    });
    let text =
        serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化项目清单失败：{e}"))?;
    std::fs::create_dir_all(harness_root()).map_err(|e| format!("线束根目录建不出来：{e}"))?;
    crate::catalog::write_atomic(&projects_path(), text.as_bytes())
}

pub fn find_project(project: &str) -> Option<Project> {
    load_projects().into_iter().find(|item| item.id == project)
}

pub fn project_exists(project: &str) -> bool {
    find_project(project).is_some()
}

/// 写操作的前置校验：项目必须真的在清单里。
///
/// 为什么读不查、写要查：读一个不存在的项目得到空数据是安全的降级；
/// 写进去就成了「一堆没人认领的线束」，而且下次启动谁也不会去看那棵目录。
pub fn require_project(project: &str) -> Result<(), String> {
    if project.trim().is_empty() {
        return Err("没有选中项目：电气数据都挂在项目下，先建一个项目".to_string());
    }
    if !project_exists(project.trim()) {
        return Err(format!("项目 {} 不在清单里", project.trim()));
    }
    Ok(())
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// 建一个空项目。
pub fn create_project(code: &str, name: &str, note: &str) -> Result<Project, String> {
    let code = code.trim();
    if code.is_empty() {
        return Err("项目代号不能空（P01 / X01）".to_string());
    }
    if name.trim().is_empty() {
        return Err("项目名称不能空：写车型或阶段，方便以后认（P01 是谁）".to_string());
    }
    let mut all = load_projects();
    if all.iter().any(|item| item.code.eq_ignore_ascii_case(code)) {
        return Err(format!("代号 {code} 已经有一个项目了"));
    }
    let id = next_id(all.iter().map(|item| item.id.as_str()), "p-");
    let project = Project {
        id: id.clone(),
        code: code.to_string(),
        name: name.trim().to_string(),
        note: note.trim().to_string(),
        created: today(),
    };
    std::fs::create_dir_all(project_dir(&id)).map_err(|e| format!("项目目录建不出来：{e}"))?;
    all.push(project.clone());
    save_projects(&mut all)?;
    Ok(project)
}

/// 改一个项目的代号 / 名称 / 备注（id 不可改）。
pub fn update_project(row: Project) -> Result<Project, String> {
    let mut all = load_projects();
    if !all.iter().any(|item| item.id == row.id) {
        return Err(format!("项目 {} 不在清单里", row.id));
    }
    let code = row.code.trim();
    if code.is_empty() {
        return Err("项目代号不能空".to_string());
    }
    if all
        .iter()
        .any(|item| item.id != row.id && item.code.eq_ignore_ascii_case(code))
    {
        return Err(format!("代号 {code} 已经有一个项目了"));
    }
    // 名字不许清空：清空之后下拉里只剩一个代号，几天后就没人记得 P02 是什么
    if row.name.trim().is_empty() {
        return Err("项目名称不能空".to_string());
    }
    let saved = Project {
        code: code.to_string(),
        name: row.name.trim().to_string(),
        note: row.note.trim().to_string(),
        ..row
    };
    if let Some(slot) = all.iter_mut().find(|item| item.id == saved.id) {
        *slot = saved.clone();
    }
    save_projects(&mut all)?;
    Ok(saved)
}

/// 删一个项目：**整个目录挪进 `harness/.trash/`**，不直接删（AGENTS §0 第三条）。
///
/// 挪走的同时往快照里放一份 `.project.json`：项目清单里那一行下面就被移掉了，
/// 不存一份的话还原出来只剩目录名（「P02 · 某某车型」变成「p-0002」，人不敢认）。
/// 见 `recycle.rs`。
pub fn delete_project(id: &str) -> Result<PathBuf, String> {
    require_project(id)?;
    let dir = project_dir(id);
    let trash = harness_root().join(".trash");
    std::fs::create_dir_all(&trash).map_err(|e| format!("回收目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let target = trash.join(format!("{id}-{stamp}"));
    if dir.is_dir() {
        std::fs::rename(&dir, &target).map_err(|e| format!("项目挪进回收目录失败：{e}"))?;
    }
    if let Some(project) = find_project(id) {
        let text = serde_json::to_string_pretty(&project.to_json())
            .map_err(|e| format!("序列化项目失败：{e}"))?;
        crate::catalog::write_atomic(&target.join(".project.json"), text.as_bytes())?;
    }
    let mut all = load_projects();
    all.retain(|item| item.id != id);
    save_projects(&mut all)?;
    Ok(target)
}

/// 从已有项目派生一个新项目：**复制目录 + 重新分配线束 id**。
///
/// 为什么必须重新分配 id：派生 = 两份独立的数据。id 复制过去以后，
/// 「按 id 找目录」会有两个结果，配对（`h-0002/c-0001`）也会指到源项目那条。
/// 线束号（`HX-0101`）**保持不变** —— 新项目的图还没出，人正是照着老编号认的；
/// 要改是一个一个改，不能替人决定。
///
/// 复制时跳过 `.trash`：派生要的是「现在这套设计」，不是删掉的东西。
///
/// 返回（新项目, 复制了几条线束）。
pub fn derive_project(from: &str, code: &str, name: &str) -> Result<(Project, usize), String> {
    require_project(from)?;
    let project = create_project(code, name, &format!("派生自 {}", from))?;
    let src = project_dir(from);
    let dst = project_dir(&project.id);
    copy_tree(&src, &dst, &[".trash"])?;

    // 老 id → 新 id。必须先算完再改文件：改到一半时新 id 可能撞上还没改的老 id。
    let mut old_heads = load_index(&project.id);
    if old_heads.is_empty() {
        return Ok((project, 0));
    }
    let mut taken: Vec<String> = all_harness_ids();
    let mut map: Vec<(String, String)> = Vec::new();
    for head in &old_heads {
        let id = next_id(taken.iter().map(String::as_str), "h-");
        taken.push(id.clone());
        map.push((head.id.clone(), id));
    }

    // 目录改名 + meta 里的 id / 配对件前缀
    for (old, new) in &map {
        let from_dir = dst.join(old);
        let to_dir = dst.join(new);
        if from_dir.is_dir() {
            std::fs::rename(&from_dir, &to_dir)
                .map_err(|e| format!("派生时线束目录改名失败（{old} → {new}）：{e}"))?;
        }
        rewrite_meta(&to_dir, new, &map)?;
    }

    // 清单一并换新 id（`save_index` 会重排）
    for head in old_heads.iter_mut() {
        if let Some((_, new)) = map.iter().find(|(old, _)| *old == head.id) {
            head.id = new.clone();
        }
    }
    save_index(&project.id, &mut old_heads)?;
    Ok((project, map.len()))
}

/// 派生时改一份 `meta.json`：换 id，并把**指向本项目的**配对件前缀换成新 id。
///
/// 注意看的是配对件的**前半段**（被指的那条线束），不是这个文件自己的 id：
/// 一份文件里可能指着同项目的另一条线束（跨束配对），那条也该换。
///
/// 指向别的项目的引用在这里原样留着（项目内隔离下不该存在），让 `mate_problems`
/// 去报 —— 不在这里猜。
fn rewrite_meta(dir: &Path, new_id: &str, map: &[(String, String)]) -> Result<(), String> {
    let path = dir.join("meta.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(());
    };
    let Ok(mut doc) = serde_json::from_str::<Value>(&text) else {
        return Ok(());
    };
    doc["id"] = Value::String(new_id.to_string());
    if let Some(items) = doc.get_mut("接插件").and_then(Value::as_array_mut) {
        for item in items {
            let Some(mate) = item.get("配对件").and_then(Value::as_str) else {
                continue;
            };
            let Some((head, tail)) = mate.split_once('/') else {
                continue;
            };
            if let Some((_, renamed)) = map.iter().find(|(old, _)| old == head) {
                item["配对件"] = Value::String(format!("{renamed}/{tail}"));
            }
        }
    }
    let out =
        serde_json::to_string_pretty(&doc).map_err(|e| format!("派生时序列化线束失败：{e}"))?;
    crate::catalog::write_atomic(&path, out.as_bytes())
}

/// 全部项目下所有线束的 id（`next_id` 用它保证 id 全局唯一）。
pub fn all_harness_ids() -> Vec<String> {
    load_projects()
        .iter()
        .flat_map(|project| load_index(&project.id).into_iter().map(|head| head.id))
        .collect()
}

/// 把所有项目里重复的线束 id 找出来（启动时检查一次）。
///
/// 重复只有一种来源：**手工拷了整个项目目录**（做「派生」时最常见的手法）。
/// 不检查的后果不是报错，而是「按 id 找线束」有时找到这一份、有时那一份 ——
/// 打开的是同一条线束，改的却是另一个项目。
pub fn duplicate_harness_ids() -> Vec<String> {
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for project in load_projects() {
        for head in load_index(&project.id) {
            *seen.entry(head.id).or_insert(0) += 1;
        }
    }
    seen.into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(id, count)| {
            format!(
                "线束 id {id} 在 {count} 个项目里重复：多半是手工复制过项目目录，请联系维护者清理"
            )
        })
        .collect()
}

/// 旧布局 → 项目化布局。**幂等**：`projects.json` 存在就什么都不做。
///
/// 老版本把 6 条线束直接摊在 `harness/` 下。启动时自动收进 `p-0001`：
/// 不弹框问名字（大部分人说不出「默认项目该叫什么」，弹框只会卡住启动），
/// 名字取数据根目录名，之后在界面里改。
///
/// 返回迁移建出来的项目（没迁移则 `None`），只用于启动日志。
pub fn migrate_legacy() -> Option<Project> {
    if projects_path().exists() {
        return None;
    }
    let root = harness_root();
    let Ok(entries) = std::fs::read_dir(&root) else {
        return None;
    };
    let names: Vec<String> = entries
        .flatten()
        .map(|item| item.file_name().to_string_lossy().to_string())
        .collect();
    let legacy_harnesses: Vec<String> = names
        .iter()
        .filter(|name| name.starts_with("h-") && root.join(name).is_dir())
        .cloned()
        .collect();
    // 没有 index.json 也没有线束目录 = 全新的库，不需要迁移
    if legacy_harnesses.is_empty() && !root.join("index.json").is_file() {
        return None;
    }

    let name = crate::paths::base_dir()
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "默认项目".to_string());
    let project = Project {
        id: "p-0001".to_string(),
        code: "P01".to_string(),
        name,
        note: "旧数据自动收进来的".to_string(),
        created: today(),
    };
    let dir = project_dir(&project.id);
    if std::fs::create_dir_all(&dir).is_err() {
        return None;
    }

    // 清单先留一份：万一下一步搬不动，人还能照着它手工恢复
    let backup = root.join(".migrate_backup");
    let _ = std::fs::create_dir_all(&backup);
    let _ = std::fs::copy(root.join("index.json"), backup.join("index.json"));

    for name in ["index.json", "devices.json", "power.json", ".trash"] {
        let from = root.join(name);
        if from.exists() {
            let _ = std::fs::rename(&from, dir.join(name));
        }
    }
    for id in legacy_harnesses {
        let _ = std::fs::rename(root.join(&id), dir.join(&id));
    }

    let mut all = load_projects();
    all.push(project.clone());
    let _ = save_projects(&mut all);
    Some(project)
}

/// 递归复制目录（`skip` 里的名字整枝跳过）。
fn copy_tree(from: &Path, to: &Path, skip: &[&str]) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("派生时建目录失败：{e}"))?;
    let entries =
        std::fs::read_dir(from).map_err(|e| format!("派生时读不到 {}：{e}", from.display()))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if skip.contains(&name.as_str()) {
            continue;
        }
        let src = entry.path();
        let dst = to.join(&name);
        if src.is_dir() {
            copy_tree(&src, &dst, skip)?;
        } else if std::fs::copy(&src, &dst).is_err() {
            return Err(format!("派生时复制 {} 失败", src.display()));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
