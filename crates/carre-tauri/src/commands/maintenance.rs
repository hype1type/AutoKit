//! 维护类 command：备份/还原、孤儿图片清理、图片回收站、日志、注册状态。
//!
//! 全部是 core 已有能力的薄包装：`backup` / `media` / `specs` / `license` /
//! `logging`。这一层不做「删哪些文件」的判断 —— 那是 core 的职责，判断错了
//! 就是把用户的图删掉。

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};

use crate::error::{context, CmdResult};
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
///
/// **必须是 `async`**：整库备份 = 复制 `carre/data` 下的全部文件（几十 MB 到几百 MB），
/// 同步跑会把窗口钉住好几秒，用户以为程序死了。
///
/// `job_id` 由前端生成后传进来：先拿到 id 界面才能点「取消」。进度按文件数发
/// `job:progress` 事件（复制前先数一遍总数，所以进度条是确定的）。
#[tauri::command]
pub async fn make_backup<R: Runtime>(
    app: AppHandle<R>,
    tag: Option<String>,
    job_id: Option<String>,
) -> CmdResult<BackupRow> {
    let job = crate::jobs::Job::attach("backup", job_id);
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let base = carre_core::paths::base_dir();
        let tag = tag.as_deref().unwrap_or("手动");
        let mut on = |done: u64, total: u64, text: &str| {
            job.progress(&handle, done, total, text);
            !job.cancelled()
        };
        carre_core::backup::make_with(&base, tag, &mut on)
    })
    .await
    .map_err(|e| format!("备份线程异常：{e}"))?;

    let info = result?;
    crate::log_info!("整库备份完成：{}（{}）", info.name, info.summary());
    Ok(backup_row(info))
}

fn backup_row(info: carre_core::backup::BackupInfo) -> BackupRow {
    BackupRow {
        name: info.name.clone(),
        dir: info.dir.display().to_string(),
        files: info.files,
        bytes: info.bytes,
        summary: info.summary(),
    }
}

/// 不带进度、不可取消的备份（测试与脚本用）。
pub fn make_backup_impl(tag: Option<&str>) -> CmdResult<BackupRow> {
    let base = carre_core::paths::base_dir();
    let info = carre_core::backup::make_with(base, tag.unwrap_or("手动"), &mut |_, _, _| true)?;
    crate::log_info!("整库备份完成：{}（{}）", info.name, info.summary());
    Ok(backup_row(info))
}

/// 还原一份备份；返回还原了多少个文件 + 落点。
///
/// **必须是 `async`**：还原是整库复制 + 重建目录快照，和备份同一量级。
/// 进度把「先备份当前库」那一步也算了进去 —— 那一步同样慢，不给进度会像卡住。
#[tauri::command]
pub async fn restore_backup<R: Runtime>(
    app: AppHandle<R>,
    name: String,
    job_id: Option<String>,
) -> CmdResult<RestoreResult> {
    let job = crate::jobs::Job::attach("restore", job_id);
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let base = carre_core::paths::base_dir();
        let info = carre_core::backup::list(base)
            .into_iter()
            .find(|info| info.name == name)
            .ok_or_else(|| format!("找不到备份：{name}"))?;
        let mut on = |done: u64, total: u64, text: &str| {
            job.progress(&handle, done, total, text);
            !job.cancelled()
        };
        let (files, dir) = carre_core::backup::restore_with(&info.dir, base, &mut on)?;
        // 还原之后所有「从磁盘读出来的东西」都要重读，否则界面还是旧的
        state.reload();
        state.reload_connector_library();
        crate::log_info!(
            "已还原备份 {}：{files} 个文件 → {}",
            info.name,
            dir.display()
        );
        Ok(RestoreResult {
            files,
            dir: dir.display().to_string(),
        })
    })
    .await
    .map_err(|e| format!("还原线程异常：{e}"))?
}

pub fn restore_impl(state: &AppState, name: &str) -> CmdResult<RestoreResult> {
    let base = carre_core::paths::base_dir();
    let info = carre_core::backup::list(base)
        .into_iter()
        .find(|info| info.name == name)
        .ok_or_else(|| format!("找不到备份：{name}"))?;
    let (files, dir) = carre_core::backup::restore_with(&info.dir, base, &mut |_, _, _| true)?;
    // 还原之后所有「从磁盘读出来的东西」都要重读，否则界面还是旧的
    state.reload();
    state.reload_connector_library();
    crate::log_info!(
        "已还原备份 {}：{files} 个文件 → {}",
        info.name,
        dir.display()
    );
    Ok(RestoreResult {
        files,
        dir: dir.display().to_string(),
    })
}

