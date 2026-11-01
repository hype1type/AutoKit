//! 公共控件：按钮、卡片、勾选项、文本行（视觉层，事件由调用方绑定）。

use carre_core::constants::{SPEC_CHECK_FIELD, SPEC_STATUS_ATTENTION, SPEC_STATUS_OK};
use carre_core::report::{Kind, Record};
use gpui::prelude::*;
use gpui::{
    div, px, AnyView, App, Context, Div, ElementId, FontWeight, Render, SharedString, Stateful,
    Window,
};

use crate::theme;

/// 按钮行统一高度。
///
/// 以前 `button` 26、`primary_button` 26、`tool` 26、`tool_toggle` 22，
/// 混在同一行（看图工具栏、条目标题行）时高低参差，看着像没对齐。
/// 全部收到 24：行高够用，两行工具栏也省一点纵向空间。
pub const BTN_H: f32 = 24.;

pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(BTN_H))
        .px_3()
        .flex()
        .items_center()
        .rounded_md()
        .border_1()
        .border_color(theme::c(theme::BORDER))
        .bg(theme::c(theme::PANEL))
        .text_size(px(12.))
        .text_color(theme::c(theme::TEXT))
        .cursor_pointer()
        .whitespace_nowrap()
        .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
        .child(label.into())
}

pub fn primary_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(BTN_H))
        .px_3()
        .flex()
        .items_center()
        .rounded_md()
        .bg(theme::accent_fill())
        .text_size(px(12.))
        .text_color(theme::fixed(theme::TEXT_ON_ACCENT))
        .cursor_pointer()
        .whitespace_nowrap()
        .hover(|s| s.bg(theme::c(theme::ACCENT_DEEP)))
        .child(label.into())
}

/// 危险动作按钮（移除 / 删除之类）。
///
/// 以前是红底白字常驻，压在「编辑」「保存」旁边时视觉权重比主操作还大 ——
/// 只读态下最该被看到的是「编辑」，结果眼睛先被红块吸走。现在改成描边：
/// 平时只有红字和红框，鼠标压上去才填红底，确认感留在 hover 上。
pub fn danger_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(BTN_H))
        .px_3()
        .flex()
        .items_center()
        .rounded_md()
        .border_1()
        .border_color(theme::c(theme::DANGER))
        .bg(theme::c(theme::PANEL))
        .text_size(px(12.))
        .text_color(theme::c(theme::DANGER))
        .cursor_pointer()
        .whitespace_nowrap()
        .hover(|s| {
            s.bg(theme::c(theme::DANGER_DEEP))
                .border_color(theme::c(theme::DANGER_DEEP))
                .text_color(theme::fixed(theme::TEXT_ON_ACCENT))
        })
        .child(label.into())
}

/// 分段筛选按钮（选中态有底色）。
pub fn chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(24.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(12.))
        .border_1()
        .border_color(if active {
            theme::accent_fill()
        } else {
            theme::c(theme::BORDER)
        })
        .bg(if active {
            theme::accent_fill()
        } else {
            theme::c(theme::PANEL)
        })
        .text_size(px(11.))
        .whitespace_nowrap()
        .text_color(if active {
            theme::fixed(theme::TEXT_ON_ACCENT)
        } else {
            theme::c(theme::MUTED)
        })
        .cursor_pointer()
        .when(!active, |d| d.hover(|s| s.bg(theme::c(theme::ROW_HOVER))))
        .child(label.into())
}

/// 工具栏按钮：比普通按钮紧凑（无边框），悬停才出色块。
pub fn tool(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(26.))
        .px_2()
        .flex()
        .items_center()
        .rounded_md()
        .text_size(px(12.))
        .text_color(theme::c(theme::TEXT))
        .cursor_pointer()
        .whitespace_nowrap()
        .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
        .child(label.into())
}

/// 工具栏上的开关按钮（放大镜 / 固定 / 滚轮缩放这类）：选中时填底色。
pub fn tool_toggle(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(22.))
        .px_2()
        .flex()
        .items_center()
        .rounded_sm()
        .text_size(px(12.))
        .whitespace_nowrap()
        .cursor_pointer()
        .text_color(theme::c(if active { theme::ACCENT } else { theme::TEXT }))
        .bg(theme::c(if active {
            theme::ACCENT_SOFT
        } else {
            theme::PANEL
        }))
        .border_1()
        .border_color(theme::c(if active {
            theme::ACCENT_SOFT
        } else {
            theme::PANEL
        }))
        .hover(|s| s.bg(theme::c(theme::ACCENT_SOFT)))
        .child(label.into())
}

