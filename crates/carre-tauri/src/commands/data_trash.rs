//! 资料与库的回收站：代号册 / 校核文件 / 接插件物料、器件、自定义符号。
//!
//! 前三类各有自己的回收目录（代号册 `.trash`、`checks/.trash`），记录型快照统一放
//! `data/.trash/records/`；这里只负责把列表、还原、彻底删除和清空分派到对应领域。

use serde::Serialize;
use serde_json::Value;
use tauri::State;

use carre_core::check::CheckFile;
use carre_core::connector_library::{validate_part, ConnectorPart};
use carre_core::harness::{self, Device};
use carre_core::symbol_library::{SymbolLibrary, SymbolRecord};
use carre_core::{codebook_trash, record_trash};

use crate::error::CmdResult;
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataTrashRow {
    pub file: String,
    pub path: String,
    pub kind: String,
    pub kind_label: String,
    pub name: String,
    pub note: String,
    pub time: String,
    pub size_text: String,
}

fn check_trash_dir() -> std::path::PathBuf {
    super::checks::checks_dir().join(".trash")
}

fn entries_check_trash() -> Vec<(carre_core::trash::FileItem, String)> {
    let mut items = carre_core::trash::list(&check_trash_dir());
    for item in &mut items {
        let fallback = item.name.clone();
        item.note = match std::fs::read_to_string(&item.path) {
            Ok(text) => match serde_json::from_str::<CheckFile>(text.trim_start_matches('\u{feff}')) {
                Ok(file) => {
                    let title = [
                        file.meta.standard.trim(),
                        file.meta.part_name.trim(),
                        file.meta.table_title.trim(),
                    ]
                    .into_iter()
                    .find(|value| !value.is_empty())
                    .unwrap_or(fallback.as_str());
                    format!("{title} · {} 行", file.rows.len())
                }
                Err(_) => "读不出来".to_string(),
            },
            Err(_) => "读不出来".to_string(),
        };
    }
    items
        .into_iter()
        .map(|item| {
            let file = item
                .path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            (item, file)
        })
        .collect()
}

fn find_check_item(path: &str) -> CmdResult<carre_core::trash::FileItem> {
    entries_check_trash()
        .into_iter()
        .map(|(item, _)| item)
        .find(|item| item.path.display().to_string() == path)
        .ok_or_else(|| "校核文件回收目录里没有这一条".to_string())
}

// ---------------------------------------------------------------------------
// 代号册
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn codebook_trash_list() -> Vec<DataTrashRow> {
    codebook_trash::list()
        .into_iter()
        .map(|entry| {
            let size_text = entry.item.size_text();
            DataTrashRow {
                file: entry
                    .item
                    .path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string(),
                path: entry.item.path.display().to_string(),
                kind: entry.kind.to_string(),
                kind_label: entry.kind_label.to_string(),
                name: entry.item.name,
                note: entry.item.note,
                time: entry.item.time,
                size_text,
            }
        })
        .collect()
}

#[tauri::command]
pub fn codebook_trash_restore(kind: String, path: String) -> CmdResult<String> {
    let text = codebook_trash::restore(&kind, &path)?;
    Ok(format!("已还原代号册：{text}"))
}

#[tauri::command]
pub fn codebook_trash_purge(kind: String, path: String) -> CmdResult<()> {
    codebook_trash::purge(&kind, &path)
}

#[tauri::command]
pub fn codebook_trash_empty() -> CmdResult<(usize, u64)> {
    codebook_trash::empty()
}

// ---------------------------------------------------------------------------
// 校核文件
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn check_trash_list() -> Vec<DataTrashRow> {
    entries_check_trash()
        .into_iter()
        .map(|(item, file)| {
            let size_text = item.size_text();
            DataTrashRow {
                file,
                path: item.path.display().to_string(),
                kind: "check".to_string(),
                kind_label: "校核文件".to_string(),
                name: item.name,
                note: item.note,
                time: item.time,
                size_text,
            }
        })
        .collect()
}

