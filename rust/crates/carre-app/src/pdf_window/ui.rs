//! `CarreApp` 里「ui」这一块（从 pdf_window.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl PdfWindow {
    pub(crate) fn header(&self, cx: &mut Context<Self>) -> gpui::Div {
        let file = self
            .path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| self.path.display().to_string());
        let pages = if self.pages > 0 {
            format!("（{} 页）", self.pages)
        } else {
            String::new()
        };
        let can_prev = self.index > 0;
        let can_next = self.pages > 0 && self.index + 1 < self.pages;

        let nav = self.header_nav(can_prev, can_next, cx);
        let view = self.header_view(cx);

        div()
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_2()
            .bg(theme::c(theme::PANEL))
            .border_b_1()
            .border_color(theme::c(theme::BORDER))
            .child(self.header_title_row(&file, &pages, cx))
            .child(div().flex().flex_wrap().items_center().gap_1().child(nav))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(view)
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme::c(theme::MUTED))
                            .child(self.page_line()),
                    ),
            )
    }

    /// 标题行：编号·名称 + 文件名（页数）+ 打开 / 关闭。
    pub(crate) fn header_title_row(
        &self,
        file: &str,
        pages: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .child(format!("{} · {}", self.code, self.name)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(format!("{file}{pages}")),
            )
            .child(
                widgets::tool("pdf-open", "打开 PDF…")
                    .on_click(cx.listener(|this, _, _, cx| this.pick_file(cx))),
            )
            .child(
                widgets::tool("pdf-close", "关闭")
                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
            )
    }

    /// 翻页与页次校准那几个按钮。
    pub(crate) fn header_nav(
        &self,
        can_prev: bool,
        can_next: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                widgets::tool("pdf-prev", "◀ 上一页")
                    .when(!can_prev, |this| this.opacity(0.4))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.index > 0 {
                            this.goto(this.index - 1, cx);
                        }
                    })),
            )
            .child(
                div()
                    .px_2()
                    .text_size(px(12.))
                    .font_family(theme::FONT_MONO)
                    .child(format!("PDF {}", self.index + 1)),
            )
            .child(
                widgets::tool("pdf-next", "下一页 ▶")
                    .when(!can_next, |this| this.opacity(0.4))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.goto(this.index + 1, cx);
                    })),
            )
            .child(tool_gap())
            .child(
                widgets::tool("pdf-target", "回到页次").on_click(cx.listener(|this, _, _, cx| {
                    match pdf::index_of_page(this.page_no, this.offset, this.pages) {
                        Some(index) => {
                            this.goto(index, cx);
                            this.status = this.page_line();
                        }
                        None => {
                            this.status = "这个编号没有页次，或者页次落在文件外面".to_string();
                            cx.notify();
                        }
                    }
                })),
            )
            .child(
                widgets::tool("pdf-cal", "对齐到本页")
                    .on_click(cx.listener(|this, _, _, cx| this.calibrate(cx))),
            )
            .child(
                widgets::tool("pdf-off-minus", "偏移 −")
                    .on_click(cx.listener(|this, _, _, cx| this.nudge_offset(-1, cx))),
            )
            .child(
                widgets::tool("pdf-off-plus", "偏移 ＋")
                    .on_click(cx.listener(|this, _, _, cx| this.nudge_offset(1, cx))),
            )
    }

    /// 缩放 / 旋转那一组。
    pub(crate) fn header_view(&self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                widgets::tool("pdf-fit", "整页").on_click(cx.listener(|this, _, _, cx| {
                    this.fit_page = true;
                    this.fitted_view = (0.0, 0.0);
                    this.pane.fit();
                    cx.notify();
                })),
            )
            .child(
                widgets::tool("pdf-zout", "－").on_click(cx.listener(|this, _, _, cx| {
                    this.fit_page = false;
                    this.pane.zoom_by(-1);
                    cx.notify();
                })),
            )
            .child(
                widgets::tool("pdf-zin", "＋").on_click(cx.listener(|this, _, _, cx| {
                    this.fit_page = false;
                    this.pane.zoom_by(1);
                    cx.notify();
                })),
            )
            .child(
                widgets::tool("pdf-rot", "旋转").on_click(cx.listener(|this, _, _, cx| {
                    if this.rects.is_empty() {
                        this.pane.rotate();
                        this.status = "已顺着时针转 90°".to_string();
                    } else {
                        this.status =
                            "先清空裁剪框再旋转（转了之后框的位置就对不上了）".to_string();
                    }
                    cx.notify();
                })),
            )
            .child(widgets::tool_sep())
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::HINT_TEXT))
                    .whitespace_nowrap()
                    .child("滚轮翻页 · Ctrl+滚轮缩放"),
            )
    }

    pub(crate) fn panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let slots = self.panel_slots(cx);
        let list = self.panel_rect_list(cx);
        let busy = self.attaching;

        div()
            .w(px(PANEL_W))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .bg(theme::c(theme::PANEL))
            .border_l_1()
            .border_color(theme::c(theme::BORDER))
            .child(widgets::section_title("挂到哪个槽位"))
            .child(slots)
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(format!("已框 {} 块", self.rects.len())),
            )
            .child(
                div()
                    .id("pdf-rect-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(list),
            )
            .child(
                widgets::primary_button(
                    "pdf-attach",
                    if busy {
                        "正在合成…"
                    } else {
                        "生成并挂图"
                    },
                )
                .on_click(cx.listener(|this, _, _, cx| this.start_attach(cx))),
            )
            .child(self.panel_buttons(cx))
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::HINT_TEXT))
                    .child("左键拖＝框区域 · 右键拖＝移动画面 · 滚轮＝缩放 · ←/→ 翻页"),
            )
    }

    /// 槽位选择那一排（带各自的颜色点）。
    pub(crate) fn panel_slots(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut slots = div().flex().flex_wrap().gap_1();
        for (index, slot) in SLOTS.iter().enumerate() {
            let active = self.slot == index;
            let count = self.slot_count(index);
            let label = if count > 0 {
                format!("{slot} {count}")
            } else {
                slot.to_string()
            };
            let color: gpui::Hsla = gpui::rgb(theme::crop_color(index + 1)).into();
            slots = slots.child(
                div()
                    .id(SharedString::from(format!("pdf-slot-{index}")))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(if active {
                        color
                    } else {
                        theme::c(theme::BORDER)
                    })
                    .bg(if active {
                        color.opacity(0.16)
                    } else {
                        theme::c(theme::PANEL)
                    })
                    .text_size(px(12.))
                    .cursor_pointer()
                    .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(color))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.slot = index;
                        this.status = format!("之后框的区域归到「{}」", SLOTS[index]);
                        cx.notify();
                    })),
            );
        }
        slots
    }

    /// 已框区域的清单（每行可单独删）。
    pub(crate) fn panel_rect_list(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut list = div().flex().flex_col().gap_1();
        if self.rects.is_empty() {
            list = list.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::HINT_TEXT))
                    .child("在页面上拖出要裁的区域；同一槽位的多块会上下拼成一张图"),
            );
        }
        for (index, rect) in self.rects.iter().enumerate() {
            let page = rect.page + 1;
            let color: gpui::Hsla = gpui::rgb(theme::crop_color(rect.slot + 1)).into();
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .py(px(2.))
                    .child(div().w(px(3.)).h(px(12.)).rounded_full().bg(color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_size(px(11.))
                            .child(format!(
                                "P{} · {} · {}×{}",
                                page, SLOTS[rect.slot], rect.w as u32, rect.h as u32
                            )),
                    )
                    .child(
                        widgets::tool(SharedString::from(format!("pdf-rect-{index}")), "×")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if index < this.rects.len() {
                                    this.rects.remove(index);
                                    this.status = format!("已删掉第 {} 块", index + 1);
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        list
    }

    /// 撤销 / 清空。
    pub(crate) fn panel_buttons(&self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .gap_1()
            .child(
                widgets::button("pdf-undo", "撤销").on_click(cx.listener(|this, _, _, cx| {
                    if let Some(rect) = this.rects.pop() {
                        this.status = format!("已撤回一块（{}）", SLOTS[rect.slot]);
                    } else {
                        this.status = "还没有框过区域".to_string();
                    }
                    cx.notify();
                })),
            )
            .child(
                widgets::button("pdf-clear", "清空").on_click(cx.listener(|this, _, _, cx| {
                    this.rects.clear();
                    this.status = "已清空裁剪框".to_string();
                    cx.notify();
                })),
            )
    }

    /// 每帧先把「该加载 / 该渲染 / 该重算适应」这些副作用做掉，再画。
    pub(crate) fn sync_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            self.focus.focus(window);
        }
        // 首帧才拿得到窗口句柄：后台任务靠它回到**这个**窗口（不是主窗口）
        self.handle = Some(window.window_handle());
        self.dpi = window.scale_factor();

        let title = format!("{} · PDF 取图 · {}", APP_TITLE, self.code);
        if self.title != title {
            self.title = title.clone();
            window.set_window_title(&title);
        }

        if self.doc.is_none() && !self.loading && self.error.is_none() {
            self.start_load(cx);
        }
        if self.doc.is_some() && self.rendered != Some(self.index) {
            self.start_render(cx);
        }

        // 「整页适应」：画布尺寸变了就重算一次（只在尺寸变时算，不然每帧都在改 zoom）
        let bounds = self.pane.bounds.get();
        let (view_w, view_h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        if self.fit_page && (view_w, view_h) != self.fitted_view && view_w > 8.0 && view_h > 8.0 {
            self.fitted_view = (view_w, view_h);
            self.apply_fit_page();
        }
        // 纹理按屏幕物理像素重建（PDF 位图常常 1500×2000，不降采样会一直缩略图糊）
        self.pane.ensure_display_texture(view_w, self.dpi);
    }

    /// 画布：页面 + 标记 + 加载提示，左键框选、右键平移、滚轮缩放。
    pub(crate) fn canvas_area(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let marks = self.marks();
        let element = self.pane.element("pdf-canvas", marks);
        let badges = self.badges(cx);
        let has_page = self.pane.has_image();
        let dragging = self.pane.pan_drag.is_some();
        let hint = if let Some(err) = self.error.clone() {
            err
        } else if !has_page {
            if self.loading {
                "正在打开 PDF…".to_string()
            } else if self.rendering.is_some() {
                format!("正在渲染第 {} 页…", self.index + 1)
            } else {
                "还没有页面".to_string()
            }
        } else {
            String::new()
        };

        div()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .m_2()
            .rounded_sm()
            .overflow_hidden()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::TOOLBAR_BG))
            .cursor(if dragging {
                gpui::CursorStyle::ClosedHand
            } else {
                gpui::CursorStyle::Crosshair
            })
            .child(element)
            .children(badges)
            .children((!hint.is_empty()).then(|| {
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px_6()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child(hint)
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    if !this.pane.has_image() {
                        return;
                    }
                    // 不跟踪光标十字线：手册页上面横一道竖一道地压着，
                    // 反倒看不清要框的那根线（目录里那张图靠十字线对位才需要）
                    this.pane.begin_crop(ev.position);
                    cx.notify();
                }),
            )
            // 右键拖 = 移动画面（左键已经被「框区域」占了）
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    if !this.pane.has_image() {
                        return;
                    }
                    this.pane.begin_pan(ev.position);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.drag_move(f32::from(ev.position.x), f32::from(ev.position.y)) {
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| this.end_drag(cx)),
            )
            .on_scroll_wheel(cx.listener(|this, ev: &gpui::ScrollWheelEvent, _, cx| {
                if !this.pane.has_image() {
                    return;
                }
                this.pane.wheel(ev.delta, ev.modifiers);
                cx.notify();
            }))
    }

    /// 底部一行：状态 + 右侧提示。
    pub(crate) fn status_bar(&self) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_1()
            .text_size(px(11.))
            .text_color(theme::c(theme::MUTED))
            .bg(theme::c(theme::PANEL))
            .border_t_1()
            .border_color(theme::c(theme::BORDER))
            .child(div().flex_none().child(self.status.clone()))
            .child(div().flex_1())
            .child(div().flex_none().child(self.pane.note.clone()))
    }
}
