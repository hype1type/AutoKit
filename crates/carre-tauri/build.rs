fn main() {
    // 前端构建产物是**编译期内嵌**的（tauri.conf.json 的 build.frontendDist）。
    // 不盯着它的话，只改了 ui/ 再 `cargo build` 会拿到上一次内嵌的旧 dist，
    // 表现成「明明改了界面，窗口里还是老样子」—— 迁移时最费时间的那种坑。
    println!("cargo:rerun-if-changed=../../ui/dist");
    println!("cargo:rerun-if-changed=../../ui/dist/index.html");
    // CATIA 宏**不**编进二进制了：运行时从「设置 → CATIA 宏」的目录里读，
    // 所以这里也不用盯着 scripts/catia（那个目录现在只是宏的样例/开发副本）。
    tauri_build::build()
}
