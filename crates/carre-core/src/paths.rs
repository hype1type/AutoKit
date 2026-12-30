//! 运行期文件路径解析。
//!
//! 早期实现把 BASE_DIR 定成「包的上一级目录」。Rust 二进制位于
//! `rust/target/debug|release/`，因此这里从**可执行文件所在目录**向上找
//! 「含 `carre/data/library/standard_parts.json` 的目录」，找到即视为项目根。
//! 环境变量 `CARRE_HOME` 可显式覆盖（打包/便携使用时最省事）。
//!
//! ## 目录布局
//!
//! 程序碰的所有文件都在 `carre/` 这一棵里，按用途分文件夹 —— 不再往项目根
//! 散落 `config.json` / `ui.json` / `crash.log` / `.ico`：
//!
//! ```text
//! carre/
//! ├── config/    设置类：config.json、config.bak.json、ui.json、
//! │              marks.json、history.json、license.json、
//! │              pdf_prefs.json、image_rotation.json
//! ├── data/      内容数据，按存储形态分三类：
//! │   ├── db/       SQLite：autokit.db（主库 + WAL/SHM 侧车）
//! │   ├── json/     文件型内容：pages/、templates/、checks/、三类代号册、
//! │   │             harness/、ui_extra.json 等小 JSON
//! │   ├── library/  大体积 / 基本不改的领域资料：standard_parts.json、
//! │   │             connector_library.json、symbol_library.json、specs/（分片+图片）、
//! │   │             page_groups.json
//! │   └── .trash/   回收站（保留在 data 顶层）
//! ├── logs/      运行日志 app-YYYY-MM-DD.log + crash.log
//! ├── assets/    运行期读的资源（窗口图标）
//! └── backups/   整库备份
//! ```
//!
//! **边界**：`data/` 是「丢了就得重新录入」的内容，`config/` 是「丢了重设
//! 一次」的偏好；两者备份策略不同（见 [`crate::backup`]）。
//!
//! ## 老布局迁移
//!
//! 1.3.x 及更早版本配置直接写在项目根。启动时 [`migrate_legacy`] 会把这些
//! 文件搬到新位置，**只搬目标不存在的那几个**，重复调用无副作用。
//!
//! 1.30.28 及更早版本把 `autokit.db` / 页面 / 标准件目录都摊在 `data/` 顶层。
//! 启动时 [`migrate_storage_layout`] 按上述三类目录一次性归档；冲突项与无法
//! 归类的旧条目挪进 `data/.trash/storage-legacy-<时间>/`，不直接删除。

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// 自动探测出来的数据根（进程内解析一次）。
static DETECTED: OnceLock<PathBuf> = OnceLock::new();

/// 显式指定的数据根（[`init_with`]）。**每次调用都先看它**，所以不怕被
/// 别的代码提前触发自动探测 —— 那正是并行测试里踩到的坑：先跑到的用例
/// 把根定成了 `target/debug/deps`，后来的用例再想改就没机会了。
static OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

pub fn base_dir() -> &'static Path {
    if let Some(dir) = OVERRIDE.get() {
        return dir.as_path();
    }
    DETECTED.get_or_init(resolve_base_dir)
}

/// 显式指定数据根，之后的 [`base_dir`] 一律用它。
///
/// 返回是否设置成功：已经设置过时返回 `false`，原有值不变（先设的赢）。
///
/// 为什么需要它：`base_dir()` 原来只有「自动探测」一条路，测试只能靠「每个
/// 测试文件单独一个进程 + 改 `CARRE_HOME`」绕过 —— 而 `cargo test --lib`
/// 的所有用例挤在同一个进程里并行跑，谁先碰到 `base_dir()` 谁就替所有人定死
/// 目录，结果一批用例依赖「本机恰好有 carre/data」才能过。有了显式入口，
/// 测试可以拷一份 fixture 到临时目录再指过去，不碰真实数据、也不依赖执行顺序。
///
/// 生产代码**不要**调用它：自动探测（含 `CARRE_HOME`）已经覆盖了打包和便携场景。
pub fn init_with(base: impl Into<PathBuf>) -> bool {
    OVERRIDE.set(base.into()).is_ok()
}

/// 是否已经显式指定过数据根（测试里用来断言没被意外提前初始化）。
pub fn is_initialized() -> bool {
    OVERRIDE.get().is_some()
}

