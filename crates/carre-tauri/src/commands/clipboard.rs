//! 系统剪贴板：复制文本、把剪贴板里的图挂到槽位。
//!
//! 为什么不直接用前端的 `navigator.clipboard`：`tauri.localhost` 不是**安全上下文**，
//! 有些机器上 `navigator.clipboard` 干脆是 `undefined` —— 表现就是「点了复制没反应」
//! 或者「Ctrl+V 贴图报错」。后端这边用 clipboard-manager 插件（Wry 内部走 Win32），
//! 行为稳定，跨平台也现成。

use std::io::Cursor;

use tauri::{AppHandle, Runtime, State};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::error::{CmdResult, context, invalid};
use crate::state::AppState;

/// 往系统剪贴板写一段文本（复制编号 / 复制清单 / 复制解析结果都走它）。
#[tauri::command]
pub fn copy_text<R: Runtime>(app: AppHandle<R>, text: String) -> CmdResult<()> {
    app.clipboard()
        .write_text(text)
        .map_err(|e| context("写剪贴板失败", e))
}

/// 读系统剪贴板里的文本：「粘贴选型…」直接读剪贴板，不用先弹框让人再粘一遍。
#[tauri::command]
pub fn read_clipboard_text<R: Runtime>(app: AppHandle<R>) -> CmdResult<String> {
    app.clipboard()
        .read_text()
        .map_err(|e| context("剪贴板里没有可读的文本", e))
}

/// 把系统剪贴板里的位图挂到某编号的某槽位（旧版 Ctrl+V 的粘贴挂图）。
#[tauri::command]
pub fn attach_clipboard_image<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    code: String,
    slot: String,
) -> CmdResult<String> {
    let png = clipboard_png(&app)?;
    use base64::Engine;
    let data = base64::engine::general_purpose::STANDARD.encode(&png);
    crate::commands::image::attach_data(&state, &code, &slot, &data, None)
}

/// 把剪贴板里的位图贴进某个页面的 `media/` 目录，返回块里该存的相对路径。
///
/// 和「选图」走同一条落库规则（`media::import`：按内容指纹命名、扩展名跟文件头
/// 走），只是源文件来自剪贴板 —— 先落一个临时 PNG，导入后立刻删掉临时文件。
#[tauri::command]
pub fn paste_page_image<R: Runtime>(app: AppHandle<R>, page_name: String) -> CmdResult<String> {
    let png = clipboard_png(&app)?;

    // 临时文件名带上时间戳，避免同一秒连贴两张时抢同一个文件。
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f");
    let temp = std::env::temp_dir().join(format!("粘贴图片-{stamp}.png"));
    std::fs::write(&temp, &png).map_err(|e| context("剪贴板图片落临时文件失败", e))?;

    let stored = carre_core::media::import(&page_name, &temp);
    let _ = std::fs::remove_file(&temp);
    let stored = stored?;
    crate::log_info!("粘贴图片：{page_name} ← 剪贴板（{stored}）");
    Ok(stored)
}

/// 剪贴板位图 → PNG 字节（剪贴板里没有图就报一句人话）。
fn clipboard_png<R: Runtime>(app: &AppHandle<R>) -> CmdResult<Vec<u8>> {
    // 插件报的是英文原话（"The clipboard contents were not available ..."），
    // 对用户没意义，这里换成一句能照做的提示。
    let image = app
        .clipboard()
        .read_image()
        .map_err(|_| invalid("剪贴板里没有图片：先复制一张图，再按 Ctrl+V"))?;
    let (width, height) = (image.width(), image.height());
    if width == 0 || height == 0 {
        return Err(invalid("剪贴板里的图片是空的"));
    }
    let rgba = image.rgba().to_vec();
    let buffer = ::image::RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| invalid("剪贴板图片的像素数据和尺寸对不上"))?;
    let mut out = Cursor::new(Vec::new());
    buffer
        .write_to(&mut out, ::image::ImageFormat::Png)
        .map_err(|e| context("剪贴板图片转 PNG 失败", e))?;
    Ok(out.into_inner())
}
