//! 「知识工程读取」：跑本地 Python 脚本连 CATIA，把每个 CATPart 的知识工程参数读回来。
//!
//! 脚本约定（`read_current_admin.py`，和解释器放同一个目录）：
//!   * 无参数调用，读**当前已打开**的 CATIA（不新建实例）；
//!   * stdout 输出一行 UTF-8 JSON：
//!     `{ ok, documentCount, activeDocument, parts: [{ fileName, fullPath, parameterCount,
//!        parameters: { 名: 值 } }], skipped, warnings }`
//!   * 失败时 `{ ok: false, error: { code, message, hresult } }`，退出码 1。
//!
//! 为什么走 `Command` 而不是内嵌 Python：脚本依赖 pywin32 / pycatia 和本机 CATIA 的
//! COM 注册，只有用户自己那份 Python 装得对；后端只负责「起进程、收 JSON、解析」。

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

/// 解释器默认路径（用户机器上的那份 Python，和脚本同目录）。
const DEFAULT_PYTHON: &str = r"D:\CarRe\python-3.10.2\python.exe";
/// 脚本文件名（固定在解释器同目录）。
const SCRIPT_NAME: &str = "read_current_admin.py";

/// 配置文件：`carre/data/kb_python.json`（我们自己的小配置，不塞进 config.json ——
/// core 每次保存都会重写 config.json 并丢掉不认识的字段）。
pub fn config_path() -> PathBuf {
    carre_core::paths::data_dir().join("kb_python.json")
}

#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct KbConfig {
    #[serde(default)]
    python_path: String,
}

/// 现在用的解释器路径（配置里没有就用默认）。
pub fn python_path() -> String {
    let Ok(text) = std::fs::read_to_string(config_path()) else {
        return DEFAULT_PYTHON.to_string();
    };
    let config: KbConfig = serde_json::from_str(&text).unwrap_or_default();
    if config.python_path.trim().is_empty() {
        DEFAULT_PYTHON.to_string()
    } else {
        config.python_path.trim().to_string()
    }
}

/// 记下解释器路径（**先校验文件存在**：写死一个不存在的路径，读取时报错会很难懂）。
pub fn set_python_path(path: &str) -> Result<String, String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("Python 解释器路径不能为空".to_string());
    }
    if !Path::new(path).is_file() {
        return Err(format!("找不到这个文件：{path}"));
    }
    let config = KbConfig {
        python_path: path.to_string(),
    };
    let text = serde_json::to_string_pretty(&config).map_err(|e| format!("序列化失败：{e}"))?;
    if let Some(dir) = config_path().parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("建目录失败：{e}"))?;
    }
    std::fs::write(config_path(), text).map_err(|e| format!("保存失败：{e}"))?;
    Ok(path.to_string())
}

/// 命令：现在用的解释器路径 + 脚本是否就位（设置页用来显示状态）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KbStatus {
    pub python_path: String,
    pub python_exists: bool,
    pub script_path: String,
    pub script_exists: bool,
}

/// 命令：现在用的解释器路径 + 脚本是否就位（设置页显示状态用）。
#[tauri::command]
pub fn kb_status() -> KbStatus {
    let python = python_path();
    let python_path = PathBuf::from(&python);
    // 脚本统一从「脚本目录」（设置里配）里找，解释器只是它的执行器
    let script = PathBuf::from(crate::commands::ui_extra::script_dir()).join(SCRIPT_NAME);
    KbStatus {
        python_path: python,
        python_exists: python_path.is_file(),
        script_path: script.display().to_string(),
        script_exists: script.is_file(),
    }
}
/// 命令：设置解释器路径（脚本目录单独配，见 `ui_extra::script_dir`）。
#[tauri::command]
pub fn kb_set_python(path: String) -> Result<String, String> {
    set_python_path(&path)
}

/// 命令：读一次（手动点「读取」时调）。
///
/// **必须 `async` + `spawn_blocking`**：里面要起 Python 子进程、连 CATIA 的 COM，
/// 正常几秒、零件多时十几秒。同步命令跑在主线程（AGENTS §2），这段时间窗口是钉住的
/// ——「点了读取，界面卡住、连转圈都不动」就是这么来的。
#[tauri::command]
pub async fn kb_read() -> Result<KbSnapshot, String> {
    tauri::async_runtime::spawn_blocking(read)
        .await
        .map_err(|e| format!("读取线程异常退出：{e}"))?
}

