//! 应用状态与窗口几何。
//!
//! 状态里放四类东西（迁移文档 §5.6）：
//!
//! - `ConfigManager`：配置（`load()` 每次读盘，`save*()` 每次写盘）；
//! - `HistoryManager` / `MarkManager`：要 `&mut` 才能改，套 Mutex；
//! - **目录与规格的只读快照**（`Arc<Catalog>` / `Arc<SpecBook>`）。
//!
//! 为什么要自己持有一份快照，而不是用 core 的 `get_catalog()` / `get_specs()`：
//! 那两个是 `OnceLock`，挂图 / 裁剪 / 摘图 / 改分组之后**不会重读**，界面就成了
//! 「文件已经变了、显示还是旧的」。旧 gpui 版也是这么干的（`reload_specs()`），
//! 这里保持一致：任何写盘动作做完就调 [`AppState::reload`]。

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

use carre_core::catalog::Catalog;
use carre_core::connector_library::ConnectorLibrary;
use carre_core::report::Record;
use carre_core::specs::SpecBook;
use carre_core::storage::{AppConfig, ConfigManager, HistoryManager, MarkManager, UiState};
use serde::Serialize;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Runtime, WebviewWindow, Window};

/// 最近一次解析的结果。
///
/// 为什么留在 Rust 侧：筛选、导出、复制都要按同一份结果算（迁移文档 §1 铁律 2
/// 「前端不复制业务逻辑」）。前端只拿序列化好的卡片去画。
#[derive(Default)]
pub struct ParseState {
    pub records: Vec<Record>,
    pub summary: String,
    pub total: usize,
    pub success: usize,
    pub fail: usize,
    pub dup: usize,
    pub new_count: usize,
    /// 这一批用的输出字段（CSV 表头就是它）。
    pub fields: Vec<String>,
}

/// 「已录入」标记的一步历史（Ctrl+Z 撤销用）。
struct MarksUndo {
    label: String,
    batch: BTreeSet<String>,
    marks: BTreeSet<String>,
}

/// 交给 `app.manage()` 的应用状态。
/// 看大图窗口要显示的那一组图（窗口建好后由前端 `image_window_context` 取）。
///
/// 和 `pdf_context` 一样不走 URL 参数：`WebviewUrl::App` 收的是 PathBuf，
/// 查询串会被当成文件名的一部分，新窗口就停在 `about:blank` 了。
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageCtx {
    /// 这一组图的绝对路径，左右切换按这个顺序。
    pub paths: Vec<String>,
    /// 打开时停在第几张（越界时后端会夹回范围内）。
    pub start: usize,
    /// 标题里那半句（条目名 / 型号 / 编号），空就只写「看大图」。
    pub title: String,
}

/// 线束图独立窗口要显示哪条线束（窗口建好后由前端 `board_window_context` 取）。
///
/// `project` 必须一起带过去：线束按项目分目录，独立窗口是新的 JS 上下文，
/// 主窗口里 `api/harness.ts` 记的当前项目传不过去，少了它会读不到线束。
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardCtx {
    pub project: String,
    pub harness: String,
    /// 窗口标题与页内展示用（编号 + 名称），空就只写「线束图」。
    pub title: String,
}

/// 走向（结构编辑）独立窗口的上下文：和线束图窗口一样只要项目 + 线束 + 标题。
pub type TreeCtx = BoardCtx;

/// 原理图独立窗口的上下文：多带一个当前子视图（A3 图纸 / 模块 / 泳道 / 接线图）。
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchematicCtx {
    pub project: String,
    pub harness: String,
    pub title: String,
    /// `sheet` / `blocks` / `lanes` / `wire`，空按 `sheet`。
    pub mode: String,
}

