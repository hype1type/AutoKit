//! 护栏：命令层不许自己「先 load 再 save」改一整份页面 / 模板。
//!
//! 为什么：Tauri 的非 async command 跑在线程池里，**不同的命令会真的并发执行**。
//! 一份页面是整份重写的，两个「读 → 改 → 写」撞在一起就是后写的把先写的整份覆盖，
//! 全程没有任何报错。实测过：8 线程各加 25 条，不锁时最后只剩 27 条（少了 173 条）。
//!
//! 正确写法是 `page::update(name, |page| { … })` / `template::update(name, |tmpl| { … })`：
//! 它把读、改、写整段都关在写锁里（见 `carre_core::store`）。
//!
//! 唯一允许「直接 save 而不 load」的是**新建**（文件本来不存在，没有读改写竞态），
//! 这类函数体里也不会出现 `load_*`，所以不会被这条规则误伤。

use std::path::{Path, PathBuf};

/// 确有必要同时 load + save 两个不同文件的命令，写在这里并说明理由。
///
/// 目前一个都没有。真加的时候想清楚：**这两个文件是不是必须一起变**，
/// 是的话应该由 core 提供一个带锁的组合操作，而不是在命令层拼。
const ALLOWED: &[(&str, &str, &str)] = &[];

fn commands_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("commands")
}

/// 目录下的 `.rs`，**含子目录**。
///
/// 拆过模块以后命令不都在 `commands/` 顶层的（`commands/parser/` 里就有三条），
/// 只看顶层会漏检 —— 和 `command_async_guard` 同一条理由。
fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries {
        let path = entry.expect("目录项读不出来").path();
        if path.is_dir() {
            out.extend(rust_files(&path));
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    out.sort();
    out
}

/// `xxx.rs` + `xxx/` 子模块的全部源码拼起来（拆过模块的函数可能落在子模块里）。
fn module_source(path: &Path) -> String {
    let mut text = std::fs::read_to_string(path).expect("源文件读不出来");
    let dir = path.with_extension("");
    if dir.is_dir() {
        for child in rust_files(&dir) {
            text.push('\n');
            text.push_str(&std::fs::read_to_string(&child).expect("子模块读不出来"));
        }
    }
    text
}

#[test]
fn commands_never_hand_roll_read_modify_write() {
    let dir = commands_dir();
    let files = rust_files(&dir);

    let mut problems: Vec<String> = Vec::new();
    for path in files {
        let file = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let text = std::fs::read_to_string(&path).expect("源文件读不出来");

        for (name, _is_async, in_command) in scan_functions(&text) {
            if !in_command {
                continue;
            }
            let body = function_body(&text, &name);
            // `update` 的闭包里本来就会出现 `save_page` 这类调用，那是合法的：
            // 它由 core 持锁，这里只是"改哪些字段"的描述。所以有 update 就放过。
            if body.contains("page::update(") || body.contains("template::update(") {
                continue;
            }

            let loads =
                body.contains("page::load_page(") || body.contains("template::load_template(");
            let saves =
                body.contains("page::save_page(") || body.contains("template::save_template(");
            if !(loads && saves) {
                continue;
            }
            if ALLOWED.iter().any(|(f, n, _)| *f == file && *n == name) {
                continue;
            }
            problems.push(format!(
                "commands/{file}::{name} 自己 load 了再 save —— 改成 page::update / template::update"
            ));
        }
    }

    assert!(
        problems.is_empty(),
        "这些命令是手搓的「读改写」，并发时会静默丢数据：\n{}",
        problems.join("\n")
    );
}

/// `store` 这把锁必须真的被两个 update 用上（防呆：别哪天把 `let _guard` 删了）。
#[test]
fn updates_actually_take_the_lock() {
    let core = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("没有上级目录")
        .join("carre-core")
        .join("src");

    for file in ["page.rs", "template.rs"] {
        let text = module_source(&core.join(file));
        let body = function_body(&text, "update");
        assert!(
            !body.is_empty(),
            "{file} 里找不到 `update` —— 改名了就把这条护栏一起改"
        );
        assert!(
            body.contains("crate::store::write_guard()"),
            "{file}::update 没有拿写锁，并发时会覆盖别人的改动"
        );
        assert!(
            body.contains("load_page(") || body.contains("load_template("),
            "{file}::update 应该在锁里读整份，而不是让调用方先读好再传进来"
        );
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
