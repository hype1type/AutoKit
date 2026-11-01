//! 维护类 command：备份/还原、孤儿图片清理、图片回收站、日志、注册状态。
//!
//! 全部是 core 已有能力的薄包装：`backup` / `media` / `specs` / `license` /
//! `logging`。这一层不做「删哪些文件」的判断 —— 那是 core 的职责，判断错了
//! 就是把用户的图删掉。

use serde::Serialize;
use tauri::State;

use crate::error::{CmdResult, context};
use crate::state::AppState;

// ---------------------------------------------------------------------------
// 备份 / 还原
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRow {
    /// 备份目录名（界面上显示这个，还原时也按它找）。
    pub name: String,
    pub dir: String,
    pub files: usize,
    pub bytes: u64,
    pub summary: String,
}

#[tauri::command]
pub fn list_backups() -> Vec<BackupRow> {
    let base = carre_core::paths::base_dir();
    carre_core::backup::list(base)
        .iter()
        .map(|info| BackupRow {
            name: info.name.clone(),
            dir: info.dir.display().to_string(),
            files: info.files,
            bytes: info.bytes,
            summary: info.summary(),
        })
        .collect()
}

/// 做一份整库备份（`carre/backups/<时间戳>/`）。
#[tauri::command]
pub fn make_backup(tag: Option<String>) -> CmdResult<BackupRow> {
    let base = carre_core::paths::base_dir();
    let tag = tag.unwrap_or_else(|| "手动".to_string());
    let info = carre_core::backup::make(base, &tag)?;
    crate::log_info!("整库备份完成：{}（{}）", info.name, info.summary());
    Ok(BackupRow {
        name: info.name.clone(),
        dir: info.dir.display().to_string(),
        files: info.files,
        bytes: info.bytes,
        summary: info.summary(),
    })
}

/// 还原一份备份；返回还原了多少个文件 + 落点。
#[tauri::command]
pub fn restore_backup(name: String, state: State<'_, AppState>) -> CmdResult<RestoreResult> {
    restore_impl(&state, &name)
}

pub fn restore_impl(state: &AppState, name: &str) -> CmdResult<RestoreResult> {
    let base = carre_core::paths::base_dir();
    let info = carre_core::backup::list(base)
        .into_iter()
        .find(|info| info.name == name)
        .ok_or_else(|| format!("找不到备份：{name}"))?;
    let (files, dir) = carre_core::backup::restore(&info.dir, base)?;
    // 还原之后所有「从磁盘读出来的东西」都要重读，否则界面还是旧的
    state.reload();
    crate::log_info!("已还原备份 {}：{files} 个文件 → {}", info.name, dir.display());
    Ok(RestoreResult {
        files,
        dir: dir.display().to_string(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub files: usize,
    pub dir: String,
}

// ---------------------------------------------------------------------------
// 孤儿图片（没有任何页面 / 规格引用的文件）
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanRow {
    pub path: String,
    /// 显示用的相对路径（`media/<页名>/x.png`）。
    pub rel: String,
    pub size: u64,
    pub size_text: String,
}

/// 扫全部孤儿图片（`pages/media/` + `specs/images/`）。
#[tauri::command]
pub fn scan_orphans() -> Vec<OrphanRow> {
    carre_core::media::scan_all_orphans()
        .iter()
        .map(|file| OrphanRow {
            path: file.path.display().to_string(),
            rel: file.rel.clone(),
            size: file.size,
            size_text: human_bytes(file.size),
        })
        .collect()
}

/// 把孤儿图片移进回收站（不是直接删：`trash_file` 会留一份）。
#[tauri::command]
pub fn trash_orphan(path: String) -> CmdResult<String> {
    let moved = carre_core::media::trash_file(std::path::Path::new(&path))?;
    crate::log_info!("孤儿图片进回收站：{path}");
    Ok(moved.display().to_string())
}

/// 一次清理全部孤儿图片；返回（移走个数, 释放字节）。
#[tauri::command]
pub fn trash_all_orphans() -> CmdResult<(usize, u64)> {
    let orphans = carre_core::media::scan_all_orphans();
    let mut count = 0usize;
    let mut bytes = 0u64;
    for file in &orphans {
        if carre_core::media::trash_file(&file.path).is_ok() {
            count += 1;
            bytes += file.size;
        }
    }
    crate::log_info!("清理孤儿图片：{count} 个 / {}", human_bytes(bytes));
    Ok((count, bytes))
}

fn human_bytes(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1.0 {
        format!("{mb:.1} MB")
    } else {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    }
}

// ---------------------------------------------------------------------------
// 日志 / 注册
// ---------------------------------------------------------------------------

/// 最近的运行日志（设置面板「复制最近日志」）。
#[tauri::command]
pub fn recent_logs(lines: Option<usize>) -> String {
    crate::logging::tail(lines.unwrap_or(120))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LicenseView {
    pub machine: String,
    pub code: String,
    pub ok: bool,
    pub hint: String,
}

#[tauri::command]
pub fn license_status() -> LicenseView {
    let status = carre_core::license::status();
    LicenseView {
        machine: status.machine.clone(),
        code: status.code.clone(),
        ok: status.ok,
        hint: status.hint(),
    }
}

/// 写入注册码（校验仍然在 core：`license::save` 自己会验机器码）。
#[tauri::command]
pub fn save_license(code: String) -> CmdResult<LicenseView> {
    carre_core::license::save(&code)?;
    Ok(license_status())
}

/// 数据目录与配置文件位置（设置面板底部那几行）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathsView {
    pub base_dir: String,
    pub config_dir: String,
    pub data_dir: String,
    pub logs_dir: String,
    pub backups_dir: String,
}

#[tauri::command]
pub fn paths_view() -> PathsView {
    PathsView {
        base_dir: carre_core::paths::base_dir().display().to_string(),
        config_dir: carre_core::paths::config_dir().display().to_string(),
        data_dir: carre_core::paths::data_dir().display().to_string(),
        logs_dir: carre_core::paths::logs_dir().display().to_string(),
        backups_dir: carre_core::paths::backups_dir().display().to_string(),
    }
}

/// 在资源管理器里打开某个目录（日志 / 备份 / 配置）。
#[tauri::command]
pub fn open_dir<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    kind: String,
) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let dir = match kind.as_str() {
        "logs" => carre_core::paths::logs_dir(),
        "backups" => carre_core::paths::backups_dir(),
        "config" => carre_core::paths::config_dir(),
        _ => carre_core::paths::data_dir(),
    };
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| context("打开目录失败", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orphan_scan_does_not_panic_on_real_data() {
        // 只扫不改：这条用例保证「扫描」这一步在任何数据目录下都不炸
        let rows = scan_orphans();
        for row in &rows {
            assert!(!row.path.is_empty());
            assert!(!row.rel.is_empty());
        }
    }

    #[test]
    fn backups_are_listable() {
        for backup in list_backups() {
            assert!(!backup.name.is_empty());
        }
    }

    #[test]
    fn logs_can_be_tailed() {
        let text = recent_logs(Some(5));
        assert!(text.lines().count() <= 5);
    }

    #[test]
    fn human_bytes_reads_naturally() {
        assert_eq!(human_bytes(2048), "2 KB");
        assert_eq!(human_bytes(3 * 1024 * 1024), "3.0 MB");
    }
}