fn resolve_base_dir() -> PathBuf {
    if let Ok(home) = std::env::var("CARRE_HOME") {
        let p = PathBuf::from(home);
        if p.is_dir() {
            return p;
        }
    }

    // 同时认新布局（library/）与尚未迁移的旧布局（顶层），升级后首次启动仍能找到项目根。
    let new_marker = Path::new("carre")
        .join("data")
        .join("library")
        .join("standard_parts.json");
    let old_marker = Path::new("carre").join("data").join("standard_parts.json");
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }

    for start in roots {
        let mut cur: Option<&Path> = Some(start.as_path());
        for _ in 0..8 {
            let Some(dir) = cur else { break };
            if dir.join(&new_marker).is_file() || dir.join(&old_marker).is_file() {
                return dir.to_path_buf();
            }
            cur = dir.parent();
        }
    }

    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

// ---------------------------------------------------------------------------
// 目录
// ---------------------------------------------------------------------------

/// `carre/` 本身。
pub fn root_dir() -> PathBuf {
    base_dir().join("carre")
}

/// 设置类文件目录：`carre/config/`。
pub fn config_dir() -> PathBuf {
    root_dir().join("config")
}

/// 内容数据目录：`carre/data/`（其下再分 db / json / library 三类）。
pub fn data_dir() -> PathBuf {
    root_dir().join("data")
}

/// `data/` 下按存储形态划分的三类目录名。
pub const DB_DIR_NAME: &str = "db";
pub const JSON_DIR_NAME: &str = "json";
pub const LIBRARY_DIR_NAME: &str = "library";

/// SQLite 目录：`carre/data/db/`。
pub fn db_dir() -> PathBuf {
    data_dir().join(DB_DIR_NAME)
}

/// JSON 内容目录：`carre/data/json/`。
pub fn json_dir() -> PathBuf {
    data_dir().join(JSON_DIR_NAME)
}

/// 领域资料库目录：`carre/data/library/`。
pub fn library_dir() -> PathBuf {
    data_dir().join(LIBRARY_DIR_NAME)
}

/// 指定项目根下的 `carre/data/`（备份 / 同步等拿到显式 `base` 时用）。
pub fn data_dir_at(base: &Path) -> PathBuf {
    base.join("carre").join("data")
}

/// 指定项目根下的 SQLite 主库：`carre/data/db/autokit.db`。
pub fn db_file_at(base: &Path) -> PathBuf {
    data_dir_at(base)
        .join(DB_DIR_NAME)
        .join("autokit.db")
}

/// 同步清单里数据库的固定相对路径（相对 `data/`，统一 `/` 分隔）。
pub const DB_REL_PATH: &str = "db/autokit.db";

/// 默认 SQLite 主库：`carre/data/db/autokit.db`。
pub fn db_file() -> PathBuf {
    db_dir().join("autokit.db")
}

/// 运行日志目录：`carre/logs/`。
pub fn logs_dir() -> PathBuf {
    root_dir().join("logs")
}

/// 运行期资源目录：`carre/assets/`。
pub fn assets_dir() -> PathBuf {
    root_dir().join("assets")
}

/// 整库备份目录：`carre/backups/`。
pub fn backups_dir() -> PathBuf {
    root_dir().join("backups")
}

// ---------------------------------------------------------------------------
// 设置类文件
// ---------------------------------------------------------------------------

pub fn config_file() -> PathBuf {
    config_dir().join("config.json")
}

/// 打开设置面板时自动存的那份（`config.bak.json`）。
pub fn config_backup_file() -> PathBuf {
    config_dir().join("config.bak.json")
}

/// 侧栏折叠状态等纯界面偏好：`ui.json`。
pub fn ui_file() -> PathBuf {
    config_dir().join("ui.json")
}

pub fn history_file() -> PathBuf {
    config_dir().join("history.json")
}

pub fn mark_file() -> PathBuf {
    config_dir().join("marks.json")
}

/// 注册信息：`license.json`。
pub fn license_file() -> PathBuf {
    config_dir().join("license.json")
}

/// PDF 取图的偏好：记「最近打开的手册」和「每份文件的页码偏移」。
///
/// 手册印的页次跟 PDF 页序号通常差几页（封面、目录在前），校准一次以后
/// 就不用再管。
pub fn pdf_prefs_file() -> PathBuf {
    config_dir().join("pdf_prefs.json")
}

/// 图片旋转角度记录。
///
/// 手册扫描件的方向是「一页装好几张图」混着排的，转正一次就够了；角度按
/// **图片文件**记录，下次打开同一张还是那个方向。
pub fn image_rotation_file() -> PathBuf {
    config_dir().join("image_rotation.json")
}

// ---------------------------------------------------------------------------
// 资源与日志
// ---------------------------------------------------------------------------

