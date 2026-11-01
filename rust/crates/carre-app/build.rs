//! 给 `carre.exe` 本身打上图标。
//!
//! Explorer、任务栏、快捷方式认的是**exe 文件里的图标资源**；运行期的
//! `WM_SETICON`（见 `src/platform.rs`）只改窗口图标，改不了文件 —— 所以
//! 「生成的软件没有图标」只能靠编进 PE 资源。
//!
//! 这里不引第三方 crate：直接找 Windows SDK 的 `rc.exe` 编一份 `.rc`，
//! 再把生成的 `.res` 交给链接器。找不到 `rc.exe`（没装 SDK）就安静跳过，
//! 图标没了但程序照样编得过。

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let icon = manifest.join("assets").join("carre.ico");
    println!("cargo:rerun-if-changed=assets/carre.ico");
    println!("cargo:rerun-if-changed=build.rs");
    // 版本号变了必须重跑：显式列了 rerun-if-changed 之后，Cargo 不再按
    // 「包内任何文件变了」重跑，而版本号写死在 .res 里 —— 不盯着这个环境变量，
    // 改 Cargo.toml 的 version 后 exe 属性里还是旧版本号。
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        // GNU 工具链用 windres，参数不一样；这套工具链平时不用于发布，跳过。
        return;
    }
    if !icon.is_file() {
        println!("cargo:warning=assets/carre.ico 不存在，exe 不会带图标");
        return;
    }
    let Some(rc) = find_rc() else {
        println!("cargo:warning=没找到 rc.exe（Windows SDK），exe 不会带图标");
        return;
    };

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let rc_file = out_dir.join("carre.rc");
    let res_file = out_dir.join("carre.res");
    if let Err(err) = std::fs::write(&rc_file, resource_script(&icon)) {
        println!("cargo:warning=写 carre.rc 失败：{err}");
        return;
    }

    // /c 65001：脚本里有中文（产品名），明确告诉 rc 按 UTF-8 读
    let status = Command::new(&rc)
        .arg("/nologo")
        .arg("/c")
        .arg("65001")
        .arg(format!("/fo{}", res_file.display()))
        .arg(&rc_file)
        .status();
    match status {
        Ok(s) if s.success() && res_file.is_file() => {
            println!("cargo:rustc-link-arg-bins={}", res_file.display());
        }
        Ok(s) => println!("cargo:warning=rc.exe 退出码 {s}，exe 不会带图标"),
        Err(err) => println!("cargo:warning=调不起 rc.exe（{err}），exe 不会带图标"),
    }
}

/// 资源脚本：一枚图标 + 版本信息（右键属性里能看到的那个）。
fn resource_script(icon: &Path) -> String {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".into());
    let (major, minor, patch) = split_version(&version);
    // .rc 里的路径要转义反斜杠
    let icon_path = icon.display().to_string().replace('\\', "\\\\");
    format!(
        "\u{feff}1 ICON \"{icon_path}\"\n\
         \n\
         1 VERSIONINFO\n\
         FILEVERSION {major},{minor},{patch},0\n\
         PRODUCTVERSION {major},{minor},{patch},0\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         BEGIN\n\
         \x20 BLOCK \"StringFileInfo\"\n\
         \x20 BEGIN\n\
         \x20\x20\x20 BLOCK \"080404b0\"\n\
         \x20\x20\x20 BEGIN\n\
         \x20\x20\x20\x20\x20 VALUE \"FileDescription\", \"CarRe 汽车标准件工具箱\"\n\
         \x20\x20\x20\x20\x20 VALUE \"ProductName\", \"CarRe 汽车标准件工具箱\"\n\
         \x20\x20\x20\x20\x20 VALUE \"FileVersion\", \"{version}\"\n\
         \x20\x20\x20\x20\x20 VALUE \"ProductVersion\", \"{version}\"\n\
         \x20\x20\x20\x20\x20 VALUE \"OriginalFilename\", \"carre.exe\"\n\
         \x20\x20         \x20 END\n\
         \x20 END\n\
         \x20 BLOCK \"VarFileInfo\"\n\
         \x20 BEGIN\n\
         \x20\x20\x20 VALUE \"Translation\", 0x0804, 1200\n\
         \x20 END\n\
         END\n"
    )
}

fn split_version(text: &str) -> (u32, u32, u32) {
    let mut it = text.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
    )
}

/// 找 `rc.exe`：环境变量 → PATH → Windows Kits 里版本号最大的那个。
fn find_rc() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("CARRE_RC") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    // PATH 里能直接跑就用它
    if Command::new("rc").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc"));
    }
    let roots = [
        std::env::var("ProgramFiles(x86)").unwrap_or_default(),
        std::env::var("ProgramFiles").unwrap_or_default(),
    ];
    let mut best: Option<(Vec<u32>, PathBuf)> = None;
    for root in roots {
        if root.is_empty() {
            continue;
        }
        let bin = Path::new(&root).join("Windows Kits").join("10").join("bin");
        let Ok(entries) = std::fs::read_dir(&bin) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let candidate = entry.path().join("x64").join("rc.exe");
            if !candidate.is_file() {
                continue;
            }
            let key: Vec<u32> = name
                .split('.')
                .map(|p| p.parse::<u32>().unwrap_or(0))
                .collect();
            if best.as_ref().map(|(k, _)| key > *k).unwrap_or(true) {
                best = Some((key, candidate));
            }
        }
    }
    best.map(|(_, path)| path)
}
