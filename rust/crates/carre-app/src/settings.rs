//! 统一设置面板（`Ctrl+,`）。
//!
//! 这里只放**跟界面排布有关、用户会想自己调**的那几项：目录两栏比例、
//! 解析输入栏的显示与宽度、窗口置顶。以前它们散在工具栏 / 侧边栏里，
//! 而且两栏比例只能靠改代码 —— 现在拖一次、设一次都记在 config.json。
//!
//! 比例与宽度都是「改完立刻生效」，点「完成」只是关窗（不存在取消回滚：
//! 用户看到的样子就是保存下来的样子）。

use carre_core::storage::{INPUT_WIDTH_MAX, INPUT_WIDTH_MIN, SPLIT_MAX, SPLIT_MIN};
use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, MouseButton, MouseDownEvent, SharedString, Window};

use crate::state::{CarreApp, SettingsTab};
use crate::theme;
use crate::widgets;

/// 两栏比例的步进（「－」「＋」各按一下）。
const SPLIT_STEP: f32 = 0.05;
/// 输入栏宽度的步进。
const WIDTH_STEP: f32 = 20.0;
/// 选型夹高度的步进（左栏高度的百分比）。
const PICK_STEP: f32 = 0.05;

mod layout_ops;
mod license;
mod orphans;
mod sections;

impl CarreApp {
    pub fn settings_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let nav = self.settings_nav(cx);
        let pane = self.settings_pane(cx);
        let footer = self.settings_footer(cx);

        let panes = div()
            .flex()
            .gap_3()
            .flex_1()
            .min_h_0()
            .child(nav)
            .child(pane);

        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h_0()
            .child(panes)
            .child(footer);

        self.overlay_frame_max("设置".to_string(), 660.0, 620.0, body)
    }

    /// 左侧分类导航。
    fn settings_nav(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let tab = self.settings_tab;
        let mut nav = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .w(px(132.))
            .flex_none()
            .pr_2()
            .border_r_1()
            .border_color(theme::c(theme::BORDER));
        for item in SettingsTab::ALL {
            let active = item == tab;
            nav = nav.child(
                div()
                    .id(SharedString::from(format!("settings-tab-{}", item.label())))
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(32.))
                    .px_2()
                    .rounded_md()
                    .cursor_pointer()
                    .text_size(px(12.))
                    .when(active, |d| {
                        d.bg(theme::c(theme::ACCENT_SOFT))
                            .text_color(theme::c(theme::ACCENT))
                            .font_weight(FontWeight::BOLD)
                    })
                    .when(!active, |d| {
                        d.text_color(theme::c(theme::TEXT))
                            .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
                    })
                    // 选中态左侧一根竖条：光靠底色在浅色主题里不够显眼
                    .child(
                        div()
                            .w(px(3.))
                            .h(px(14.))
                            .flex_none()
                            .rounded_xs()
                            .bg(theme::c(if active { theme::ACCENT } else { theme::PANEL })),
                    )
                    .child(item.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings_tab = item;
                        cx.notify();
                    })),
            );
        }
        // 分类的层级说明放在最下面：既不打断导航，又说明「这几类是干什么的」
        nav.child(div().flex_1()).child(
            div()
                .pt_2()
                .text_size(px(10.))
                .text_color(theme::c(theme::MUTED))
                .child("改动自动保存"),
        )
    }

    /// 右侧当前分类的面板（标题 + 说明 + 各分区的表单）。
    fn settings_pane(&mut self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let tab = self.settings_tab;
        let content = match tab {
            SettingsTab::Appearance => self.section_window(cx),
            SettingsTab::Layout => div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.section_split(cx))
                .child(self.section_pick(cx)),
            SettingsTab::Parser => self.section_input(cx),
            SettingsTab::Behavior => self.section_behavior(cx),
            SettingsTab::Maintenance => self.section_maintenance(cx),
            SettingsTab::License => self.section_license(cx),
        };
        div()
            .id("settings-pane")
            .flex_1()
            .min_w_0()
            // 给个下限高度：换分类时面板不会因为内容长短而上下跳
            .min_h(px(360.))
            .max_h(px(430.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(widgets::section_title(tab.label()))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme::c(theme::MUTED))
                            .child(tab.note()),
                    ),
            )
            .child(content)
    }

    /// 底部按钮条：完成 / 恢复默认 / 撤销本次改动 / Esc 提示。
    fn settings_footer(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .pt_2()
            .border_t_1()
            .border_color(theme::c(theme::BORDER))
            .child(
                widgets::primary_button("settings-ok", "完成").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.show_settings = false;
                        this.persist_ui();
                        this.set_status("设置已保存");
                        cx.notify();
                    },
                )),
            )
            .child(
                widgets::button("settings-default", "恢复默认").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.apply_split(carre_core::storage::SPLIT_DEFAULT, cx);
                        this.parser.input_width = carre_core::storage::INPUT_WIDTH_DEFAULT;
                        this.persist_ui();
                        this.set_status("布局已恢复默认（点「撤销本次改动」可退回）");
                        cx.notify();
                    },
                )),
            )
            // 「改完立刻写盘」没有取消这一说，误点「恢复默认」就回不去了。
            // 打开面板时会备一份 config.bak.json，这里一键退回。
            .child(
                widgets::button("settings-undo", "撤销本次改动")
                    .on_click(cx.listener(|this, _, _, cx| this.restore_settings_backup(cx))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child("Esc 关闭"),
            )
    }
}

// ----------------------------------------------------------------------
// 清理未使用的图片
// ----------------------------------------------------------------------
impl CarreApp {}

/// 人看的体积：`1.2 MB` / `34 KB` / `512 B`。
fn human_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let value = bytes as f64;
    if value < KB {
        format!("{bytes} B")
    } else if value < KB * KB {
        format!("{:.0} KB", value / KB)
    } else if value < KB * KB * KB {
        format!("{:.1} MB", value / (KB * KB))
    } else {
        format!("{:.2} GB", value / (KB * KB * KB))
    }
}

/// 小步进按钮：`[－5%]` 这种，比满宽按钮更省横向空间。
fn step_button(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<CarreApp>,
    action: fn(&mut CarreApp, &mut Context<CarreApp>),
) -> gpui::Stateful<gpui::Div> {
    widgets::button(SharedString::from(id), label)
        .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
}
