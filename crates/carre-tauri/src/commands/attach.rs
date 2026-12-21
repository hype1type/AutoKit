//! 附件块的命令：选文件 → 按模板配的模式（链接 / 复制）挂进块里、打开、在文件夹里显示。
//!
//! 业务规则全在 [`carre_core::attach`]（命名、去重、失效判断都能单测），这里只
//! 收参数、调 core、把「打不开」的原因说成人话。

use std::path::Path;

use tauri::{AppHandle, Runtime};
use tauri_plugin_opener::OpenerExt;

use carre_core::attach;
use carre_core::block::AttachMode;

use crate::error::{context, CmdResult};

/// 挂附件：返回该写进块里的值（复制模式是 `media/<页名>/文件名`，链接模式是绝对路径）。
///
/// `mode` 由前端按模板里的 `选项[0]` 传下来；认不出的按**链接**处理 ——
/// 宁可不复制，也不要悄悄往人家数据目录里塞一份几十兆的文件。
#[tauri::command]
pub fn attach_add(page_name: String, mode: String, sources: Vec<String>) -> CmdResult<Vec<String>> {
    let mode = AttachMode::parse(&mode);
    let result = attach::add(&page_name, mode, &sources)?;
    crate::log_info!(
        "挂附件：{} 个（{}）→ {}",
        result.len(),
        mode.as_str(),
        result.join("、")
    );
    Ok(result)
}

/// 用系统默认程序打开附件（PDF 用阅读器、STEP 用 CAD，不在程序里自绘）。
#[tauri::command]
pub fn attach_open<R: Runtime>(app: AppHandle<R>, path: String) -> CmdResult<()> {
    let real = openable(&path)?;
    app.opener()
        .open_path(real.display().to_string(), None::<&str>)
        .map_err(|err| context("打开附件失败", err))?;
    Ok(())
}

/// 在资源管理器里显示这个附件（链接模式常要顺着找同目录的其它图纸）。
#[tauri::command]
pub fn attach_reveal<R: Runtime>(app: AppHandle<R>, path: String) -> CmdResult<()> {
    let real = openable(&path)?;
    app.opener()
        .reveal_item_in_dir(&real)
        .map_err(|err| context("在文件夹里显示失败", err))?;
    Ok(())
}

/// 这批附件里哪些还在（与输入等长，`true` = 还在）。
///
/// 链接模式必须查：文件被挪走 / 换台机器之后记录本身没坏，但点不开了 ——
/// 界面上要标出来，不能点了没反应。
#[tauri::command]
pub fn attach_check(paths: Vec<String>) -> Vec<bool> {
    paths.iter().map(|path| attach::exists(path)).collect()
}

/// 解析成真实路径并确认还在，返回那句「文件不在了：…」的统一说法。
///
/// 这里不用 `invalid()`：文件不在是环境问题，不是参数填错了 —— 前缀写成
/// 「参数不正确」会让人回去改模板。
fn openable(stored: &str) -> CmdResult<std::path::PathBuf> {
    let real = attach::resolve(stored);
    if !real.is_file() {
        return Err(format!("文件不在了：{}", display_name(stored, &real)));
    }
    Ok(real)
}

/// 报错里写什么：链接模式给绝对路径（好让人自己去找），复制模式给文件名
/// （`media/某页/x.pdf` 这种相对路径对人没意义）。
fn display_name(stored: &str, real: &Path) -> String {
    if Path::new(stored).is_absolute() {
        real.display().to_string()
    } else {
        real.file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| real.display().to_string())
    }
}

#[cfg(test)]
#[path = "attach_tests.rs"]
mod tests;
