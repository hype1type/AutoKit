//! 线束图的**独立窗口**（和 PDF 取图 / 看大图一个路数：单独一个系统窗口）。
//!
//! 为什么需要它：图纸常要放到副屏或一边对照数据一边看，全屏只是盖住主窗口
//! （主窗口还在下面，切出去就没了）；独立窗口可以并排摆，主窗口继续孔位 / 导线表。
//!
//! 上下文不走 URL 参数（`WebviewUrl::App` 收 PathBuf，`?x=y` 会被当成文件名），
//! 和 `image_window.rs` 同一套做法：存进 `AppState`，窗口里的前端用
//! `board_window_context` 取。**项目 id 必须一起带**：线束按项目分目录，
//! 新窗口是新的 JS 上下文，`api/harness.ts` 记的当前项目不会自动带过去。

use tauri::{AppHandle, Emitter, Manager, Runtime, State, WebviewUrl, WebviewWindowBuilder};

use crate::error::{CmdResult, context, invalid};
use crate::state::{AppState, BoardCtx};

/// 窗口 label（前端 `main.ts` 按它分流到 [`crate`] 的线束图窗口）。
const BOARD_WINDOW: &str = "board";

/// 同一份产物、同一个 origin（`tauri.localhost`）。
fn same_url<R: Runtime>(app: &AppHandle<R>) -> WebviewUrl {
    app.get_webview_window("main")
        .and_then(|window| window.url().ok())
        .map(WebviewUrl::External)
        .unwrap_or_default()
}

/// 新窗口尺寸：主显示器 84% × 92%（图纸比看大图更宽，横向留足）。
fn window_size<R: Runtime>(app: &AppHandle<R>) -> (f64, f64) {
    let fallback = (1240.0, 900.0);
    app.primary_monitor()
        .ok()
        .flatten()
        .map(|monitor| {
            let logical = monitor.size().to_logical::<f64>(monitor.scale_factor());
            (
                (logical.width * 0.84).max(900.0),
                (logical.height * 0.92).max(620.0),
            )
        })
        .unwrap_or(fallback)
}

/// 窗口标题：`线束图 · HX-0102 右风道`，没标题就只写「线束图」。
fn window_title(ctx: &BoardCtx) -> String {
    let title = ctx.title.trim();
    if title.is_empty() {
        "线束图".to_string()
    } else {
        format!("线束图 · {title}")
    }
}

/// 窗口里的前端来问「这次看哪条线束」。
#[tauri::command]
pub fn board_window_context(state: State<'_, AppState>) -> BoardCtx {
    state.board_context()
}

/// 打开线束图**独立窗口**。
///
/// 窗口已经开着时不再开第二个：把它叫到前面，并把上下文换成本次这条线束
/// （通过 `carre:board-open` 广播，窗口里的页面监听着）。
///
/// 返回 `true` = 这次新建了窗口，`false` = 复用了已经开着的那个。
///
/// **必须是 `async`**：`WebviewWindowBuilder::build()` 要把建窗任务投递到主线程再等
/// 它回来，同步 command 跑在主线程上会在同一个线程上等自己（死锁）。
#[tauri::command]
pub async fn open_board_window<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    project: String,
    harness: String,
    title: Option<String>,
) -> CmdResult<bool> {
    let project = project.trim().to_string();
    let harness = harness.trim().to_string();
    if project.is_empty() {
        return Err(invalid("还没有选中项目"));
    }
    if harness.is_empty() {
        return Err(invalid("没有可显示的线束"));
    }
    let ctx = BoardCtx {
        project,
        harness,
        title: title.unwrap_or_default().trim().to_string(),
    };
    state.set_board_context(ctx.clone());

    if let Some(window) = app.get_webview_window(BOARD_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.set_title(&window_title(&ctx));
        let _ = window.emit("carre:board-open", &ctx);
        return Ok(false);
    }

    let (width, height) = window_size(&app);
    WebviewWindowBuilder::new(&app, BOARD_WINDOW, same_url(&app))
        .title(window_title(&ctx))
        .inner_size(width, height)
        .min_inner_size(900.0, 620.0)
        .center()
        .build()
        .map_err(|e| context("创建线束图窗口失败", e))?;
    crate::log_info!("打开线束图窗口：{}", ctx.harness);
    Ok(true)
}