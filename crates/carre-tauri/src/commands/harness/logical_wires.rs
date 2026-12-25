//! 原理图显式逻辑导线命令层：列表与整表保存。
//!
//! 校验和自动补 id 都在 core（`logical_wire.rs`）；这里只做传输结构和错误包装。

use serde::{Deserialize, Serialize};
use tauri::State;

use carre_core::harness::{self, LogicalWire, MAX_LOGICAL_WIRES};

use crate::error::{invalid, CmdResult};
use crate::state::AppState;

use super::{bad, problems_message};

/// 一条逻辑导线的传输结构（前后端 camelCase）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LogicalWireRow {
    pub id: String,
    pub code: String,
    pub from_device: String,
    pub from_port: String,
    pub to_device: String,
    pub to_port: String,
    pub remark: String,
}

impl LogicalWireRow {
    pub(super) fn of(wire: &LogicalWire) -> Self {
        Self {
            id: wire.id.clone(),
            code: wire.code.clone(),
            from_device: wire.from_device.clone(),
            from_port: wire.from_port.clone(),
            to_device: wire.to_device.clone(),
            to_port: wire.to_port.clone(),
            remark: wire.remark.clone(),
        }
    }

    fn into_wire(self) -> LogicalWire {
        LogicalWire {
            id: self.id,
            code: self.code,
            from_device: self.from_device,
            from_port: self.from_port,
            to_device: self.to_device,
            to_port: self.to_port,
            remark: self.remark,
        }
    }
}

pub fn logical_wires(project: &str) -> CmdResult<Vec<LogicalWireRow>> {
    Ok(harness::load_logical_wires(project.trim())
        .iter()
        .map(LogicalWireRow::of)
        .collect())
}

pub fn save_logical_wires(
    project: &str,
    rows: Vec<LogicalWireRow>,
) -> CmdResult<Vec<LogicalWireRow>> {
    let project = project.trim();
    let devices = harness::load_devices(project);
    let mut wires: Vec<LogicalWire> = rows
        .into_iter()
        .map(LogicalWireRow::into_wire)
        .map(|mut item| {
            item.normalize();
            item
        })
        .filter(|item| {
            !(item.from_device.is_empty()
                && item.from_port.is_empty()
                && item.to_device.is_empty()
                && item.to_port.is_empty())
        })
        .collect();
    if wires.len() > MAX_LOGICAL_WIRES {
        return Err(invalid(&format!(
            "逻辑导线最多 {MAX_LOGICAL_WIRES} 条，当前 {} 条",
            wires.len()
        )));
    }

    let mut ids: Vec<String> = wires
        .iter()
        .map(|wire| wire.id.clone())
        .filter(|id| !id.is_empty())
        .collect();
    if let Some(dup) = ids
        .iter()
        .enumerate()
        .find_map(|(index, id)| ids[..index].iter().any(|other| other == id).then(|| id.clone()))
    {
        return Err(invalid(&format!("逻辑导线 id 重复：{dup}")));
    }
    for wire in wires.iter_mut() {
        if wire.id.is_empty() {
            wire.id = harness::next_logical_wire_id(ids.iter().map(String::as_str));
            ids.push(wire.id.clone());
        }
    }

    let problems = harness::logical_wire_problems(&wires, &devices);
    if !problems.is_empty() {
        return Err(bad(problems_message(&problems)));
    }

    harness::save_logical_wires(project, &mut wires).map_err(|err| invalid(&err))?;
    Ok(wires.iter().map(LogicalWireRow::of).collect())
}

#[tauri::command]
pub fn harness_logical_wires(
    _state: State<'_, AppState>,
    project: String,
) -> CmdResult<Vec<LogicalWireRow>> {
    logical_wires(&project)
}

#[tauri::command]
pub fn harness_save_logical_wires(
    _state: State<'_, AppState>,
    project: String,
    wires: Vec<LogicalWireRow>,
) -> CmdResult<Vec<LogicalWireRow>> {
    save_logical_wires(&project, wires)
}