/// 工具栏分组之间的竖线。
pub fn tool_sep() -> Div {
    div()
        .w(px(1.))
        .h(px(16.))
        .flex_none()
        .mx_1()
        .bg(theme::c(theme::BORDER))
}

pub fn checkbox(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    checked: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded_sm()
        .cursor_pointer()
        .hover(|s| s.bg(theme::c(theme::ACCENT_SOFT)))
        .child(
            div()
                .w(px(14.))
                .h(px(14.))
                .border_1()
                .border_color(theme::c(if checked {
                    theme::ACCENT
                } else {
                    theme::BORDER
                }))
                .bg(if checked {
                    theme::accent_fill()
                } else {
                    theme::c(theme::PANEL)
                })
                .rounded_xs()
                .flex()
                .items_center()
                .justify_center()
                .text_color(theme::fixed(theme::TEXT_ON_ACCENT))
                .text_size(px(11.))
                .child(if checked { "✓" } else { "" }),
        )
        .child(label.into())
}

/// 侧栏里的文字动作项：左侧标题、右侧快捷键提示。
pub fn side_action(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    hint: &'static str,
) -> Stateful<Div> {
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .h(px(26.))
        .px_2()
        .rounded_md()
        .text_size(px(12.))
        .text_color(theme::c(theme::SIDEBAR_FG))
        .cursor_pointer()
        .hover(|s| s.bg(theme::c(theme::SIDEBAR_HOVER)))
        .child(label.into());
    if !hint.is_empty() {
        row = row.child(
            div()
                .flex_none()
                .text_size(px(10.))
                .text_color(theme::c(theme::SIDEBAR_MUTED))
                .child(hint),
        );
    }
    row
}

/// 侧栏里的勾选项：深底上的自绘方框（否则白底方块在侧栏上太跳）。
pub fn side_check(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    hint: &'static str,
    checked: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .h(px(26.))
        .px_2()
        .rounded_md()
        .text_size(px(12.))
        .text_color(theme::c(theme::SIDEBAR_FG))
        .cursor_pointer()
        .hover(|s| s.bg(theme::c(theme::SIDEBAR_HOVER)))
        .child(
            div()
                .w(px(13.))
                .h(px(13.))
                .flex_none()
                .rounded_sm()
                .border_1()
                .border_color(if checked {
                    theme::sidebar_active()
                } else {
                    theme::c(theme::SIDEBAR_SEP)
                })
                .bg(if checked {
                    theme::sidebar_active()
                } else {
                    theme::c(theme::SIDEBAR_HOVER)
                })
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(10.))
                .text_color(theme::fixed(theme::TEXT_ON_ACCENT))
                .child(if checked { "✓" } else { "" }),
        )
        .child(label.into())
        .child(div().flex_1())
        .child(
            div()
                .flex_none()
                .text_size(px(10.))
                .text_color(theme::c(theme::SIDEBAR_MUTED))
                .child(hint),
        )
}

/// 悬停提示的内容（一个只有一行字的小盒子）。
///
/// 折叠后的侧栏全是图标按钮，名字只能靠它说；`.tooltip()` 要的是一个
/// `AnyView`，所以这里给个最小的视图来装那句话。
pub struct TipLabel(pub SharedString);

impl Render for TipLabel {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_sm()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::PANEL))
            .text_size(px(11.))
            .text_color(theme::c(theme::TEXT))
            .child(self.0.clone())
    }
}

/// 给 `.tooltip()` 用的提示构造器：`div().tooltip(widgets::tip("说明"))`。
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = text.into();
    move |_window: &mut Window, cx: &mut App| cx.new(|_cx| TipLabel(text.clone())).into()
}

pub fn hint(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .text_color(theme::c(theme::MUTED))
        .child(text.into())
}

pub fn section_title(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .font_weight(FontWeight::BOLD)
        .text_color(theme::c(theme::TEXT))
        .child(text.into())
}

