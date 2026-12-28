//! 绘制图纸 JSON 存储：每张图一个文件，另存 `index.json` 摘要。

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::model::{SchematicPage, SchematicPageSummary, PAPER_A3_LANDSCAPE};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct SchematicIndex {
    pages: Vec<SchematicPageSummary>,
}

pub fn schematic_dir() -> PathBuf {
    crate::paths::json_dir().join("schematic")
}

fn index_path(dir: &Path) -> PathBuf {
    dir.join("index.json")
}

fn page_path(dir: &Path, id: &str) -> Result<PathBuf, String> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(format!("图纸 id 不合法：{id}"));
    }
    Ok(dir.join(format!("{id}.json")))
}

fn load_index_at(dir: &Path) -> SchematicIndex {
    let text = fs::read_to_string(index_path(dir)).unwrap_or_default();
    serde_json::from_str::<SchematicIndex>(&text).unwrap_or_default()
}

fn save_index_at(dir: &Path, mut index: SchematicIndex) -> Result<(), String> {
    index
        .pages
        .sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.id.cmp(&b.id)));
    fs::create_dir_all(dir).map_err(|e| format!("图纸目录建不出来：{e}"))?;
    let text = serde_json::to_string_pretty(&index)
        .map_err(|e| format!("序列化图纸索引失败：{e}"))?;
    crate::catalog::write_atomic(&index_path(dir), text.as_bytes())
}

pub fn list(project: &str) -> Vec<SchematicPageSummary> {
    list_at(&schematic_dir(), project)
}

fn list_at(dir: &Path, project: &str) -> Vec<SchematicPageSummary> {
    let index = load_index_at(dir);
    let mut rows: Vec<SchematicPageSummary> = index
        .pages
        .into_iter()
        .filter(|row| row.project_id == project)
        .filter(|row| page_path(dir, &row.id).map(|p| p.is_file()).unwrap_or(false))
        .collect();
    if rows.is_empty() {
        rows = scan_pages(dir, project);
    }
    rows.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.id.cmp(&b.id)));
    rows
}

fn scan_pages(dir: &Path, project: &str) -> Vec<SchematicPageSummary> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || path.file_name().and_then(|n| n.to_str()) == Some("index.json") {
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(page) = serde_json::from_str::<SchematicPage>(&text) else {
            continue;
        };
        if page.project_id == project {
            rows.push(SchematicPageSummary::of(&page));
        }
    }
    rows
}

pub fn load(project: &str, id: &str) -> Result<SchematicPage, String> {
    load_at(&schematic_dir(), project, id)
}

fn load_at(dir: &Path, project: &str, id: &str) -> Result<SchematicPage, String> {
    let path = page_path(dir, id.trim())?;
    let text = fs::read_to_string(&path).map_err(|_| format!("图纸不存在：{}", id.trim()))?;
    let mut page: SchematicPage =
        serde_json::from_str(&text).map_err(|e| format!("图纸文件解析失败：{e}"))?;
    page.normalize();
    if page.project_id != project {
        return Err(format!("图纸 {} 不属于当前项目", id.trim()));
    }
    Ok(page)
}

pub fn save(project: &str, page: SchematicPage) -> Result<SchematicPage, String> {
    require_project(project)?;
    save_at(&schematic_dir(), project, page)
}

fn save_at(dir: &Path, project: &str, mut page: SchematicPage) -> Result<SchematicPage, String> {
    if page.project_id.is_empty() {
        page.project_id = project.to_string();
    }
    if page.project_id != project {
        return Err("图纸所属项目与当前项目不一致".to_string());
    }
    page.normalize();
    let mut index = load_index_at(dir);
    if page.id.is_empty() {
        page.id = next_page_id(&index);
    } else if !index.pages.iter().any(|row| row.id == page.id) {
        // 索引丢失时也不要复用已有文件 id 之外的空洞；允许显式 id。
        if page_path(dir, &page.id)?.is_file() {
            let existing = load_at(dir, project, &page.id)?;
            if existing.project_id != project {
                return Err(format!("图纸 id 已被其他项目占用：{}", page.id));
            }
        }
    }
    if page.name.is_empty() {
        page.name = "未命名原理图".to_string();
    }
    if page.paper.is_empty() {
        page.paper = PAPER_A3_LANDSCAPE.to_string();
    }
    page.updated_at = crate::page::now_text();
    let path = page_path(dir, &page.id)?;
    fs::create_dir_all(dir).map_err(|e| format!("图纸目录建不出来：{e}"))?;
    let text =
        serde_json::to_string_pretty(&page).map_err(|e| format!("序列化图纸失败：{e}"))?;
    crate::catalog::write_atomic(&path, text.as_bytes())?;
    let summary = SchematicPageSummary::of(&page);
    index.pages.retain(|row| row.id != page.id);
    index.pages.push(summary);
    save_index_at(dir, index)?;
    Ok(page)
}

fn next_page_id(index: &SchematicIndex) -> String {
    crate::harness::next_id(
        index.pages.iter().map(|row| row.id.as_str()),
        "sch-",
    )
}

fn require_project(project: &str) -> Result<(), String> {
    if project.trim().is_empty() {
        return Err("还没有选中项目".to_string());
    }
    if !crate::harness::load_projects()
        .iter()
        .any(|item| item.id == project)
    {
        return Err(format!("项目不存在：{project}"));
    }
    Ok(())
}

pub fn delete(project: &str, id: &str) -> Result<(), String> {
    delete_at(
        &schematic_dir(),
        &crate::paths::data_dir().join(".trash").join("schematic"),
        project,
        id,
    )
}

fn delete_at(dir: &Path, trash: &Path, project: &str, id: &str) -> Result<(), String> {
    let page = load_at(dir, project, id)?;
    let source = page_path(dir, &page.id)?;
    fs::create_dir_all(trash).map_err(|e| format!("回收目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f");
    let target = trash.join(format!("{}-{}.json", page.id, stamp));
    fs::rename(&source, &target).map_err(|e| format!("图纸挪进回收站失败：{e}"))?;
    let mut index = load_index_at(dir);
    index.pages.retain(|row| row.id != page.id);
    save_index_at(dir, index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "carre-schematic-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&dir).expect("建临时目录");
        dir
    }

    #[test]
    fn save_list_load_and_delete_page() {
        let dir = temp_dir("store");
        let trash = temp_dir("trash");
        let mut page = SchematicPage::default();
        page.project_id = "p-1".to_string();
        page.name = " 主控制回路 ".to_string();
        let saved = save_at(&dir, "p-1", page).expect("保存");
        assert!(saved.id.starts_with("sch-"));
        assert_eq!(saved.name, "主控制回路");
        let rows = list_at(&dir, "p-1");
        assert_eq!(rows.len(), 1);
        assert!(list_at(&dir, "p-2").is_empty());
        let loaded = load_at(&dir, "p-1", &saved.id).expect("读取");
        assert_eq!(loaded.id, saved.id);
        delete_at(&dir, &trash, "p-1", &saved.id).expect("删除");
        assert!(load_at(&dir, "p-1", &saved.id).is_err());
        assert!(fs::read_dir(&trash).expect("读回收站").next().is_some());
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(trash);
    }

    #[test]
    fn other_project_cannot_load_page() {
        let dir = temp_dir("isolation");
        let mut page = SchematicPage::default();
        page.project_id = "p-1".to_string();
        let saved = save_at(&dir, "p-1", page).expect("保存");
        assert!(load_at(&dir, "p-2", &saved.id).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}