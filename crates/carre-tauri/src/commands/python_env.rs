//! 外部程序自动检索：
//!   * `python.exe` 在程序所在目录 / 当前运行目录里找；
//!   * 脚本文件夹只从数据目录（`carre/data/`）里找。
//!
//! 「脚本文件夹」按内容认：目录里直接有 `.py` 文件才算；优先带知识工程入口
//! `read_current_admin.py` 的目录，其次 `.py` 多、离根目录近的目录。

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// 最多往下看两层（例：`python-3.10.2/` 一层，`.venv/Scripts/` 两层）。
const MAX_DEPTH: usize = 2;
/// 知识工程固定入口脚本；命中它的目录优先当脚本文件夹。
const KB_SCRIPT: &str = "read_current_admin.py";
/// 这些目录与外部程序无关，而且可能非常大，直接跳过。
const SKIP_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    ".idea",
    ".vscode",
    "target",
    "dist",
    "build",
    "__pycache__",
    "deps",
    "incremental",
    ".fingerprint",
    "examples",
    "lib",
    "include",
    "site-packages",
];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PythonEnvScan {
    /// 这次实际扫描过的根目录（按优先顺序）。
    pub searched: Vec<String>,
    pub python_path: Option<String>,
    pub script_dir: Option<String>,
    /// 选中的脚本文件夹里直接放着的 `.py` 数量。
    pub script_count: usize,
}

#[derive(Debug, Clone)]
struct DirInfo {
    dir: PathBuf,
    depth: usize,
    py_files: usize,
    has_kb_script: bool,
    python_exe: Option<PathBuf>,
}

fn skipped(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    SKIP_DIRS.iter().any(|item| lower == *item)
}

fn is_py_file(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("py"))
        .unwrap_or(false)
}

fn walk_dir(dir: &Path, depth: usize, out: &mut Vec<DirInfo>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut info = DirInfo {
        dir: dir.to_path_buf(),
        depth,
        py_files: 0,
        has_kb_script: false,
        python_exe: None,
    };
    let mut children: Vec<PathBuf> = Vec::new();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().to_string();
        if file_type.is_dir() {
            if depth < MAX_DEPTH && !skipped(&name) {
                children.push(entry.path());
            }
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        if name.eq_ignore_ascii_case("python.exe") {
            info.python_exe = Some(entry.path());
        } else if is_py_file(&name) {
            info.py_files += 1;
            if name.eq_ignore_ascii_case(KB_SCRIPT) {
                info.has_kb_script = true;
            }
        }
    }
    if info.python_exe.is_some() || info.py_files > 0 {
        out.push(info);
    }
    for child in children {
        walk_dir(&child, depth + 1, out);
    }
}

fn folder_name_bonus(dir: &Path) -> i32 {
    let name = dir
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if name.contains("python") {
        20
    } else if matches!(name.as_str(), "script" | "scripts" | "脚本" | "脚本文件夹") {
        12
    } else {
        0
    }
}

fn dir_rank(info: &DirInfo) -> i32 {
    let mut score = (MAX_DEPTH.saturating_sub(info.depth) as i32) * 2;
    score += (info.py_files.min(20) as i32) * 4;
    if info.has_kb_script {
        score += 120;
    }
    if info.python_exe.is_some() {
        score += 8;
    }
    score + folder_name_bonus(&info.dir)
}

fn detect_in_roots(python_roots: &[PathBuf], script_roots: &[PathBuf]) -> PythonEnvScan {
    let mut python_infos: Vec<DirInfo> = Vec::new();
    for root in python_roots {
        walk_dir(root, 0, &mut python_infos);
    }
    let mut script_infos: Vec<DirInfo> = Vec::new();
    for root in script_roots {
        walk_dir(root, 0, &mut script_infos);
    }

    let mut python_best: Option<&DirInfo> = None;
    let mut python_score = i32::MIN;
    for info in python_infos.iter().filter(|info| info.python_exe.is_some()) {
        let score = dir_rank(info);
        if score > python_score {
            python_score = score;
            python_best = Some(info);
        }
    }

    let mut script_best: Option<&DirInfo> = None;
    let mut script_score = i32::MIN;
    for info in script_infos.iter().filter(|info| info.py_files > 0) {
        let mut score = dir_rank(info);
        if let Some(py) = python_best {
            if py.dir == info.dir {
                score += 18;
            }
        }
        if score > script_score {
            script_score = score;
            script_best = Some(info);
        }
    }

    let mut searched: Vec<String> = Vec::new();
    for root in python_roots.iter().chain(script_roots.iter()) {
        let text = root.display().to_string();
        if !searched.iter().any(|item| item.eq_ignore_ascii_case(&text)) {
            searched.push(text);
        }
    }

    PythonEnvScan {
        searched,
        python_path: python_best
            .and_then(|info| info.python_exe.as_ref())
            .map(|path| path.display().to_string()),
        script_dir: script_best.map(|info| info.dir.display().to_string()),
        script_count: script_best.map(|info| info.py_files).unwrap_or(0),
    }
}