/// 窗口图标：`carre/assets/caomei_round.ico`。
///
/// exe 自带的图标由 `build.rs` 编进去（`crates/carre-app/assets/carre.ico`），
/// 这个是运行期 `WM_SETICON` 用的那一份，两者互不相干。
pub fn icon_file() -> PathBuf {
    assets_dir().join("caomei_round.ico")
}

/// 崩溃日志：跟运行日志放一起（`carre/logs/crash.log`）。
pub fn crash_file() -> PathBuf {
    logs_dir().join("crash.log")
}

// ---------------------------------------------------------------------------
// 内容数据
// ---------------------------------------------------------------------------

/// 标准件编号对照表（基本不改的大数据）：`data/library/standard_parts.json`。
pub fn catalog_file() -> PathBuf {
    library_dir().join("standard_parts.json")
}

/// 手动分组覆盖表（可写，界面上分组后落盘）。
///
/// 跟对照表**同目录**：`Catalog` 是按「对照表所在目录」找覆盖表的，
/// 两份文件必须住一起，挪走就丢分组。
pub fn page_groups_file() -> PathBuf {
    library_dir().join("page_groups.json")
}

/// 接插件库（可写）：厂家件 —— 护套 / 端子 / 防水栓 / 盲堵。
///
/// 刻意与 `standard_parts.json` 分开：标准件是国标/行标件、按编号前缀查，
/// 接插件物料是厂家件、按「系列 + 线径」查适配关系，两种用法混一张表会互相拖累。
pub fn connector_library_file() -> PathBuf {
    library_dir().join("connector_library.json")
}

/// 原理图自定义符号库（可写，跨项目共用）：用户绘制的符号。
pub fn symbol_library_file() -> PathBuf {
    library_dir().join("symbol_library.json")
}

/// 规格分片目录：`data/library/specs/parts/<编号>.json`。
pub fn specs_dir() -> PathBuf {
    library_dir().join("specs")
}

/// 图片目录：`data/specs/images/<编号>/`。
pub fn images_dir() -> PathBuf {
    specs_dir().join("images")
}

/// 老的单文件布局（只读兼容）。
pub fn legacy_specs_file() -> PathBuf {
    library_dir().join("part_specs.json")
}

/// 数据模板目录：`data/templates/<模板名>.json`。
///
/// 一个模板一个文件（跟 `specs/parts` 一个风格）：改一个不会牵连别的，
/// 也不会因为一处写坏就整表打不开。
pub fn templates_dir() -> PathBuf {
    json_dir().join("templates")
}

/// 端子代号书目录：`data/terminal-codes/<公司id>.json`。
///
/// 一册一个文件（跟模板同一个理由）。内置两册（通用 DIN / YX）在首启时从这里
/// 落盘 —— 落过之后用户改的就是他的那份，不再被内置内容覆盖。
pub fn terminal_dir() -> PathBuf {
    json_dir().join("terminal-codes")
}

/// 「当前用哪一本代号书」：`config/terminal.json`。
///
/// 放 config 而不是 data：这是「这个人/这家厂现在按哪套标准出图」的偏好，
/// 不是内容数据 —— 丢掉重选一次就行，不该跟着备份/还原走。
pub fn terminal_current_file() -> PathBuf {
    config_dir().join("terminal.json")
}

/// 线束代号书目录：`data/harness-codes/<公司id>.json`。
///
/// 和端子代号书一样按公司分册，一册一个文件；首启落内置的吉利册。
pub fn harness_code_dir() -> PathBuf {
    json_dir().join("harness-codes")
}

/// 「当前用哪本线束代号书」：`config/harness-code.json`。
pub fn harness_code_current_file() -> PathBuf {
    config_dir().join("harness-code.json")
}

/// 接插件代号书目录：`data/connector-codes/<公司id>.json`。
///
/// 按公司分册，一册一个文件；首启落内置的吉利册（238 条）。
pub fn connector_code_dir() -> PathBuf {
    json_dir().join("connector-codes")
}

/// 「当前用哪本接插件代号书」：`config/connector-code.json`。
pub fn connector_code_current_file() -> PathBuf {
    config_dir().join("connector-code.json")
}

/// 工具页数据目录：`data/pages/<页名>.json`。
///
/// 一个工具页一个文件，页面里自带条目与它用的模板名；
/// 侧栏扫这个目录得到「有哪些页」，加一页不用改 Rust。
pub fn pages_dir() -> PathBuf {
    json_dir().join("pages")
}

/// 检查表目录：`data/json/checks/<组键>.json`。
pub fn checks_dir() -> PathBuf {
    json_dir().join("checks")
}

