//! 运行期文件路径解析。
//!
//! 早期实现把 BASE_DIR 定成「包的上一级目录」。Rust 二进制位于
//! `rust/target/debug|release/`，因此这里从**可执行文件所在目录**向上找
//! 「含 `carre/data/standard_parts.json` 的目录」，找到即视为项目根。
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
//! ├── data/      内容数据：standard_parts.json、page_groups.json、
//! │              specs/（分片+图片）、pages/、templates/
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

    let marker = Path::new("carre").join("data").join("standard_parts.json");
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
            if dir.join(&marker).is_file() {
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

/// 内容数据目录：`carre/data/`。
pub fn data_dir() -> PathBuf {
    root_dir().join("data")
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

/// 标准件编号对照表（只读静态数据）。
pub fn catalog_file() -> PathBuf {
    data_dir().join("standard_parts.json")
}

/// 手动分组覆盖表（可写，界面上分组后落盘）。
///
/// 跟对照表**同目录**：`Catalog` 是按「对照表所在目录」找覆盖表的，
/// 两份文件必须住一起，挪走就丢分组。
pub fn page_groups_file() -> PathBuf {
    data_dir().join("page_groups.json")
}

/// 电器库（可写）：厂家件 —— 护套 / 端子 / 防水栓 / 盲堵。
///
/// 刻意与 `standard_parts.json` 分开：标准件是国标/行标件、按编号前缀查，
/// 电器件是厂家件、按「系列 + 线径」查适配关系，两种用法混一张表会互相拖累。
pub fn electric_file() -> PathBuf {
    data_dir().join("electric.json")
}

/// 原理图自定义符号库（可写，跨项目共用）：用户绘制的符号。
pub fn symbol_library_file() -> PathBuf {
    data_dir().join("symbol_library.json")
}

/// 规格分片目录：`data/specs/parts/<编号>.json`。
pub fn specs_dir() -> PathBuf {
    data_dir().join("specs")
}

/// 图片目录：`data/specs/images/<编号>/`。
pub fn images_dir() -> PathBuf {
    specs_dir().join("images")
}

/// 老的单文件布局（只读兼容）。
pub fn legacy_specs_file() -> PathBuf {
    data_dir().join("part_specs.json")
}

/// 数据模板目录：`data/templates/<模板名>.json`。
///
/// 一个模板一个文件（跟 `specs/parts` 一个风格）：改一个不会牵连别的，
/// 也不会因为一处写坏就整表打不开。
pub fn templates_dir() -> PathBuf {
    data_dir().join("templates")
}

/// 端子代号书目录：`data/terminal-codes/<公司id>.json`。
///
/// 一册一个文件（跟模板同一个理由）。内置两册（通用 DIN / YX）在首启时从这里
/// 落盘 —— 落过之后用户改的就是他的那份，不再被内置内容覆盖。
pub fn terminal_dir() -> PathBuf {
    data_dir().join("terminal-codes")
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
    data_dir().join("harness-codes")
}

/// 「当前用哪本线束代号书」：`config/harness-code.json`。
pub fn harness_code_current_file() -> PathBuf {
    config_dir().join("harness-code.json")
}

/// 接插件代号书目录：`data/connector-codes/<公司id>.json`。
///
/// 按公司分册，一册一个文件；首启落内置的吉利册（238 条）。
pub fn connector_code_dir() -> PathBuf {
    data_dir().join("connector-codes")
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
    data_dir().join("pages")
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
    }
}
