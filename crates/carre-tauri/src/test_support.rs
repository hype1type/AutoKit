//! 只在测试里存在的「数据根」。
//!
//! `paths::base_dir()` 是进程级 `OnceLock`，`cargo test --lib` 的所有用例挤在
//! 同一个进程里 —— 谁先调用谁决定全局目录。以前的做法是各用例设 `CARRE_HOME`，
//! 但那是进程级环境变量，用例之间会互相踩，所以干脆没人设，结果一批用例只在
//! 「本机恰好有 `D:\CarRe\carre\data`」时才过。
//!
//! 现在的做法：把仓库里 `testdata/carre/` 这份 fixture 拷到临时目录，**用一次**
//! [`carre_core::paths::init_with`] 把数据根定死在那里。好处：
//!
//! - 测试读到的是入库的固定数据，本机有没有 `carre/` 都跑得一样；
//! - 测试写的东西（标记、历史、页面）落在临时目录，不污染仓库和真实数据；
//! - 顺序无关：第一个调用者建目录，后面的直接复用。
//!
//! 注意：fixture 只放了用例真正需要的部分（对照表 + Q320 的规格分片）。
//! 新用例需要别的数据就往 `testdata/carre/data/` 里加，**不要**指向真实数据目录。

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static HOME: OnceLock<PathBuf> = OnceLock::new();

/// 仓库里的 fixture 目录（`<repo>/testdata`，即 `carre/` 的上一级）。
pub fn fixture_dir() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata");
    dir.canonicalize().unwrap_or(dir)
}

/// 本次测试进程使用的临时数据根，第一次调用时把 fixture 拷过去并初始化。
///
/// 所有需要 `AppState` / 目录 / 规格的用例，**第一行**先调它：
///
/// ```ignore
/// let state = { crate::test_support::home(); AppState::new() };
/// ```
pub fn home() -> &'static Path {
    HOME.get_or_init(|| {
        let base = std::env::temp_dir().join(format!("carre-lib-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::create_dir_all(&base);
        copy_dir(&fixture_dir(), &base);
        // 运行期会往这几个目录写东西，fixture 里没有就先建出来
        for sub in [
            "carre/config",
            "carre/data/db",
            "carre/data/json/pages",
            "carre/data/json/templates",
            "carre/logs",
        ] {
            let _ = std::fs::create_dir_all(base.join(sub));
        }

        // 只生效一次（本进程内先设的赢）。这里是唯一入口，正常不会失败；
        // 万一失败说明有别的代码也在设数据根，那测试数据就不再可控，必须响。
        assert!(
            carre_core::paths::init_with(&base),
            "数据根已由别处指定（{}），本进程的测试数据不再可控；\
             不要在测试里设 CARRE_HOME，统一走 test_support::home()",
            carre_core::paths::base_dir().display()
        );
        base
    })
}

/// 测试用的 `AppState`：先保证数据根指向 fixture，再建状态。
///
/// 用例里统一写 `let state = crate::test_support::state();`，不要直接
/// `AppState::new()` —— 那样会读到本机的真实数据（或者什么都没有）。
pub fn state() -> crate::state::AppState {
    home();
    crate::state::AppState::new()
}

/// 线束数据的**全局串行锁**。
///
/// 线束命令读写的是同一份真实布局（清单 / 器件 / 电源都是「读全量 → 改 → 写回」），
/// 两个用例并行时各自读到旧清单、各自写回，会互相抹掉 —— 表现出来是「随机某个
/// 用例挂了」，重跑又过。
///
/// 锁放在这里而不是各测试文件里：`harness_tests` 与 `harness::project::tests`
/// 共用同一棵 `harness/`，各拿各的锁等于没锁（项目那组还会整棵清空）。
/// 清掉测试进程内的 SQLite 主库及 WAL/SHM 旁文件（等价于旧版清空 `harness/`）。
///
/// 调用方必须持有 [`harness_lock`]；只给需要「从零开始」的项目级用例使用。
pub fn reset_db() {
    home();
    let db = carre_core::db::db_file();
    for path in [
        db.clone(),
        db.with_file_name("autokit.db-wal"),
        db.with_file_name("autokit.db-shm"),
        db.with_file_name("autokit.db-journal"),
    ] {
        let _ = std::fs::remove_file(path);
    }
}

pub fn harness_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|err| err.into_inner())
}

fn copy_dir(from: &Path, to: &Path) {
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            let _ = std::fs::create_dir_all(&target);
            copy_dir(&path, &target);
        } else if std::fs::copy(&path, &target).is_err() {
            // fixture 里的文件必须都能拷；拷不动说明路径算错了
            panic!(
                "fixture 拷贝失败：{} → {}",
                path.display(),
                target.display()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    /// fixture 必须带着对照表和 Q320 规格分片，否则一半用例会退化成"空数据也过"。
    #[test]
    fn fixture_has_catalog_and_one_spec_part() {
        let base = super::home();
        assert!(base.join("carre/data/library/standard_parts.json").is_file());
        assert!(base.join("carre/data/library/specs/parts/Q320.json").is_file());
    }
}
