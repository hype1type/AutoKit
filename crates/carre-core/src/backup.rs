//! 整库备份 / 还原。
//!
//! 配置丢了顶多重设一次，但 `carre/data/` 里是几百张**手工挂上去**的图、
//! 321 份规格分片、录好的工具页条目 —— 这些丢了就得重新扫 PDF 裁一遍。
//! 所以这里备份的是「整库」，不是某一个文件。
//!
//! ## 备份范围
//!
//! ```text
//! carre/backups/20261031-053000/
//! ├── data/      ← carre/data/ 中除 `.trash`、汽车标准件图片外的内容（规格分片、页面、模板、分组）
//! └── config/    ← carre/config/ 整棵（界面设置、录入标记、历史库、注册码）
//! ```
//!
//! ## 几条刻意的取舍
//!
//! - 备份**放在 `carre/backups/`**，跟 data/config 平级而不是塞进它们里面 ——
//!   否则下一次备份会把上一次的备份也包进去，一次比一次大。
//! - **跳过 `.trash`**：那是删图后的回收站，备份它等于把垃圾也存一份。
//!   还原之后回收站是空的，但不影响任何在用的数据。
//! - **跳过汽车标准件图片目录**（`data/library/specs/images/`，旧布局 `data/specs/images/`）：
//!   约 300 MB 的静态图片，能从 PDF 重新裁取，不必每次备份 / 同步前备份都复制一份。
//!   规格分片 `specs/parts`、标准件对照表等小数据照常备份；还原是合并覆盖，
//!   备份里没有图片也不会删掉本机现有的图片。
//! - 还原前**先把当前库也备一份**（`还原前-…`），选错备份也能退回来。
//! - 还原是「覆盖」不是「清空重建」：备份里没有的文件保持原样。这样从旧备份
//!   还原不会顺手删掉你后来新挂的图之外的东西 —— 该删的自己在界面上删。
//!
//! 所有函数都接受 `base`（项目根）参数而不是直接读全局路径，
//! 单测才能用临时目录跑，不会碰到真实数据。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// 用户取消时返回的错误文本（命令层原样透给前端）。
pub const CANCELLED: &str = "已取消";

/// 进度回调：`(已完成, 总数, 当前文件)` → 返回 `false` 表示取消。
///
/// 用 `FnMut` 而不是 trait object：调用方几乎都是闭包（命令层把事件发给窗口），
/// 泛型能让编译器把它内联掉 —— 几万个文件时这点开销是看得见的。
pub type Progress<'a> = dyn FnMut(u64, u64, &str) -> bool + 'a;

/// 复制过程中的进度上下文。
struct CopyCtx<'a> {
    done: u64,
    total: u64,
    on: &'a mut Progress<'a>,
}

/// 一起备份的两棵子树（`carre/<name>` → `<备份目录>/<name>`）。
const TREES: [&str; 2] = ["data", "config"];

/// 1.3.x 的备份把这三个文件摊在备份目录顶层；还原时照样认。
const LEGACY_ROOT_FILES: [&str; 3] = ["config.json", "marks.json", "history.json"];

/// 复制时整目录跳过的名字。
const SKIP_DIRS: [&str; 2] = [".trash", "backups"];

/// 常规备份跳过的数据目录（相对 `carre/data/`，统一 `/` 分隔）。
///
/// 汽车标准件图片是一份约 300 MB、可由 PDF 重新裁取的静态素材，备份 / 同步前备份
/// 反复复制它既慢又占空间。只跳图片目录；`specs/parts` 分片、`standard_parts.json`、
/// `page_groups.json` 等用户数据照常备份。
const SKIP_DATA_DIRS: [&str; 2] = ["library/specs/images", "specs/images"];

/// 复制时跳过的文件后缀：写到一半的临时文件、SQLite 侧车文件都没有备份价值。
const SKIP_SUFFIX: [&str; 5] = [".tmp", ".importing", "-wal", "-shm", "-journal"];

