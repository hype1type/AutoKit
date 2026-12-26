//! 看大图的**独立窗口**（和 PDF 取图一个路数：单独一个系统窗口，不盖主窗口）。
//!
//! 为什么不做成盖在主窗口上的一层：
//!  * 看大图是为了「对位、量尺寸」，常常要把主窗口里的数据当参照一起看，
//!    盖住了就什么也看不见；
//!  * 用户能把它拖到副屏去，主窗口继续翻条目；
//!  * 和 PDF 取图窗口的行为一致 —— 同一个软件里两个「看图」的动作长得不一样会让人迷惑。
//!
//! 上下文不走 URL 参数（`WebviewUrl::App` 收 PathBuf，`?x=y` 会被当成文件名，
//! 新窗口就停在 `about:blank`），和 `pdf.rs` 同一套做法：存进 `AppState`，
//! 窗口建好之后前端用 `image_window_context` 来取。

use tauri::{AppHandle, Emitter, Manager, Runtime, State, WebviewUrl, WebviewWindowBuilder};

use crate::error::{context, invalid, CmdResult};
use crate::state::{AppState, ImageCtx};

/// 窗口 label（前端 `main.ts` 按它分流到 [`crate`] 的看图页面）。
const IMAGE_WINDOW: &str = "image";

/// 同一份产物、同一个 origin（`tauri.localhost`）。自己拼 `index.html` 有过先例：
/// 资源协议只认根路径，拼出来的地址加载不出来。
fn same_url<R: Runtime>(app: &AppHandle<R>) -> WebviewUrl {
    app.get_webview_window("main")
        .and_then(|window| window.url().ok())
        .map(WebviewUrl::External)
        .unwrap_or_default()
}

/// 新窗口尺寸：主显示器 78% × 92%（比 PDF 取图略大 —— 这里只看图，没有侧栏）。
fn window_size<R: Runtime>(app: &AppHandle<R>) -> (f64, f64) {
    let fallback = (1180.0, 940.0);
    app.primary_monitor()
        .ok()
        .flatten()
        .map(|monitor| {
            let logical = monitor.size().to_logical::<f64>(monitor.scale_factor());
            (
                (logical.width * 0.78).max(820.0),
                (logical.height * 0.92).max(620.0),
            )
        })
        .unwrap_or(fallback)
}

/// 窗口标题：`看大图 · Q110 / 产品图 · 3 张` 这种，够认出是哪一条就行。
fn window_title(ctx: &ImageCtx) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !ctx.title.is_empty() {
        parts.push(ctx.title.clone());
    }
    if ctx.paths.len() > 1 {
        parts.push(format!("{} 张", ctx.paths.len()));
    }
    if parts.is_empty() {
        "看大图".to_string()
    } else {
        format!("看大图 · {}", parts.join(" / "))
    }
}

/// 窗口里的前端来问「这次要看哪几张」。
#[tauri::command]
pub fn image_window_context(state: State<'_, AppState>) -> ImageCtx {
    state.image_context()
}

/// 打开看大图**独立窗口**。
///
/// 窗口已经开着时不再开第二个：把它叫到前面，并把内容换成本次这组图
/// （通过 `carre:image-open` 广播，窗口里的看图页面监听着）。
///
/// 返回 `true` = 这次新建了窗口，`false` = 复用了已经开着的那个。
///
/// **必须是 `async`**：`WebviewWindowBuilder::build()` 要把建窗任务投递到主线程再等
/// 它回来，同步 command 就跑在主线程上 —— 在同一个线程上等自己会死锁（`pdf.rs`
/// 里踩过：窗口出来了但停在 `about:blank`，前端 invoke 永不返回）。
#[tauri::command]
pub async fn open_image_window<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    paths: Vec<String>,
    start: Option<usize>,
    title: Option<String>,
) -> CmdResult<bool> {
    let paths: Vec<String> = paths
        .into_iter()
        .map(|path| path.trim().to_string())
        .filter(|path| !path.is_empty())
        .collect();
    if paths.is_empty() {
        return Err(invalid("没有可看的图"));
    }
    let ctx = ImageCtx {
        start: start.unwrap_or(0).min(paths.len() - 1),
        paths,
        title: title.unwrap_or_default().trim().to_string(),
    };
    state.set_image_context(ctx.clone());

    if let Some(window) = app.get_webview_window(IMAGE_WINDOW) {
        // Android 是单窗口，桌面窗口控制方法在移动端不存在；平台闸门也会拦下此命令。
        #[cfg(not(target_os = "android"))]
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.set_title(&window_title(&ctx));
        let _ = window.emit("carre:image-open", &ctx);
        return Ok(false);
    }

    let (width, height) = window_size(&app);
    let builder = WebviewWindowBuilder::new(&app, IMAGE_WINDOW, same_url(&app))
        .title(window_title(&ctx))
        .inner_size(width, height)
        .min_inner_size(820.0, 620.0);
    #[cfg(not(target_os = "android"))]
    let builder = builder.center();
    builder
        .build()
        .map_err(|e| context("创建看大图窗口失败", e))?;
    crate::log_info!("打开看大图窗口：{} 张", ctx.paths.len());
    Ok(true)
}
