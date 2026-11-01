fn main() {
    // 前端构建产物是**编译期内嵌**的（tauri.conf.json 的 build.frontendDist）。
    // 不盯着它的话，只改了 ui/ 再 `cargo build` 会拿到上一次内嵌的旧 dist，
    // 表现成「明明改了界面，窗口里还是老样子」—— 迁移时最费时间的那种坑。
    println!("cargo:rerun-if-changed=../../ui/dist");
    println!("cargo:rerun-if-changed=../../ui/dist/index.html");
    tauri_build::build()
}