/// 空状态：一块空白区域中间的「还没有… + 下一步怎么做」。
///
/// 以前这些地方就是纯空白 —— 用户分不清「没有数据」和「没加载出来」，
/// 也不知道下一步该点哪。统一成两行：第一行说现状，第二行说动作。
///
/// 自己带 `absolute` 铺满父容器，所以要放进 `relative()` 的盒子里。
/// **不挂任何事件监听器**：gpui 只给挂了 handler 的元素生成命中盒，所以它
/// 盖在编辑器上也不会把点击吞掉（下面该聚焦、该拖选的照旧）。
pub fn empty_state(title: impl Into<SharedString>, action: impl Into<SharedString>) -> Div {
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .left_0()
        .right_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(empty_block(title, action))
}

/// 空状态的「内容」，不带定位：塞进列表底部、卡片里那种有正常文档流的位置用这个。
pub fn empty_block(title: impl Into<SharedString>, action: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1()
        .py(px(24.))
        .child(
            div()
                .text_size(px(13.))
                .text_color(theme::c(theme::MUTED))
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(theme::c(theme::HINT_TEXT))
                .child(action.into()),
        )
}
/// 边框色：标记态优先（本批亮绿 / 历史暗绿），否则看类型。
fn kind_border(record: &Record) -> u32 {
    if record.kind == Kind::Error {
        return theme::CARD_BORDER_ERROR;
    }
    if record.batch_marked {
        return theme::CARD_BORDER_BATCH_MARKED;
    }
    if record.history_marked {
        return theme::CARD_BORDER_HISTORY_MARKED;
    }
    match record.kind {
        Kind::Normal => theme::CARD_BORDER_NORMAL,
        Kind::Dup => theme::CARD_BORDER_DUP,
        Kind::Warn => theme::CARD_BORDER_WARN,
        Kind::Error => theme::CARD_BORDER_ERROR,
    }
}

/// 卡片底色：一律白（深色下一律面板色）。
///
/// 以前按状态给整卡上淡红 / 淡绿 / 淡黄，一屏几十张时底色互相压着看，
/// 反而显脏；状态现在交给左边那根色条和标题色，「已录入」交给右上角徽章。
/// 只有错误卡留一点点极淡的红，提示「这条不正常」。
fn kind_bg(record: &Record) -> u32 {
    match record.kind {
        Kind::Error => 0xfdf6f6,
        _ => theme::PANEL,
    }
}

/// 内容行配色：规格核对用专用色（符合=绿、可能有问题=紫），告警琥珀、错误深红。
fn row_color(field: &str, value: &str) -> u32 {
    if field.starts_with('⚠') {
        return theme::CARD_TITLE_WARN;
    }
    if field == SPEC_CHECK_FIELD {
        if value.starts_with(SPEC_STATUS_OK) {
            return theme::SPEC_OK;
        }
        if SPEC_STATUS_ATTENTION.iter().any(|s| value.starts_with(s)) {
            return theme::SPEC_ATTENTION;
        }
    }
    theme::TEXT
}

/// 卡片右上角的小徽章（「本批已录入」这类）：淡底 + 同色字，不抢标题。
fn badge(text: impl Into<SharedString>, color: u32) -> Div {
    div()
        .flex_none()
        .h(px(16.))
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .bg(theme::c(color).opacity(0.12))
        .text_size(px(10.))
        .text_color(theme::c(color))
        .whitespace_nowrap()
        .child(text.into())
}

