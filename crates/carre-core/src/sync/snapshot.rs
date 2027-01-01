//! 共享快照：拷贝 / 校验 / 应用同步结果。

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use super::{
    dbmerge, http, Manifest, ManifestFile, PullSummary, SyncMode, SyncProgress, APP_ID, CANCELLED,
    PROTOCOL_VERSION,
};
use crate::backup;

const SKIP_DIRS: [&str; 3] = [".trash", "backups", "sync"];
const SKIP_SUFFIX: [&str; 5] = [".tmp", ".importing", "-wal", "-shm", "-journal"];
const SKIP_FILES: [&str; 1] = ["ai.json"];
const MAX_MANIFEST_FILES: usize = 200_000;
/// 共享快照不复制资料库（图片 / 规格分片等大头）；客户端选「含 library」时再按需读取。
const ROOT_EXCLUDED_FROM_SNAPSHOT: [&str; 1] = ["library"];
/// 资料库哈希缓存放在 `carre/sync/` 下，重建快照时保留（只清旧快照 / 残留暂存）。
const LIBRARY_CACHE_FILE: &str = "library-hash-cache.json";
const LIBRARY_CACHE_VERSION: u32 = 1;

pub fn sync_root(base: &Path) -> PathBuf {
    base.join("carre").join("sync")
}

fn stamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

fn created_at() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// 清单里的路径一律是相对 `data/` 的 `/` 分隔路径；拒绝绝对路径、`..`、反斜杠、
/// Windows 盘符 / ADS 冒号，防止恶意清单写到数据目录外面。
pub(crate) fn safe_relative(path: &str) -> Result<PathBuf, String> {
    if path.is_empty() {
        return Err("路径为空".into());
    }
    if path.starts_with('/') || path.contains('\\') || path.contains('\0') {
        return Err("不能是绝对路径或包含非法字符".into());
    }
    let mut out = PathBuf::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err("路径包含空片段或 ..".into());
        }
        if part.contains(':') {
            return Err("路径包含冒号".into());
        }
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        return Err("路径为空".into());
    }
    Ok(out)
}

/// 64 位 FNV-1a 十六进制摘要（判断「内容是否变化」用，不是安全哈希）。
pub fn hash_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("打开文件失败 {}：{e}", path.display()))?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("读取文件失败 {}：{e}", path.display()))?;
        if n == 0 {
            break;
        }
        for byte in &buf[..n] {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    Ok(format!("{hash:016x}"))
}

fn skipped_dir(name: &str) -> bool {
    SKIP_DIRS.contains(&name)
}

fn skipped_file(name: &str) -> bool {
    SKIP_SUFFIX.iter().any(|suffix| name.ends_with(suffix)) || SKIP_FILES.contains(&name)
}