/// 复制时跳过的**具体文件名**（哪怕在 `config/` 里）。
///
/// 历史版本的 `ai.json` 里可能存过接口 api_key：AI 功能已移除，但老数据目录里仍可能
/// 留着这个文件。备份目录经常被整个拷给别人（换机器、发给同事看数据），密钥不该跟着走；
/// 还原时它也不会被覆盖 —— 因为备份里根本没有它。
const SKIP_FILES: [&str; 1] = ["ai.json"];

/// 一次备份的结果。
#[derive(Debug, Clone)]
pub struct BackupInfo {
    /// 备份目录本身。
    pub dir: PathBuf,
    /// 备份名（目录名，界面上显示这个）。
    pub name: String,
    pub files: usize,
    pub bytes: u64,
}

impl BackupInfo {
    /// 「12.3 MB / 486 个文件」这种给人看的一行。
    pub fn summary(&self) -> String {
        format!("{} 个文件 · {}", self.files, human_bytes(self.bytes))
    }
}

fn human_bytes(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// 备份放在 `carre/backups/`。
pub fn backup_root(base: &Path) -> PathBuf {
    base.join("carre").join("backups")
}

fn stamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

/// 做一次备份。`tag` 用作目录名前缀（`"库"`、`"还原前"`）。
///
/// 同名目录已存在时加 `-2`、`-3`：同秒钟点两次也不会互相覆盖。
pub fn make(base: &Path, tag: &str) -> Result<BackupInfo, String> {
    make_with(base, tag, &mut |_, _, _| true)
}

/// 带进度、可取消的备份。
///
/// 复制前先数一遍文件总数（只 `read_dir`，不读内容，几百毫秒），这样进度条从
/// 一开始就是确定的；数不出来（权限问题）就当 0，界面退化成不确定进度。
pub fn make_with(base: &Path, tag: &str, on: &mut Progress<'_>) -> Result<BackupInfo, String> {
    let db_path = crate::paths::db_file_at(base);
    // SQLite 用 WAL 时只拷 .db 会丢最近的提交；备份前先并回主库。
    crate::db::checkpoint_at(&db_path)?;
    let root = backup_root(base);
    fs::create_dir_all(&root).map_err(|e| format!("备份目录建不出来：{e}"))?;
    let (name, dir) = unique_slot(&root, tag)?;

    let mut stats = Stats::default();

    let mut total = 0;
    for tree in TREES {
        let src = base.join("carre").join(tree);
        if src.is_dir() {
            total += count_tree(&src, tree, "", true);
        }
    }
    let mut ctx = CopyCtx { done: 0, total, on };

    // 内容数据 + 设置，两棵子树各自整棵复制
    for tree in TREES {
        let src = base.join("carre").join(tree);
        if src.is_dir() {
            let dst = dir.join(tree);
            copy_tree(&src, &dst, tree, "", &mut stats, &mut ctx)
                .map_err(|e| copy_error(e, tree))?;
        }
    }
    let (done, total) = (ctx.done, ctx.total.max(ctx.done));
    (ctx.on)(done, total, "备份完成");

    Ok(BackupInfo {
        dir,
        name,
        files: stats.files,
        bytes: stats.bytes,
    })
}

/// 在 `carre/backups/` 下为新备份占一个不重名的空目录（`<tag>-<时间戳>`）。
pub(crate) fn unique_slot(root: &Path, tag: &str) -> Result<(String, PathBuf), String> {
    let mut name = format!("{tag}-{}", stamp());
    let mut dir = root.join(&name);
    let mut n = 2;
    while dir.exists() {
        name = format!("{tag}-{}-{n}", stamp());
        dir = root.join(&name);
        n += 1;
    }
    fs::create_dir_all(&dir).map_err(|e| format!("备份目录建不出来：{e}"))?;
    Ok((name, dir))
}

/// 把 `carre/data/` 里的现有内容整体移进一份备份（同一卷 rename，不复制），
/// 仅留在原地的 `keep` 路径（相对 `data/`，如 `library/standard_parts.json`）与
/// 顶层 `.trash` 不动。
///
/// 「清空数据」用：移动本身就是一份可在备份列表里还原的备份 —— 几百 MB 的
/// 图库不用先复制再删，省掉双份空间，也避免「复制到一半」留下半份备份。
/// 移动失败会把已移走的条目原样搬回去，不会留下删一半的库。
pub fn move_data_aside(base: &Path, tag: &str, keep: &[&str]) -> Result<BackupInfo, String> {
    let data = crate::paths::data_dir_at(base);
    if !data.is_dir() {
        return Err("数据目录不存在".into());
    }
    // 同 make_with：先把 WAL 并回主库，再整体挪走。
    crate::db::checkpoint_at(&crate::paths::db_file_at(base))?;
    let root = backup_root(base);
    fs::create_dir_all(&root).map_err(|e| format!("备份目录建不出来：{e}"))?;
    let (name, dir) = unique_slot(&root, tag)?;
    let dst_data = dir.join("data");
    fs::create_dir_all(&dst_data).map_err(|e| format!("备份目录建不出来：{e}"))?;

    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut stats = Stats::default();
    if let Err(err) = move_dir_contents(&data, &dst_data, "", keep, &mut moved, &mut stats) {
        // 回滚已移走的条目：宁可维持原样，也不能只清了一半
        for (orig, moved_to) in moved.iter().rev() {
            let _ = fs::rename(moved_to, orig);
        }
        let _ = fs::remove_dir(&dst_data);
        let _ = fs::remove_dir(&dir);
        return Err(err);
    }
    if moved.is_empty() {
        let _ = fs::remove_dir(&dst_data);
        let _ = fs::remove_dir(&dir);
        return Err("当前没有可清空的数据".into());
    }
    Ok(BackupInfo {
        dir,
        name,
        files: stats.files,
        bytes: stats.bytes,
    })
}

/// 逐项搬走 `src` 的内容到 `dst`；`rel_prefix` 是相对 `data/` 的路径（统一 `/`）。
/// `keep` 里的文件不搬；若某个目录里还有保留项，只递归搬走同级的其它内容。
fn move_dir_contents(
    src: &Path,
    dst: &Path,
    rel_prefix: &str,
    keep: &[&str],
    moved: &mut Vec<(PathBuf, PathBuf)>,
    stats: &mut Stats,
) -> Result<(), String> {
    let entries = fs::read_dir(src).map_err(|e| format!("读数据目录失败：{e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("读数据目录失败：{e}"))?;
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();
        let rel = if rel_prefix.is_empty() {
            name.to_string()
        } else {
            format!("{rel_prefix}/{name}")
        };
        if rel_prefix.is_empty() && name == ".trash" {
            continue;
        }
        if keep.iter().any(|k| *k == rel) {
            continue;
        }
        let from = entry.path();
        let ty = entry
            .file_type()
            .map_err(|e| format!("读取文件类型失败：{e}"))?;
        let has_kept_child = ty.is_dir()
            && keep
                .iter()
                .any(|k| k.starts_with(&format!("{rel}/")));
        if has_kept_child {
            move_dir_contents(&from, dst, &rel, keep, moved, stats)?;
            continue;
        }
        let to = dst.join(&rel);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建备份子目录失败：{e}"))?;
        }
        let (files, bytes) = if ty.is_dir() {
            measure(&from)
        } else {
            (1, entry.metadata().map(|m| m.len()).unwrap_or(0))
        };
        fs::rename(&from, &to).map_err(|err| format!("把 {rel} 移入备份失败：{err}"))?;
        moved.push((from, to));
        stats.files += files;
        stats.bytes += bytes;
    }
    Ok(())
}

/// 列出已有备份（按名字倒序＝最新在前）。
pub fn list(base: &Path) -> Vec<BackupInfo> {
    let root = backup_root(base);
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut out: Vec<BackupInfo> = entries
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| {
            let path = e.path();
            let (files, bytes) = measure(&path);
            BackupInfo {
                name: e.file_name().to_string_lossy().to_string(),
                dir: path,
                files,
                bytes,
            }
        })
        .collect();
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

/// 彻底删除一份备份（不可恢复，界面上必须先二次确认）。
///
/// 只接受 `list(base)` 能列出来的目录名，并再次核对其父目录就是 `carre/backups/`，
/// 避免伪造目录名（如 `../data`）把删除引到备份目录之外。备份是副本，删除不会碰
/// 当前数据目录；如果只是不想用它，放着不管也不会被还原，除非用户主动选择。
pub fn delete(base: &Path, name: &str) -> Result<(), String> {
    let info = list(base)
        .into_iter()
        .find(|info| info.name == name)
        .ok_or_else(|| format!("找不到备份：{name}"))?;
    let root = backup_root(base);
    if info.dir.parent() != Some(root.as_path()) {
        return Err("备份路径异常，已拒绝删除".into());
    }
    if info.dir.exists() {
        fs::remove_dir_all(&info.dir)
            .map_err(|e| format!("删不掉备份 {}：{e}", info.name))?;
    }
    Ok(())
}

/// 从某个备份还原。返回 `(还原了多少文件, 还原前的安全备份目录)`。
///
/// 顺序是「先备份当前 → 再覆盖」，中途失败至少还有还原前那份。
pub fn restore(backup: &Path, base: &Path) -> Result<(usize, PathBuf), String> {
    restore_with(backup, base, &mut |_, _, _| true)
}

/// 带进度、可取消的还原。
///
/// 进度总数把「先备份当前库」那一步也算进去 —— 那一步同样是整库复制，
/// 而且往往比还原本身还慢；不给它进度，用户会以为卡在 0%。
pub fn restore_with(
    backup: &Path,
    base: &Path,
    on: &mut Progress<'_>,
) -> Result<(usize, PathBuf), String> {
    if !backup.is_dir() {
        return Err("这个备份目录不存在".into());
    }
    if !backup.join("data").is_dir() && !backup.join("config").is_dir() {
        return Err("不像是一个备份目录（既没有 data/ 也没有 config/）".into());
    }

    let mut incoming = 0;
    for tree in TREES {
        let src = backup.join(tree);
        if src.is_dir() {
            // 旧备份里可能仍有标准件图片，还原时会真的复制它们，所以源备份全数计入。
            incoming += count_tree(&src, tree, "", false);
        }
    }
    let mut safety_total = 0;
    for tree in TREES {
        let src = base.join("carre").join(tree);
        if src.is_dir() {
            safety_total += count_tree(&src, tree, "", true);
        }
    }
    let total = incoming + safety_total;

    // 先把手头这份存起来：宁可多花几秒，也不能让「选错备份」变成不可逆
    let safety = make_with(base, "还原前", &mut |done, _sub, text| {
        on(
            done.min(safety_total),
            total,
            &format!("先备份当前库：{text}"),
        )
    })?;

    let mut stats = Stats::default();
    let mut ctx = CopyCtx {
        done: safety_total,
        total,
        on,
    };
    let backup_has_db = backup.join("data").join("db").join("autokit.db").is_file()
        || backup.join("data").join("autokit.db").is_file();
    let backup_has_data = backup.join("data").is_dir();
    if backup_has_data {
        // 旧库的 -wal/-shm 不能跟着新 .db 一起用，否则会回放旧事务；挪进回收站保留。
        let data_dir = crate::paths::data_dir_at(base);
        let db_dir = data_dir.join(crate::paths::DB_DIR_NAME);
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
        let sidecar_trash = data_dir.join(".trash").join(format!("db-sidecars-{stamp}"));
        let mut trash_ready = false;
        for suffix in ["-wal", "-shm", "-journal"] {
            let sidecar = db_dir.join(format!("autokit.db{suffix}"));
            if sidecar.exists() {
                if !trash_ready {
                    let _ = fs::create_dir_all(&sidecar_trash);
                    trash_ready = true;
                }
                let target = sidecar_trash.join(format!("autokit.db{suffix}"));
                let _ = fs::rename(&sidecar, target);
            }
        }
        if !backup_has_db {
            // 这是数据库迁移前的旧备份：把当前 autokit.db 挪进回收站，
            // 让还原后的旧 JSON 在下一次 ensure_ready 时重新导入成新库。
            let db = db_dir.join("autokit.db");
            if db.exists() {
                if !trash_ready {
                    let _ = fs::create_dir_all(&sidecar_trash);
                }
                let target = sidecar_trash.join("autokit.db");
                fs::rename(&db, &target)
                    .map_err(|e| format!("旧数据库挪进回收目录失败：{e}"))?;
            }
        }
    }
    for tree in TREES {
        let src = backup.join(tree);
        if src.is_dir() {
            let dst = base.join("carre").join(tree);
            if tree == "data" {
                // 兼容 1.30.28 及以前的旧备份：按映射落到新的 db/json/library 布局。
                copy_tree_mapped(&src, &dst, &mut stats, &mut ctx)
                    .map_err(|e| copy_error(e, tree))?;
            } else {
                copy_tree(&src, &dst, tree, "", &mut stats, &mut ctx)
                    .map_err(|e| copy_error(e, tree))?;
            }
        }
    }
    // 1.3.x 的备份：三个 json 摊在顶层，还原时落回 carre/config/
    for file in LEGACY_ROOT_FILES {
        let src = backup.join(file);
        if src.is_file() {
            let dst = base.join("carre").join("config").join(file);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("建 config 目录失败：{e}"))?;
            }
            fs::copy(&src, &dst).map_err(|e| format!("还原本 {file} 失败：{e}"))?;
            stats.files += 1;
        }
    }
    let (done, total) = (ctx.done.max(ctx.total), ctx.total.max(ctx.done));
    (ctx.on)(done, total, "还原完成");

    Ok((stats.files, safety.dir))
}

