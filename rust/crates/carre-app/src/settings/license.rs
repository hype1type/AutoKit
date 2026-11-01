//! `CarreApp` 里「license」这一块（从 settings.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    // ------------------------------------------------------------------
    // 分区
    // ------------------------------------------------------------------
    /// 「注册」：机器码 + 注册码。离线校验，换机器就得重新注册。
    pub(crate) fn section_license(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let machine = self.license_machine.clone();
        let ok = self.license_ok;
        let focused = self.focus == crate::state::FocusTarget::LicenseCode;
        let element = self.license_code.element_focused("license-input", focused);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::section_title("注册"))
            .child(self.license_machine_row(&machine, cx))
            .child(self.license_input_row(element, focused, cx))
            .child(Self::license_note(ok))
            .child(widgets::hint(
                "注册是离线的：注册码由机器码算出来，换硬件 / 换机器就失效，不需要联网。",
            ))
    }

    /// 机器码那行（只读 + 复制）。
    pub(crate) fn license_machine_row(
        &mut self,
        machine: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let machine_for_copy = machine.to_string();
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child("机器码"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_family(theme::FONT_MONO)
                    .text_size(px(12.))
                    .child(machine.to_string()),
            )
            .child(
                widgets::tool("license-copy", "复制").on_click(
                    cx.listener(move |this, _, _, cx| this.copy_text(&machine_for_copy, cx)),
                ),
            )
    }

    /// 注册码输入框 + 激活 / 清除。
    pub(crate) fn license_input_row(
        &mut self,
        element: impl gpui::IntoElement,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child("注册码"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(26.))
                    .border_1()
                    .border_color(theme::c(if focused {
                        theme::ACCENT
                    } else {
                        theme::BORDER
                    }))
                    .rounded_sm()
                    .overflow_hidden()
                    .cursor_text()
                    .child(element)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                            this.focus_editor(
                                crate::state::FocusTarget::LicenseCode,
                                ev.position,
                                window,
                                cx,
                            );
                        }),
                    ),
            )
            .child(
                widgets::primary_button("license-ok", "激活")
                    .on_click(cx.listener(|this, _, _, cx| this.license_activate(cx))),
            )
            .child(
                widgets::button("license-clear", "清除")
                    .on_click(cx.listener(|this, _, _, cx| this.license_clear(cx))),
            )
    }

    /// 注册状态一句话。
    pub(crate) fn license_note(ok: bool) -> gpui::Div {
        div()
            .text_size(px(11.))
            .text_color(theme::c(if ok { theme::ACCENT } else { theme::MUTED }))
            .child(if ok {
                "已注册：这台机器可以直接用".to_string()
            } else {
                "未注册：把上面的机器码发给我们，换一个注册码回来粘进去".to_string()
            })
    }

    /// 激活：先按本机机器码校验，对了才写文件（写进去也不能用的情况不要发生）。
    pub fn license_activate(&mut self, cx: &mut Context<Self>) {
        let code = self.license_code.text.trim().to_string();
        let machine = self.license_machine.clone();
        if code.is_empty() {
            self.set_status("还没粘注册码");
            cx.notify();
            return;
        }
        if !carre_core::license::verify(&machine, &code) {
            self.license_ok = false;
            self.set_status("注册码跟这台机器的机器码对不上（照抄时别多带字符）");
            cx.notify();
            return;
        }
        match carre_core::license::save(&code) {
            Ok(_) => {
                self.license_ok = true;
                self.set_status("已注册，谢谢");
            }
            Err(err) => self.set_status(format!("注册信息写不进去：{err}")),
        }
        cx.notify();
    }

    /// 清除注册（换机器前先把旧的清掉，免得看着像还能用）。
    pub fn license_clear(&mut self, cx: &mut Context<Self>) {
        match carre_core::license::save("") {
            Ok(_) => {
                self.license_ok = false;
                self.license_code.clear();
                self.set_status("已清除注册信息");
            }
            Err(err) => self.set_status(format!("清除失败：{err}")),
        }
        cx.notify();
    }
}
