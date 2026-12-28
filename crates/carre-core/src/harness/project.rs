//! 项目：电气数据的隔离单位（数据库模式）。
//!
//! 一个项目 = 一次装车开发（一个车型 / 一个阶段）。项目清单、器件、电源、线束
//! 都存在 `carre/data/autokit.db`，由 `project_id` 做逻辑隔离；删除时的回收站
//! 快照与旧版目录布局仍保留在 `carre/data/harness/.trash/`，便于恢复与兼容。
//!
//! 三条定死的规矩：
//! 1. 项目必须先存在，电气数据都挂在项目下；
//! 2. 线束 id 全局唯一（`h-0001`），跨项目引用不靠目录名；
//! 3. 复用只能派生（在数据库里复制当前设计并重新分配线束 id），不能共享。

use std::path::PathBuf;

use super::*;

/// 一个项目（`harness_project` 表的一行）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Project {
    /// 内部 id（`p-0001`），**永不改**。
    pub id: String,
    /// 代号（`P01`），显示用，可改。项目内唯一。
    pub code: String,
    pub name: String,
    pub note: String,
    /// 建立日期（`2026-12-09`），只记不判。
    pub created: String,
}

impl Project {
    pub(super) fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "代号": self.code,
            "名称": self.name,
            "备注": self.note,
            "建立": self.created,
        })
    }

    pub(super) fn from_json(value: &serde_json::Value) -> Option<Self> {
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

/// 旧文件位置 `harness/projects.json`（兼容导入 / 迁移检查）。
pub fn projects_path() -> PathBuf {
    harness_root().join("projects.json")
}

/// 项目目录（数据库模式下作为历史 / 回收站快照的虚拟根）。
pub fn project_dir(project: &str) -> PathBuf {
    harness_root().join(project)
}

/// 全部项目。
pub fn load_projects() -> Vec<Project> {
    db::load_projects()
}

pub fn save_projects(projects: &mut [Project]) -> Result<(), String> {
    db::save_projects(projects)
}

pub fn find_project(project: &str) -> Option<Project> {
    load_projects().into_iter().find(|item| item.id == project)
}

pub fn project_exists(project: &str) -> bool {
    find_project(project).is_some()
}

/// 写操作的前置校验：项目必须真的在清单里。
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
    db::create_project(code, name, note)
}

/// 改一个项目的代号 / 名称 / 备注（id 不可改）。
pub fn update_project(row: Project) -> Result<Project, String> {
    db::update_project(row)
}

/// 删一个项目：先导出完整快照到 `harness/.trash/`，再从数据库删除项目行。
pub fn delete_project(id: &str) -> Result<PathBuf, String> {
    require_project(id)?;
    let dir = project_dir(id);
    let trash = harness_root().join(".trash");
    std::fs::create_dir_all(&trash).map_err(|e| format!("回收目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let target = trash.join(format!("{id}-{stamp}"));
    let moved = if dir.is_dir() {
        std::fs::rename(&dir, &target).map_err(|e| format!("项目挪进回收目录失败：{e}"))?;
        true
    } else {
        std::fs::create_dir_all(&target).map_err(|e| format!("回收目录建不出来：{e}"))?;
        false
    };
    if let Err(err) = db::export_project_to_dir(id, &target) {
        if moved {
            let _ = std::fs::rename(&target, &dir);
        }
        return Err(err);
    }
    if let Err(err) = crate::schematic_editor::store::remove_project_pages(id) {
        return Err(format!("项目已导出快照，但移除项目图纸失败：{err}"));
    }
    if let Err(err) = db::delete_project_row(id) {
        // 项目行删失败：把刚才移走的图纸照快照补回来，别让项目与图纸脱节。
        let _ = crate::schematic_editor::store::import_project_pages(id, &target.join("schematic"));
        return Err(err);
    }
    Ok(target)
}

/// 从已有项目派生一个新项目：在数据库复制当前设计并重新分配线束 id。
pub fn derive_project(from: &str, code: &str, name: &str) -> Result<(Project, usize), String> {
    db::clone_project(from, code, name)
}

/// 全部项目下所有线束的 id（`next_id` 用它保证 id 全局唯一）。
pub fn all_harness_ids() -> Vec<String> {
    db::all_harness_ids()
}

/// 把所有项目里重复的线束 id 找出来（数据库主键已保证唯一）。
pub fn duplicate_harness_ids() -> Vec<String> {
    db::duplicate_harness_ids()
}

/// 旧布局 → 项目化目录布局的文件迁移。
///
/// 只负责把旧版本摊在 `harness/` 下的目录搬进 `p-0001/` 并写一份兼容
/// `projects.json`；真正的数据入库由启动时的 `db::init()` 完成。重复调用幂等。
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

    let mut all = db::file_projects();
    all.push(project.clone());
    let _ = db::write_projects_file(&mut all);
    Some(project)
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;