/// 旧版备份 `data/<相对路径>` 到新版三类目录的映射；已经是新布局的原样保留。
fn map_backup_data_rel(rel: &str) -> PathBuf {
    // 旧备份里的接插件库数据文件：无论旧布局摊在 data/ 顶层还是已进 library/，
    // 都直接落到新文件名，避免还原后再留一份旧名文件。
    if rel == "electric.json" || rel == "library/electric.json" {
        return PathBuf::from("library").join("connector_library.json");
    }
    let first = rel.split('/').next().unwrap_or(rel);
    let category = if matches!(first, "db" | "json" | "library") {
        return PathBuf::from(rel);
    } else if matches!(
        first,
        "autokit.db" | "autokit.db-wal" | "autokit.db-shm" | "autokit.db-journal"
    ) {
        "db"
    } else if matches!(
        first,
        "standard_parts.json"
            | "page_groups.json"
            | "connector_library.json"
            | "symbol_library.json"
            | "specs"
            | "part_specs.json"
    ) {
        "library"
    } else {
        "json"
    };
    PathBuf::from(category).join(rel)
}

/// 还原备份里的 `data/`：按 [`map_backup_data_rel`] 落到新布局。
fn copy_tree_mapped(
    src: &Path,
    dst_root: &Path,
    stats: &mut Stats,
    ctx: &mut CopyCtx<'_>,
) -> io::Result<()> {
    copy_tree_mapped_inner(src, dst_root, "", stats, ctx)
}