/// 线束快照 / 回收站目录根：`data/json/harness/`。
pub fn harness_dir() -> PathBuf {
    json_dir().join("harness")
}

/// 通用 JSON 内容文件：`data/json/<name>`。
pub fn json_file(name: &str) -> PathBuf {
    json_dir().join(name)
}

// ---------------------------------------------------------------------------
// 老布局迁移
// ---------------------------------------------------------------------------

/// 把 1.3.x 及更早版本散在项目根的运行期文件搬进 `carre/`。
///
/// 返回搬动过的文件名（启动时打一行日志）。规则：
///
/// - **目标已存在就跳过** —— 用户可能已经在新位置改过，不能被旧文件盖回去；
/// - 搬不动的（占用、权限）直接跳过，不 panic：程序照样能跑，只是那份旧文件
///   留在原地；
/// - 幂等：第二次启动时源文件已经没了，什么也不做。
pub fn migrate_legacy() -> Vec<String> {
    let base = base_dir();
    let mut moved: Vec<String> = Vec::new();

    // 项目根 → carre/config（1.3.x 的落点）
    for name in [
        "config.json",
        "config.bak.json",
        "ui.json",
        "marks.json",
        "history.json",
    ] {
        move_if_absent(&base.join(name), &config_dir().join(name), &mut moved);
    }

    // carre/data → carre/config（这几个是设置，不是内容）
    for name in ["license.json", "pdf_prefs.json", "image_rotation.json"] {
        move_if_absent(&data_dir().join(name), &config_dir().join(name), &mut moved);
    }

    // 项目根 → carre/logs、carre/assets
    move_if_absent(&base.join("crash.log"), &crash_file(), &mut moved);
    move_if_absent(&base.join("caomei_round.ico"), &icon_file(), &mut moved);

    // 项目根/backups → carre/backups（同盘 rename，几百 MB 也是瞬间）
    let old = base.join("backups");
    if old.is_dir()
        && !backups_dir().exists()
        && std::fs::create_dir_all(root_dir()).is_ok()
        && std::fs::rename(&old, backups_dir()).is_ok()
    {
        moved.push("backups/".to_string());
    }

    moved
}

/// 把旧版摊在 `carre/data/` 顶层的条目迁入 `db/`、`json/`、`library/`。
///
/// 幂等：目标已存在就不覆盖旧文件；重名冲突项和无法归类的未知条目分别挪进
/// `data/.trash/storage-legacy-<时间>/` 与 `data/json/_legacy/`，都不直接删除。
pub fn migrate_storage_layout() -> Vec<String> {
    migrate_storage_layout_at(base_dir())
}

const DB_FILES: &[&str] = &[
    "autokit.db",
    "autokit.db-wal",
    "autokit.db-shm",
    "autokit.db-journal",
];