fn copy_tree_filtered(src: &Path, dst: &Path, skip_library_root: bool) -> Result<(usize, u64), String> {
    let mut files = 0usize;
    let mut bytes = 0u64;
    fs::create_dir_all(dst).map_err(|e| format!("创建共享快照目录失败：{e}"))?;
    let entries = fs::read_dir(src).map_err(|e| format!("读取数据目录失败：{e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("读取数据目录失败：{e}"))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let ty = entry
            .file_type()
            .map_err(|e| format!("读取文件类型失败：{e}"))?;
        if ty.is_dir() {
            if skipped_dir(&name)
                || (skip_library_root && ROOT_EXCLUDED_FROM_SNAPSHOT.contains(&name.as_ref()))
            {
                continue;
            }
            let (sub_files, sub_bytes) =
                copy_tree_filtered(&entry.path(), &dst.join(name.as_ref()), false)?;
            files += sub_files;
            bytes += sub_bytes;
        } else if ty.is_file() {
            if skipped_file(&name) {
                continue;
            }
            let len = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
            fs::copy(entry.path(), dst.join(name.as_ref()))
                .map_err(|e| format!("复制共享快照失败（{name}）：{e}"))?;
            files += 1;
            bytes += len;
        }
    }
    Ok((files, bytes))
}

fn collect_files(
    root: &Path,
    dir: &Path,
    skip_junk: bool,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("读取目录失败 {}：{e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("读取目录失败 {}：{e}", dir.display()))?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let ty = entry
            .file_type()
            .map_err(|e| format!("读取文件类型失败：{e}"))?;
        if ty.is_dir() {
            if skipped_dir(&name_str) {
                continue;
            }
            collect_files(root, &entry.path(), skip_junk, out)?;
        } else if ty.is_file() {
            if skip_junk && skipped_file(&name_str) {
                continue;
            }
            let rel = entry
                .path()
                .strip_prefix(root)
                .map_err(|_| "计算相对路径失败".to_string())?
                .to_path_buf();
            let rel_text = rel
                .components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            out.push((rel_text, entry.path()));
        }
    }
    Ok(())
}

fn build_manifest_from_dir(
    data_dir: &Path,
    snapshot_id: &str,
    device_name: String,
    created_at: String,
) -> Result<Manifest, String> {
    let mut entries = Vec::new();
    if data_dir.is_dir() {
        collect_files(data_dir, data_dir, true, &mut entries)?;
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut files = Vec::with_capacity(entries.len());
    for (path, full) in entries {
        let size = fs::metadata(&full)
            .map_err(|e| format!("读取文件大小失败（{path}）：{e}"))?
            .len();
        let hash = hash_file(&full)?;
        files.push(ManifestFile { path, size, hash });
    }
    Ok(Manifest {
        app: APP_ID.to_string(),
        version: PROTOCOL_VERSION,
        snapshot_id: snapshot_id.to_string(),
        device_name,
        created_at,
        files,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct LibraryCacheEntry {
    size: u64,
    mtime_ns: u64,
    hash: String,
}

/// 资料库文件哈希缓存：路径 + 大小 + 修改时间不变时复用上次哈希，
/// 避免每次选「含 library」都重新整库读一遍图片。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct LibraryHashCache {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    entries: HashMap<String, LibraryCacheEntry>,
}

impl LibraryHashCache {
    pub(crate) fn load(base: &Path) -> Self {
        let path = sync_root(base).join(LIBRARY_CACHE_FILE);
        let Ok(bytes) = fs::read(&path) else {
            return Self::default();
        };
        serde_json::from_slice::<Self>(&bytes)
            .ok()
            .filter(|cache| cache.version == LIBRARY_CACHE_VERSION)
            .unwrap_or_default()
    }

    fn save(&self, base: &Path) {
        let Ok(bytes) = serde_json::to_vec(self) else {
            return;
        };
        let path = sync_root(base).join(LIBRARY_CACHE_FILE);
        // 缓存是可重建的加速数据，写失败不影响清单本身。
        let _ = crate::catalog::write_atomic(&path, &bytes);
    }
}

fn mtime_ns(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|dur| dur.as_nanos().min(u128::from(u64::MAX)) as u64)
        .unwrap_or(0)
}

/// 按需生成资料库清单：只扫描 `data/library/`，文件未变时直接复用缓存哈希。
pub(crate) fn build_library_manifest(
    base: &Path,
    snapshot: &Manifest,
    cache: &mut LibraryHashCache,
) -> Result<Manifest, String> {
    let data_dir = base.join("carre").join("data");
    let library_dir = data_dir.join("library");
    let mut entries = Vec::new();
    if library_dir.is_dir() {
        collect_files(&data_dir, &library_dir, true, &mut entries)?;
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut files = Vec::with_capacity(entries.len());
    let mut next_entries = HashMap::with_capacity(entries.len());
    for (path, full) in entries {
        let meta = fs::metadata(&full)
            .map_err(|e| format!("读取资料库文件信息失败（{path}）：{e}"))?;
        let size = meta.len();
        let mtime = mtime_ns(&meta);
        let hash = match cache.entries.get(&path) {
            Some(prev) if prev.size == size && prev.mtime_ns == mtime => prev.hash.clone(),
            _ => hash_file(&full)?,
        };
        next_entries.insert(
            path.clone(),
            LibraryCacheEntry {
                size,
                mtime_ns: mtime,
                hash: hash.clone(),
            },
        );
        files.push(ManifestFile { path, size, hash });
    }
    if cache.version != LIBRARY_CACHE_VERSION || cache.entries != next_entries {
        cache.version = LIBRARY_CACHE_VERSION;
        cache.entries = next_entries;
        cache.save(base);
    }
    Ok(Manifest {
        app: APP_ID.to_string(),
        version: PROTOCOL_VERSION,
        snapshot_id: snapshot.snapshot_id.clone(),
        device_name: snapshot.device_name.clone(),
        created_at: snapshot.created_at.clone(),
        files,
    })
}

/// 生成一份新的共享快照（`carre/sync/share-<时间>-<pid>/`），返回快照目录和清单。
///
/// 只复制 `db/`、`json/` 等小数据；`data/library/` 不复制也不预先哈希，
/// 这样开始共享不再等待几百 MB 图片被整份拷贝。
pub fn build_snapshot(base: &Path, device_name: String) -> Result<(PathBuf, Manifest), String> {
    let data_dir = base.join("carre").join("data");
    crate::db::checkpoint_at(&crate::paths::db_file_at(base))?;

    let root = sync_root(base);
    if root.exists() {
        // 只清自己的缓存目录（`carre/sync/` 下的旧快照 / 残留暂存），不碰 data 与 backups；
        // 资料库哈希缓存文件保留，下次选「含 library」可复用。
        for entry in fs::read_dir(&root)
            .map_err(|e| format!("清理旧共享快照失败：{e}"))?
            .flatten()
        {
            if entry.file_name().to_string_lossy() == LIBRARY_CACHE_FILE {
                continue;
            }
            let path = entry.path();
            let _ = if path.is_dir() {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
        }
    }
    fs::create_dir_all(&root).map_err(|e| format!("创建同步目录失败：{e}"))?;

    let snapshot_id = format!("{}-{}", stamp(), std::process::id());
    let snapshot_dir = root.join(format!("share-{snapshot_id}"));
    let snapshot_data = snapshot_dir.join("data");
    fs::create_dir_all(&snapshot_data).map_err(|e| format!("创建共享快照失败：{e}"))?;
    if data_dir.is_dir() {
        copy_tree_filtered(&data_dir, &snapshot_data, true)?;
    }
    let manifest =
        build_manifest_from_dir(&snapshot_data, &snapshot_id, device_name, created_at())?;
    Ok((snapshot_dir, manifest))
}

/// 校验共享端清单：协议号、路径安全、去重、哈希格式。
pub fn validate_manifest(manifest: &Manifest) -> Result<(), String> {
    if manifest.app != APP_ID {
        return Err("对方不是 AutoKit 同步共享端".into());
    }
    if manifest.version != PROTOCOL_VERSION {
        return Err(format!(
            "同步协议版本不兼容（本机支持 v{PROTOCOL_VERSION}，对方是 v{}），请先升级到同一版本",
            manifest.version
        ));
    }
    if manifest.snapshot_id.trim().is_empty() {
        return Err("共享端清单缺少快照编号".into());
    }
    if manifest.files.len() > MAX_MANIFEST_FILES {
        return Err(format!("共享端文件数量异常（{}）", manifest.files.len()));
    }
    let mut seen = HashSet::new();
    let mut seen_lower = HashSet::new();
    for file in &manifest.files {
        safe_relative(&file.path)
            .map_err(|err| format!("共享端文件路径不安全：{}（{err}）", file.path))?;
        let segments: Vec<&str> = file.path.split('/').collect();
        let first = segments.first().copied().unwrap_or_default();
        // 顶层 `.trash` / `backups` / `sync` 拒绝外，任意层级的同名目录也要拒绝：
        // 只查第一段时，`json/pages/.trash/x` 这类嵌套回收站会被接受并写进本机。
        let dir_count = segments.len().saturating_sub(1);
        if SKIP_DIRS.contains(&first)
            || segments[..dir_count]
                .iter()
                .any(|part| SKIP_DIRS.contains(part))
        {
            return Err(format!("共享端清单包含不允许同步的目录：{}", file.path));
        }
        let name = file.path.rsplit('/').next().unwrap_or_default();
        if skipped_file(name) {
            return Err(format!("共享端清单包含不应同步的文件：{}", file.path));
        }
        if file.hash.len() != 16 || !file.hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("共享端文件摘要格式不正确：{}", file.path));
        }
        if !seen.insert(file.path.as_str()) {
            return Err(format!("共享端清单里有重复文件：{}", file.path));
        }
        if !seen_lower.insert(file.path.to_lowercase()) {
            return Err(format!("共享端清单里有仅大小写不同的文件：{}", file.path));
        }
    }
    Ok(())
}

fn move_to_trash(data_dir: &Path, trash_root: &Path, rel: &Path) -> Result<bool, String> {
    let from = data_dir.join(rel);
    if !from.exists() {
        return Ok(false);
    }
    let target = trash_root.join(rel);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建回收目录失败：{e}"))?;
    }
    let mut candidate = target.clone();
    let mut n = 2;
    while candidate.exists() {
        let name = target
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| "item".to_string());
        candidate = target.with_file_name(format!("{name}-{n}"));
        n += 1;
    }
    fs::rename(&from, &candidate)
        .map_err(|e| format!("把本机独有文件移入回收站失败（{}）：{e}", from.display()))?;
    Ok(true)
}

fn ensure_parent(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("创建目录失败 {}：{e}", parent.display()))?;
    }
    Ok(())
}

