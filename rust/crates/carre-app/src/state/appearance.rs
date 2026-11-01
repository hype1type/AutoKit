//! `CarreApp` 里「appearance」这一块（从 state.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 切换深色主题（写进 config.json，下次启动照旧）。
    pub fn toggle_dark(&mut self, cx: &mut Context<Self>) {
        // 手动切主题＝不再跟随系统（否则下一次轮询又把它改回去）
        if self.follow_system_theme {
            self.follow_system_theme = false;
            self.cfg.ui.extra.insert(
                "theme_follow_system".to_string(),
                serde_json::Value::String("0".to_string()),
            );
        }
        self.dark = !self.dark;
        theme::set_dark(self.dark);
        self.set_status(if self.dark {
            "深色主题：看图时白底黑线的扫描件没那么刺眼"
        } else {
            "浅色主题"
        });
        self.persist_ui();
        cx.notify();
    }

    /// 开关「跟随系统」：打开时立刻套一次系统当前的应用模式。
    pub fn toggle_follow_system_theme(&mut self, cx: &mut Context<Self>) {
        self.follow_system_theme = !self.follow_system_theme;
        self.cfg.ui.extra.insert(
            "theme_follow_system".to_string(),
            serde_json::Value::String(if self.follow_system_theme { "1" } else { "0" }.to_string()),
        );
        if self.follow_system_theme {
            if let Some(system_dark) = crate::platform::system_prefers_dark() {
                self.dark = system_dark;
                theme::set_dark(system_dark);
            }
            self.set_status("主题跟随系统：系统换深浅色，这里跟着换");
        } else {
            self.set_status("主题改为手动切换（当前保持不变）");
        }
        self.persist_ui();
        cx.notify();
    }

    /// 每 3 秒看一眼系统应用模式，变了就跟着换。
    ///
    /// 为什么用轮询而不是监听 `WM_SETTINGCHANGE`：那个消息要落到窗口过程里，
    /// 而窗口过程拿不到 `App`，还得再绕一层通知；注册表读一次是微秒级的，
    /// 3 秒一次的开销可以忽略，代码也短得多。
    pub(crate) fn watch_system_theme(&self, cx: &mut Context<Self>) {
        let Some(window) = crate::tick::window(cx) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(3))
                    .await;
                // 必须走 tick::run：点「PDF 取图…」时 rfd 的文件对话框会在主线程
                // 里跑自己的消息循环，顺手把排队的主线程任务泵出来 —— 那一刻 App
                // 还被这次点击借着。裸 `this.update` 在这里是无条件 borrow_mut，
                // 于是 panic（crash.log：async_context.rs:57 RefCell already borrowed）。
                // 借不到就跳过这一拍，3 秒后再来，用户感觉不到。
                let alive = crate::tick::run(window, &this, cx, |this, cx| {
                    if this.follow_system_theme {
                        if let Some(system_dark) = crate::platform::system_prefers_dark() {
                            if system_dark != this.dark {
                                this.dark = system_dark;
                                theme::set_dark(system_dark);
                                this.cfg.ui.theme_dark = system_dark;
                                cx.notify();
                            }
                        }
                    }
                    true
                });
                match alive {
                    crate::tick::Tick::Done(true) | crate::tick::Tick::Busy => {}
                    // 实体 / 窗口 / App 已经没了，循环没有继续的意义
                    _ => break,
                }
            }
        })
        .detach();
    }

    /// 光标闪烁：有焦点时才需要，530ms 翻一次（跟系统默认节奏一致）。
    ///
    /// 为什么用后台循环而不是动画：`with_animation` 每帧都要重排一次，
    /// 闪烁只是「亮 / 不亮」两态，一个定时器足够，CPU 也安静。
    pub(crate) fn ensure_caret_blink(&mut self, cx: &mut Context<Self>) {
        if self.focus == FocusTarget::None {
            self.caret_running = false;
            crate::editor::set_caret_visible(true);
            return;
        }
        if self.caret_running {
            return;
        }
        self.caret_running = true;
        crate::editor::set_caret_visible(true);
        let Some(window) = crate::tick::window(cx) else {
            self.caret_running = false;
            return;
        };
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(530))
                    .await;
                let keep = crate::tick::run(window, &this, cx, |app, cx| {
                    if app.focus == FocusTarget::None {
                        return false;
                    }
                    crate::editor::set_caret_visible(!crate::editor::caret_visible());
                    cx.notify();
                    true
                });
                match keep {
                    crate::tick::Tick::Done(true) | crate::tick::Tick::Busy => {}
                    crate::tick::Tick::Done(false) | crate::tick::Tick::Gone => break,
                }
            }
            let _ = crate::tick::run(window, &this, cx, |app, _cx| app.caret_running = false);
        })
        .detach();
    }
}
