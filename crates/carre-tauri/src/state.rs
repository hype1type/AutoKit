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

use std::sync::{Arc, Mutex, MutexGuard, RwLock};

use carre_core::catalog::Catalog;
use carre_core::specs::SpecBook;
use carre_core::storage::{AppConfig, ConfigManager, HistoryManager, MarkManager, UiState};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Runtime, Window};

/// 交给 `app.manage()` 的应用状态。
pub struct AppState {
    /// 配置管理器（`load()` 每次读盘，`save*()` 每次写盘）。
    pub config: ConfigManager,
    /// 解析历史（`HistoryManager` 要 `&mut` 才能改，所以套一层 Mutex）。
    pub history: Mutex<HistoryManager>,
    /// 录入标记（同上）。
    pub marks: Mutex<MarkManager>,
    /// 目录快照（写盘后 [`Self::reload`] 换掉）。
    catalog: RwLock<Arc<Catalog>>,
    /// 规格快照（同上）。
    specs: RwLock<Arc<SpecBook>>,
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
            catalog: RwLock::new(Arc::new(Catalog::load_default())),
            specs: RwLock::new(Arc::new(SpecBook::load_default())),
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

/// 启动时把上次的窗口大小/位置/置顶读回来。
pub fn restore_window<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    // 标题以 core 的 APP_TITLE 为准（tauri.conf.json 里那份只是为了打包时有个名字）
    let _ = window.set_title(carre_core::constants::APP_TITLE);
    let cfg = ConfigManager::default().load();
    if let Some((w, h, x, y)) = parse_geometry(&cfg.ui.geometry) {
        // 只放大小、不强制放位置：显示器换了的时候硬放位置会把窗口丢到屏幕外。
        let _ = window.set_size(LogicalSize::new(w as f64, h as f64));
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
    let _ = window.set_always_on_top(cfg.ui.window_topmost);
    Ok(())
}

/// 关窗前把窗口几何写回 `ui.geometry`（重启后保持）。
pub fn remember_geometry<R: Runtime>(window: &Window<R>) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_geometry_reads_the_old_format() {
        assert_eq!(parse_geometry("1250x780+100+80"), Some((1250.0, 780.0, 100.0, 80.0)));
        assert_eq!(parse_geometry("860x520-20-30"), Some((860.0, 520.0, -20.0, -30.0)));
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
        let state = AppState::new();
        // 真实数据目录里一定有对照表；重载之后还是同一份（不是空壳）
        assert!(state.catalog().len() > 0);
        let before = state.specs().len();
        state.reload();
        assert_eq!(state.specs().len(), before);
    }
}
