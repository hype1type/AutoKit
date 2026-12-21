//! IPC 契约一致性：前端 `call('xxx')` 与后端 `generate_handler!` 必须对得上。
//!
//! 为什么要有这条：命令名是**字符串**，拼错或改名不会有任何编译错误 ——
//! 表现只是"点那个按钮没反应，状态栏冒一句命令不存在"。前端封装已经把
//! `invoke` 收敛到 `ui/src/api/*.ts` 里的 `call<T>('name')`，所以两边可以直接比。
//!
//! 这条测试替的是「ts-rs / specta 自动生成契约」的第一步：**名字**先钉死。
//! 参数与返回值的类型还没生成，仍靠人抄 —— 加 DTO 时记得两边都改。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const ALLOW_UNUSED: &[&str] = &[
    // 前端用不到、但保留给调试 / 将来用的命令放这里，并写清楚为什么。
    "ping",
    // 自攻螺钉「直径 ÷10」的旧入口（`63` → `6`）：界面现在走 `part_infos` / 自动解析那条
    // 链路，不再单独调它；命令保留给 CLI 与将来的批量入口。
    "thread_diameter_fix",
];

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// 后端登记了哪些命令（`generate_handler![ ... ]` 里的 `模块::函数`）。
fn registered_commands() -> BTreeSet<String> {
    let path = crate_dir().join("src/commands/mod.rs");
    let text = std::fs::read_to_string(&path).expect("读不到 commands/mod.rs");
    let start = text
        .find("generate_handler![")
        .expect("commands/mod.rs 里找不到 generate_handler![");
    let body = &text[start..];
    let end = body.find(']').expect("generate_handler![ 没有收尾的 ]");
    let mut out = BTreeSet::new();
    for item in body[..end].split(',') {
        let item = item.trim();
        if item.is_empty() || item.starts_with("//") {
            continue;
        }
        let name = item.rsplit("::").next().unwrap_or(item).trim();
        if name.is_empty() {
            continue;
        }
        out.insert(name.to_string());
    }
    out
}

/// 前端调用了哪些命令（`ui/src/api/*.ts` 里的 `call<T>('name', …)`）。
fn invoked_commands() -> BTreeSet<String> {
    let dir = crate_dir().join("../../ui/src/api");
    let mut out = BTreeSet::new();
    let entries =
        std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("读不到 {}：{e}", dir.display()));
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("ts") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("读不到前端 api 文件");
        collect_calls(&text, &mut out);
    }
    out
}

/// 从 `call<…>('name'` 里抠出命令名。
///
/// 手写一个很小的扫描器而不是正则：泛型参数里可能还套着 `<` `>`（`call<Record<string, string>>(`），
/// 正则匹配尖括号很容易漏。
fn collect_calls(text: &str, out: &mut BTreeSet<String>) {
    let bytes: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        // 既要认 `call<`，也要认包了一层的 `xxxCall<`（harness api 走的是
        // `harnessCall<T>('harness_bom', …)`，命令名照样是字面量，不扫就全成孤儿命令）。
        // 大小写敏感，所以两种写法都得列出来。
        let needle = if starts_with_at(&bytes, i, "call<") {
            "call<"
        } else if starts_with_at(&bytes, i, "Call<") {
            "Call<"
        } else {
            i += 1;
            continue;
        };
        i += needle.len();
        // 跳过泛型参数（配平尖括号）
        let mut depth = 1;
        while i < bytes.len() && depth > 0 {
            match bytes[i] {
                '<' => depth += 1,
                '>' => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        // 期待 `(` 然后是引号
        while i < bytes.len() && bytes[i].is_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != '(' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || (bytes[i] != '\'' && bytes[i] != '"') {
            continue;
        }
        let quote = bytes[i];
        i += 1;
        let mut name = String::new();
        while i < bytes.len() && bytes[i] != quote {
            name.push(bytes[i]);
            i += 1;
        }
        if !name.is_empty() {
            out.insert(name);
        }
    }
}

fn starts_with_at(chars: &[char], at: usize, needle: &str) -> bool {
    let mut i = at;
    for want in needle.chars() {
        if i >= chars.len() || chars[i] != want {
            return false;
        }
        i += 1;
    }
    true
}

/// 前端调的每一个命令，后端都必须登记（否则运行时是"命令不存在"）。
#[test]
fn every_invoked_command_is_registered() {
    let registered = registered_commands();
    let invoked = invoked_commands();
    assert!(
        !invoked.is_empty(),
        "一个前端命令都没扫到，扫描器坏了（{}）",
        Path::new("ui/src/api").display()
    );

    let missing: Vec<&String> = invoked.difference(&registered).collect();
    assert!(
        missing.is_empty(),
        "前端调用了没登记的命令（加 #[tauri::command] 后忘了写进 commands/mod.rs 的 handler!）：{missing:?}"
    );
}

/// 反过来：登记了但前端从不调用 —— 要么是死命令，要么名字拼错了。
#[test]
fn no_orphan_commands() {
    let registered = registered_commands();
    let invoked = invoked_commands();
    let orphans: Vec<&String> = registered
        .difference(&invoked)
        .filter(|name| !ALLOW_UNUSED.contains(&name.as_str()))
        .collect();
    assert!(
        orphans.is_empty(),
        "这些命令登记了但前端没人调（删掉，或加进 ALLOW_UNUSED 并写明原因）：{orphans:?}"
    );
}

/// 每个「不是主窗口」的窗口 label 都得进 capabilities 的 `windows` 白名单。
///
/// 为什么值得一条测试：漏掉的症状是**那个窗口里所有 IPC 全被拒**，而主窗口一切正常 ——
/// 表现成「点开大图是一张白纸 / 按钮全灰」，日志里只有一行权限错误。加窗口时最容易忘。
#[test]
fn extra_windows_are_covered_by_capabilities() {
    let caps = std::fs::read_to_string(crate_dir().join("capabilities/default.json"))
        .expect("读不到 capabilities/default.json");

    // 找 `const XXX_WINDOW: &str = "label";` 这种常量（pdf.rs / image_window.rs 各一个）
    let mut labels: Vec<String> = Vec::new();
    let dir = crate_dir().join("src/commands");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("读不到 commands 目录")
        .map(|entry| entry.expect("目录项读不出来").path())
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("rs"))
        .collect();
    files.sort();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("读不到源文件");
        for line in text.lines() {
            let line = line.trim();
            if !line.starts_with("const ") || !line.contains("_WINDOW: &str = ") {
                continue;
            }
            if let Some(value) = line.rsplit('"').nth(1) {
                labels.push(value.to_string());
            }
        }
    }

    assert!(
        !labels.is_empty(),
        "一个窗口 label 常量都没找到，测试本身失效了"
    );
    for label in labels {
        assert!(
            caps.contains(&format!("\"{label}\"")),
            "窗口 {label} 不在 capabilities/default.json 的 windows 白名单里 —— \
             那个窗口里的所有 IPC 都会被拒（表现成白屏 / 按钮没反应）"
        );
    }
}