fn copy_tree_mapped_inner(
    dir: &Path,
    dst_root: &Path,
    rel_prefix: &str,
    stats: &mut Stats,
    ctx: &mut CopyCtx<'_>,
) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let ty = entry.file_type()?;
        let rel = if rel_prefix.is_empty() {
            name_str.to_string()
        } else {
            format!("{rel_prefix}/{name_str}")
        };
        if ty.is_dir() {
            if SKIP_DIRS.iter().any(|s| *s == name_str) {
                continue;
            }
            copy_tree_mapped_inner(&entry.path(), dst_root, &rel, stats, ctx)?;
        } else if ty.is_file() {
            if SKIP_SUFFIX.iter().any(|s| name_str.ends_with(s))
                || SKIP_FILES.iter().any(|s| *s == name_str)
            {
                continue;
            }
            let to = dst_root.join(map_backup_data_rel(&rel));
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &to)?;
            stats.files += 1;
            stats.bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
            ctx.done += 1;
            if ctx.done % 20 == 0 || ctx.done >= ctx.total {
                let (done, total, label) = (ctx.done, ctx.total, rel);
                if !(ctx.on)(done, total, &label) {
                    return Err(io::Error::new(io::ErrorKind::Interrupted, CANCELLED));
                }
            }
        }
    }
    Ok(())
}

