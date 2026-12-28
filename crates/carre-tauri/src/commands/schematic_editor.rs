//! 原理图绘制模式：图纸列表 / 读写 / 回写预览与事务回写。
//!
//! 业务规则全部在 `carre_core::schematic_editor`，这一层只做参数转换与错误包装。

use carre_core::schematic_editor::{
    self, trash::SchematicTrashRow, SchematicPage, SchematicPageSummary, WritebackPreview,
};

use crate::error::{invalid, CmdResult};

fn map_err(err: String) -> String {
    invalid(&err)
}

#[tauri::command]
pub fn schematic_editor_list(project: String) -> CmdResult<Vec<SchematicPageSummary>> {
    Ok(schematic_editor::list(project.trim()))
}

#[tauri::command]
pub fn schematic_editor_load(project: String, id: String) -> CmdResult<SchematicPage> {
    schematic_editor::load(project.trim(), id.trim()).map_err(map_err)
}

#[tauri::command]
pub fn schematic_editor_save(project: String, page: SchematicPage) -> CmdResult<SchematicPage> {
    schematic_editor::save(project.trim(), page).map_err(map_err)
}

#[tauri::command]
pub fn schematic_editor_delete(project: String, id: String) -> CmdResult<bool> {
    schematic_editor::delete(project.trim(), id.trim()).map_err(map_err)?;
    Ok(true)
}

#[tauri::command]
pub fn schematic_editor_preview_writeback(
    project: String,
    page: SchematicPage,
) -> CmdResult<WritebackPreview> {
    schematic_editor::preview_writeback(project.trim(), &page).map_err(map_err)
}

#[tauri::command]
pub fn schematic_editor_apply_writeback(
    project: String,
    page: SchematicPage,
) -> CmdResult<SchematicPage> {
    schematic_editor::apply_writeback(project.trim(), &page).map_err(map_err)
}

#[tauri::command]
pub fn schematic_editor_trash_list() -> CmdResult<Vec<SchematicTrashRow>> {
    Ok(schematic_editor::trash::list())
}

#[tauri::command]
pub fn schematic_editor_trash_restore(file: String) -> CmdResult<SchematicPage> {
    schematic_editor::trash::restore(&file).map_err(map_err)
}

#[tauri::command]
pub fn schematic_editor_trash_purge(file: String) -> CmdResult<bool> {
    schematic_editor::trash::purge(&file).map_err(map_err)?;
    Ok(true)
}

#[tauri::command]
pub fn schematic_editor_trash_empty() -> CmdResult<(usize, u64)> {
    schematic_editor::trash::empty().map_err(map_err)
}
