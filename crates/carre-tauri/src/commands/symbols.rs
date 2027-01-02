//! 原理图符号库：自定义符号的列表 / 保存 / 删除。
//!
//! 内置符号在前端，只有用户绘制或修改后的符号落盘到
//! `data/symbol_library.json`。本文件只把参数转给 `carre_core::symbol_library`，
//! 校验与原子写都在 core 里，命令层不做业务判断。

use carre_core::symbol_library::{SymbolLibrary, SymbolRecord};

use crate::error::CmdResult;

#[tauri::command]
pub fn symbols_list() -> CmdResult<Vec<SymbolRecord>> {
    Ok(SymbolLibrary::load_default().list())
}

#[tauri::command]
pub fn symbols_save(symbol: SymbolRecord) -> CmdResult<SymbolRecord> {
    SymbolLibrary::save_symbol(symbol)
}

#[tauri::command]
pub fn symbols_delete(id: String) -> CmdResult<bool> {
    SymbolLibrary::delete_symbol_to_trash(&id)
}
