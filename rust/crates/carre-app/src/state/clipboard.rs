//! `CarreApp` 里「clipboard」这一块（从 state.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    // ------------------------------------------------------------------
    // 剪贴板查编号（对应悬浮球的查询动作）
    // ------------------------------------------------------------------
    pub fn query_clipboard(&mut self, cx: &mut Context<Self>) {
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        let text = text.trim().to_string();
        if text.is_empty() {
            self.set_status("剪贴板里没有文字（先复制一个标准件编号）");
            cx.notify();
            return;
        }
        let candidates = code_candidates(&text);
        if candidates.is_empty() {
            self.set_status(format!("剪贴板里没认出标准件编号：{}", truncate(&text, 40)));
            cx.notify();
            return;
        }
        for code in &candidates {
            if self
                .catalog_tool
                .resolve_code(&self.catalog, code)
                .is_some()
            {
                self.switch_tool(TOOL_CATALOG, cx);
                self.catalog_show(code, cx);
                self.set_status(format!("剪贴板查询：{}（已选中，右边是它的图）", code));
                cx.notify();
                return;
            }
        }
        self.set_status(format!("对照表里没有「{}」这一条", candidates[0]));
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 剪贴板监听（「复制即查」）
    // ------------------------------------------------------------------
    /// 开关监听。开着时后台每 700ms 看一眼剪贴板：出现新的、且像编号的文字就查。
    ///
    /// 700ms 是权衡：比人一次复制操作的间隔大（不会同一条查好几次），
    /// 又不至于让人等。剪贴板是纯文本读取，开销可以忽略。
    pub fn toggle_clipboard_watch(&mut self, cx: &mut Context<Self>) {
        self.clipboard_watch = !self.clipboard_watch;
        if self.clipboard_watch {
            self.clip_last.clear();
            self.start_clipboard_watch(cx);
            self.set_status("剪贴板监听已开：复制一个编号就自动查（Ctrl+T 旁的开关也能关）");
        } else {
            self.set_status("剪贴板监听已关");
        }
        self.persist_ui();
        cx.notify();
    }

    pub fn start_clipboard_watch(&mut self, cx: &mut Context<Self>) {
        if self.clip_watch_running {
            return;
        }
        self.clip_watch_running = true;
        let Some(window) = crate::tick::window(cx) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(700))
                    .await;
                // 借不到（模态框在泵消息）就跳过这一拍，别 break
                match crate::tick::run(window, &this, cx, |app, cx| app.clipboard_tick(cx)) {
                    crate::tick::Tick::Done(true) | crate::tick::Tick::Busy => {}
                    crate::tick::Tick::Done(false) | crate::tick::Tick::Gone => break,
                }
            }
            let _ = crate::tick::run(window, &this, cx, |app, _cx| {
                app.clip_watch_running = false;
            });
        })
        .detach();
    }

    /// 一次轮询。返回**是否继续监听**（开关关掉就停）。
    pub(crate) fn clipboard_tick(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.clipboard_watch {
            return false;
        }
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default()
            .trim()
            .to_string();
        if text.is_empty() || text == self.clip_last {
            return true;
        }
        self.clip_last = text.clone();
        // 只有「看着像编号」才动：不然复制一句中文也会把界面翻一遍
        if !code_candidates(&text).is_empty() {
            self.query_clipboard(cx);
        }
        true
    }
}
