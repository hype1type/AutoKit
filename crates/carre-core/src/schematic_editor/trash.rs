//! 原理图回收站：删除图纸挪进 `data/.trash/schematic/<id>-<时间戳>.json`，
//! 这里提供列出 / 还原 / 彻底删除 / 清空。

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::model::SchematicPage;
use super::store::{self, schematic_dir};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchematicTrashRow {
    /// 回收目录里的文件名（还原 / 彻底删除按它定位）。
    pub file: String,
    pub id: String,
    pub name: String,
    pub project: String,
    pub time: String,
    pub size_bytes: u64,
    pub size_text: String,
}

fn trash_dir() -> PathBuf {
    crate::paths::data_dir().join(".trash").join("schematic")
}

fn size_text(bytes: u64) -> String {
    let kb = bytes as f64 / 1024.0;
    if kb < 1024.0 {
        format!("{kb:.0} KB")
    } else {
        format!("{:.1} MB", kb / 1024.0)
    }
}

fn safe_file(file: &str) -> Result<String, String> {
    let file = file.trim();
    if file.is_empty() || file.contains('/') || file.contains('\\') || file.contains("..") {
        return Err(format!("不像一个回收站文件名：{file}"));
    }
    Ok(file.to_string())
}

pub fn list() -> Vec<SchematicTrashRow> {
    list_at(&trash_dir())
}

fn list_at(dir: &Path) -> Vec<SchematicTrashRow> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let file = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_string();
        if file.is_empty() {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let (fallback_id, time) = crate::trash::split_stamp(stem);
        let bytes = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(mut page) = serde_json::from_str::<SchematicPage>(&text) else {
            continue;
        };
        page.normalize();
        out.push(SchematicTrashRow {
            file,
            id: if page.id.is_empty() {
                fallback_id.clone()
            } else {
                page.id.clone()
            },
            name: if page.name.is_empty() {
                fallback_id
            } else {
                page.name.clone()
            },
            project: page.project_id,
            time,
            size_bytes: bytes,
            size_text: size_text(bytes),
        });
    }
    out.sort_by(|a, b| b.time.cmp(&a.time).then(a.file.cmp(&b.file)));
    out
}

pub fn restore(file: &str) -> Result<SchematicPage, String> {
    let file = safe_file(file)?;
    let trash = trash_dir();
    let path = trash.join(&file);
    if !path.is_file() {
        return Err(format!("回收站里已经没有 {file} 了"));
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("读不到图纸回收文件：{e}"))?;
    let mut page: SchematicPage =
        serde_json::from_str(&text).map_err(|e| format!("图纸回收文件损坏：{e}"))?;
    page.normalize();
    if !crate::harness::project_exists(&page.project_id) {
        return Err(format!(
            "图纸所属项目 {} 已不存在，先还原项目再还原图纸",
            page.project_id
        ));
    }
    restore_at(&trash, &schematic_dir(), &file)
}

fn restore_at(trash: &Path, dir: &Path, file: &str) -> Result<SchematicPage, String> {
    let file = safe_file(file)?;
    let path = trash.join(&file);
    let text = fs::read_to_string(&path).map_err(|e| format!("读不到图纸回收文件：{e}"))?;
    let mut page: SchematicPage =
        serde_json::from_str(&text).map_err(|e| format!("图纸回收文件损坏：{e}"))?;
    page.normalize();
    if page.id.is_empty() || dir.join(format!("{}.json", page.id)).is_file() {
        page.id.clear();
    }
    let project = page.project_id.clone();
    let saved = store::save_at_for_trash(dir, &project, page)?;
    fs::remove_file(&path).map_err(|e| format!("还原后清理回收文件失败：{e}"))?;
    Ok(saved)
}

pub fn purge(file: &str) -> Result<(), String> {
    let file = safe_file(file)?;
    let path = trash_dir().join(file);
    if path.is_file() {
        fs::remove_file(&path).map_err(|e| format!("删不掉 {}：{e}", path.display()))?;
    }
    Ok(())
}

pub fn empty() -> Result<(usize, u64), String> {
    crate::trash::purge_dir(&trash_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "carre-schematic-trash-{name}-{}-{}",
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
    fn trash_lists_restores_and_avoids_overwrite() {
        let dir = temp_dir("live");
        let trash = temp_dir("trash");
        let mut page = SchematicPage::default();
        page.project_id = "p-1".to_string();
        page.name = "主回路".to_string();
        let saved = store::save_at_for_trash(&dir, "p-1", page.clone()).expect("保存");
        // 模拟删除：挪进临时回收目录
        fs::rename(
            dir.join(format!("{}.json", saved.id)),
            trash.join(format!("{}.json", format!("{}-20261228-120000.000", saved.id))),
        )
        .expect("挪进回收站");
        let rows = list_at(&trash);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, saved.id);
        assert_eq!(rows[0].name, "主回路");
        assert_eq!(rows[0].project, "p-1");
        let restored = restore_at(&trash, &dir, &rows[0].file).expect("还原");
        assert_eq!(restored.id, saved.id);
        assert!(dir.join(format!("{}.json", saved.id)).is_file());
        assert!(list_at(&trash).is_empty());
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(trash);
    }
}