/// 彻底删除一份备份（不可恢复，界面负责二次确认）。
///
/// **必须是 `async`**：一份备份可能含数百 MB / 数百个文件，删除要走后台线程，
/// 否则同步命令会卡住窗口。
#[tauri::command]
pub async fn delete_backup(name: String) -> CmdResult<()> {
    let base = carre_core::paths::base_dir();
    let to_log = name.clone();
    tauri::async_runtime::spawn_blocking(move || carre_core::backup::delete(&base, &name))
        .await
        .map_err(|e| format!("删除备份线程异常：{e}"))??;
    crate::log_info!("已删除备份：{to_log}");
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub files: usize,
    pub dir: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearDataResult {
    pub backup_name: String,
    pub backup_dir: String,
    pub files: usize,
    pub bytes: u64,
    pub summary: String,
    pub stopped_sharing: bool,
}

/// 清空全部业务数据；清空前先把现有 `carre/data/` 整份移进一份备份。
///
/// **必须是 `async`**：移动几百 MB 的数据目录并重建 SQLite，放在主线程会卡死窗口。
/// 保留 `carre/config/`（注册信息、界面设置、历史库、录入标记）与
/// `carre/data/library/standard_parts.json`（项目根标记 + 标准件基础对照表）。
#[tauri::command]
pub async fn clear_data<R: Runtime>(
    app: AppHandle<R>,
    job_id: Option<String>,
) -> CmdResult<ClearDataResult> {
    let job = crate::jobs::Job::attach("clear", job_id);
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || -> CmdResult<ClearDataResult> {
        let state = handle.state::<AppState>();
        // 先停掉局域网共享，免得它继续把旧快照发给别的设备
        let stopped_sharing = {
            let mut guard = state.sync_host.lock().unwrap_or_else(|e| e.into_inner());
            match guard.take() {
                Some(host) => {
                    host.stop();
                    true
                }
                None => false,
            }
        };
        let base = carre_core::paths::base_dir();
        job.progress(&handle, 0, 0, "正在把旧数据移入备份…");
        let outcome = carre_core::reset::clear_data(base)?;
        job.progress(&handle, 0, 0, "正在重建空白数据库…");
        if let Err(err) = carre_core::db::init() {
            return Err(format!(
                "旧数据已移入备份 {}，但重建空数据库失败：{err}",
                outcome.backup.name
            ));
        }
        state.reset_after_clear();
        let info = outcome.backup;
        let summary = info.summary();
        crate::log_info!("已清空数据：旧数据备份为 {}（{}）", info.name, summary);
        Ok(ClearDataResult {
            backup_name: info.name,
            backup_dir: info.dir.display().to_string(),
            files: info.files,
            bytes: info.bytes,
            summary,
            stopped_sharing,
        })
    })
    .await
    .map_err(|e| format!("清空数据线程异常：{e}"))?;
    result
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
///
/// 图多的库里这一步要读几万个文件名，所以改成 `async` + 进度 + 可取消：
/// 以前是同步命令，扫的时候界面完全没反应，用户只能干等。
/// 不带进度、不可取消的版本（测试与脚本用；实现只有一份映射）。
pub fn scan_orphans_impl() -> CmdResult<Vec<OrphanRow>> {
    Ok(orphan_rows(&carre_core::media::scan_all_orphans()))
}

fn orphan_rows(files: &[carre_core::media::OrphanFile]) -> Vec<OrphanRow> {
    files
        .iter()
        .map(|file| OrphanRow {
            path: file.path.display().to_string(),
            rel: file.rel.clone(),
            size: file.size,
            size_text: human_bytes(file.size),
        })
        .collect()
}

#[tauri::command]
pub async fn scan_orphans<R: Runtime>(
    app: AppHandle<R>,
    job_id: Option<String>,
) -> CmdResult<Vec<OrphanRow>> {
    let job = crate::jobs::Job::attach("scan", job_id);
    let handle = app.clone();
    let rows = tauri::async_runtime::spawn_blocking(move || {
        let mut on = |done: u64, total: u64, text: &str| {
            job.progress(&handle, done, total, text);
            !job.cancelled()
        };
        carre_core::media::scan_all_orphans_with(&mut on)
    })
    .await
    .map_err(|e| format!("扫描线程异常：{e}"))??;

    Ok(orphan_rows(&rows))
}

/// 把孤儿图片移进回收站（不是直接删：`trash_file` 会留一份）。
///
/// 挪到哪个目录由 core 决定（`images/.trash` 或 `media/.trash`），这里再登记一笔
/// 原路径 —— 回收站要能列出它、还要能还原回原来的位置。
#[tauri::command]
pub fn trash_orphan(path: String) -> CmdResult<String> {
    let source = std::path::Path::new(&path);
    let moved = carre_core::media::trash_file(source)?;
    crate::orphan_trash::record(&moved, source)?;
    crate::log_info!("孤儿图片进回收站：{path} → {}", moved.display());
    Ok(moved.display().to_string())
}

/// 孤儿图片回收站里的一行。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanTrashRow {
    pub file: String,
    pub name: String,
    pub original: String,
    pub at: String,
    pub size_text: String,
}

