//! AutoKit 汽车标准件工具箱 —— Tauri 2 入口。
//!
//! release 构建不带控制台窗口（双击 exe 不会弹黑框）；debug 构建保留控制台，
//! 方便看 `dbg!` / panic 信息。

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// 体积门禁（阈值见仓库根 clippy.toml）：函数 ≤100 行、参数 ≤8 个。
#![deny(clippy::too_many_lines, clippy::too_many_arguments)]

fn main() {
    // 路径相关的启动动作（数据根、迁移、日志）放进 `run()` 的 setup 里：
    // 桌面端按原规则探测数据根，Android 先拿到应用沙盒目录再初始化。
    carre_tauri_lib::run();
}
