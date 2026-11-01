//! `CarreApp` 里「config」这一块（从 state.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 当前要落盘的 ui 段（窗口几何来自配置里已经记下的那一份）。
    pub(crate) fn ui_state(&self) -> UiState {
        UiState {
            input_pane_visible: self.input_pane_visible,
            window_topmost: self.topmost,
            floating_ball: self.cfg.ui.floating_ball,
            geometry: self.cfg.ui.geometry.clone(),
            active_tool: self.active.to_string(),
            floating_ball_position: self.cfg.ui.floating_ball_position,
            catalog_split: self.catalog_tool.split,
            pick_ratio: self.catalog_tool.pick_ratio,
            parser_input_width: self.parser.input_width,
            clipboard_watch: self.clipboard_watch,
            theme_dark: self.dark,
            // 未知键原样保留：`last_dir` 这类小状态塞在这里，
            // 不必为它改一次 core 的结构体
            extra: self.cfg.ui.extra.clone(),
        }
    }

    /// 上次导入 / 导出用过哪个目录（没有或已不存在就返回 `None`）。
    pub fn last_dir(&self) -> Option<std::path::PathBuf> {
        let path = self.cfg.ui.extra.get("last_dir")?.as_str()?;
        let dir = std::path::PathBuf::from(path);
        dir.is_dir().then_some(dir)
    }

    /// 记住这次用的目录，下次导入 / 导出直接落在这里。
    pub fn remember_dir(&mut self, file: &std::path::Path) {
        let Some(dir) = file.parent() else {
            return;
        };
        let text = dir.to_string_lossy().to_string();
        if text.is_empty() {
            return;
        }
        self.cfg
            .ui
            .extra
            .insert("last_dir".to_string(), serde_json::Value::String(text));
        self.persist_ui();
    }

    pub fn persist_ui(&mut self) {
        let ui = self.ui_state();
        let _ = self.cfg_mgr.save_ui(&ui);
        self.cfg.ui = ui;
    }

    /// 打开设置面板：先把当前配置存一份，再显示。
    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        if !self.show_settings {
            let _ = crate::settings_backup::backup(&carre_core::paths::config_dir());
        }
        self.show_settings = true;
        cx.notify();
    }

    /// 把配置恢复成「打开设置面板之前」的样子。
    pub fn restore_settings_backup(&mut self, cx: &mut Context<Self>) {
        let root = carre_core::paths::config_dir();
        match crate::settings_backup::restore(&root) {
            Ok(true) => {}
            Ok(false) => {
                self.set_status("没有可恢复的备份：本次还没打开过设置面板");
                cx.notify();
                return;
            }
            Err(err) => {
                crate::log_error!("恢复设置备份失败：{err}");
                self.set_status(format!("恢复失败：{err}"));
                cx.notify();
                return;
            }
        }
        let cfg = carre_core::storage::ConfigManager::default().load();
        self.apply_config(cfg);
        // 拆分出来的 ui.json 里也有这些值，顺手同步回去，
        // 否则下次启动读到的还是改坏的那份。
        self.persist_ui();
        crate::log_info!("已从 config.bak.json 恢复设置");
        self.set_status("已恢复到打开设置前的状态");
        cx.notify();
    }

    /// 把一份配置灌回内存里的界面状态（恢复备份时用）。
    pub(crate) fn apply_config(&mut self, cfg: carre_core::storage::AppConfig) {
        self.catalog_tool.split = cfg.ui.catalog_split;
        self.catalog_tool.pick_ratio = cfg.ui.pick_ratio;
        self.parser.input_width = cfg.ui.parser_input_width;
        self.input_pane_visible = cfg.ui.input_pane_visible;

        // 这两项要顺手作用到窗口 / 全局主题上，不能只改内存里的 bool
        if self.dark != cfg.ui.theme_dark {
            self.dark = cfg.ui.theme_dark;
            theme::set_dark(self.dark);
        }
        if self.topmost != cfg.ui.window_topmost {
            self.topmost = cfg.ui.window_topmost;
            crate::platform::set_topmost(self.topmost);
        }
        self.clipboard_watch = cfg.ui.clipboard_watch;

        self.parser.enable_dup_check = cfg.enable_dup_check;
        self.parser.auto_add_history = cfg.auto_add_history;
        self.parser.field_order = cfg.field_order();
        self.parser.checked = cfg.checked_fields();
        self.cfg = cfg;
    }

    /// 整库还原之后：把内存里**所有从磁盘读出来的**东西重读一遍。
    ///
    /// 少读一样就会出现最难看的那种状态：文件已经换回去了、界面还是旧的。
    /// 尤其是规格快照和图片位图缓存，它们各自攥着一份旧数据，不清就等于
    /// 「还原成功但看起来没变」。
    pub fn reload_after_restore(&mut self, cx: &mut Context<Self>) {
        let cfg = carre_core::storage::ConfigManager::default().load();
        self.apply_config(cfg);

        // 历史库与录入标记：这两个 json 都可能被换掉
        self.history = HistoryManager::default();
        self.history.load();
        self.marks = MarkManager::default();
        self.marks.load();

        // 对照表
        self.catalog = Catalog::load_default();

        // 规格快照
        self.reload_specs();

        // 目录工具：图片文件可能整批换过，位图缓存必须清；
        // 行也要重建（「有没有图」的勾选全靠它）
        self.catalog_tool.left.clear();
        self.catalog_tool.right.clear();
        self.catalog_tool.coverage_cache = None;
        let keyword = self.catalog_tool.search.text.clone();
        self.catalog_tool
            .refresh_rows(&self.catalog, &self.specs, &keyword);
        self.rebuild_row_items();

        // 工具页：侧栏列表重扫；当前页强制重读（草稿作废 —— 数据都换了）
        self.page_tool.pages = carre_core::page::list_pages();
        if let Some(name) = self.page_tool.current.as_ref().map(|p| p.name.clone()) {
            self.page_tool.current = None;
            self.page_tool.draft = None;
            self.page_tool.loaded = false;
            self.page_ensure_loaded(&name);
        }

        // 解析结果里的「历史已录入」跟着变
        self.sync_marks();
        self.refresh_mark_status();
        cx.notify();
    }

    pub fn save_full_config(&mut self) {
        let order = self.parser.field_order.clone();
        let checked = self.parser.checked.clone();
        let ui = self.ui_state();
        let _ = self.cfg_mgr.save(
            &order,
            &checked,
            self.cfg.enable_dup_check,
            self.cfg.auto_add_history,
            &ui,
        );
        self.cfg.ui = ui;
        self.cfg.enable_dup_check = self.parser.enable_dup_check;
        self.cfg.auto_add_history = self.parser.auto_add_history;
    }

    pub fn selected_fields(&self) -> Vec<String> {
        self.parser
            .field_order
            .iter()
            .filter(|f| self.parser.checked.get(*f).copied().unwrap_or(false))
            .cloned()
            .collect()
    }

    /// 切换窗口置顶：改 Win32 窗口样式 + 写配置 + 状态栏说一声。
    pub fn toggle_topmost(&mut self, cx: &mut Context<Self>) {
        self.topmost = !self.topmost;
        let ok = crate::platform::set_topmost(self.topmost);
        let text = match (self.topmost, ok) {
            (true, true) => "窗口已置顶".to_string(),
            (false, true) => "已取消窗口置顶".to_string(),
            _ => "这个平台不支持窗口置顶".to_string(),
        };
        self.persist_ui();
        self.set_status(text);
        cx.notify();
    }

    /// 重读规格数据（导入图片后调）。
    ///
    /// 规格是**只读快照**：早期实现用文件时间戳做「变了就重读」的缓存，这里
    /// 改成显式重载 —— 只有本程序会写规格（挂图），写完自己知道，没必要每次
    /// 访问都去 stat 一遍目录。
    pub fn reload_specs(&mut self) {
        self.specs = std::sync::Arc::new(SpecBook::load_default());
        // 规格变了，全库搜索的索引里那份文本就过期了
        self.finder.dirty = true;
    }
}