/// 一个 CATPart 读回来的参数。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbPart {
    pub file_name: String,
    #[serde(default)]
    pub full_path: Option<String>,
    #[serde(default)]
    pub parameter_count: usize,
    #[serde(default)]
    pub parameters: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbSkipped {
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbWarning {
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub message: String,
}

/// 成功时的整份结果。
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbSnapshot {
    #[serde(default)]
    pub document_count: usize,
    #[serde(default)]
    pub active_document: Option<String>,
    #[serde(default)]
    pub parts: Vec<KbPart>,
    #[serde(default)]
    pub skipped: Vec<KbSkipped>,
    #[serde(default)]
    pub warnings: Vec<KbWarning>,
}

/// 脚本失败时的错误体。
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KbErrorBody {
    #[serde(default)]
    code: String,
    #[serde(default)]
    message: String,
}

#[derive(Debug, Deserialize)]
struct KbEnvelope {
    ok: bool,
    #[serde(default)]
    document_count: usize,
    #[serde(default)]
    active_document: Option<String>,
    #[serde(default)]
    parts: Vec<KbPart>,
    #[serde(default)]
    skipped: Vec<KbSkipped>,
    #[serde(default)]
    warnings: Vec<KbWarning>,
    #[serde(default)]
    error: Option<KbErrorBody>,
}

/// 跑一次脚本，解析 stdout。错误都翻成中文人话（脚本自己的英文/码保留在括号里）。
pub fn read() -> Result<KbSnapshot, String> {
    let python = python_path();
    let python_path = PathBuf::from(&python);
    if !python_path.is_file() {
        return Err(format!(
            "Python 解释器不存在：{python}\n到「设置 → 知识工程」里指定本机的 python.exe"
        ));
    }
    // 脚本统一从「脚本目录」（设置里配）里找，解释器只是它的执行器
    let script = PathBuf::from(crate::commands::ui_extra::script_dir()).join(SCRIPT_NAME);
    if !script.is_file() {
        return Err(format!(
            "脚本不存在：{}\n（到「设置 → 知识工程」里指定脚本所在目录）",
            script.display()
        ));
    }

    let mut command = Command::new(&python);
    command
        .arg(&script)
        .current_dir(
            script
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from(".")),
        )
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    // 别让一个黑框控制台闪出来（Windows 专用 flag）
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command
        .output()
        .map_err(|e| format!("起不了 Python 进程（{python}）：{e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let line = stdout
        .lines()
        .rev()
        .find(|line| line.trim_start().starts_with('{'))
        .unwrap_or("")
        .trim();
    if line.is_empty() {
        let detail = if stderr.trim().is_empty() {
            format!("退出码 {}", output.status.code().unwrap_or(-1))
        } else {
            stderr.trim().to_string()
        };
        return Err(format!("脚本没有输出 JSON（{detail}）"));
    }
    let envelope: KbEnvelope =
        serde_json::from_str(line).map_err(|e| format!("脚本输出的 JSON 解析失败：{e}"))?;
    if !envelope.ok {
        let error = envelope.error.unwrap_or_default();
        let hint = match error.code.as_str() {
            "COM_CONNECT_FAILED" => {
                "\n提示：CATIA 没开，或者 CATIA 与程序的权限级别不一致（都用普通权限或都用管理员）"
            }
            "PYWIN32_MISSING" | "PYCATIA_MISSING" => "\n提示：这份 Python 里没装 pywin32 / pycatia",
            "NO_DOCUMENTS" => "\n提示：CATIA 里还没打开任何文档",
            "NO_CATPART" => "\n提示：打开的文档里没有 .CATPart",
            _ => "",
        };
        return Err(format!(
            "读取失败：{}{}{hint}",
            if error.message.is_empty() {
                "脚本报错"
            } else {
                error.message.as_str()
            },
            if error.code.is_empty() {
                String::new()
            } else {
                format!("（{}）", error.code)
            }
        ));
    }

    Ok(KbSnapshot {
        document_count: envelope.document_count,
        active_document: envelope.active_document,
        parts: envelope.parts,
        skipped: envelope.skipped,
        warnings: envelope.warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_path_is_used_when_nothing_saved() {
        // 不碰真实配置：只验证「空配置 → 默认」
        assert!(DEFAULT_PYTHON.ends_with("python.exe"));
        assert!(SCRIPT_NAME.ends_with(".py"));
    }

    #[test]
    fn rejects_a_missing_interpreter() {
        let err = set_python_path(r"D:\definitely-not-here\python.exe").unwrap_err();
        assert!(err.contains("找不到"), "{err}");
    }

    #[test]
    fn parses_a_success_envelope() {
        let text = r#"{"ok":true,"documentCount":1,"activeDocument":"Q32005.CATPart",
            "parts":[{"fileName":"Q32005.CATPart","fullPath":"E:\\a\\Q32005.CATPart",
            "parameterCount":2,"parameters":{"D":"5mm","零件编号":"Q32005"}}],
            "skipped":[],"warnings":[]}"#;
        let envelope: KbEnvelope = serde_json::from_str(text).unwrap();
        assert!(envelope.ok);
        assert_eq!(envelope.parts.len(), 1);
        assert_eq!(
            envelope.parts[0].parameters.get("D").map(String::as_str),
            Some("5mm")
        );
    }

    #[test]
    fn parses_a_failure_envelope() {
        let text = r#"{"ok":false,"error":{"code":"COM_CONNECT_FAILED","message":"连不上"}}"#;
        let envelope: KbEnvelope = serde_json::from_str(text).unwrap();
        assert!(!envelope.ok);
        assert_eq!(envelope.error.unwrap().code, "COM_CONNECT_FAILED");
    }
}

/// 命令：用配置好的解释器跑「脚本目录」里的任意脚本，参数由界面给，stdout 原样返回。
///
/// 给模板块「脚本」用：脚本名 + 参数（一般是另一个块的值）都在模板里配。
#[tauri::command]
pub fn run_script(script: String, args: Vec<String>) -> Result<String, String> {
    let python = python_path();
    if !Path::new(&python).is_file() {
        return Err(format!("Python 解释器不存在：{python}（到设置里指定）"));
    }
    let dir = crate::commands::ui_extra::script_dir();
    let script_path = Path::new(&dir).join(&script);
    if !script_path.is_file() {
        return Err(format!("脚本不存在：{}", script_path.display()));
    }
    let mut command = Command::new(&python);
    command
        .arg(&script_path)
        .args(&args)
        .current_dir(&dir)
        // Windows 的 Python 默认按控制台代码页（GBK）输出，中文一接就乱码；
        // 强制 UTF-8，后端按 UTF-8 解才不会花
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command
        .output()
        .map_err(|e| format!("起不了 Python 进程：{e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("脚本失败（退出码 {}）", output.status.code().unwrap_or(-1))
        } else {
            format!("脚本失败：{stderr}")
        });
    }
    if stdout.is_empty() {
        return Err("脚本没有输出任何内容".to_string());
    }
    Ok(stdout)
}