/// 回收站「图片」页用：孤儿图片（`images/.trash` 与 `media/.trash`）。
#[tauri::command]
pub fn orphan_trash() -> Vec<OrphanTrashRow> {
    crate::orphan_trash::list()
        .into_iter()
        .map(|item| {
            let size = std::fs::metadata(&item.file).map(|m| m.len()).unwrap_or(0);
            let name = std::path::Path::new(&item.file)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            OrphanTrashRow {
                file: item.file,
                name,
                original: item.original,
                at: item.at,
                size_text: human_bytes(size),
            }
        })
        .collect()
}

#[tauri::command]
pub fn restore_orphan_trash(file: String) -> CmdResult<String> {
    let landed = crate::orphan_trash::restore(&file)?;
    crate::log_info!("从回收站还原孤儿图片：{file} → {landed}");
    Ok(landed)
}

#[tauri::command]
pub fn purge_orphan_trash(file: String) -> CmdResult<()> {
    crate::orphan_trash::purge(&file)
}

/// 一次清理全部孤儿图片；返回（移走个数, 释放字节）。
#[tauri::command]
pub fn trash_all_orphans() -> CmdResult<(usize, u64)> {
    let orphans = carre_core::media::scan_all_orphans();
    let mut count = 0usize;
    let mut bytes = 0u64;
    for file in &orphans {
        // 挪成功了还要登记原路径，否则回收站里看不到、也还原不回去
        if let Ok(moved) = carre_core::media::trash_file(&file.path) {
            let _ = crate::orphan_trash::record(&moved, &file.path);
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
// 回收站：页面 / 模板（旧版回收站的 4 个页签：图片 / 页面 / 模板 / 条目）
// ---------------------------------------------------------------------------

/// 回收站里的一份文件（页面 / 模板都用这个形状）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashFileRow {
    /// `.trash/` 里的真实路径 —— 还原/彻底删除都按它找。
    pub path: String,
    pub name: String,
    pub time: String,
    pub size_text: String,
    pub note: String,
}

fn trash_rows(items: &[carre_core::trash::FileItem]) -> Vec<TrashFileRow> {
    items
        .iter()
        .map(|item| TrashFileRow {
            path: item.path.display().to_string(),
            name: item.name.clone(),
            time: item.time.clone(),
            size_text: item.size_text(),
            note: item.note.clone(),
        })
        .collect()
}

fn find_trash_item(
    items: Vec<carre_core::trash::FileItem>,
    path: &str,
) -> CmdResult<carre_core::trash::FileItem> {
    items
        .into_iter()
        .find(|item| item.path.display().to_string() == path)
        .ok_or_else(|| format!("回收站里没有这一条：{path}"))
}

#[tauri::command]
pub fn page_trash() -> Vec<TrashFileRow> {
    trash_rows(&carre_core::page::trash_list())
}

#[tauri::command]
pub fn restore_page_trash(state: State<'_, AppState>, path: String) -> CmdResult<String> {
    let item = find_trash_item(carre_core::page::trash_list(), &path)?;
    let (name, warn) = carre_core::page::restore_from_trash(&item)?;
    state.reload();
    crate::log_info!("从回收站还原页面：{name}");
    Ok(match warn {
        Some(warn) => format!("{name}（{warn}）"),
        None => name,
    })
}

#[tauri::command]
pub fn purge_page_trash(path: String) -> CmdResult<()> {
    let item = find_trash_item(carre_core::page::trash_list(), &path)?;
    carre_core::page::purge_from_trash(&item)
}

#[tauri::command]
pub fn purge_all_page_trash() -> CmdResult<(usize, u64)> {
    carre_core::page::purge_all()
}

#[tauri::command]
pub fn template_trash() -> Vec<TrashFileRow> {
    trash_rows(&carre_core::template::trash_list())
}

#[tauri::command]
pub fn restore_template_trash(state: State<'_, AppState>, path: String) -> CmdResult<String> {
    let item = find_trash_item(carre_core::template::trash_list(), &path)?;
    let name = carre_core::template::restore_from_trash(&item)?;
    state.reload();
    crate::log_info!("从回收站还原模板：{name}");
    Ok(name)
}

#[tauri::command]
pub fn purge_template_trash(path: String) -> CmdResult<()> {
    let item = find_trash_item(carre_core::template::trash_list(), &path)?;
    carre_core::template::purge_from_trash(&item)
}

#[tauri::command]
pub fn purge_all_template_trash() -> CmdResult<(usize, u64)> {
    carre_core::template::purge_all()
}

// ---------------------------------------------------------------------------
// 回收站：同步覆盖时移进 `data/.trash/sync-*` 的本机旧文件
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncTrashRow {
    pub dir: String,
    pub mode: String,
    pub time: String,
    pub files: usize,
    pub bytes: u64,
    pub size_text: String,
    /// 快照内文件的相对路径（最多 core 的 `MAX_PATHS` 条），界面展开查看内容用。
    pub paths: Vec<String>,
}

#[tauri::command]
pub fn sync_trash() -> Vec<SyncTrashRow> {
    let data = carre_core::paths::data_dir();
    carre_core::sync::trash::list_in(&data)
        .into_iter()
        .map(|row| SyncTrashRow {
            dir: row.dir,
            mode: row.mode,
            time: row.time,
            files: row.files,
            bytes: row.bytes,
            size_text: carre_core::sync::trash::size_label(row.bytes),
            paths: row.paths,
        })
        .collect()
}

#[tauri::command]
pub fn restore_sync_trash(state: State<'_, AppState>, dir: String) -> CmdResult<String> {
    let data = carre_core::paths::data_dir();
    let (restored, skipped) = carre_core::sync::trash::restore_in(&data, &dir)?;
    if restored > 0 {
        state.reload();
    }
    crate::log_info!("从同步回收站还原 {restored} 份文件（跳过已存在 {skipped} 份）：{dir}");
    Ok(if skipped > 0 {
        format!("已还原 {restored} 份；{skipped} 份因当前已存在同名文件而跳过")
    } else {
        format!("已还原 {restored} 份")
    })
}

#[tauri::command]
pub fn purge_sync_trash(dir: String) -> CmdResult<()> {
    let data = carre_core::paths::data_dir();
    carre_core::sync::trash::purge_in(&data, &dir)
}

#[tauri::command]
pub fn empty_sync_trash() -> CmdResult<(usize, u64)> {
    let data = carre_core::paths::data_dir();
    carre_core::sync::trash::empty_in(&data)
}

// ---------------------------------------------------------------------------
// 回收站：留在 `data/.trash/` 根部、未被其他分类接管的历史遗留条目
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverTrashRow {
    pub name: String,
    pub label: String,
    pub time: String,
    pub is_dir: bool,
    pub files: usize,
    pub bytes: u64,
    pub size_text: String,
    pub paths: Vec<String>,
}

#[tauri::command]
pub fn leftover_trash() -> Vec<LeftoverTrashRow> {
    let data = carre_core::paths::data_dir();
    carre_core::sync::trash::list_leftovers_in(&data)
        .into_iter()
        .map(|row| LeftoverTrashRow {
            name: row.name,
            label: row.label,
            time: row.time,
            is_dir: row.is_dir,
            files: row.files,
            bytes: row.bytes,
            size_text: carre_core::sync::trash::size_label(row.bytes),
            paths: row.paths,
        })
        .collect()
}

#[tauri::command]
pub fn purge_leftover_trash(name: String) -> CmdResult<()> {
    let data = carre_core::paths::data_dir();
    carre_core::sync::trash::purge_leftover_in(&data, &name)
}

#[tauri::command]
pub fn empty_leftover_trash() -> CmdResult<(usize, u64)> {
    let data = carre_core::paths::data_dir();
    carre_core::sync::trash::empty_leftovers_in(&data)
}

// ---------------------------------------------------------------------------
// 日志 / 注册
// ---------------------------------------------------------------------------

/// 最近的运行日志（设置面板「复制最近日志」）。
#[tauri::command]
pub fn recent_logs(lines: Option<usize>) -> String {
    crate::logging::tail(lines.unwrap_or(120))
}

/// 前端写一行日志（全局错误捕获用）。
///
/// 界面里的异常（Vue 渲染、未处理的 Promise）后端本来一无所知：没有这条命令时，
/// 用户报「它报错了」，日志里干干净净，只能靠猜。级别只收 info / warn / error，
/// 别的当 info，免得前端拼错一个词就把日志级别污染了。
#[tauri::command]
pub fn log_ui(level: String, text: String) {
    let text = text.replace(['\r', '\n'], " ⏎ ");
    match level.as_str() {
        "error" => crate::log_error!("[UI] {text}"),
        "warn" => crate::log_warn!("[UI] {text}"),
        _ => crate::log_info!("[UI] {text}"),
    }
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
pub fn open_dir<R: tauri::Runtime>(app: tauri::AppHandle<R>, kind: String) -> CmdResult<()> {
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
        let rows = scan_orphans_impl().expect("扫描失败");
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
