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

pub(crate) fn save_at_for_trash(
    dir: &Path,
    project: &str,
    page: SchematicPage,
) -> Result<SchematicPage, String> {
    save_at(dir, project, page)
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
        page.id = next_page_id(&index, dir)?;
    } else {
        let path = page_path(dir, &page.id)?;
        if path.is_file() {
            let existing = load_at(dir, project, &page.id).map_err(|_| {
                format!("图纸 id 已被其他项目占用或文件损坏：{}", page.id)
            })?;
            let _ = existing;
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

fn next_page_id(index: &SchematicIndex, dir: &Path) -> Result<String, String> {
    let mut used: Vec<String> = index
        .pages
        .iter()
        .map(|row| row.id.clone())
        .collect();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if !entry.path().is_file() {
                continue;
            }
            if entry.path().extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            if let Some(stem) = entry.path().file_stem().and_then(|stem| stem.to_str()) {
                if stem.starts_with("sch-") {
                    used.push(stem.to_string());
                }
            }
        }
    }
    Ok(crate::harness::next_id(used.iter().map(String::as_str), "sch-"))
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

/// 把项目的图纸导出进项目快照目录（`<snapshot>/schematic/`）。
pub fn export_project_pages(project: &str, dir: &Path) -> Result<usize, String> {
    let rows = list(project);
    if rows.is_empty() {
        return Ok(0);
    }
    fs::create_dir_all(dir).map_err(|e| format!("图纸快照目录建不出来：{e}"))?;
    let mut summaries = Vec::new();
    for row in &rows {
        let page = load(project, &row.id)?;
        let text =
            serde_json::to_string_pretty(&page).map_err(|e| format!("序列化图纸失败：{e}"))?;
        crate::catalog::write_atomic(&dir.join(format!("{}.json", page.id)), text.as_bytes())?;
        summaries.push(SchematicPageSummary::of(&page));
    }
    let doc = SchematicIndex { pages: summaries };
    let text = serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化图纸索引失败：{e}"))?;
    crate::catalog::write_atomic(&dir.join("index.json"), text.as_bytes())?;
    Ok(rows.len())
}

/// 从项目快照目录导回图纸：项目 id 按落地后的 id 重写，撞号就分配新图纸 id。
pub fn import_project_pages(project: &str, dir: &Path) -> Result<usize, String> {
    import_project_pages_mapped(&schematic_dir(), project, dir, None)
}

fn import_project_pages_mapped(
    store_dir: &Path,
    project: &str,
    dir: &Path,
    harness_map: Option<&std::collections::BTreeMap<String, String>>,
) -> Result<usize, String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(0);
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("json"))
        .filter(|path| path.file_name().and_then(|name| name.to_str()) != Some("index.json"))
        .collect();
    files.sort();
    let mut count = 0usize;
    for path in files {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(mut page) = serde_json::from_str::<SchematicPage>(&text) else {
            continue;
        };
        page.project_id = project.to_string();
        if let Some(map) = harness_map {
            page.harness_id = map
                .get(&page.harness_id)
                .cloned()
                .unwrap_or_default();
        }
        page.normalize();
        let id_path = if page.id.is_empty() {
            None
        } else {
            page_path(store_dir, &page.id).ok()
        };
        if id_path.map(|item| item.is_file()).unwrap_or(false) {
            page.id.clear();
        }
        save_at(store_dir, project, page)?;
        count += 1;
    }
    Ok(count)
}

/// 项目派生时复制图纸：图纸换新 id、项目改新项目，线束 id 按派生映射重写。
pub fn copy_project_pages(
    from: &str,
    to: &str,
    harness_map: &std::collections::BTreeMap<String, String>,
) -> Result<usize, String> {
    let rows = list(from);
    let store_dir = schematic_dir();
    let mut count = 0usize;
    for row in rows {
        let mut page = load(from, &row.id)?;
        page.id.clear();
        page.project_id = to.to_string();
        page.harness_id = harness_map
            .get(&page.harness_id)
            .cloned()
            .unwrap_or_default();
        save_at(&store_dir, to, page)?;
        count += 1;
    }
    Ok(count)
}

