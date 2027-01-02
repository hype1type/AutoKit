//! 护栏：会卡死窗口 / 让程序消失的那几类命令，必须是 `async`。
//!
//! 两类历史事故都记在这里，别再踩：
//!
//! * **同步 command 跑在主线程**，而主线程被 WebView2 要求是 STA。碰 COM 的命令
//!   （`catia_*`）会在当前线程 `CoInitializeEx(MTA)`，WebView2 随后崩掉 ——
//!   用户看到的是「点一下窗口直接没了」（0xc0000374）。
//! * 同一线程上做重活（渲染 PDF 页、写 xlsx、整库复制）会让窗口整个钉住，
//!   用户以为程序死了，于是再点一次，触发第二次同样的重活。
//!
//! 判定标准写死在这里而不是写在文档里：文档没人读，测试会红。
//!
//! **怎么加规则**：新写一个碰 COM / 重 IO 的命令时，往 `MUST_BE_ASYNC` 里加一行
//! （或者让它调用下面 `HEAVY_CALLS` 里的符号 —— 那条是自动查的）。

use std::path::{Path, PathBuf};

/// 明确点名的命令：`(文件, 函数名, 为什么必须 async)`。
///
/// 只放「确实重」的：轻量的纯内存命令保持同步更好（少一次线程切换，
/// 而且 `State` 借用不用绕 AppHandle）。
const MUST_BE_ASYNC: &[(&str, &str, &str)] = &[
    (
        "catia.rs",
        "catia_status",
        "碰 COM：会把线程改成 MTA，主线程必须是 STA",
    ),
    (
        "catia.rs",
        "catia_center",
        "碰 COM + 在 CATIA 里跑宏，几百毫秒到几秒",
    ),
    (
        "commands/pdf.rs",
        "pdf_open",
        "建整份 PDF 的对象树，几百页能到上百毫秒",
    ),
    ("commands/pdf.rs", "pdf_render", "打开 PDF + 光栅化一页"),
    (
        "commands/pdf.rs",
        "pdf_crop_to_slot",
        "再渲染一次整页再裁剪写盘",
    ),
    (
        "commands/pdf.rs",
        "open_pdf_window",
        "建窗要回主线程等自己，同步会死锁",
    ),
    (
        "commands/board_window.rs",
        "open_board_window",
        "建窗要回主线程等自己，同步会死锁",
    ),
    (
        "commands/board_window.rs",
        "open_schematic_window",
        "建窗要回主线程等自己，同步会死锁",
    ),
    (
        "commands/board_window.rs",
        "open_tree_window",
        "建窗要回主线程等自己，同步会死锁",
    ),
    (
        "commands/parser/export.rs",
        "export_xlsx",
        "几万行 OOXML 打包 + 写盘",
    ),
    (
        "commands/maintenance.rs",
        "make_backup",
        "复制整个 carre/data",
    ),
    ("commands/maintenance.rs", "restore_backup", "整库复制还原"),
    (
        "commands/maintenance.rs",
        "clear_data",
        "移动整个 carre/data 到备份并重建 SQLite",
    ),
    (
        "commands/kb.rs",
        "kb_read",
        "起 Python 子进程 + 连 CATIA 的 COM，正常几秒、零件多时十几秒",
    ),
    (
        "commands/python_env.rs",
        "python_env_scan",
        "递归遍历程序目录 / 当前目录找 python.exe 与 .py 脚本文件夹",
    ),
    (
        "commands/harness/power_calc.rs",
        "harness_power_calc",
        "跨全部线束孔位 + 接插件库做电源分配核算，必须离开主线程",
    ),
    (
        "commands/harness/power_calc.rs",
        "harness_power_calc_preview",
        "同上，给电源页草稿做实时预览",
    ),
    (
        "commands/sync.rs",
        "sync_scan_qr",
        "等待安卓端实时扫码页返回识别结果（跨端异步调用）",
    ),
];