#[tauri::command]
pub fn check_trash_restore(path: String) -> CmdResult<String> {
    let item = find_check_item(&path)?;
    let key = super::checks::safe_name(&item.name);
    let target = super::checks::checks_dir().join(format!("{key}.json"));
    if target.exists() {
        return Err(format!(
            "校核文件「{key}」已经存在，没有覆盖；快照仍留在回收站"
        ));
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("建校核目录失败：{e}"))?;
    }
    std::fs::rename(&item.path, &target).map_err(|e| format!("还原校核文件失败：{e}"))?;
    Ok(format!("已还原校核文件：{key}"))
}

#[tauri::command]
pub fn check_trash_purge(path: String) -> CmdResult<()> {
    let item = find_check_item(&path)?;
    carre_core::trash::purge(&item)
}

#[tauri::command]
pub fn check_trash_empty() -> CmdResult<(usize, u64)> {
    carre_core::trash::purge_dir(&check_trash_dir())
}

// ---------------------------------------------------------------------------
// 记录型快照：接插件物料 / 器件 / 自定义符号
// ---------------------------------------------------------------------------

fn record_kind_label(kind: &str) -> &'static str {
    match kind {
        "connector_part" => "接插件物料",
        "device" => "器件",
        "symbol" => "自定义符号",
        _ => "记录",
    }
}

#[tauri::command]
pub fn record_trash_list() -> Vec<DataTrashRow> {
    record_trash::list()
        .into_iter()
        .map(|item| {
            let size_text = item.size_text();
            DataTrashRow {
                file: item.file,
                path: item.path.display().to_string(),
                kind_label: record_kind_label(&item.kind).to_string(),
                kind: item.kind,
                name: item.name,
                note: item.note,
                time: item.time,
                size_text,
            }
        })
        .collect()
}

#[tauri::command]
pub fn record_trash_restore(state: State<'_, AppState>, file: String) -> CmdResult<String> {
    let (snapshot, path) = record_trash::load(&file)?;
    let text = match snapshot.kind.as_str() {
        "connector_part" => {
            let part: ConnectorPart = serde_json::from_value(snapshot.payload.clone())
                .map_err(|e| format!("接插件物料快照损坏：{e}"))?;
            validate_part(&part).map_err(|e| format!("接插件物料快照不完整：{e}"))?;
            let mut library = (*state.connector_library()).clone();
            if library.get(&part.code).is_some() {
                return Err(format!(
                    "接插件库里已经有件号「{}」，没有覆盖；快照仍留在回收站",
                    part.code
                ));
            }
            library.upsert(part.clone());
            library.save()?;
            state.reload_connector_library();
            format!("已还原接插件物料：{}", part.code)
        }
        "device" => {
            let project = snapshot
                .payload
                .get("project")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| "器件快照没有记录所属项目".to_string())?
                .to_string();
            let device_value = snapshot
                .payload
                .get("device")
                .cloned()
                .ok_or_else(|| "器件快照缺少器件内容".to_string())?;
            let device: Device = serde_json::from_value(device_value)
                .map_err(|e| format!("器件快照损坏：{e}"))?;
            let shown = harness::restore_device_from_trash(&project, device)?;
            format!("已还原器件：{shown}（项目 {project}）")
        }
        "symbol" => {
            let record: SymbolRecord = serde_json::from_value(snapshot.payload.clone())
                .map_err(|e| format!("符号快照损坏：{e}"))?;
            let saved = SymbolLibrary::restore_symbol_from_trash(record)?;
            format!("已还原自定义符号：{}", saved.name)
        }
        other => return Err(format!("不认识的记录回收类型：{other}")),
    };
    if let Err(err) = record_trash::discard(&path) {
        // 数据已经还原成功了：快照删不掉只是残留一份旧备份，不要报成「还原失败」让用户重复点。
        return Ok(format!("{text}（但回收快照没删掉：{err}）"));
    }
    Ok(text)
}

#[tauri::command]
pub fn record_trash_purge(file: String) -> CmdResult<()> {
    record_trash::purge_file(&file)
}

#[tauri::command]
pub fn record_trash_empty() -> CmdResult<(usize, u64)> {
    record_trash::empty()
}