/// 对指定项目根执行目录布局迁移（返回被移动的条目，供启动日志记录）。
pub fn migrate_storage_layout_at(base: &Path) -> Vec<String> {
    const LIBRARY_NAMES: &[&str] = &[
        "standard_parts.json",
        "page_groups.json",
        "connector_library.json",
        "symbol_library.json",
        "specs",
        "part_specs.json",
    ];
    const JSON_NAMES: &[&str] = &[
        "pages",
        "templates",
        "checks",
        "terminal-codes",
        "harness-codes",
        "connector-codes",
        "harness",
        "ui_extra.json",
        "kb_python.json",
        "trash_orphans.json",
        "catalog_edits.json",
        "history_trash.json",
        "pyscript",
        "vbscript",
        "catia-macros",
        ".migrate_backup",
    ];

    let data = data_dir_at(base);
    if !data.is_dir() {
        return Vec::new();
    }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let mut moved = Vec::new();
    for (category, names) in [
        (DB_DIR_NAME, DB_FILES),
        (LIBRARY_DIR_NAME, LIBRARY_NAMES),
        (JSON_DIR_NAME, JSON_NAMES),
    ] {
        let category_dir = data.join(category);
        for &name in names {
            let src = data.join(name);
            if !src.exists() {
                continue;
            }
            let dst = category_dir.join(name);
            // 数据库冲突不能只看「目标文件是否存在」：目标可能是新版本刚建的空库，
            // 而旧版摊在 data/ 下的 autokit.db 才是用户真正的数据。按业务行数取舍，
            // 空目标挪进回收站，旧库顶上来；两者都有数据时仍保留目标，旧库进回收站。
            if category == DB_DIR_NAME && name == "autokit.db" && dst.is_file() && src.is_file() {
                let src_rows = sqlite_user_rows(&src);
                let dst_rows = sqlite_user_rows(&dst);
                if src_rows > dst_rows {
                    let replaced_dir = data
                        .join(".trash")
                        .join(format!("storage-legacy-{stamp}"))
                        .join("db-replaced");
                    if move_files(&category_dir, &replaced_dir, DB_FILES)
                        && move_files(&data, &category_dir, DB_FILES)
                    {
                        moved.push(format!(
                            "db/autokit.db（保留旧库 {src_rows} 行业务数据，空目标 {dst_rows} 行已进回收站）"
                        ));
                        continue;
                    }
                    // 顶替失败：把目标库搬回来，避免当前库消失。
                    let _ = move_files(&replaced_dir, &category_dir, DB_FILES);
                }
            }
            if !dst.exists()
                && std::fs::create_dir_all(&category_dir).is_ok()
                && std::fs::rename(&src, &dst).is_ok()
            {
                moved.push(format!("{category}/{name}"));
                continue;
            }
            // 目标已存在（或改名失败）：旧条目挪进回收站，不能盖掉新数据，也不直接删。
            let conflict = data
                .join(".trash")
                .join(format!("storage-legacy-{stamp}"))
                .join(category);
            if std::fs::create_dir_all(&conflict).is_ok()
                && std::fs::rename(&src, conflict.join(name)).is_ok()
            {
                moved.push(format!("旧冲突项 {category}/{name}"));
            }
        }
    }

    // 已按旧布局归档过的机器：接插件库数据文件还是旧文件名，改名到新文件名。
    migrate_legacy_connector_library_file(&data, &stamp, &mut moved);

    // 已经升级过 1.30.28/1.30.29 的机器：空库已经生效，旧的真库被前一轮冲突规则
    // 挪进了 .trash/storage-legacy-*/db/。如果当前库仍没有任何业务行，自动从回收站
    // 找回数据最多的一份副本；当前空库备份到单独的回收站目录，避免再次覆盖。
    recover_trashed_db_if_current_empty(&data, &stamp, &mut moved);

    // 余下无法归类的旧条目（早期遗留的 config.json / 未知文件）收进 json/_legacy，
    // 保证迁移完成后 data 顶层只剩 db / json / library / .trash。
    if let Ok(entries) = std::fs::read_dir(&data) {
        let legacy = data.join(JSON_DIR_NAME).join("_legacy");
        for entry in entries.flatten() {
            let name_os = entry.file_name();
            let name = name_os.to_string_lossy().to_string();
            if matches!(
                name.as_str(),
                ".trash" | DB_DIR_NAME | JSON_DIR_NAME | LIBRARY_DIR_NAME
            ) {
                continue;
            }
            let src = entry.path();
            let dst = legacy.join(format!("{stamp}-{name}"));
            if std::fs::create_dir_all(&legacy).is_ok() && std::fs::rename(&src, &dst).is_ok() {
                moved.push(format!("json/_legacy/{stamp}-{name}"));
            }
        }
    }
    moved
}

/// 接插件库数据文件的历史文件名：仅用于升级时迁移到 `connector_library.json`。
const LEGACY_CONNECTOR_LIBRARY_FILE: &str = "electric.json";

/// 把旧版 `electric.json`（无论已归档到 library/ 还是仍在 data/ 顶层）改名为
/// `connector_library.json`；目标已存在时把旧文件挪进回收站，绝不覆盖新数据。
fn migrate_legacy_connector_library_file(data: &Path, stamp: &str, moved: &mut Vec<String>) {
    let library = data.join(LIBRARY_DIR_NAME);
    let target = library.join("connector_library.json");
    let sources = [data.join(LEGACY_CONNECTOR_LIBRARY_FILE), library.join(LEGACY_CONNECTOR_LIBRARY_FILE)];
    for src in sources {
        if !src.is_file() {
            continue;
        }
        if !target.exists()
            && std::fs::create_dir_all(&library).is_ok()
            && std::fs::rename(&src, &target).is_ok()
        {
            moved.push(format!("{LIBRARY_DIR_NAME}/connector_library.json"));
            continue;
        }
        let conflict = data
            .join(".trash")
            .join(format!("storage-legacy-{stamp}"))
            .join(LIBRARY_DIR_NAME);
        if std::fs::create_dir_all(&conflict).is_ok()
            && std::fs::rename(&src, conflict.join(LEGACY_CONNECTOR_LIBRARY_FILE)).is_ok()
        {
            moved.push(format!("旧冲突项 {LIBRARY_DIR_NAME}/{LEGACY_CONNECTOR_LIBRARY_FILE}"));
        }
    }
}