fn is_dev_build_dir(dir: &Path) -> bool {
    let Some(name) = dir.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if !name.eq_ignore_ascii_case("debug") && !name.eq_ignore_ascii_case("release") {
        return false;
    }
    dir.parent()
        .and_then(|parent| parent.file_name())
        .and_then(|name| name.to_str())
        .map(|name| name.eq_ignore_ascii_case("target"))
        .unwrap_or(false)
}

fn root_key(path: &Path) -> String {
    path.display().to_string().replace('/', "\\").to_ascii_lowercase()
}

fn candidate_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut push = |path: PathBuf| {
        if path.is_dir() && seen.insert(root_key(&path)) {
            roots.push(path);
        }
    };

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            push(dir.to_path_buf());
            // `target/debug`、`target/release` 里只有构建产物，顺带把工程根目录也扫了
            if is_dev_build_dir(dir) {
                if let Some(project_root) = dir.parent().and_then(|parent| parent.parent()) {
                    push(project_root.to_path_buf());
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        push(cwd);
    }
    roots
}

fn scan_current_env() -> PythonEnvScan {
    let python_roots = candidate_roots();
    let data_dir = carre_core::paths::data_dir();
    let script_roots = if data_dir.is_dir() {
        vec![data_dir]
    } else {
        Vec::new()
    };
    detect_in_roots(&python_roots, &script_roots)
}

/// 命令：自动检索 Python 解释器与数据目录下的脚本文件夹。
///
/// 要读目录树，放到 `spawn_blocking` 里，别占主线程。
#[tauri::command]
pub async fn python_env_scan() -> Result<PythonEnvScan, String> {
    tauri::async_runtime::spawn_blocking(scan_current_env)
        .await
        .map_err(|e| format!("自动检索线程异常退出：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(tag: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "carre-python-env-{tag}-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn touch(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, b"").unwrap();
    }

    #[test]
    fn finds_python_and_scripts_next_to_each_other() {
        let root = temp_root("same");
        let py_dir = root.join("python-3.10.2");
        touch(&py_dir.join("python.exe"));
        touch(&py_dir.join("read_current_admin.py"));
        touch(&py_dir.join("helper.py"));
        touch(&root.join("scripts").join("other.py"));
        touch(&root.join("node_modules").join("dep").join("python.exe"));

        let found = detect_in_roots(&[root.clone()], &[root.clone()]);
        assert_eq!(
            found.python_path.as_deref(),
            Some(py_dir.join("python.exe").to_string_lossy().as_ref())
        );
        assert_eq!(
            found.script_dir.as_deref(),
            Some(py_dir.to_string_lossy().as_ref())
        );
        assert_eq!(found.script_count, 2);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn script_folder_is_only_searched_under_data_dir() {
        let root = temp_root("data-split");
        let py_dir = root.join("python-3.10.2");
        let data_dir = root.join("carre").join("data");
        let script_dir = data_dir.join("pyscript");
        touch(&py_dir.join("python.exe"));
        // 程序目录里的 .py 不参与脚本文件夹检索
        touch(&py_dir.join("read_current_admin.py"));
        touch(&script_dir.join("jump.py"));
        touch(&script_dir.join("read_current_admin.py"));

        let found = detect_in_roots(&[root.clone()], &[data_dir.clone()]);
        assert_eq!(
            found.python_path.as_deref(),
            Some(py_dir.join("python.exe").to_string_lossy().as_ref())
        );
        assert_eq!(
            found.script_dir.as_deref(),
            Some(script_dir.to_string_lossy().as_ref())
        );
        assert_eq!(found.script_count, 2);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn prefers_kb_script_folder_when_scripts_are_separate() {
        let root = temp_root("split");
        let py_dir = root.join("pyenv");
        let script_dir = root.join("tools");
        touch(&py_dir.join("python.exe"));
        touch(&py_dir.join("unrelated.py"));
        touch(&script_dir.join("read_current_admin.py"));

        let found = detect_in_roots(&[root.clone()], &[root.clone()]);
        assert_eq!(
            found.python_path.as_deref(),
            Some(py_dir.join("python.exe").to_string_lossy().as_ref())
        );
        assert_eq!(
            found.script_dir.as_deref(),
            Some(script_dir.to_string_lossy().as_ref())
        );
        assert_eq!(found.script_count, 1);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn empty_root_reports_nothing_found() {
        let root = temp_root("empty");
        let found = detect_in_roots(&[root.clone()], &[root.clone()]);
        assert!(found.python_path.is_none());
        assert!(found.script_dir.is_none());
        assert_eq!(found.script_count, 0);
        let _ = fs::remove_dir_all(root);
    }
}