pub struct AppState {
    /// 配置管理器（`load()` 每次读盘，`save*()` 每次写盘）。
    pub config: ConfigManager,
    /// 解析历史（`HistoryManager` 要 `&mut` 才能改，所以套一层 Mutex）。
    pub history: Mutex<HistoryManager>,
    /// 录入标记（同上）。
    pub marks: Mutex<MarkManager>,
    /// 最近一次解析结果。
    pub parser: Mutex<ParseState>,
    /// 本批已录入的编号（内存态，跟旧版一致：关掉程序就不再算「本批」）。
    batch_marks: Mutex<BTreeSet<String>>,
    /// 标记 / 撤销的栈（最多 20 步）。
    undo: Mutex<Vec<MarksUndo>>,
    /// 目录快照（写盘后 [`Self::reload`] 换掉）。
    catalog: RwLock<Arc<Catalog>>,
    /// 规格快照（同上）。
    specs: RwLock<Arc<SpecBook>>,
    /// 接插件库快照（同上）。
    ///
    /// 这里持有一份快照而不是每次调 `ConnectorLibrary::load_default()`：选型器是**边打字边查**
    /// （搜件号、列候选），每次读盘+解析几百条 JSON 在输入框里就是肉眼可见的顿。
    connector_library: RwLock<Arc<ConnectorLibrary>>,
    /// PDF 取图窗口要用的「编号 + 槽位」。
    ///
    /// 为什么不走 URL 参数：`WebviewUrl::App` 收的是 **PathBuf**，`?window=pdf` 这种
    /// 查询串会被当成文件名的一部分（实测新窗口停在 `about:blank`）。改成窗口建好
    /// 之后由前端用 `pdf_window_context` 命令来取，顺手也就没有转义问题了。
    pdf_context: Mutex<(String, String)>,
    /// 看大图窗口要显示的那组图（同上，由窗口里的前端来取）。
    image_context: Mutex<ImageCtx>,
    /// 线束图独立窗口要看哪条线束（同上，由窗口里的前端来取）。
    board_context: Mutex<BoardCtx>,
    /// 原理图独立窗口看哪条线束、哪个子视图。
    schematic_context: Mutex<SchematicCtx>,
    /// 走向独立窗口看哪条线束。
    tree_context: Mutex<TreeCtx>,
    /// 局域网双端同步的共享端句柄（开启共享时持有快照 + 监听线程）。
    pub sync_host: Mutex<Option<carre_core::sync::Host>>,
    /// 应用内 MCP HTTP 服务句柄（Android / Windows 局域网调用；关闭 / 退出时释放）。
    pub mcp_host: Mutex<Option<carre_mcp::http::Host>>,
}

impl AppState {
    pub fn new() -> Self {
        let mut history = HistoryManager::new(carre_core::paths::history_file());
        history.load();
        let mut marks = MarkManager::new(carre_core::paths::mark_file());
        marks.load();
        Self {
            config: ConfigManager::default(),
            history: Mutex::new(history),
            marks: Mutex::new(marks),
            parser: Mutex::new(ParseState::default()),
            batch_marks: Mutex::new(BTreeSet::new()),
            undo: Mutex::new(Vec::new()),
            catalog: RwLock::new(Arc::new(Catalog::load_default())),
            specs: RwLock::new(Arc::new(SpecBook::load_default())),
            connector_library: RwLock::new(Arc::new(ConnectorLibrary::load_default())),
            pdf_context: Mutex::new((String::new(), carre_core::specs::IMAGE_SLOTS[0].to_string())),
            image_context: Mutex::new(ImageCtx::default()),
            board_context: Mutex::new(BoardCtx::default()),
            schematic_context: Mutex::new(SchematicCtx::default()),
            tree_context: Mutex::new(TreeCtx::default()),
            sync_host: Mutex::new(None),
            mcp_host: Mutex::new(None),
        }
    }

    // ---- PDF 取图窗口的上下文 ----

    pub fn set_pdf_context(&self, code: &str, slot: Option<&str>) {
        let slot = slot
            .map(|s| s.to_string())
            .unwrap_or_else(|| carre_core::specs::IMAGE_SLOTS[0].to_string());
        *self.pdf_context.lock().unwrap_or_else(|e| e.into_inner()) = (code.to_string(), slot);
    }

    pub fn set_image_context(&self, ctx: ImageCtx) {
        *self.image_context.lock().unwrap_or_else(|e| e.into_inner()) = ctx;
    }