/// 统计 SQLite 文件里业务表的行数；文件不存在、损坏或还没建表都算 0。
/// 迁移冲突时用它判断哪一份才是真正有数据的库，而不是按文件时间/newer 盲选。
fn sqlite_user_rows(path: &Path) -> u64 {
    if !path.is_file() {
        return 0;
    }
    let Ok(conn) = rusqlite::Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return 0;
    };
    let Ok(mut stmt) = conn.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT IN ('meta', 'sqlite_sequence')",
    ) else {
        return 0;
    };
    let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(0)) else {
        return 0;
    };
    let mut total = 0u64;
    for name in rows.flatten() {
        let escaped = name.replace('"', "\"\"");
        if let Ok(n) = conn.query_row(
            &format!("SELECT count(*) FROM \"{escaped}\""),
            [],
            |row| row.get::<_, i64>(0),
        ) {
            total = total.saturating_add(n.max(0) as u64);
        }
    }
    total
}

/// 把一组已知文件名从源目录搬到目标目录；任一已存在文件搬失败都返回 false。
fn move_files(src_dir: &Path, dst_dir: &Path, names: &[&str]) -> bool {
    if std::fs::create_dir_all(dst_dir).is_err() {
        return false;
    }
    for name in names {
        let src = src_dir.join(name);
        if !src.exists() {
            continue;
        }
        if std::fs::rename(&src, dst_dir.join(name)).is_err() {
            return false;
        }
    }
    true
}

/// 当前数据库为空时，从回收站的旧布局冲突目录恢复业务数据最多的那份库。
fn recover_trashed_db_if_current_empty(data: &Path, stamp: &str, moved: &mut Vec<String>) {
    let active_dir = data.join(DB_DIR_NAME);
    let active = active_dir.join("autokit.db");
    let active_rows = sqlite_user_rows(&active);
    if active_rows > 0 {
        return;
    }
    let trash = data.join(".trash");
    let Ok(entries) = std::fs::read_dir(&trash) else {
        return;
    };
    let mut candidates: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("storage-legacy-")
        })
        .map(|e| e.path().join(DB_DIR_NAME).join("autokit.db"))
        .filter(|p| p.is_file())
        .collect();
    // 目录名带时间戳，倒序优先最新一份。
    candidates.sort();
    candidates.reverse();
    let Some(candidate) = candidates
        .into_iter()
        .find(|p| sqlite_user_rows(p) > active_rows)
    else {
        return;
    };
    let Some(candidate_dir) = candidate.parent() else {
        return;
    };
    let replaced_dir = trash.join(format!("storage-legacy-{stamp}-empty-db"));
    if !move_files(&active_dir, &replaced_dir, DB_FILES) {
        return;
    }
    let mut copied = true;
    for name in DB_FILES {
        let src = candidate_dir.join(name);
        if !src.exists() {
            continue;
        }
        if std::fs::create_dir_all(&active_dir).is_err()
            || std::fs::copy(&src, active_dir.join(name)).is_err()
        {
            copied = false;
            break;
        }
    }
    let restored_rows = if copied { sqlite_user_rows(&active) } else { 0 };
    if restored_rows > active_rows {
        moved.push(format!(
            "从回收站恢复旧数据库（{active_rows} 行 → {restored_rows} 行业务数据）"
        ));
        return;
    }
    // 恢复失败就退回原状，不留下一个半成品库。
    for name in DB_FILES {
        let _ = std::fs::remove_file(active_dir.join(name));
    }
    let _ = move_files(&replaced_dir, &active_dir, DB_FILES);
}

