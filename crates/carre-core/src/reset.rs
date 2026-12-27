//! 清空业务数据。
//!
//! 只动 `carre/data/`，保留 `carre/config/`（注册信息 / 界面设置 / 历史库 / 录入标记）：
//! - `library/standard_parts.json` 必须留下 —— 它既是 Windows 探测项目根的标记
//!   （见 `paths::resolve_base_dir`），也是新空库重新导入标准件对照表的来源；
//! - 其余内容（SQLite 库、页面、模板、线束项目、规格图、代号册、检查表、脚本）
//!   整体挪进 `carre/backups/清空数据前-<时间>/data/`，移动即备份，不直接删除；
//! - 挪完由调用方执行 `db::init()` 建一份空库（会自动重新导入标准件对照表）。

use std::path::Path;

use crate::backup::{self, BackupInfo};

/// 清空时留在 `carre/data/` 里的相对路径（相对 `data/`）。
pub const KEEP: &[&str] = &["library/standard_parts.json"];

/// 清空前自动生成的那份备份的目录名前缀。
pub const BACKUP_TAG: &str = "清空数据前";

#[derive(Debug)]
pub struct ClearOutcome {
    pub backup: BackupInfo,
}

/// 把 `carre/data/` 里的业务数据整体移入备份，只留下 [`KEEP`] 与 `.trash`。
pub fn clear_data(base: &Path) -> Result<ClearOutcome, String> {
    let data = base.join("carre").join("data");
    if !data.is_dir() {
        return Err("数据目录不存在".into());
    }
    let backup = backup::move_data_aside(base, BACKUP_TAG, KEEP)?;
    // `move_data_aside` 不会移走 data 目录本身，这里只为保险（例如目录恰好被外部删了）
    std::fs::create_dir_all(&data).map_err(|e| format!("重建数据目录失败：{e}"))?;
    Ok(ClearOutcome { backup })
}

#[cfg(test)]
#[path = "reset_tests.rs"]
mod tests;