/// 删除项目前，把已导出过快照的图纸从正式存储里移除（不单独进图纸回收站）。
pub fn remove_project_pages(project: &str) -> Result<usize, String> {
    let dir = schematic_dir();
    let rows = list(project);
    for row in &rows {
        let path = page_path(&dir, &row.id)?;
        if path.is_file() {
            fs::remove_file(&path).map_err(|e| format!("移除项目图纸失败：{e}"))?;
        }
    }
    let mut index = load_index_at(&dir);
    let before = index.pages.len();
    index.pages.retain(|row| row.project_id != project);
    if before != index.pages.len() || !rows.is_empty() {
        save_index_at(&dir, index)?;
    }
    Ok(rows.len())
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
    fn next_id_skips_existing_unindexed_file_and_blocks_foreign_id() {
        let dir = temp_dir("ids");
        let mut first = SchematicPage::default();
        first.project_id = "p-1".to_string();
        let saved = save_at(&dir, "p-1", first).expect("保存");
        // 索引丢了也不能复用磁盘上已有文件的 id。
        let _ = fs::remove_file(index_path(&dir));
        let mut second = SchematicPage::default();
        second.project_id = "p-1".to_string();
        let saved2 = save_at(&dir, "p-1", second).expect("保存第二张");
        assert_ne!(saved2.id, saved.id);
        // 其他项目不能借同 id 覆盖 p-1 的图纸。
        let mut foreign = SchematicPage::default();
        foreign.id = saved.id.clone();
        foreign.project_id = "p-2".to_string();
        let err = save_at(&dir, "p-2", foreign).expect_err("应阻止覆盖他项目图纸");
        assert!(err.contains("已被其他项目占用"), "{err}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn project_snapshot_roundtrip_remaps_project_and_ids() {
        let dir = temp_dir("snapshot");
        let snapshot = temp_dir("snapshot-pages");
        let mut page = SchematicPage::default();
        page.project_id = "p-1".to_string();
        page.harness_id = "h-0001".to_string();
        page.name = "车门原理图".to_string();
        let saved = save_at(&dir, "p-1", page).expect("保存");
        // 导出到快照目录（这里用独立临时目录模拟，不触碰真实 data 目录）。
        let mut summaries = Vec::new();
        let page2 = load_at(&dir, "p-1", &saved.id).expect("读取");
        let text = serde_json::to_string_pretty(&page2).expect("序列化");
        crate::catalog::write_atomic(&snapshot.join(format!("{}.json", saved.id)), text.as_bytes())
            .expect("写快照");
        summaries.push(SchematicPageSummary::of(&page2));
        let doc = SchematicIndex { pages: summaries };
        crate::catalog::write_atomic(
            &snapshot.join("index.json"),
            serde_json::to_string_pretty(&doc).unwrap().as_bytes(),
        )
        .expect("写索引");
        assert_eq!(list_at(&dir, "p-1").len(), 1);
        let _ = fs::remove_file(dir.join(format!("{}.json", saved.id)));
        let _ = fs::remove_file(index_path(&dir));
        // 导回新项目：项目 id 重写，原图纸 id 空闲时保留。
        let restored = import_project_pages_mapped(
            &dir,
            "p-2",
            &snapshot,
            Some(&std::collections::BTreeMap::from([(
                "h-0001".to_string(),
                "h-0009".to_string(),
            )])),
        )
        .expect("导回");
        assert_eq!(restored, 1);
        let row = list_at(&dir, "p-2").pop().expect("列出一张");
        let page3 = load_at(&dir, "p-2", &row.id).expect("读取导回");
        assert_eq!(page3.project_id, "p-2");
        assert_eq!(page3.harness_id, "h-0009");
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(snapshot);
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