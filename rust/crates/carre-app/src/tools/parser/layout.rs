//! `CarreApp` 里「layout」这一块（从 parser.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    // ------------------------------------------------------------------
    // 界面
    // ------------------------------------------------------------------
    pub fn parser_view(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        self.sync_fast_text();
        self.parser_layout(cx)
    }

    pub(crate) fn parser_layout(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let toolbar = self.parser_toolbar(cx);
        let mut row = div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(self.parser_results(cx));
        if self.input_pane_visible {
            row = row
                .child(self.input_divider(cx))
                .child(self.parser_input_pane(cx));
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(toolbar)
            .child(row)
    }

    /// 工具栏：一条浅色带 + 分组。
    ///
    /// 以前是两行、十一个同样粗细的描边按钮，扫一眼分不清「哪个是主操作」。
    /// 现在：解析是唯一的实心按钮；其余按「清单 / 标记 / 配置」分组，
    /// 组间一条竖线，按钮本身只留文字（悬停才出色块），视觉噪音小很多。
    pub(crate) fn parser_toolbar(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let list_group = self.parser_list_group(cx);
        let mark_group = self.parser_mark_group(cx);
        let config_group = self.parser_config_group(cx);

        let toggle_label = if self.input_pane_visible {
            "收起输入栏 ◀"
        } else {
            "展开输入栏 ▶"
        };

        div()
            .flex()
            .items_start()
            .gap_2()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(theme::c(theme::TOOLBAR_BG))
            .border_1()
            .border_color(theme::c(theme::BORDER))
            // 左侧：主操作 + 三组次要操作（挤不下时组内换行）
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .flex_1()
                    .min_w_0()
                    .child(
                        widgets::primary_button("btn-parse", "解析").on_click(
                            cx.listener(|this, _, window, cx| this.parse_all(window, cx)),
                        ),
                    )
                    .child(
                        widgets::tool("btn-clear", "清空")
                            .on_click(cx.listener(|this, _, _, cx| this.clear_all(cx))),
                    )
                    .child(widgets::tool_sep())
                    .child(list_group)
                    .child(widgets::tool_sep())
                    .child(mark_group)
                    .child(widgets::tool_sep())
                    .child(config_group),
            )
            // 右侧：这两个跟当前窗口宽度无关，钉在最右边
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_none()
                    .child(widgets::tool("btn-help", "F1 帮助").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.help_open = !this.help_open;
                            cx.notify();
                        },
                    )))
                    .child(
                        widgets::tool("btn-toggle-input", toggle_label)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_input_pane(cx))),
                    ),
            )
    }

    /// 清单组：导入 / 导出 TXT / 导出 CSV。
    pub(crate) fn parser_list_group(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(
                widgets::tool("btn-import", "导入清单")
                    .on_click(cx.listener(|this, _, window, cx| this.import_table(window, cx))),
            )
            .child(
                widgets::tool("btn-export-txt", "导出 TXT")
                    .on_click(cx.listener(|this, _, window, cx| this.export_txt(window, cx))),
            )
            .child(
                widgets::tool("btn-export-csv", "导出 CSV")
                    .on_click(cx.listener(|this, _, window, cx| this.export_csv(window, cx))),
            )
    }

    /// 标记组：本批全部标记 / 撤销 / 清除标记。
    pub(crate) fn parser_mark_group(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(
                widgets::tool("btn-mark-all", "本批全部标记")
                    .on_click(cx.listener(|this, _, window, cx| this.mark_all(window, cx))),
            )
            .child(
                widgets::tool("btn-undo", "撤销")
                    .on_click(cx.listener(|this, _, window, cx| this.undo_marks(window, cx))),
            )
            .child(
                widgets::tool("btn-clear-marks", "清除标记")
                    .on_click(cx.listener(|this, _, window, cx| this.clear_marks(window, cx))),
            )
    }

    /// 配置组：输出字段 / 查重 / 历史库 / 保存配置。
    pub(crate) fn parser_config_group(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(
                widgets::tool("btn-fields", "输出字段").on_click(cx.listener(|this, _, _, cx| {
                    this.parser.show_fields = true;
                    cx.notify();
                })),
            )
            .child(
                widgets::tool("btn-dup", "查重").on_click(cx.listener(|this, _, _, cx| {
                    this.parser.show_dup_settings = true;
                    cx.notify();
                })),
            )
            .child(
                widgets::tool("btn-history", "历史库")
                    .on_click(cx.listener(|this, _, _, cx| this.open_history(cx))),
            )
            .child(
                widgets::tool("btn-save-cfg", "保存配置")
                    .on_click(cx.listener(|this, _, _, cx| this.save_config_now(cx))),
            )
    }

    /// 算这一帧哪些卡片要真正渲染（虚拟化）。
    ///
    /// 不在窗口里的卡片**不删掉**，而是换成一块等高的空 div 占位 ——
    /// 这样子元素的下标始终等于 `visible` 里的位置，来回滚动不会错位。
    /// 空 div 没有子元素、没有事件监听，布局成本比一张真卡片低两个数量级。
    pub(crate) fn card_window(&mut self) -> (usize, usize) {
        let visible = self.parser.visible.clone();
        let count = visible.len();
        if count == 0 {
            return (0, 0);
        }

        // 视口高度：首帧布局还没算（bounds 为 0），先用窗口高度估一个，
        // 下一帧就有真值了。
        let view_h = {
            let h = f32::from(self.parser.list_scroll.bounds().size.height);
            if h > 1.0 {
                h
            } else {
                (self.view_h - 260.0).max(240.0)
            }
        };

        // 前缀高度：tops[i] 是第 i 张卡片的顶边位置
        if self.parser.measured.len() != count {
            self.parser.measured = vec![0.0; count];
        }
        let mut tops: Vec<f32> = Vec::with_capacity(count + 1);
        let mut acc = 0.0;
        tops.push(0.0);
        for position in 0..count {
            // 量过的用实测值，没量过的先按公式估（下一帧就会被校正）
            acc += self.parser.row_height(position) + CARD_GAP;
            tops.push(acc);
        }
        let total = acc;

        // 向下滚时 offset.y 是负的，转成正的「已滚过多少」
        let mut scrolled = (-f32::from(self.parser.list_scroll.offset().y)).max(0.0);

        // 键盘 ↑↓ 切到视口外的卡片：直接把滚动位置改成让它居中。
        // （不用 `scroll_to_item`：那个要读上一帧的子元素边界，而虚拟化之后
        //  目标那格上一帧多半是个占位，位置对不上。）
        if let Some(target) = self.parser.scroll_to.take() {
            if let Some(position) = visible.iter().position(|&index| index == target) {
                let item_top = tops[position];
                let item_h = (tops[position + 1] - tops[position] - CARD_GAP).max(1.0);
                if item_top < scrolled || item_top + item_h > scrolled + view_h {
                    let max_scroll = (total - view_h).max(0.0);
                    let want = (item_top - (view_h - item_h) / 2.0).clamp(0.0, max_scroll);
                    self.parser
                        .list_scroll
                        .set_offset(gpui::point(px(0.), px(-want)));
                    scrolled = want;
                }
            }
        }

        let start = tops
            .partition_point(|&top| top <= scrolled)
            .saturating_sub(1)
            .saturating_sub(2)
            .min(count - 1);

        let limit = scrolled + view_h;
        let mut end = start;
        while end < count && tops[end] < limit {
            end += 1;
        }
        end = (end + 2).min(count);

        (start, end)
    }

    /// 结果区（解析结果卡片列表 / 快速模式纯文本）
    pub(crate) fn parser_results(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let filters = self.parser_filter_row(cx);
        let search_group = self.parser_search_group(cx);
        let body = self.parser_results_body(cx);
        let summary = if self.parser.summary.is_empty() {
            String::new()
        } else {
            format!("{}{}", self.parser.summary, self.filter_note())
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .rounded_md()
            .overflow_hidden()
            .bg(theme::c(theme::PANEL))
            // 表头带：标题 + 筛选 + 搜索合在一条浅底色的带子里，
            // 和下面的内容用一根细线分开（不再是三层各自一张卡片）
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .bg(theme::c(theme::TOOLBAR_BG))
                    .border_b_1()
                    .border_color(theme::c(theme::BORDER))
                    // 第一行：标题 + 右端搜索
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::c(theme::TEXT))
                                    .child("解析结果"),
                            )
                            .child(div().flex_1())
                            .child(search_group),
                    )
                    // 第二行：筛选项
                    .child(filters),
            )
            // 中间这层必须是 flex 容器：里面那个滚动框靠 `flex_1 + min_h_0`
            // 才拿得到「剩下多少高度」。少了这两句它会按内容撑开，
            // 滚动条永远不出现 —— 卡片一多就滚不动了。
            .child(div().flex().flex_col().flex_1().min_h_0().p_2().child(body))
            // 页脚：条数 / 筛选说明，顺带把键位提示放这儿（表头已经够挤了）
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py(px(6.))
                    .border_t_1()
                    .border_color(theme::c(theme::BORDER))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(11.))
                            .text_color(theme::c(theme::MUTED))
                            .child(summary),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(10.))
                            .text_color(theme::c(theme::HINT_TEXT))
                            .child("↑↓ 切换 · 空格标记 · F1 帮助"),
                    ),
            )
    }

    /// 筛选项那一排（全部 / 出问题 / 已标记 …）。
    pub(crate) fn parser_filter_row(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let mut filters = div().flex().flex_wrap().items_center().gap_1().child(
            div()
                .mr_1()
                .text_size(px(11.))
                .text_color(theme::c(theme::MUTED))
                .child("筛选"),
        );
        for filter in Filter::options() {
            let active = self.parser.filter == filter;
            filters = filters.child(
                widgets::chip(
                    SharedString::from(format!("filter-{}", filter.label())),
                    filter.label(),
                    active,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.parser.filter = filter;
                    this.apply_filter(cx);
                })),
            );
        }
        filters
    }

    /// 结果区右上角的搜索框 + 清空按钮。
    pub(crate) fn parser_search_group(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let search_wrap = div()
            .w(px(200.))
            .flex_shrink()
            .h(px(26.))
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .rounded(px(13.))
            .bg(theme::c(theme::PANEL))
            .overflow_hidden()
            .cursor_text()
            .child(
                self.parser
                    .search
                    .element_focused("parser-search", self.focus == FocusTarget::ParserSearch),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    this.focus_editor(FocusTarget::ParserSearch, ev.position, window, cx);
                }),
            )
            .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                this.parser.search.scroll_by(-scroll_lines(ev));
                cx.notify();
            }));

        // 标题行右侧只放搜索；筛选项单独一行（放得下就一行，放不下自己换行）
        div()
            .flex()
            .items_center()
            .gap_1()
            .flex_none()
            .child(search_wrap)
            .child(widgets::tool("btn-clear-search", "✕").on_click(cx.listener(
                |this, _, _, cx| {
                    this.parser.search.clear();
                    this.apply_filter(cx);
                },
            )))
    }

    /// 结果区主体：极速模式是一个大文本框，普通模式是虚拟滚动的卡片流。
    pub(crate) fn parser_results_body(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.parser.fast_mode() {
            return div()
                .flex_1()
                .min_h_0()
                .rounded_sm()
                .bg(theme::c(theme::SHEET_BG))
                .overflow_hidden()
                .cursor_text()
                .child(
                    self.parser
                        .fast
                        .element_focused("parser-fast", self.focus == FocusTarget::ParserInput),
                )
                .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                    this.parser.fast.scroll_by(-scroll_lines(ev));
                    cx.notify();
                }))
                .into_any_element();
        }
        self.parser_card_list(cx).into_any_element()
    }

    /// 卡片流（虚拟滚动）：只渲染视口附近那几张，其余用等高占位撑着。
    pub(crate) fn parser_card_list(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        // 子元素排好版之后把每张卡的真实高度量回来：估高只是权宜，
        // 一张差半像素、一百多张滚到底就能把最后一张裁掉半截。
        // 这里只写数据、不触发重绘（下一帧算高度时自然用上）。
        let entity = cx.entity();
        let mut list = div()
            .flex()
            .flex_col()
            .p_1()
            .on_children_prepainted(move |bounds, _window, cx| {
                let heights: Vec<f32> = bounds.iter().map(|b| f32::from(b.size.height)).collect();
                entity.update(cx, |this, _| this.parser.absorb_measured(&heights));
            })
            .id("parser-cards");
        if self.parser.visible.is_empty() {
            list = list.child(widgets::empty_block(
                "还没有解析结果",
                "右侧输入区每行填一个编号，然后按 Ctrl+Enter 或点「解析」",
            ));
        }
        // 只渲染视口附近那几张（几百条时不再每帧布局几百个卡片）；
        // 其余用等高占位撑着，保证子元素下标 == visible 下标。
        let (start, end) = self.card_window();
        for position in 0..self.parser.visible.len() {
            let Some(&record_index) = self.parser.visible.get(position) else {
                continue;
            };
            let Some(record) = self.parser.records.get(record_index) else {
                continue;
            };
            if position < start || position >= end {
                list = list.child(
                    div()
                        .h(px(self.parser.row_height(position)))
                        .mb(px(CARD_GAP))
                        .flex_none(),
                );
                continue;
            }
            let focused = self.parser.cards_focus == Some(record_index);
            let card = widgets::record_card(record_index, record, focused);
            list = list.child(
                div()
                    .id(SharedString::from(format!("card-{}", record_index)))
                    .flex_none()
                    .mb(px(CARD_GAP))
                    .cursor_pointer()
                    .child(card)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.parser_focus_card(record_index, cx);
                        this.toggle_record(record_index, window, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _, _, cx| {
                            this.jump_to_catalog(record_index, cx);
                        }),
                    ),
            );
        }
        // 列表 + 自绘滚动条并排：条是占地方的（不盖内容），
        // 否则按条的那一下会顺带选中下面的卡片
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("parser-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.parser.list_scroll)
                    .rounded_sm()
                    // 底色比卡片暗一档：白卡片才浮得起来（深色下同理，卡片更亮）
                    .bg(theme::c(theme::BG))
                    // 虚拟化后「渲染哪几张」是在 render 阶段算的，
                    // 光靠框架滚一滚只会重绘旧切片，得主动要求重算一次。
                    .on_scroll_wheel(cx.listener(|_, _: &ScrollWheelEvent, _, cx| {
                        cx.notify();
                    }))
                    .child(list),
            )
            .child(
                widgets::scroll_bar("parser-scroll-bar", &self.parser.list_scroll, true)
                    // 不声明 flex_none 的话，这 10px 会被列表挤成 0 宽（看不见条）
                    .flex_none()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                            let handle = this.parser.list_scroll.clone();
                            this.scroll_bar_press(handle, true, ev, cx);
                        }),
                    ),
            )
    }

    /// 结果区与输入栏之间的分隔条：按住左右拖动改输入栏宽度（原版 PanedWindow 那根）。
    /// 视觉是 6px 细线，命中区加宽到 14px，鼠标不用精确压线。
    pub(crate) fn input_divider(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let dragging = self.parser.drag_start.is_some();
        div()
            .w(px(14.))
            .flex_none()
            .flex()
            .justify_center()
            .cursor(gpui::CursorStyle::ResizeLeftRight)
            .child(
                div()
                    .w(px(6.))
                    .h_full()
                    .rounded_sm()
                    .bg(theme::c(if dragging {
                        theme::ACCENT
                    } else {
                        theme::BORDER
                    }))
                    .hover(|s| s.bg(theme::c(theme::ACCENT))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    this.parser.drag_start =
                        Some((f32::from(ev.position.x), this.parser.input_width));
                    cx.notify();
                }),
            )
    }

    /// 拖分隔条：窗口级鼠标移动（只更新宽度，不做命中判断）。
    pub fn drag_divider(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some((start_x, start_width)) = self.parser.drag_start else {
            return;
        };
        // 分隔条在输入栏左侧：鼠标往左拖 → 输入栏变宽
        let max =
            (self.view_w - self.sidebar_w() - crate::state::CONTENT_PAD - RESULT_MIN_W - DIVIDER_W)
                .clamp(INPUT_WIDTH_MIN, INPUT_WIDTH_MAX);
        self.parser.input_width = (start_width - (x - start_x)).clamp(INPUT_WIDTH_MIN, max);
        cx.notify();
    }

    /// 输入栏当前的**有效**宽度：配置里存的是像素，窗口变窄时必须让位给
    /// 结果列表，否则结果区会被挤成一条竖缝（文字只能一个字一行地竖排）。
    pub(crate) fn effective_input_width(&self) -> f32 {
        let avail = (self.view_w - self.sidebar_w() - crate::state::CONTENT_PAD).max(360.0);
        let max = (avail - RESULT_MIN_W - DIVIDER_W).max(INPUT_WIDTH_MIN);
        self.parser.input_width.min(max)
    }

    pub(crate) fn parser_input_pane(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let width = self.effective_input_width();
        let lines = self
            .parser
            .input
            .text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count();
        div()
            .flex()
            .flex_col()
            .w(px(width))
            .flex_none()
            .min_h_0()
            .p_2()
            .gap_2()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .rounded_md()
            .overflow_hidden()
            .bg(theme::c(theme::PANEL))
            // 标题行：左边说这是什么，右边把这个「待解析行数」报出来
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::c(theme::TEXT))
                                    .child("输入编号"),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme::c(theme::MUTED))
                                    .child("每行一个，可带备注"),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .h(px(18.))
                            .px(px(7.))
                            .flex()
                            .items_center()
                            .rounded(px(9.))
                            .bg(theme::c(theme::ACCENT_SOFT))
                            .text_size(px(10.))
                            .text_color(theme::c(theme::ACCENT))
                            .child(format!("{lines} 行")),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .rounded_sm()
                    .bg(theme::c(theme::SHEET_BG))
                    .overflow_hidden()
                    .cursor_text()
                    .child(
                        self.parser.input.element_focused(
                            "parser-input",
                            self.focus == FocusTarget::ParserInput,
                        ),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                            this.focus_editor(FocusTarget::ParserInput, ev.position, window, cx);
                        }),
                    )
                    .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                        this.parser.input.scroll_by(-scroll_lines(ev));
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::HINT_TEXT))
                    .child("Ctrl+Enter 解析 · Ctrl+I 收起"),
            )
    }
}