/// 搬一个文件：源在、目标不在才动。父目录顺手建出来。
fn move_if_absent(src: &Path, dst: &Path, moved: &mut Vec<String>) {
    if !src.is_file() || dst.exists() {
        return;
    }
    if let Some(parent) = dst.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
    }
    if std::fs::rename(src, dst).is_ok() {
        moved.push(
            src.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_home(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "carre-paths-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(dir.join("carre/data")).unwrap();
        std::fs::write(dir.join("carre/data/standard_parts.json"), "{}").unwrap();
        dir
    }

    /// 迁移的搬运规则本身（不依赖全局 base_dir）。
    #[test]
    fn move_if_absent_respects_existing_target() {
        let dir = temp_home("move");
        let src = dir.join("old.json");
        let dst = dir.join("carre/config/new.json");
        std::fs::write(&src, "old").unwrap();

        let mut moved = Vec::new();
        move_if_absent(&src, &dst, &mut moved);
        assert_eq!(moved.len(), 1);
        assert!(!src.exists());
        assert_eq!(std::fs::read_to_string(&dst).unwrap(), "old");

        // 目标已存在：不能拿旧文件盖掉新文件
        std::fs::write(&src, "stale").unwrap();
        move_if_absent(&src, &dst, &mut moved);
        assert_eq!(moved.len(), 1, "第二次不该再记一条");
        assert_eq!(std::fs::read_to_string(&dst).unwrap(), "old");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_if_absent_skips_missing_source() {
        let dir = temp_home("missing");
        let mut moved = Vec::new();
        move_if_absent(&dir.join("nope.json"), &dir.join("x/nope.json"), &mut moved);
        assert!(moved.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 目录布局是「一个用途一个文件夹」，别再把配置文件摊回根目录。
    #[test]
    fn layout_keeps_runtime_files_under_carre() {
        for path in [
            config_file(),
            ui_file(),
            mark_file(),
            history_file(),
            license_file(),
            pdf_prefs_file(),
            image_rotation_file(),
            crash_file(),
        ] {
            assert!(
                path.starts_with(root_dir()),
                "{} 应该在 carre/ 下面",
                path.display()
            );
        }
        assert!(config_file().starts_with(config_dir()));
        assert!(crash_file().starts_with(logs_dir()));
        assert!(catalog_file().starts_with(data_dir()));
        assert!(catalog_file().starts_with(library_dir()));
        assert!(specs_dir().starts_with(library_dir()));
        assert!(pages_dir().starts_with(json_dir()));
        assert!(templates_dir().starts_with(json_dir()));
        assert!(checks_dir().starts_with(json_dir()));
        assert!(db_file().starts_with(db_dir()));
    }

    fn test_db(path: &Path, rows: usize) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let conn = rusqlite::Connection::open(path).unwrap();
        conn.execute_batch("CREATE TABLE IF NOT EXISTS catalog_part (id INTEGER PRIMARY KEY)")
            .unwrap();
        for i in 0..rows {
            conn.execute("INSERT INTO catalog_part (id) VALUES (?1)", [i as i64])
                .unwrap();
        }
    }

    #[test]
    fn migration_keeps_nonempty_old_db_over_empty_new_db() {
        let dir = temp_home("layout-db-conflict");
        let data = dir.join("carre/data");
        test_db(&data.join("autokit.db"), 3);
        test_db(&data.join("db/autokit.db"), 0);

        let moved = migrate_storage_layout_at(&dir);
        assert!(
            moved.iter().any(|m| m.contains("保留旧库")),
            "迁移日志应明确记录保留了有数据的旧库：{moved:?}"
        );
        let conn = rusqlite::Connection::open(data.join("db/autokit.db")).unwrap();
        let count: i64 = conn
            .query_row("SELECT count(*) FROM catalog_part", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 3, "旧库数据不能被空目标库顶掉");
        assert!(!data.join("autokit.db").exists());

        let replaced = std::fs::read_dir(data.join(".trash"))
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("storage-legacy-")
            })
            .any(|e| e.path().join("db-replaced/autokit.db").is_file());
        assert!(replaced, "被替换的空目标库应备份在回收站");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recovers_nonempty_old_db_from_trash_when_current_db_is_empty() {
        let dir = temp_home("layout-db-recover");
        let data = dir.join("carre/data");
        test_db(&data.join("db/autokit.db"), 0);
        let legacy = data.join(".trash/storage-legacy-20261227-223057/db/autokit.db");
        test_db(&legacy, 4);

        let moved = migrate_storage_layout_at(&dir);
        assert!(
            moved.iter().any(|m| m.contains("从回收站恢复旧数据库")),
            "应从回收站恢复业务库：{moved:?}"
        );
        let conn = rusqlite::Connection::open(data.join("db/autokit.db")).unwrap();
        let count: i64 = conn
            .query_row("SELECT count(*) FROM catalog_part", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 4, "恢复后应找回旧库数据");
        assert!(legacy.is_file(), "回收站里的旧库副本不能删除");

        let empty_backup = std::fs::read_dir(data.join(".trash"))
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("storage-legacy-")
            })
            .any(|e| e.path().join("autokit.db").is_file()
                && e.file_name().to_string_lossy().contains("empty-db"));
        assert!(empty_backup, "恢复前的空库应单独备份");
        assert!(migrate_storage_layout_at(&dir).is_empty(), "恢复后再跑应幂等");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrates_flat_data_into_three_buckets_once() {
        let dir = temp_home("layout-migrate");
        let data = dir.join("carre/data");
        std::fs::create_dir_all(data.join("pages")).unwrap();
        std::fs::create_dir_all(data.join("specs/parts")).unwrap();
        std::fs::create_dir_all(data.join("harness/h-1")).unwrap();
        std::fs::create_dir_all(data.join("db")).unwrap();
        std::fs::create_dir_all(data.join(".trash")).unwrap();
        std::fs::write(data.join("autokit.db"), b"db").unwrap();
        std::fs::write(data.join("autokit.db-wal"), b"wal").unwrap();
        std::fs::write(data.join("pages/a.json"), "{}").unwrap();
        std::fs::write(data.join("specs/parts/Q1.json"), "{}").unwrap();
        std::fs::write(data.join("harness/h-1/meta.json"), "{}").unwrap();
        std::fs::write(data.join("ui_extra.json"), r#"{"new":true}"#).unwrap();
        std::fs::write(data.join("connector_library.json"), "{}").unwrap();
        std::fs::write(data.join("history_trash.json"), "[]").unwrap();
        std::fs::write(data.join("mystery.bin"), b"unknown").unwrap();
        // 目标已存在：旧文件必须进回收站而不是覆盖
        std::fs::create_dir_all(data.join("json")).unwrap();
        std::fs::write(data.join("json/ui_extra.json"), r#"{"keep":true}"#).unwrap();
        std::fs::write(data.join(".trash/old.txt"), "old").unwrap();

        let moved = migrate_storage_layout_at(&dir);
        assert!(moved.len() >= 8, "{moved:?}");
        assert!(data.join("db/autokit.db").is_file());
        assert!(data.join("db/autokit.db-wal").is_file());
        assert!(data.join("json/pages/a.json").is_file());
        assert!(data.join("json/harness/h-1/meta.json").is_file());
        assert!(data.join("json/history_trash.json").is_file());
        assert!(data.join("library/specs/parts/Q1.json").is_file());
        assert!(data.join("library/connector_library.json").is_file());
        assert!(!data.join("autokit.db").exists(), "旧位置不能留一份");
        assert!(!data.join("pages").exists());
        assert!(!data.join("specs").exists());
        assert!(!data.join("connector_library.json").exists());

        // 冲突：新文件保留，旧文件进回收站
        assert_eq!(
            std::fs::read_to_string(data.join("json/ui_extra.json")).unwrap(),
            r#"{"keep":true}"#
        );
        let trashed = std::fs::read_dir(data.join(".trash"))
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("storage-legacy-")
            })
            .any(|e| e.path().join("json/ui_extra.json").is_file());
        assert!(trashed, "冲突的旧文件应进回收站");

        // 未知条目收进 json/_legacy，原有 .trash 不动
        let legacy_has_mystery = std::fs::read_dir(data.join("json/_legacy"))
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with("mystery.bin"));
        assert!(legacy_has_mystery, "未知旧条目不能直接丢");
        assert_eq!(
            std::fs::read_to_string(data.join(".trash/old.txt")).unwrap(),
            "old"
        );

        // 幂等：第二次没有可搬的东西
        assert!(migrate_storage_layout_at(&dir).is_empty());
        let leftover: Vec<String> = std::fs::read_dir(&data)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|name| !matches!(name.as_str(), "db" | "json" | "library" | ".trash"))
            .collect();
        assert!(leftover.is_empty(), "data 顶层应只剩三类目录与 .trash：{leftover:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn renames_legacy_connector_library_file_in_library() {
        let dir = temp_home("layout-legacy-connector-library");
        let lib = dir.join("carre/data/library");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("electric.json"), r#"{"parts":[]}"#).unwrap();

        let moved = migrate_storage_layout_at(&dir);
        assert!(moved.iter().any(|m| m.contains("connector_library.json")), "{moved:?}");
        assert!(lib.join("connector_library.json").is_file());
        assert!(!lib.join("electric.json").exists());

        // 再次执行应幂等
        assert!(migrate_storage_layout_at(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_connector_library_file_goes_to_trash_when_new_file_exists() {
        let dir = temp_home("layout-legacy-connector-library-conflict");
        let lib = dir.join("carre/data/library");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("connector_library.json"), r#"{"parts":["new"]}"#).unwrap();
        std::fs::write(lib.join("electric.json"), r#"{"parts":["old"]}"#).unwrap();

        let moved = migrate_storage_layout_at(&dir);
        assert!(moved.iter().any(|m| m.contains("旧冲突项")), "{moved:?}");
        assert_eq!(
            std::fs::read_to_string(lib.join("connector_library.json")).unwrap(),
            r#"{"parts":["new"]}"#
        );
        assert!(!lib.join("electric.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

}
