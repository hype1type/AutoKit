//! 「编号速查」工具：单条编号即时拆解，只查看、不查重、不写历史库。

use carre_core::constants::PARSED_FIELDS;
use carre_core::parser::parse_code;
use carre_core::report::{build_record, format_records, DuplicateInfo};
use carre_core::specs::attach_to;
use gpui::prelude::*;
use gpui::{div, px, Context, MouseButton, MouseDownEvent, ScrollWheelEvent};

use crate::editor::Editor;
use crate::state::{CarreApp, FocusTarget};
use crate::theme;
use crate::widgets;

pub const TOOL_QUICKLOOK: &str = "quicklook";
const SAMPLE: &str = "HGQ32012T13F61";

pub struct QuickState {
    pub input: Editor,
    pub result: Editor,
}

impl QuickState {
    pub fn new() -> Self {
        Self {
            input: Editor::new(false, SAMPLE),
            result: Editor::new(true, "").readonly(true).with_gutter(false),
        }
    }
}

impl CarreApp {
    pub fn quick_view(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let toolbar = self.quick_toolbar(cx);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(toolbar)
            .child(self.quick_result_panel(cx))
    }

    /// 顶部一行：编号输入框 + 速查 / 清空 / 复制。
    fn quick_toolbar(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        // 允许换行：窗口拉窄时后面那句提示会整体掉到第二行，
        // 而不是被窗口右边缘切掉半句（解析页的工具栏也是这样处理的）
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child("编号："),
            )
            .child(
                div()
                    .w(px(280.))
                    .h(px(30.))
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .rounded_sm()
                    .overflow_hidden()
                    .cursor_text()
                    .child(
                        self.quick
                            .input
                            .element_focused("quick-input", self.focus == FocusTarget::QuickInput),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                            this.focus_editor(FocusTarget::QuickInput, ev.position, window, cx);
                        }),
                    ),
            )
            .child(
                widgets::primary_button("quick-go", "速查")
                    .on_click(cx.listener(|this, _, _, cx| this.quick_lookup(cx))),
            )
            .child(
                widgets::button("quick-clear", "清空")
                    .on_click(cx.listener(|this, _, _, cx| this.quick_clear(cx))),
            )
            .child(
                widgets::button("quick-copy", "复制结果")
                    .on_click(cx.listener(|this, _, _, cx| this.quick_copy(cx))),
            )
            .child(widgets::hint("（只查看；结果框里可以拖选，Ctrl+C 复制）"))
    }

    /// 「解析结果」只读框（含空状态与滚动）。
    fn quick_result_panel(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .p_2()
            .gap_1()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .rounded_md()
            .bg(theme::c(theme::PANEL))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child("解析结果"),
            )
            .child(
                div()
                    // 空状态要绝对定位铺在这块上，外层得是定位容器
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .rounded_sm()
                    .overflow_hidden()
                    .cursor_text()
                    .child(
                        self.quick.result.element_focused(
                            "quick-result",
                            self.focus == FocusTarget::QuickResult,
                        ),
                    )
                    // 只读框空着时那片白什么也不说：补一句去哪儿、按什么。
                    // 空状态不挂监听器，所以点击照样落得到下面的编辑器上。
                    .when(self.quick.result.text.trim().is_empty(), |d| {
                        d.child(widgets::empty_state(
                            "还没有查询结果",
                            "在上方输入编号，点「速查」或按回车",
                        ))
                    })
                    // 只读文本也要能选：按下定位起点，后续的「拖动 / 松手」
                    // 由根节点那套拖动通道续上（`drag_moved` / `drag_finished`）。
                    // 挂在这个框上实测收不到移动事件 —— 里面那个整块大的
                    // 编辑器子元素把指针占了，只有根节点稳定收得到。
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                            this.focus = FocusTarget::QuickResult;
                            let index = this.quick.result.index_for_point(ev.position, window);
                            this.quick.result.begin_select(index);
                            cx.notify();
                        }),
                    )
                    .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                        let lines = match ev.delta {
                            gpui::ScrollDelta::Lines(p) => p.y,
                            gpui::ScrollDelta::Pixels(p) => f32::from(p.y) / theme::LINE_HEIGHT,
                        };
                        this.quick.result.scroll_by(-lines);
                        cx.notify();
                    })),
            )
    }

    pub fn quick_lookup(&mut self, cx: &mut Context<Self>) {
        let code = self.quick.input.text.trim().to_string();
        if code.is_empty() {
            self.quick
                .result
                .set_text("请输入一个编号，例如：HGQ32012T13F61\n");
            self.set_status("请输入编号");
            cx.notify();
            return;
        }
        let mut parsed = parse_code(&code, Some(&self.catalog));
        attach_to(&mut parsed, &self.specs);
        let fields: Vec<&str> = PARSED_FIELDS.to_vec();
        let record = build_record(
            1,
            &code,
            "",
            &parsed,
            &DuplicateInfo::default(),
            &fields,
            false,
        );
        let text = format_records(std::slice::from_ref(&record)) + "\n";
        self.quick.result.set_text(&text);
        self.set_status(match record.kind {
            carre_core::report::Kind::Error => format!("无法解析：{}", code),
            carre_core::report::Kind::Warn => format!("已解析（有告警）：{}", code),
            _ => format!("已解析：{}", code),
        });
        self.focus = FocusTarget::QuickInput;
        cx.notify();
    }

    /// 复制解析结果：**有选区就复制选区**，没有就整块复制。
    pub fn quick_copy(&mut self, cx: &mut Context<Self>) {
        let text = match self.quick.result.selected_text() {
            Some(selected) if !selected.is_empty() => selected,
            _ => self.quick.result.text.clone(),
        };
        if text.trim().is_empty() {
            self.set_status("还没有解析结果，先点「速查」");
            cx.notify();
            return;
        }
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.set_status("已复制解析结果（也可以直接在框里拖选）");
        cx.notify();
    }

    pub fn quick_clear(&mut self, cx: &mut Context<Self>) {
        self.quick.input.clear();
        self.quick.result.clear();
        self.focus = FocusTarget::QuickInput;
        self.set_status("已清空");
        cx.notify();
    }
}