/// 复制失败的文案：被取消不是「失败」，别让用户以为数据出问题了。
fn copy_error(err: io::Error, tree: &str) -> String {
    if err.kind() == io::ErrorKind::Interrupted {
        CANCELLED.to_string()
    } else {
        format!("复制 {tree} 失败：{err}")
    }
}

#[derive(Default)]
struct Stats {
    files: usize,
    bytes: u64,
}

fn join_rel(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}/{name}")
    }
}

/// 这条相对路径（相对 `carre/<tree>`）是否属于常规备份跳过的大目录。
fn skip_backup_dir(tree: &str, rel: &str) -> bool {
    tree == "data" && SKIP_DATA_DIRS.iter().any(|p| *p == rel)
}

/// 递归复制目录。`dst` 不存在就建。每 20 个文件汇报一次进度并检查取消。
fn copy_tree(
    src: &Path,
    dst: &Path,
    tree: &str,
    rel_prefix: &str,
    stats: &mut Stats,
    ctx: &mut CopyCtx<'_>,
) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let ty = entry.file_type()?;

        if ty.is_dir() {
            if SKIP_DIRS.iter().any(|s| *s == name_str) {
                continue;
            }
            let child_rel = join_rel(rel_prefix, &name_str);
            if skip_backup_dir(tree, &child_rel) {
                continue;
            }
            copy_tree(&entry.path(), &dst.join(&name), tree, &child_rel, stats, ctx)?;
        } else if ty.is_file() {
            if SKIP_SUFFIX.iter().any(|s| name_str.ends_with(s)) {
                continue;
            }
            // 历史密钥文件不进备份（`config/ai.json`）
            if SKIP_FILES.iter().any(|s| *s == name_str) {
                continue;
            }
            let from = entry.path();
            let to = dst.join(&name);
            fs::copy(&from, &to)?;
            stats.files += 1;
            stats.bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);

            ctx.done += 1;
            if ctx.done % 20 == 0 || ctx.done >= ctx.total {
                let (done, total, label) = (ctx.done, ctx.total, name_str.to_string());
                if !(ctx.on)(done, total, &label) {
                    // 用 Interrupted 而不是新建错误类型：`io::Error` 本来就有这个语义，
                    // 上层 `copy_error` 按 kind 就能把「取消」和「真失败」分开。
                    return Err(io::Error::new(io::ErrorKind::Interrupted, CANCELLED));
                }
            }
        }
        // 符号链接等一律不碰
    }
    Ok(())
}

