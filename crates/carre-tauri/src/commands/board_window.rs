//! 线束相关的三个**独立窗口**：线束图 / 基本原理图 / 走向（结构编辑）。
//!
//! 为什么需要它们：图纸、原理图或走向常要放到副屏，或者一边对照数据一边看；
//! 全屏只是盖住主窗口（主窗口还在下面，切出去就没了），独立窗口可以并排摆。
//!
//! 上下文不走 URL 参数（`WebviewUrl::App` 收 PathBuf，`?x=y` 会被当成文件名），
//! 和 `image_window.rs` 同一套做法：存进 `AppState`，窗口里的前端用各自
//! `*_window_context` 命令取。**项目 id 必须一起带**：线束按项目分目录，
//! 新窗口是新的 JS 上下文，`api/harness.ts` 记的当前项目不会自动带过去。

use tauri::{AppHandle, Emitter, Manager, Runtime, State, WebviewUrl, WebviewWindowBuilder};

use crate::error::{context, invalid, CmdResult};
use crate::state::{AppState, BoardCtx, SchematicCtx, TreeCtx};

/// 窗口 label（前端 `main.ts` 按它分流到各自的根组件）。
const BOARD_WINDOW: &str = "board";
const SCHEMATIC_WINDOW: &str = "schematic";
const TREE_WINDOW: &str = "tree";

const BOARD_EVENT: &str = "carre:board-open";
const SCHEMATIC_EVENT: &str = "carre:schematic-open";
const TREE_EVENT: &str = "carre:tree-open";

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

/// 窗口标题：`线束图 · HX-0102 右风道`，没标题就只写前缀。
fn window_title(prefix: &str, title: &str) -> String {
    let title = title.trim();
    if title.is_empty() {
        prefix.to_string()
    } else {
        format!("{prefix} · {title}")
    }
}

fn clean(project: String, harness: String) -> CmdResult<(String, String)> {
    let project = project.trim().to_string();
    let harness = harness.trim().to_string();
    if project.is_empty() {
        return Err(invalid("还没有选中项目"));
    }
    if harness.is_empty() {
        return Err(invalid("没有可显示的线束"));
    }
    Ok((project, harness))
}

/// 已经开着就前置、改标题，并通过事件让窗口里的页面换上下文；返回 `true` = 复用了。
fn reuse_window<R: Runtime>(app: &AppHandle<R>, label: &str, title: &str) -> bool {
    if let Some(window) = app.get_webview_window(label) {
        #[cfg(not(target_os = "android"))]
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.set_title(title);
        true
    } else {
        false
    }
}

/// 新建独立窗口（同尺寸、同最小尺寸）。
fn build_window<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    title: &str,
    error_title: &str,
) -> CmdResult<()> {
    let (width, height) = window_size(app);
    let builder = WebviewWindowBuilder::new(app, label, same_url(app))
        .title(title)
        .inner_size(width, height)
        .min_inner_size(900.0, 620.0);
    #[cfg(not(target_os = "android"))]
    let builder = builder.center();
    builder
        .build()
        .map(|_| ())
        .map_err(|e| context(error_title, e))
}

// ---- 线束图独立窗口 ----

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
    let (project, harness) = clean(project, harness)?;
    let ctx = BoardCtx {
        project,
        harness,
        title: title.unwrap_or_default().trim().to_string(),
    };
    state.set_board_context(ctx.clone());
    let title = window_title("线束图", &ctx.title);
    if reuse_window(&app, BOARD_WINDOW, &title) {
        if let Some(window) = app.get_webview_window(BOARD_WINDOW) {
            let _ = window.emit(BOARD_EVENT, &ctx);
        }
        return Ok(false);
    }
    build_window(&app, BOARD_WINDOW, &title, "创建线束图窗口失败")?;
    crate::log_info!("打开线束图窗口：{}", ctx.harness);
    Ok(true)
}

// ---- 原理图独立窗口 ----

/// 窗口里的前端来问「这次看哪条线束、哪个原理图子视图」。
#[tauri::command]
pub fn schematic_window_context(state: State<'_, AppState>) -> SchematicCtx {
    state.schematic_context()
}

fn normalize_schematic_mode(mode: Option<String>) -> String {
    match mode.unwrap_or_default().trim() {
        "device" => "device".to_string(),
        "functional" => "functional".to_string(),
        "blocks" => "blocks".to_string(),
        "lanes" => "lanes".to_string(),
        "wire" => "wire".to_string(),
        _ => "sheet".to_string(),
    }
}

/// 打开原理图**独立窗口**（与线束图窗口同一套复用/广播规则）。
///
/// **必须是 `async`**：建窗要回主线程等自己，同步 command 会死锁。
#[tauri::command]
pub async fn open_schematic_window<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    project: String,
    harness: String,
    title: Option<String>,
    mode: Option<String>,
) -> CmdResult<bool> {
    let (project, harness) = clean(project, harness)?;
    let ctx = SchematicCtx {
        project,
        harness,
        title: title.unwrap_or_default().trim().to_string(),
        mode: normalize_schematic_mode(mode),
    };
    state.set_schematic_context(ctx.clone());
    let title = window_title("原理图", &ctx.title);
    if reuse_window(&app, SCHEMATIC_WINDOW, &title) {
        if let Some(window) = app.get_webview_window(SCHEMATIC_WINDOW) {
            let _ = window.emit(SCHEMATIC_EVENT, &ctx);
        }
        return Ok(false);
    }
    build_window(&app, SCHEMATIC_WINDOW, &title, "创建原理图窗口失败")?;
    crate::log_info!("打开原理图窗口：{} / {}", ctx.harness, ctx.mode);
    Ok(true)
}

// ---- 走向（结构编辑）独立窗口 ----

/// 窗口里的前端来问「这次看哪条线束」。
#[tauri::command]
pub fn tree_window_context(state: State<'_, AppState>) -> TreeCtx {
    state.tree_context()
}

/// 打开走向**独立窗口**（与线束图窗口同一套复用/广播规则）。
///
/// **必须是 `async`**：建窗要回主线程等自己，同步 command 会死锁。
#[tauri::command]
pub async fn open_tree_window<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    project: String,
    harness: String,
    title: Option<String>,
) -> CmdResult<bool> {
    let (project, harness) = clean(project, harness)?;
    let ctx = TreeCtx {
        project,
        harness,
        title: title.unwrap_or_default().trim().to_string(),
    };
    state.set_tree_context(ctx.clone());
    let title = window_title("走向", &ctx.title);
    if reuse_window(&app, TREE_WINDOW, &title) {
        if let Some(window) = app.get_webview_window(TREE_WINDOW) {
            let _ = window.emit(TREE_EVENT, &ctx);
        }
        return Ok(false);
    }
    build_window(&app, TREE_WINDOW, &title, "创建走向窗口失败")?;
    crate::log_info!("打开走向窗口：{}", ctx.harness);
    Ok(true)
}
