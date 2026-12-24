//! AutoKit 汽车标准件工具箱 —— Tauri 2 入口。
//!
//! release 构建不带控制台窗口（双击 exe 不会弹黑框）；debug 构建保留控制台，
//! 方便看 `dbg!` / panic 信息。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// 体积门禁（阈值见仓库根 clippy.toml）：函数 ≤100 行、参数 ≤8 个。
#![deny(clippy::too_many_lines, clippy::too_many_arguments)]

fn main() {
    // 老布局（配置摊在项目根）先搬进 carre/ 下的分类目录，再让任何模块去读路径：
    // 幂等，搬不动也只是留在原地，不影响启动。
    let moved = carre_core::paths::migrate_legacy();
    // crash.log 只记崩溃；运行日志（carre/logs/，保留 7 天）用于复盘「某个功能没反应」。
    carre_tauri_lib::logging::install_panic_logger();
    carre_tauri_lib::logging::init();
    if !moved.is_empty() {
        carre_tauri_lib::log_info!("已把老布局文件搬进 carre/：{}", moved.join("、"));
    }
    carre_tauri_lib::run(moved);
}