struct ApplyStats {
    copied: usize,
    trashed: usize,
    merged_rows: usize,
}

/// 下载条目在共享端的来源：快照内序号，或实时资料库清单内序号。
#[derive(Debug, Clone, Copy)]
pub(crate) enum FileSource {
    Snapshot(usize),
    Library(usize),
}

fn apply_overwrite(
    data_dir: &Path,
    staging: &Path,
    manifest: &Manifest,
    files: &[(FileSource, &ManifestFile, PathBuf)],
    trash_root: &Path,
    include_library: bool,
    stats: &mut ApplyStats,
) -> Result<(), String> {
    let manifest_set: HashSet<&str> = manifest
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    let mut local_files = Vec::new();
    if data_dir.is_dir() {
        // 覆盖模式要找出本机独有的所有文件（含 SQLite 侧车等），不按同步跳过规则过滤。
        collect_files(data_dir, data_dir, false, &mut local_files)?;
    }
    for (rel_text, _) in &local_files {
        if manifest_set.contains(rel_text.as_str()) {
            continue;
        }
        // 不含 library 的覆盖同步只覆盖基础数据：本机资料库必须原样保留，不能当「本机独有」清走。
        if !include_library && rel_text.starts_with("library/") {
            continue;
        }
        let rel = safe_relative(rel_text)?;
        if move_to_trash(data_dir, trash_root, &rel)? {
            stats.trashed += 1;
        }
    }
    for (_, file, rel) in files {
        let file = *file;
        let staged = staging.join(rel);
        if !staged.is_file() {
            // 大小与哈希一致、没有重新下载的文件：原地保留即可。
            continue;
        }
        let dst = data_dir.join(rel);
        if dst.is_dir() && move_to_trash(data_dir, trash_root, rel)? {
            stats.trashed += 1;
        }
        ensure_parent(&dst)?;
        fs::copy(&staged, &dst).map_err(|e| format!("写入本地文件失败（{}）：{e}", file.path))?;
        stats.copied += 1;
    }
    Ok(())
}