    pub fn image_context(&self) -> ImageCtx {
        self.image_context
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn set_board_context(&self, ctx: BoardCtx) {
        *self.board_context.lock().unwrap_or_else(|e| e.into_inner()) = ctx;
    }

    pub fn board_context(&self) -> BoardCtx {
        self.board_context
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn set_schematic_context(&self, ctx: SchematicCtx) {
        *self
            .schematic_context
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = ctx;
    }

    pub fn schematic_context(&self) -> SchematicCtx {
        self.schematic_context
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn set_tree_context(&self, ctx: TreeCtx) {
        *self.tree_context.lock().unwrap_or_else(|e| e.into_inner()) = ctx;
    }

    pub fn tree_context(&self) -> TreeCtx {
        self.tree_context
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn pdf_context(&self) -> (String, String) {
        self.pdf_context
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    // ---- 录入标记（本批 + 持久化 + 撤销） ----

    pub fn batch_marks(&self) -> BTreeSet<String> {
        self.batch_marks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// 标记 / 取消标记一批编号，并落盘。返回 MarkManager 的错误（存盘失败不该中断操作）。
    pub fn apply_marks(&self, codes: &[String], marked: bool, label: &str) -> Result<(), String> {
        if codes.is_empty() {
            return Ok(());
        }
        {
            let mut undo = self.undo.lock().unwrap_or_else(|e| e.into_inner());
            undo.push(MarksUndo {
                label: label.to_string(),
                batch: self.batch_marks(),
                marks: self.marks().marks.clone(),
            });
            if undo.len() > 20 {
                undo.remove(0);
            }
        }
        {
            let mut batch = self.batch_marks.lock().unwrap_or_else(|e| e.into_inner());
            for code in codes {
                if marked {
                    batch.insert(code.clone());
                } else {
                    batch.remove(code);
                }
            }
        }
        let saved = self.marks().mark_many(codes, marked);
        self.sync_marks();
        saved
    }

    /// 撤销上一步标记操作；返回被撤销那一步的名字。
    pub fn undo_marks(&self) -> Option<String> {
        let step = self.undo.lock().ok()?.pop()?;
        *self.batch_marks.lock().unwrap_or_else(|e| e.into_inner()) = step.batch;
        let _ = self.marks().replace_all(&step.marks);
        self.sync_marks();
        Some(step.label)
    }

    /// 清空全部标记（本批 + 持久化）。
    pub fn clear_marks(&self) -> Result<(), String> {
        {
            let mut undo = self.undo.lock().unwrap_or_else(|e| e.into_inner());
            undo.push(MarksUndo {
                label: "清除全部录入标记".to_string(),
                batch: self.batch_marks(),
                marks: self.marks().marks.clone(),
            });
            if undo.len() > 20 {
                undo.remove(0);
            }
        }
        self.batch_marks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        let saved = self.marks().clear();
        self.sync_marks();
        saved
    }

    /// 把「本批 / 历史」两份标记集合同步回最近这批记录。
    ///
    /// `ParseState.records` 是**解析那一刻**的快照：`batch_marked` / `history_marked`
    /// 是那时抄过来的。标记是解析之后才点的，只改了 `batch_marks` 与 `marks` 两份
    /// 集合 —— 不同步的话，切页（视图卸载）再回来 `parser_batch()` 从这批记录复原
    /// 界面，标记就全变回「未录入」；导出、筛选读的也是旧值。
    ///
    /// 改标记的三个入口（标记 / 撤销 / 清除）末尾都调这里，别在别处再算一遍。
    fn sync_marks(&self) {
        let batch = self.batch_marks();
        let marks = self.marks().marks.clone();
        let mut parser = self.parser.lock().unwrap_or_else(|e| e.into_inner());
        for record in &mut parser.records {
            record.batch_marked = batch.contains(&record.code);
            record.history_marked =
                record.kind != carre_core::report::Kind::Error && marks.contains(&record.code);
        }
    }

    /// 读一份最新配置（不缓存：设置面板随时可能被另一个窗口改掉）。
    pub fn cfg(&self) -> AppConfig {
        self.config.load()
    }

    pub fn history(&self) -> MutexGuard<'_, HistoryManager> {
        self.history.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn marks(&self) -> MutexGuard<'_, MarkManager> {
        self.marks.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn catalog(&self) -> Arc<Catalog> {
        self.catalog
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn specs(&self) -> Arc<SpecBook> {
        self.specs.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn connector_library(&self) -> Arc<ConnectorLibrary> {
        self.connector_library
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// 重读目录与规格（任何写盘动作之后都要调）。
    pub fn reload(&self) {
        self.reload_catalog();
        self.reload_specs();
    }

    pub fn reload_catalog(&self) {
        let mut slot = self.catalog.write().unwrap_or_else(|e| e.into_inner());
        *slot = Arc::new(Catalog::load_default());
    }

    pub fn reload_specs(&self) {
        let mut slot = self.specs.write().unwrap_or_else(|e| e.into_inner());
        *slot = Arc::new(SpecBook::load_default());
    }

    pub fn reload_connector_library(&self) {
        let mut slot = self.connector_library.write().unwrap_or_else(|e| e.into_inner());
        *slot = Arc::new(ConnectorLibrary::load_default());
    }

    /// 清空数据后：重读三份磁盘快照，并把内存里的本批解析结果 / 本批标记 /
    /// 撤销栈一并丢掉。配置里的历史库与录入标记不归「清空数据」管，保持原样。
    pub fn reset_after_clear(&self) {
        self.reload();
        self.reload_connector_library();
        *self.parser.lock().unwrap_or_else(|e| e.into_inner()) = ParseState::default();
        self.batch_marks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.undo.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// 只改 ui 段并落盘（`ConfigManager::save_ui` 会把其它键原样保留）。
    pub fn save_ui(&self, ui: &UiState) -> Result<(), String> {
        self.config.save_ui(ui)
    }

    /// 读 ui 段 → 改 → 写回。
    pub fn update_ui<F: FnOnce(&mut UiState)>(&self, edit: F) -> Result<UiState, String> {
        let mut ui = self.cfg().ui;
        edit(&mut ui);
        self.save_ui(&ui)?;
        Ok(ui)
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

/// 解析 `config.json` 里的 `ui.geometry`（格式 `宽x高+左+上`）。
///
/// 格式与旧 gpui 版完全一致（数据目录兼容 §4 也包括这段字符串）：`+`/`-` 既是
/// 分隔符也是符号位，跟 Windows 的 `%dx%d+%d+%d` 约定一致。
///
/// 与旧实现唯一的不同：旧版把 `-20` 读成 `+20`（先吃掉符号再判负，符号永远
/// 吃不到），副屏在左边时窗口会跳到右边去。这里按约定把 `-` 认成负号。
pub fn parse_geometry(text: &str) -> Option<(f32, f32, f32, f32)> {
    let text = text.trim();
    let xpos = text.find('x')?;
    let width: f32 = text[..xpos].parse().ok()?;
    let rest = &text[xpos + 1..];
    let hlen = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if hlen == 0 {
        return None;
    }
    let height: f32 = rest[..hlen].parse().ok()?;
    let mut rest = &rest[hlen..];
    let mut nums = [0f32; 2];
    for slot in nums.iter_mut() {
        let bytes = rest.as_bytes();
        if bytes.is_empty() || (bytes[0] != b'+' && bytes[0] != b'-') {
            return None;
        }
        let negative = bytes[0] == b'-';
        rest = &rest[1..];
        let n = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
        if n == 0 {
            return None;
        }
        let value: f32 = rest[..n].parse().ok()?;
        rest = &rest[n..];
        *slot = if negative { -value } else { value };
    }
    Some((width, height, nums[0], nums[1]))
}

/// 把窗口位置/大小拼成 `ui.geometry` 的字符串（`宽x高+左+上`，逻辑像素）。
pub fn geometry_string(width: f32, height: f32, x: f32, y: f32) -> String {
    format!(
        "{}x{}{}{}{}{}",
        width.round() as i64,
        height.round() as i64,
        if x < 0.0 { '-' } else { '+' },
        x.abs().round() as i64,
        if y < 0.0 { '-' } else { '+' },
        y.abs().round() as i64
    )
}

/// 把窗口摆到**鼠标所在那块显示器**的正中间。
///
/// 返回 `false` 表示没能定位（拿不到鼠标坐标、或者鼠标点不在任何一块显示器上，
/// 比如远程桌面刚连上、锁屏切换的瞬间）—— 调用方据此退回「记住上次位置」。
///
/// 尺寸不在这里改：调用方已经按上次的宽高 `set_size` 过了，这里只读回来用，
/// 免得「跟随鼠标」顺手把用户调好的窗口大小也冲掉。
fn center_on_cursor<R: Runtime>(
    app: &AppHandle<R>,
    window: &WebviewWindow<R>,
    size: Option<(f32, f32)>,
) -> bool {
    let Ok(cursor) = app.cursor_position() else {
        return false;
    };
    // 参数是物理像素（和 `cursor_position` 的坐标系一致）
    let Ok(Some(monitor)) = window.monitor_from_point(cursor.x, cursor.y) else {
        return false;
    };
    let scale = monitor.scale_factor();
    let screen = monitor.size().to_logical::<f32>(scale);
    let origin = monitor.position().to_logical::<f32>(scale);
    // 优先用配置里的宽高：`set_size` 刚调用过，此刻回读 `inner_size` 未必已经是新值
    let (width, height) = match size {
        Some((w, h)) => (w, h),
        None => {
            let Ok(inner) = window.inner_size() else {
                return false;
            };
            let logical = inner.to_logical::<f32>(scale);
            (logical.width, logical.height)
        }
    };
    let x = origin.x + (screen.width - width) / 2.0;
    let y = origin.y + (screen.height - height) / 2.0;
    window
        .set_position(LogicalPosition::new(x as f64, y as f64))
        .is_ok()
}

/// 启动时把上次的窗口大小/位置/置顶读回来。
pub fn restore_window<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    // 标题以 core 的 APP_TITLE 为准（tauri.conf.json 里那份只是为了打包时有个名字）
    let _ = window.set_title(carre_core::constants::APP_TITLE);
    let cfg = ConfigManager::default().load();
    let geometry = parse_geometry(&cfg.ui.geometry);
    if let Some((w, h, _, _)) = geometry {
        // 尺寸总是沿用上次的；位置看下面的开关。
        let _ = window.set_size(LogicalSize::new(w as f64, h as f64));
    }
    // 跟随鼠标：人在哪块屏工作，窗口就开在哪块屏中间。
    // 拿不到鼠标位置（远程桌面、锁屏切换的瞬间）时才退回「记住上次位置」。
    let size = geometry.map(|(w, h, _, _)| (w, h));
    let followed = cfg.ui.follow_cursor && center_on_cursor(app, &window, size);
    if !followed {
        if let Some((w, h, x, y)) = geometry {
            let on_screen = match window.current_monitor() {
                Ok(Some(monitor)) => {
                    let scale = monitor.scale_factor();
                    let size = monitor.size().to_logical::<f32>(scale);
                    let at = monitor.position().to_logical::<f32>(scale);
                    // 窗口只要还与这块显示器有交集，就不算「丢到屏幕外」
                    x + w > at.x && y + h > at.y && x < at.x + size.width && y < at.y + size.height
                }
                _ => true,
            };
            if on_screen {
                let _ = window.set_position(LogicalPosition::new(x as f64, y as f64));
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    let _ = window.set_always_on_top(cfg.ui.window_topmost);
    Ok(())
}

/// 关窗前把窗口几何写回 `ui.geometry`（重启后保持）。
///
/// **最大化时不写**：最大化窗口的矩形是整块屏幕（`-8-8` 这种），存下去下次启动
/// 就会开成一个「铺满屏幕但不是最大化」的窗口 —— 想最大化就点最大化，别把
/// 「上次的普通尺寸」冲掉。
pub fn remember_geometry<R: Runtime>(window: &Window<R>) {
    if !should_save_geometry(window.is_maximized().unwrap_or(false)) {
        return;
    }
    let scale = window.scale_factor().unwrap_or(1.0);
    let Ok(size) = window.inner_size() else {
        return;
    };
    let Ok(pos) = window.outer_position() else {
        return;
    };
    let logical = size.to_logical::<f32>(scale);
    let at = pos.to_logical::<f32>(scale);
    let geometry = geometry_string(logical.width, logical.height, at.x, at.y);
    let manager = ConfigManager::default();
    let mut ui = manager.load().ui;
    if ui.geometry == geometry {
        return;
    }
    ui.geometry = geometry;
    if let Err(err) = manager.save_ui(&ui) {
        crate::log_warn!("保存窗口几何失败：{err}");
    }
}

/// 最大化时要不要把这个矩形存成「上次的窗口位置」。
///
/// 不存：最大化窗口的矩形是整块屏幕（`-8-8` 这种），存下去下次启动会开成
/// 「铺满屏幕但不是最大化」的窗口，把用户原本的普通尺寸冲掉。
pub fn should_save_geometry(maximized: bool) -> bool {
    !maximized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maximized_window_does_not_overwrite_geometry() {
        assert!(!should_save_geometry(true));
        assert!(should_save_geometry(false));
    }

    #[test]
    fn parse_geometry_reads_the_old_format() {
        assert_eq!(
            parse_geometry("1250x780+100+80"),
            Some((1250.0, 780.0, 100.0, 80.0))
        );
        assert_eq!(
            parse_geometry("860x520-20-30"),
            Some((860.0, 520.0, -20.0, -30.0))
        );
        assert_eq!(parse_geometry(""), None);
        assert_eq!(parse_geometry("abc"), None);
        assert_eq!(parse_geometry("1250x780"), None);
    }

    #[test]
    fn geometry_string_round_trips() {
        let text = geometry_string(1250.0, 780.0, 100.0, 80.0);
        assert_eq!(text, "1250x780+100+80");
        assert_eq!(parse_geometry(&text), Some((1250.0, 780.0, 100.0, 80.0)));

        let negative = geometry_string(860.4, 520.6, -12.0, -3.0);
        assert_eq!(negative, "860x521-12-3");
        assert_eq!(parse_geometry(&negative), Some((860.0, 521.0, -12.0, -3.0)));
    }

    #[test]
    fn state_starts_with_snapshots_loaded() {
        let state = crate::test_support::state();
        // 真实数据目录里一定有对照表；重载之后还是同一份（不是空壳）
        assert!(state.catalog().len() > 0);
        let before = state.specs().len();
        state.reload();
        assert_eq!(state.specs().len(), before);
    }
}