/// 数一遍要复制多少文件（跳过规则与 [`copy_tree`] 完全一致，否则进度条永远到不了 100%）。
///
/// `skip_ignored = false` 用于统计旧备份里待还原的全部文件（包括当年仍被备份的图片）。
fn count_tree(dir: &Path, tree: &str, rel_prefix: &str, skip_ignored: bool) -> u64 {
    let mut total = 0;
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let Ok(ty) = entry.file_type() else {
            continue;
        };
        if ty.is_dir() {
            if SKIP_DIRS.iter().any(|s| *s == name_str) {
                continue;
            }
            let child_rel = join_rel(rel_prefix, &name_str);
            if skip_ignored && skip_backup_dir(tree, &child_rel) {
                continue;
            }
            total += count_tree(&entry.path(), tree, &child_rel, skip_ignored);
        } else if ty.is_file()
            && !SKIP_SUFFIX.iter().any(|s| name_str.ends_with(s))
            && !SKIP_FILES.iter().any(|s| *s == name_str)
        {
            total += 1;
        }
    }
    total
}

/// 只数不复制（列表里显示大小用）。
fn measure(dir: &Path) -> (usize, u64) {
    let mut stats = Stats::default();
    let _ = measure_into(dir, &mut stats);
    (stats.files, stats.bytes)
}

