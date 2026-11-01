//! CarRe 汽车标准件工具箱 —— gpui 版入口。
//!
//! release 构建不带控制台窗口（双击 exe 不会弹黑框）；debug 构建保留控制台，
//! 方便看 `dbg!` / panic 信息。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// 体积门禁（阈值见 rust/clippy.toml）：函数 ≤100 行、参数 ≤8 个。
//
// 为什么只 warn 不 deny：存量还有几个大函数（`catalog_detail` / `on_key` /
// `page_field` …），一次性拆完风险太大；先用 warn 让新增代码不再涨，拆一处
// 摘一处文件的 `#![allow(...)]`。
#![deny(clippy::too_many_lines, clippy::too_many_arguments)]

mod crop;
mod editor;
mod finder;
mod image_view;
mod ime;
mod log;
mod page_menu;
mod pdf_window;
mod platform;
mod settings;
mod settings_backup;
mod state;
mod theme;
mod tick;
mod tools;
mod widgets;

use carre_core::constants::{APP_TITLE, WINDOW_MIN_SIZE};
use gpui::prelude::*;
use gpui::{
    point, px, size, App, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions,
};

use state::CarreApp;

/// 记录 panic：release 版没有控制台，任何 panic 看上去都只是「点一下窗口就没了」。
/// 这里把时间、位置和消息追加到 `carre/logs/crash.log`，方便事后定位。
fn install_panic_logger() {
    use std::io::Write;

    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let at = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "未知位置".to_string());
        // 只有「哪一行 panic」不够用：调用链常常在 gpui 内部，没有栈就只能反推源码。
        // `force_capture` 不看 RUST_BACKTRACE，release 也一定有；只留前 40 行免得刷屏。
        let trace = std::backtrace::Backtrace::force_capture().to_string();
        let trace: String = trace.lines().take(40).collect::<Vec<_>>().join("\n");
        let text = format!("[{stamp}] {at}\n{info}\n{trace}\n\n");
        let path = carre_core::paths::crash_file();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = file.write_all(text.as_bytes());
        }
        eprintln!("{text}");
        // 正式版直接 abort（release 开了 panic = "abort"），不弹框的话
        // 用户只能看到窗口「闪退」，所以这里顺带说明一句。
        if !cfg!(debug_assertions) {
            crate::platform::error_dialog(
                "CarRe 运行出错",
                &format!("程序遇到内部错误，已经记录到：\n{}\n\n{at}", path.display()),
            );
        }
        previous(info);
    }));
}

fn main() {
    // 老布局（配置摊在项目根）先搬进 carre/ 下的分类目录，再让任何模块去读路径：
    // 幂等，搬不动也只是留在原地，不影响启动。
    let moved = carre_core::paths::migrate_legacy();
    install_panic_logger();
    // 运行日志（carre/logs/，保留 7 天）：crash.log 只记崩溃，
    // 用户说「某个功能没反应」时得靠这份流水复盘。
    log::init();
    if !moved.is_empty() {
        crate::log_info!("已把老布局文件搬进 carre/：{}", moved.join("、"));
    }
    // 单实例：两个进程一起写 config / specs / history，后写的会把先写的盖掉。
    // 第二个实例负责把已经开着的窗口叫到前面，然后自己退出。
    if !platform::claim_single_instance() {
        crate::log_info!("已有实例在运行，激活它并退出本次启动");
        platform::focus_existing_window();
        return;
    }
    crate::log_info!(
        "启动 · 版本 {} · 数据目录 {}",
        env!("CARGO_PKG_VERSION"),
        carre_core::paths::base_dir().display()
    );
    Application::new().run(|cx: &mut App| {
        let cfg = carre_core::storage::ConfigManager::default().load();
        let (w, h) = state::default_window_size();
        let (w, h, x, y) = state::parse_geometry(&cfg.ui.geometry).unwrap_or((w, h, 100.0, 80.0));
        let bounds = Bounds::new(point(px(x), px(y)), size(px(w), px(h)));

        let _window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    // `appears_transparent: true` = 让系统**不要**画标题栏
                    // （gpui 的 Windows 后端正是看这一位决定要不要留原生标题条），
                    // 标题栏改由 `CarreApp::title_bar()` 自己画：拖动区打
                    // `WindowControlArea::Drag`，最小化 / 最大化 / 关闭三个按钮打
                    // 各自的控制区，剩下的交互交给系统（双击最大化、贴边分屏都在）。
                    // 标题文字照旧传：任务栏悬浮、Alt+Tab 里还要用它认窗口。
                    titlebar: Some(TitlebarOptions {
                        title: Some(APP_TITLE.into()),
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    window_min_size: Some(size(px(WINDOW_MIN_SIZE.0), px(WINDOW_MIN_SIZE.1))),
                    ..Default::default()
                },
                |_window, cx| cx.new(CarreApp::new),
            )
            .expect("打开窗口失败");

        cx.activate(true);
    });
}