/// 出现这些调用就说明是重活（自动检查用）。
const HEAVY_CALLS: &[&str] = &[
    "PdfDoc::open(",
    "backup::make(",
    "backup::make_with(",
    "backup::restore(",
    "backup::restore_with(",
    "xlsx::write(",
    "tabular::write",
];

fn src_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

#[test]
fn named_heavy_commands_are_async() {
    for (file, name, why) in MUST_BE_ASYNC {
        let path = src_dir().join(file);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("读不到 {}：{e}", path.display()));

        // 泛型的写法是 `pub async fn xxx<R: Runtime>(`，所以只比前缀
        assert!(
            text.contains(&format!("pub async fn {name}")),
            "{file} 里的 `{name}` 必须是 `pub async fn` —— {why}"
        );
        assert!(
            !text.contains(&format!("pub fn {name}(")),
            "{file} 里的 `{name}` 又变回同步命令了 —— {why}"
        );
    }
}

/// 命令体里只要出现 `HEAVY_CALLS` 里的符号，就要求它是 async。
///
/// 这条拦的是「新写一个重命令但忘了 async」，不依赖人工维护名单；
/// 名单只需要在**出现新的重活符号**时补一行。
#[test]
fn commands_calling_heavy_work_are_async() {
    let dir = src_dir();
    let mut files: Vec<PathBuf> = vec![dir.join("catia.rs")];
    // 递归扫：命令按用途拆进了 `commands/parser/` 这类子目录，
    // 只看一层的话，拆出去的那部分就漏检了。
    collect_rs(&dir.join("commands"), &mut files);

    let mut problems: Vec<String> = Vec::new();
    for path in files {
        let text = std::fs::read_to_string(&path).expect("源文件读不出来");
        for (name, is_async, in_command) in scan_functions(&text) {
            if !in_command || is_async {
                continue;
            }
            let body = function_body(&text, &name);
            for call in HEAVY_CALLS {
                if body.contains(call) {
                    problems.push(format!(
                        "{}::{} 是同步命令，但函数体里调了 {call}",
                        path.file_name().unwrap_or_default().to_string_lossy(),
                        name
                    ));
                }
            }
        }
    }

    assert!(
        problems.is_empty(),
        "这些命令要改成 `async fn` + `spawn_blocking`：\n{}",
        problems.join("\n")
    );
}

/// 扫出目录下所有 `.rs`（含子目录）。
fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("读不到 {}：{e}", dir.display()))
    {
        let path = entry.expect("目录项读不出来").path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// 扫出文件里的顶层函数：`(名字, 是否 async, 是否 #[tauri::command])`。
fn scan_functions(text: &str) -> Vec<(String, bool, bool)> {
    let mut out = Vec::new();
    let mut command_ahead = false;
    for line in text.lines() {
        if line.trim_start().starts_with("#[tauri::command]") {
            command_ahead = true;
            continue;
        }
        let (is_async, rest) = if let Some(rest) = line.strip_prefix("pub async fn ") {
            (true, rest)
        } else if let Some(rest) = line.strip_prefix("pub fn ") {
            (false, rest)
        } else {
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if name.is_empty() {
            continue;
        }
        out.push((name, is_async, command_ahead));
        command_ahead = false;
    }
    out
}

/// 粗略取一个函数体：从签名那一行开始按花括号配平，配平到 0 就停。
///
/// 够用了 —— 这个测试只做「函数体里有没有出现某个调用」的粗筛，不追求语法精确。
fn function_body(text: &str, name: &str) -> String {
    let needle = format!("fn {name}");
    let mut body = String::new();
    let mut inside = false;
    let mut opened = false;
    let mut depth: i32 = 0;
    for line in text.lines() {
        if !inside {
            if line.starts_with("pub ") && line.contains(&needle) {
                inside = true;
            } else {
                continue;
            }
        }
        body.push_str(line);
        body.push('\n');
        if line.contains('{') {
            opened = true;
        }
        depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
        if opened && depth <= 0 {
            break;
        }
    }
    body
}