fn apply_incremental(
    data_dir: &Path,
    staging: &Path,
    manifest: &Manifest,
    files: &[(FileSource, &ManifestFile, PathBuf)],
    trash_root: &Path,
    stats: &mut ApplyStats,
) -> Result<(), String> {
    for (_, file, rel) in files {
        let file = *file;
        if file.path == crate::paths::DB_REL_PATH {
            continue;
        }
        let staged = staging.join(rel);
        if !staged.is_file() {
            continue;
        }
        let dst = data_dir.join(rel);
        if dst.is_dir() && move_to_trash(data_dir, trash_root, rel)? {
            stats.trashed += 1;
        }
        ensure_parent(&dst)?;
        fs::copy(&staged, &dst).map_err(|e| format!("写入本地文件失败（{}）：{e}", file.path))?;
        stats.copied += 1;
    }
    if !manifest.files.iter().any(|file| file.path == crate::paths::DB_REL_PATH) {
        return Ok(());
    }
    let staged_db = staging.join(crate::paths::DB_REL_PATH);
    if !staged_db.is_file() {
        // 数据库内容一致（哈希相同）被跳过，无需合并。
        return Ok(());
    }
    let local_db = data_dir.join(crate::paths::DB_REL_PATH);
    if local_db.is_file() {
        stats.merged_rows = dbmerge::merge_database(&local_db, &staged_db)?;
    } else {
        ensure_parent(&local_db)?;
        let db_dir = data_dir.join(crate::paths::DB_DIR_NAME);
        for suffix in ["-wal", "-shm", "-journal"] {
            let sidecar = db_dir.join(format!("autokit.db{suffix}"));
            if sidecar.exists() {
                let rel = PathBuf::from(format!("db/autokit.db{suffix}"));
                if move_to_trash(data_dir, trash_root, &rel)? {
                    stats.trashed += 1;
                }
            }
        }
        fs::copy(&staged_db, &local_db).map_err(|e| format!("写入本机数据库失败：{e}"))?;
        stats.copied += 1;
    }
    Ok(())
}

