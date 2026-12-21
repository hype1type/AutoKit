//! 项目：电气数据的隔离单位（`harness/projects.json`）。
//!
//! 这一层只做四件事：列、建（含派生）、改名、删。**规则全在 core**
//! （`carre_core::harness::project`）：代号唯一、目录归属、派生时换 id、
//! 删项目挪回收站 —— 这些换一个入口还得一模一样地跑一遍。
//!
//! 单独一个文件是因为 `harness.rs` 已经贴着 800 行（AGENTS §1.2），而项目这一块
//! 是新的：以后还会长（归档、导入导出一个项目）。

use serde::{Deserialize, Serialize};

use carre_core::harness::{self, Project};

use crate::error::{invalid, CmdResult};

/// 一个项目 + 它的数据规模。
///
/// `harnesses` / `devices` 是**现算的**（读本项目清单与器件表），不落盘：
/// 存一份计数就必然有一天和真实条数对不上，而项目下拉里那个数字没人会去核。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRow {
    pub id: String,
    pub code: String,
    pub name: String,
    pub note: String,
    pub created: String,
    pub harnesses: usize,
    pub devices: usize,
}

impl ProjectRow {
    fn of(project: &Project) -> Self {
        Self {
            id: project.id.clone(),
            code: project.code.clone(),
            name: project.name.clone(),
            note: project.note.clone(),
            created: project.created.clone(),
            harnesses: harness::load_index(&project.id).len(),
            devices: harness::load_devices(&project.id).len(),
        }
    }

    /// 界面传回来的（改代号 / 名称 / 备注时用，统计字段忽略）。
    fn into_project(self) -> Project {
        Project {
            id: self.id,
            code: self.code,
            name: self.name,
            note: self.note,
            created: self.created,
        }
    }
}

/// 项目下拉要的全部：清单 + 数据层面的问题。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectsDoc {
    pub projects: Vec<ProjectRow>,
    /// 启动检查出来的问题（现在是「线束 id 跨项目重复」）。空 = 没事。
    pub problems: Vec<String>,
}

/// 列项目（顺手把旧布局迁移一次）。
///
/// 迁移放在这里而不是只在启动时做，是因为**界面第一件事就是问有哪些项目**：
/// 如果启动钩子没跑（测试、或者以后换启动方式），这里补一次也不会出现
/// 「磁盘上有 6 条线束，界面说一个项目都没有」。
pub fn projects() -> ProjectsDoc {
    harness::migrate_legacy();
    ProjectsDoc {
        projects: harness::load_projects()
            .iter()
            .map(ProjectRow::of)
            .collect(),
        problems: harness::duplicate_harness_ids(),
    }
}

/// 建项目。`from` 非空 = 从那个项目**派生**（复制 + 换 id，不是共享）。
pub fn create(code: &str, name: &str, note: &str, from: &str) -> CmdResult<ProjectsDoc> {
    if from.trim().is_empty() {
        harness::create_project(code, name, note).map_err(invalid_owned)?;
    } else {
        harness::derive_project(from.trim(), code, name).map_err(invalid_owned)?;
    }
    Ok(projects())
}

/// 改代号 / 名称 / 备注。
pub fn save(row: ProjectRow) -> CmdResult<ProjectsDoc> {
    harness::update_project(row.into_project()).map_err(invalid_owned)?;
    Ok(projects())
}

/// 删项目：整个目录挪进 `harness/.trash/`，清单里去掉。
pub fn delete(id: &str) -> CmdResult<ProjectsDoc> {
    harness::delete_project(id.trim()).map_err(invalid_owned)?;
    Ok(projects())
}

fn invalid_owned(what: String) -> String {
    invalid(&what)
}

#[tauri::command]
pub fn harness_projects() -> CmdResult<ProjectsDoc> {
    Ok(projects())
}

#[tauri::command]
pub fn harness_project_create(
    code: String,
    name: String,
    note: String,
    from: String,
) -> CmdResult<ProjectsDoc> {
    create(&code, &name, &note, &from)
}

#[tauri::command]
pub fn harness_project_save(row: ProjectRow) -> CmdResult<ProjectsDoc> {
    save(row)
}

#[tauri::command]
pub fn harness_project_delete(id: String) -> CmdResult<ProjectsDoc> {
    delete(&id)
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
