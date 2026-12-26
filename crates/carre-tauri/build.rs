fn main() {
    // Android 15+ 的 16 KB 页大小设备（如 Android 17 平板）要求原生库 LOAD 段
    // 按 16 KB 对齐；NDK 默认仍按 4 KB 链接，不指定会在启动时弹「应用兼容性」警告。
    // 只对 Android 目标加，Windows 链接器不认 lld 的 max-page-size 选项。
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-arg=-Wl,-z,max-page-size=16384");
    }
    // 前端构建产物是**编译期内嵌**的（tauri.conf.json 的 build.frontendDist）。
    // 不盯着它的话，只改了 ui/ 再 `cargo build` 会拿到上一次内嵌的旧 dist，
    // 表现成「明明改了界面，窗口里还是老样子」—— 迁移时最费时间的那种坑。
    println!("cargo:rerun-if-changed=../../ui/dist");
    println!("cargo:rerun-if-changed=../../ui/dist/index.html");
    // CATIA 宏**不**编进二进制了：运行时从「设置 → CATIA 宏」的目录里读，
    // 所以这里也不用盯着 scripts/catia（那个目录现在只是宏的样例/开发副本）。
    tauri_build::build()
}