/// 下载校验后的落地：先备份，再按模式应用到 `carre/data/`。
pub(crate) fn pull_verified(
    base: &Path,
    host: &str,
    port: u16,
    manifest: &Manifest,
    files: &[(FileSource, &ManifestFile, PathBuf)],
    mode: SyncMode,
    include_library: bool,
    on: &mut SyncProgress<'_>,
) -> Result<PullSummary, String> {
    let data_dir = base.join("carre").join("data");
    fs::create_dir_all(&data_dir).map_err(|e| format!("创建数据目录失败：{e}"))?;
    crate::db::checkpoint_at(&crate::paths::db_file_at(base))?;

    let root = sync_root(base);
    fs::create_dir_all(&root).map_err(|e| format!("创建同步暂存目录失败：{e}"))?;
    let staging = root.join(format!("download-{}-{}", stamp(), std::process::id()));
    fs::create_dir_all(&staging).map_err(|e| format!("创建同步暂存目录失败：{e}"))?;

    let outcome: Result<PullSummary, String> = (|| {
        // 1. 规划：本机已有且大小 / 哈希都与清单一致的文件直接原地保留（两种模式都安全：
        // 内容本来就与共享端一致；覆盖模式随后仍会把本机独有文件清进回收站）。
        let mut plan = Vec::new();
        let mut skipped = 0usize;
        for (source, file, rel) in files {
            let source = *source;
            let file = *file;
            let local = data_dir.join(rel);
            if local.is_file()
                && fs::metadata(&local).map(|meta| meta.len()).ok() == Some(file.size)
                && hash_file(&local).ok().as_deref() == Some(file.hash.as_str())
            {
                skipped += 1;
                continue;
            }
            plan.push((source, file, rel.clone()));
        }
        let total = plan.len() as u64;

        // 2. 先全部下到暂存目录并逐个校验；任何一步失败都不碰本地数据。
        let mut downloaded = 0usize;
        for (source, file, rel) in &plan {
            let source = *source;
            let file = *file;
            if !on(
                downloaded as u64,
                total.max(1),
                &format!("正在下载：{}", file.path),
            ) {
                return Err(CANCELLED.into());
            }
            let dest = staging.join(rel);
            let got = match source {
                FileSource::Snapshot(index) => {
                    http::download_file(host, port, index, &dest, file.size)?
                }
                FileSource::Library(index) => {
                    http::download_library_file(host, port, index, &dest, file.size)?
                }
            };
            if got != file.size {
                return Err(format!("文件大小不一致：{}", file.path));
            }
            if hash_file(&dest)? != file.hash {
                return Err(format!(
                    "文件校验失败（内容在传输中变化或损坏）：{}",
                    file.path
                ));
            }
            downloaded += 1;
            if !on(
                downloaded as u64,
                total.max(1),
                &format!("已下载：{}", file.path),
            ) {
                return Err(CANCELLED.into());
            }
        }

        // 3. 写入前先做兼容性检查，再自动备份（任何本机字节都还没改）。
        if mode == SyncMode::Incremental {
            let staged_db = staging.join(crate::paths::DB_REL_PATH);
            let local_db = data_dir.join(crate::paths::DB_REL_PATH);
            if staged_db.is_file() && local_db.is_file() {
                dbmerge::check_compatible(&local_db, &staged_db)?;
            }
        }
        if !on(0, 1, "正在备份当前数据…") {
            return Err(CANCELLED.into());
        }
        let backup_info = backup::make(base, "同步前")?;
        if !on(0, 1, "正在写入本地数据…") {
            return Err(format!("已取消写入；同步前备份：{}", backup_info.name));
        }
        let trash_root = data_dir.join(".trash").join(format!(
            "sync-{}-{}",
            if mode == SyncMode::Overwrite {
                "overwrite"
            } else {
                "incremental"
            },
            stamp()
        ));
        let mut stats = ApplyStats {
            copied: 0,
            trashed: 0,
            merged_rows: 0,
        };
        let applied = match mode {
            SyncMode::Overwrite => apply_overwrite(
                &data_dir,
                &staging,
                manifest,
                files,
                &trash_root,
                include_library,
                &mut stats,
            ),
            SyncMode::Incremental => apply_incremental(
                &data_dir,
                &staging,
                manifest,
                files,
                &trash_root,
                &mut stats,
            ),
        };
        if let Err(err) = applied {
            return Err(format!(
                "{err}；同步前备份已保留：{}（可在备份列表还原）",
                backup_info.name
            ));
        }
        let scope_text = if include_library {
            "含 library"
        } else {
            "不含 library，本机资料库保留"
        };
        let message = match mode {
            SyncMode::Overwrite => format!(
                "覆盖同步（{scope_text}）完成：已用 {} 的数据替换本机内容（写入 {} 个文件，移入回收站 {} 项）",
                manifest.device_name, stats.copied, stats.trashed
            ),
            SyncMode::Incremental => format!(
                "增量同步（{scope_text}）完成：已从 {} 同步（下载 {} 个文件，跳过 {} 个未变化文件，合并数据库 {} 行，保留本机独有内容）",
                manifest.device_name, stats.copied, skipped, stats.merged_rows
            ),
        };
        let _ = on(total.max(1), total.max(1), "同步完成");
        Ok(PullSummary {
            mode,
            include_library,
            device_name: manifest.device_name.clone(),
            files_total: manifest.files.len(),
            downloaded,
            copied: stats.copied,
            skipped,
            trashed: stats.trashed,
            merged_rows: stats.merged_rows,
            backup_name: backup_info.name.clone(),
            backup_dir: backup_info.dir.display().to_string(),
            message,
        })
    })();

    // 暂存目录是本次下载的临时副本，无论成败都清掉（失败时本地数据还没被改过）。
    let _ = fs::remove_dir_all(&staging);
    outcome
}
