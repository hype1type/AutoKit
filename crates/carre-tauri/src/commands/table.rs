//! 表格数据校验命令（薄包装：规则全在 `carre_core::table_check`）。

use carre_core::table_check::{check_table as check_in_core, RowProblem};
use carre_core::template::ColumnDef;

use crate::error::CmdResult;

/// 保存前校验这条条目的表：行键空 / 行键重复 / 数值列写了非数字。
///
/// 参数照 Tauri 约定用 camelCase（`keyColumn` / `columns` / `table`）。
#[tauri::command]
pub fn table_check(
    key_column: String,
    columns: Vec<ColumnDef>,
    table: serde_json::Value,
) -> CmdResult<Vec<RowProblem>> {
    Ok(check_in_core(&key_column, &columns, &table))
}