/// 一张结果卡片（标题 + 若干字段行 + 录入状态）。
///
/// 视觉：左侧一根 3px 的状态色条说明这一条是正常 / 重复 / 可疑 / 错误，
/// 卡片本身只留一条很淡的边框 —— 满屏都是，深边框会把列表切成一块一块。
pub fn record_card(_index: usize, record: &Record, focused: bool) -> Div {
    let title_color = match record.kind {
        Kind::Error => theme::CARD_BORDER_ERROR,
        Kind::Dup => theme::CARD_TITLE_DUP,
        Kind::Warn => theme::CARD_TITLE_WARN,
        Kind::Normal => theme::TEXT,
    };

    let mut head = div().flex().items_center().gap_2().child(
        div()
            .flex_1()
            .min_w_0()
            .text_size(px(13.))
            .font_weight(FontWeight::BOLD)
            .text_color(theme::c(title_color))
            .child(record.title.clone()),
    );
    if record.kind != Kind::Error {
        if record.batch_marked {
            head = head.child(badge("✓ 本批已录入", theme::CARD_BORDER_BATCH_MARKED));
        } else if record.history_marked {
            head = head.child(badge("◷ 历史已录入", theme::CARD_BORDER_HISTORY_MARKED));
        }
    }

    let mut content = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .py(px(10.))
        .px(px(12.))
        .child(head)
        // 标题与字段之间一条极细的线：一眼分清「这是哪一条」和「它的内容」
        .child(
            div()
                .h(px(1.))
                .w_full()
                .bg(theme::c(theme::BORDER).opacity(0.6)),
        );

    for (field, value) in &record.rows {
        content = content.child(
            div()
                .flex()
                .gap_2()
                .items_start()
                .py(px(1.))
                .child(
                    div()
                        .w(px(104.))
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(theme::c(theme::HINT_TEXT))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(field.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_family(theme::FONT_MONO)
                        .text_size(px(12.))
                        .text_color(theme::c(row_color(field, value)))
                        .child(value.clone()),
                ),
        );
    }

    let mut card = div()
        .flex()
        .rounded(px(8.))
        .overflow_hidden()
        .bg(theme::c(kind_bg(record)))
        .border_1()
        // 边框比状态色淡一档：整屏都是卡片，全饱和会把列表切碎
        .border_color(theme::c(kind_border(record)).opacity(0.55))
        .hover(|s| s.border_color(theme::c(theme::CARD_FOCUS_BORDER).opacity(0.7)))
        .child(
            div()
                .w(px(3.))
                .flex_none()
                .bg(theme::c(kind_border(record)).opacity(0.9)),
        )
        .child(content);

    if focused {
        card = card
            .border_2()
            .border_color(theme::c(theme::CARD_FOCUS_BORDER));
    }
    card
}

/// 自绘的滚动条（gpui 0.2 只让滚、不画条，长列表全靠盲滚）。
///
/// 几何一律从 `ScrollHandle` 里取：`bounds()` 是视口大小、`max_offset()`
/// 是还能滚多远、`offset()` 是当前位置。这三个值在**布局**阶段才填上，
/// 所以第一帧是全 0 —— 那时返回空元素，下一帧再画。
///
/// `vertical` 为真画竖条（贴右），否则画横条（贴底）。调用方负责把它放进
/// 一个 `relative()` 的容器里：这个函数自己带 `.absolute()` 定位。
pub fn scroll_bar(
    id: impl Into<ElementId>,
    handle: &gpui::ScrollHandle,
    vertical: bool,
) -> gpui::Stateful<gpui::Div> {
    let bounds = handle.bounds();
    let max = handle.max_offset();
    let offset = handle.offset();
    let (view, span, pos) = if vertical {
        (bounds.size.height, max.height, -offset.y)
    } else {
        (bounds.size.width, max.width, -offset.x)
    };
    let (view, span, pos) = (f32::from(view), f32::from(span), f32::from(pos));

    // 条是**占地方**的（不进内容区、也不盖在上面）：盖住内容的话，按条的那一下
    // 会同时落到下面的单元格上（光标跳进去、还开始拖选），拖动就被抢走了。
    // 不需要滚时也留出同样的宽度/高度，内容宽度不会因为「有没有条」跳一下。
    let shell = if vertical {
        div().w(px(10.)).h_full()
    } else {
        div().h(px(8.)).w_full()
    };
    if span <= 1.0 || view <= 1.0 {
        return shell.id(id);
    }

    // 滑块长度按「视口 / 内容」等比缩，最短 24 px（太短就抓不住了）
    let thumb = (view * view / (view + span)).clamp(24.0f32.min(view), view);
    let travel = (view - thumb).max(0.0);
    let at = travel * (pos / span).clamp(0.0, 1.0);

    let track_color = theme::c(theme::BORDER).opacity(0.7);
    let thumb_color = theme::c(theme::MUTED).opacity(0.9);
    // 带 id 才会生成命中盒，调用方才能在上面挂「按住拖 / 点轨道跳」
    let track = shell.id(id).relative().rounded_sm().bg(track_color);
    let mut bar = div().absolute().rounded_sm().bg(thumb_color);
    bar = if vertical {
        bar.top(px(at)).right(px(1.)).w(px(6.)).h(px(thumb))
    } else {
        bar.left(px(at)).bottom(px(1.)).h(px(6.)).w(px(thumb))
    };
    track.child(bar)
}
