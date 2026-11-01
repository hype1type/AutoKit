//! 运行日志 + 崩溃日志。
//!
//! `carre/logs/app-YYYY-MM-DD.log`：按天一个文件，保留 7 天，记正常流水。
//! `carre/logs/crash.log`：只记 panic（带调用栈和时间戳），release 版没有控制台时
//! 用户看到的「点一下窗口就没了」全靠它定位。
//!
//! 为什么不用 `tracing`：单进程桌面工具，日志量每天几百行，引一套 subscriber +
//! appender 换来的只是更重的编译依赖。每次写都 `OpenOptions::append` 一次，
//! OS 页缓存足够快，也省掉「谁持有句柄、退出时要不要 flush」的麻烦。

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// 日志目录：`carre/logs/`（路径规则统一收在 core 的 `paths`）。
pub fn logs_dir() -> PathBuf {
    carre_core::paths::logs_dir()
}

/// 启动时调一次：建目录 + 清掉 7 天前的旧文件。
///
/// 清理失败（文件被别的实例占着）不影响运行，忽略即可。
pub fn init() {
    init_in(&logs_dir());
}

fn init_in(dir: &Path) {
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    prune(dir, 7);
}

/// 删掉 `keep_days` 天之前的 `app-*.log`。
fn prune(dir: &Path, keep_days: i64) {
    let cutoff = chrono::Local::now().date_naive() - chrono::Duration::days(keep_days);
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        // 只碰自己写的文件，别的文件一概不动
        let Some(date_part) = name
            .strip_prefix("app-")
            .and_then(|s| s.strip_suffix(".log"))
        else {
            continue;
        };
        let Ok(date) = chrono::NaiveDate::parse_from_str(date_part, "%Y-%m-%d") else {
            continue;
        };
        if date < cutoff {
            let _ = fs::remove_file(entry.path());
        }
    }
}

pub fn write(level: &str, text: &str) {
    write_in(&logs_dir(), level, text);
}

fn write_in(dir: &Path, level: &str, text: &str) {
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let now = chrono::Local::now();
    let name = format!("app-{}.log", now.format("%Y-%m-%d"));
    let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(name))
    else {
        return;
    };
    // 多行消息（比如错误里带路径换行）缩进一下，一条日志仍然是一块
    let body = text.replace('\n', "\n                 ");
    let _ = writeln!(file, "[{}] {level:<5} {body}", now.format("%H:%M:%S%.3f"));
}

pub fn record(level: &str, args: fmt::Arguments<'_>) {
    write(level, &args.to_string());
}

/// 取最近 `limit` 行日志（跨天时会连昨天的也一起取）。
///
/// 用户报问题时不用教他去哪个目录翻文件：设置面板里点一下「复制最近日志」，
/// 粘过来就是完整上下文。
pub fn tail(limit: usize) -> String {
    tail_in(&logs_dir(), limit)
}

fn tail_in(dir: &Path, limit: usize) -> String {
    let Ok(entries) = fs::read_dir(dir) else {
        return String::new();
    };
    // 按文件名（app-YYYY-MM-DD.log）排序＝按日期排序，取最后两个文件就够
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("app-") && n.ends_with(".log"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    let recent = &files[files.len().saturating_sub(2)..];

    let mut lines: Vec<String> = Vec::new();
    for path in recent {
        if let Ok(text) = fs::read_to_string(path) {
            lines.extend(text.lines().map(|s| s.to_string()));
        }
    }
    let start = lines.len().saturating_sub(limit);
    lines[start..].join("\n")
}

/// 记录 panic：release 版没有控制台，任何 panic 看上去都只是「点一下窗口就没了」。
/// 这里把时间、位置、消息和调用栈追加到 `carre/logs/crash.log`，方便事后定位。
pub fn install_panic_logger() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let at = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "未知位置".to_string());
        // 只有「哪一行 panic」不够用：调用链常常在 webview / winit 内部，
        // 没有栈就只能反推源码。`force_capture` 不看 RUST_BACKTRACE，release
        // 也一定有；只留前 40 行免得刷屏。
        let trace = std::backtrace::Backtrace::force_capture().to_string();
        let trace: String = trace.lines().take(40).collect::<Vec<_>>().join("\n");
        let text = format!("[{stamp}] {at}\n{info}\n{trace}\n\n");
        let path = carre_core::paths::crash_file();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = file.write_all(text.as_bytes());
        }
        eprintln!("{text}");
        previous(info);
    }));
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        $crate::logging::record("INFO", format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        $crate::logging::record("WARN", format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        $crate::logging::record("ERROR", format_args!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 每个用例一个独立临时目录：绝不往真实 `carre/logs/` 里写测试数据。
    fn temp_logs(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("carre-log-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn tail_never_returns_more_than_asked() {
        let dir = temp_logs("tail");
        init_in(&dir);
        for i in 0..20 {
            write_in(&dir, "INFO", &format!("第 {i} 行"));
        }
        let text = tail_in(&dir, 5);
        assert_eq!(text.lines().count(), 5, "tail(5) 应该正好 5 行");
        assert!(text.lines().last().unwrap().contains("第 19 行"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tail_on_empty_dir_is_empty_not_panicking() {
        let dir = temp_logs("empty");
        assert_eq!(tail_in(&dir, 10), "");
    }

    #[test]
    fn prune_removes_only_its_own_old_files() {
        let dir = temp_logs("prune");
        fs::create_dir_all(&dir).unwrap();
        let old_app = dir.join("app-2000-01-01.log");
        let other = dir.join("用户自己放的文件.txt");
        let today = dir.join(format!(
            "app-{}.log",
            chrono::Local::now().format("%Y-%m-%d")
        ));
        for path in [&old_app, &other, &today] {
            fs::write(path, "x").unwrap();
        }

        init_in(&dir);

        assert!(!old_app.exists(), "7 天前的 app-*.log 应该被清掉");
        assert!(other.exists(), "不是 app-*.log 的文件不能动");
        assert!(today.exists(), "今天的日志不能动");
        let _ = fs::remove_dir_all(&dir);
    }
}