fn measure_into(dir: &Path, stats: &mut Stats) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            measure_into(&entry.path(), stats)?;
        } else if ty.is_file() {
            stats.files += 1;
            stats.bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 造一个假的库：data 下有分片与图，config 下有 marks。
    fn fake_library(root: &Path) {
        let data = root.join("carre").join("data");
        let config = root.join("carre").join("config");
        fs::create_dir_all(data.join("library").join("specs").join("parts")).unwrap();
        fs::create_dir_all(data.join("library").join("specs").join("images").join("Q320")).unwrap();
        fs::create_dir_all(data.join(".trash")).unwrap();
        fs::create_dir_all(&config).unwrap();
        fs::write(
            data.join("library").join("specs").join("parts").join("Q320.json"),
            "{\"部件\":{}}",
        )
        .unwrap();
        fs::write(
            data.join("library").join("specs").join("images").join("Q320").join("a.png"),
            b"png",
        )
        .unwrap();
        fs::write(data.join(".trash").join("dead.png"), b"x").unwrap();
        fs::write(config.join("marks.json"), "{\"marked\":[]}").unwrap();
        fs::write(config.join("config.json"), "{}").unwrap();
    }

    #[test]
    fn backup_copies_data_and_config_but_not_trash() {
        let tmp = std::env::temp_dir().join(format!("carre-bk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fake_library(&tmp);

        let info = make(&tmp, "库").unwrap();
        assert_eq!(
            info.files, 3,
            "只应备到规格分片与两个配置文件，图片不进入常规备份，实际 {}",
            info.files
        );
        assert!(info.dir.join("data/library/specs/parts/Q320.json").is_file());
        assert!(
            !info.dir.join("data/library/specs/images").exists(),
            "汽车标准件图片目录（约 300 MB）不进入常规备份"
        );
        assert!(info.dir.join("config/marks.json").is_file());
        assert!(
            !info.dir.join("data/.trash/dead.png").exists(),
            "回收站里的删除文件不该进备份"
        );

        // 备份目录不能落进 data 里（否则下次备份会把自己包进去）
        assert!(info.dir.starts_with(backup_root(&tmp)));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn restore_keeps_local_standard_part_images_untouched() {
        let tmp = std::env::temp_dir().join(format!("carre-img-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fake_library(&tmp);

        let info = make(&tmp, "库").unwrap();
        let img = tmp.join("carre/data/library/specs/images/Q320/a.png");
        fs::write(&img, b"newer-image").unwrap();
        restore(&info.dir, &tmp).unwrap();
        assert_eq!(
            fs::read(&img).unwrap(),
            b"newer-image",
            "备份不含图片，还原既不该覆盖也不该删掉本机图片"
        );
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn delete_removes_only_named_backup_and_rejects_bad_names() {
        let tmp = std::env::temp_dir().join(format!("carre-delbk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fake_library(&tmp);
        let first = make(&tmp, "库").unwrap();
        let second = make(&tmp, "库").unwrap();

        delete(&tmp, &first.name).unwrap();
        assert!(!first.dir.exists(), "选中的备份目录应被删除");
        assert!(second.dir.is_dir(), "其它备份不受影响");
        assert!(
            tmp.join("carre/data/library/specs/parts/Q320.json").is_file(),
            "删备份绝不能碰当前数据"
        );

        assert!(delete(&tmp, "../data").is_err());
        assert!(delete(&tmp, "不存在的备份").is_err());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn backup_skips_ai_key_file() {
        let tmp = std::env::temp_dir().join(format!("carre-ai-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fake_library(&tmp);
        let ai = tmp.join("carre/config/ai.json");
        fs::write(&ai, r#"{"api_key":"sk-secret"}"#).unwrap();

        let info = make(&tmp, "库").unwrap();
        assert!(info.dir.join("config/marks.json").is_file(), "其余配置照备");
        assert!(
            !info.dir.join("config/ai.json").exists(),
            "ai.json 里有 api_key，不该跟着备份走"
        );

        // 还原是「合并覆盖」，不应删掉本机的密钥文件
        restore(&info.dir, &tmp).unwrap();
        assert!(ai.is_file(), "还原不该删掉本机的 ai.json");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn restore_puts_content_back_and_keeps_safety_copy() {
        let tmp = std::env::temp_dir().join(format!("carre-rs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fake_library(&tmp);

        let info = make(&tmp, "库").unwrap();

        // 改坏现场：覆盖一个分片、删掉 marks
        let shard = tmp.join("carre/data/library/specs/parts/Q320.json");
        let marks = tmp.join("carre/config/marks.json");
        fs::write(&shard, "{\"部件\":{\"Q320\":{}}}").unwrap();
        fs::remove_file(&marks).unwrap();

        let (count, safety) = restore(&info.dir, &tmp).unwrap();
        assert!(count > 0);
        assert_eq!(
            fs::read_to_string(&shard).unwrap(),
            "{\"部件\":{}}",
            "分片要还原成备份时的内容"
        );
        assert!(marks.is_file(), "配置文件要一起还原");
        assert!(safety.is_dir(), "还原前必须留一份当前库的备份");
        assert!(
            safety
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("还原前"),
            "安全备份要能一眼认出来"
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn empty_library_backs_up_without_panicking() {
        // 全新机器：data 还没建出来，备份也不该报错
        let tmp = std::env::temp_dir().join(format!("carre-empty-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let info = make(&tmp, "库").unwrap();
        assert_eq!(info.files, 0);
        assert!(info.dir.is_dir());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn restore_rejects_a_directory_that_is_not_a_backup() {
        let tmp = std::env::temp_dir().join(format!("carre-bad-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("随便一个目录")).unwrap();
        let err = restore(&tmp.join("随便一个目录"), &tmp).unwrap_err();
        assert!(err.contains("不像是一个备份目录"), "实际：{err}");
        let _ = fs::remove_dir_all(&tmp);
    }

    /// 取消要能真的停下来：回调返回 false 之后，后面的文件不再复制。
    #[test]
    fn cancel_stops_the_copy_and_reports_cancelled() {
        let tmp = std::env::temp_dir().join(format!("carre-cancel-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fake_library(&tmp);

        let mut seen = 0;
        let err = make_with(&tmp, "库", &mut |done, _total, _text| {
            seen = done;
            false // 第一次汇报就取消
        })
        .unwrap_err();

        assert_eq!(err, CANCELLED);
        assert!(seen > 0, "取消前应该至少汇报过一次进度");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn restoring_a_pre_database_backup_moves_current_db_aside() {
        let tmp = std::env::temp_dir().join(format!("carre-oldbk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fake_library(&tmp);
        // 当前机器已经迁到 SQLite
        let db = tmp.join("carre/data/db/autokit.db");
        fs::create_dir_all(db.parent().unwrap()).unwrap();
        {
            let conn = rusqlite::Connection::open(&db).unwrap();
            conn.execute_batch("CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT);")
                .unwrap();
        }
        // 旧版备份里只有 JSON，没有 autokit.db（故意保留旧布局验证还原映射）
        let old = backup_root(&tmp).join("旧版-20260101-000000.000");
        fs::create_dir_all(old.join("data")).unwrap();
        fs::write(
            old.join("data/standard_parts.json"),
            "{\"条目\":[{\"代号\":\"Q1\",\"产品名称\":\"旧螺栓\"}]}",
        )
        .unwrap();

        let (_, safety) = restore(&old, &tmp).unwrap();
        assert!(safety.is_dir());
        assert!(!db.exists(), "旧备份还原后要让旧 JSON 重新迁移");
        assert!(
            tmp.join("carre/data/library/standard_parts.json").is_file(),
            "旧备份的顶层 JSON 要映射进 library/"
        );
        let trashed = tmp.join("carre/data/.trash");
        let found = fs::read_dir(&trashed)
            .unwrap()
            .flatten()
            .any(|entry| entry.path().join("autokit.db").is_file());
        assert!(found, "当前数据库应挪进回收站保留");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn old_electric_backup_maps_to_connector_library_file() {
        assert_eq!(
            map_backup_data_rel("electric.json"),
            PathBuf::from("library/connector_library.json")
        );
        assert_eq!(
            map_backup_data_rel("library/electric.json"),
            PathBuf::from("library/connector_library.json")
        );
        assert_eq!(
            map_backup_data_rel("library/connector_library.json"),
            PathBuf::from("library/connector_library.json")
        );
    }

}
