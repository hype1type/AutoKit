//! `CarreApp` 里「settings」这一块（从 parser.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 把 `from` 这个字段挪到第 `to` 个位置（拖动排序用）。
    pub fn move_field(&mut self, from: &str, to: usize, cx: &mut Context<Self>) {
        let Some(start) = self.parser.field_order.iter().position(|f| f == from) else {
            return;
        };
        if start == to {
            return;
        }
        let item = self.parser.field_order.remove(start);
        let target = to.min(self.parser.field_order.len());
        self.parser.field_order.insert(target, item);
        cx.notify();
    }

    pub fn field_config_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let order = self.parser.field_order.clone();
        let mut list = div()
            .id("field-list")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap_1();
        for (index, field) in order.iter().enumerate() {
            let checked = self.parser.checked.get(field).copied().unwrap_or(false);
            list = list.child(self.field_order_row(index, field.clone(), checked, cx));
        }

        let body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(widgets::hint("左侧勾选要输出的字段，右侧调整顺序"))
            .child(list)
            .child(self.field_config_footer(cx));

        self.overlay_frame("配置输出字段".to_string(), 480.0, body)
    }

    /// 字段清单里的一行：拖把手 + 勾选框 + 四个挪位按钮。
    pub(crate) fn field_order_row(
        &mut self,
        index: usize,
        field: String,
        checked: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let field_owned = field.clone();
        let field_for_drag = field.clone();
        div()
            .id(SharedString::from(format!("field-row-{index}")))
            .flex()
            .items_center()
            .gap_2()
            .px_1()
            .rounded_sm()
            // 拖动排序：按住这一行上下拖，落到哪一行就插到它前面。
            // 拖动时跟着光标走的是一个小药丸（只显示字段名）。
            .on_drag(field_for_drag, |field, _offset, _window, cx| {
                cx.new(|_| FieldDragChip(SharedString::from(field.clone())))
            })
            .on_drop::<String>(cx.listener(move |this, dragged: &String, _window, cx| {
                this.move_field(dragged, index, cx)
            }))
            .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
            .child(
                // 拖动把手：四道横线，提示「这里能拖」
                div()
                    .w(px(12.))
                    .flex_none()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::HINT_TEXT))
                    .child("⠿"),
            )
            .child(
                widgets::checkbox(SharedString::from(format!("fld-{index}")), field, checked)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let current = this
                            .parser
                            .checked
                            .get(&field_owned)
                            .copied()
                            .unwrap_or(false);
                        this.parser.checked.insert(field_owned.clone(), !current);
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(self.field_move_buttons(index, cx))
    }

    /// ▲ / ▼ / 顶 / 底 四个挪位按钮。
    pub(crate) fn field_move_buttons(&mut self, index: usize, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                widgets::button(SharedString::from(format!("up-{index}")), "▲").on_click(
                    cx.listener(move |this, _, _, cx| {
                        if index > 0 {
                            this.parser.field_order.swap(index, index - 1);
                            cx.notify();
                        }
                    }),
                ),
            )
            .child(
                widgets::button(SharedString::from(format!("down-{index}")), "▼").on_click(
                    cx.listener(move |this, _, _, cx| {
                        if index + 1 < this.parser.field_order.len() {
                            this.parser.field_order.swap(index, index + 1);
                            cx.notify();
                        }
                    }),
                ),
            )
            .child(
                widgets::button(SharedString::from(format!("top-{index}")), "顶").on_click(
                    cx.listener(move |this, _, _, cx| {
                        let item = this.parser.field_order.remove(index);
                        this.parser.field_order.insert(0, item);
                        cx.notify();
                    }),
                ),
            )
            .child(
                widgets::button(SharedString::from(format!("bottom-{index}")), "底").on_click(
                    cx.listener(move |this, _, _, cx| {
                        let item = this.parser.field_order.remove(index);
                        this.parser.field_order.push(item);
                        cx.notify();
                    }),
                ),
            )
    }

    /// 字段配置底部：保存 / 取消 / 全选 / 默认 / 全不选。
    pub(crate) fn field_config_footer(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                widgets::primary_button("fields-ok", "保存").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.save_full_config();
                        this.parser.show_fields = false;
                        this.set_status("字段配置已保存");
                        cx.notify();
                    },
                )),
            )
            .child(
                widgets::button("fields-cancel", "取消").on_click(cx.listener(|this, _, _, cx| {
                    this.parser.show_fields = false;
                    cx.notify();
                })),
            )
            .child(
                widgets::button("fields-all", "全选").on_click(cx.listener(|this, _, _, cx| {
                    for field in all_fields() {
                        this.parser.checked.insert(field.to_string(), true);
                    }
                    cx.notify();
                })),
            )
            .child(
                widgets::button("fields-default", "默认").on_click(cx.listener(
                    |this, _, _, cx| {
                        for field in all_fields() {
                            let on = DEFAULT_FIELDS.contains(&field);
                            this.parser.checked.insert(field.to_string(), on);
                        }
                        cx.notify();
                    },
                )),
            )
            .child(
                widgets::button("fields-none", "全不选").on_click(cx.listener(|this, _, _, cx| {
                    for field in all_fields() {
                        this.parser.checked.insert(field.to_string(), false);
                    }
                    cx.notify();
                })),
            )
            .child(div().flex_1())
            .child(widgets::hint("▲▼ 挪一格 · 顶/底 直接到首尾"))
    }

    pub fn dup_settings_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let dup = self.parser.enable_dup_check;
        let auto = self.parser.auto_add_history;
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                widgets::checkbox("dup-check", "启用查重（比对历史库与本次输入）", dup).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.parser.enable_dup_check = !this.parser.enable_dup_check;
                        cx.notify();
                    }),
                ),
            )
            .child(
                widgets::checkbox("auto-history", "解析后把新编号写入历史库", auto).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.parser.auto_add_history = !this.parser.auto_add_history;
                        cx.notify();
                    }),
                ),
            )
            .child(widgets::hint("查重口径：归一化编号（去空格 + 转大写）"))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        widgets::primary_button("dup-ok", "保存").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.save_full_config();
                                this.parser.show_dup_settings = false;
                                this.set_status("查重设置已保存");
                                cx.notify();
                            },
                        )),
                    )
                    .child(widgets::button("dup-cancel", "取消").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.parser.show_dup_settings = false;
                            cx.notify();
                        },
                    ))),
            );
        self.overlay_frame("查重设置".to_string(), 420.0, body)
    }

    /// 删掉历史库里的一条。删完立刻落盘（`HistoryManager::remove` 里做的）。
    pub fn history_remove(&mut self, code: &str, cx: &mut Context<Self>) {
        match self.history.remove(code) {
            Ok(true) => self.set_status(format!("已从历史库删掉 {code}")),
            Ok(false) => self.set_status(format!("{code} 本来就不在历史库里")),
            Err(err) => self.set_status(format!("删不掉：{err}")),
        }
        cx.notify();
    }

    pub fn history_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let mut rows: Vec<(String, i64, String, String)> = self
            .history
            .history
            .iter()
            .map(|(code, e)| (code.clone(), e.count, e.first.clone(), e.last.clone()))
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let list = self.history_code_list(rows, cx);
        let body = div()
            .flex()
            .flex_col()
            .min_h_0()
            .gap_2()
            .child(list)
            .child(self.history_overlay_footer(cx));

        self.overlay_frame_max(
            format!("历史编号库（共 {} 条）", self.history.history.len()),
            660.0,
            580.0,
            body,
        )
    }

    /// 历史库清单（表头 + 每条一行）。
    pub(crate) fn history_code_list(
        &mut self,
        rows: Vec<(String, i64, String, String)>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let mut list = div()
            .id("history-list")
            .flex()
            .flex_col()
            // 高度上限而不是 flex_1：弹层的高度由内容决定，flex_1 拿不到
            // 「剩下多少」，行一多就把底下的「关闭」顶出窗口。
            .max_h(px(360.))
            .min_h_0()
            .overflow_y_scroll()
            .gap_1();
        if rows.is_empty() {
            list = list.child(widgets::hint("历史库是空的：解析后会自动记录编号。"));
        } else {
            list = list.child(Self::history_table_head());
        }
        for (code, count, first, last) in rows {
            list = list.child(self.history_code_row(code, count, first, last, cx));
        }
        list
    }

    /// 历史库表头：编号 / 次数 / 首次出现 / 最近出现。
    pub(crate) fn history_table_head() -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_3()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(theme::c(theme::BORDER))
            .text_size(px(11.))
            .text_color(theme::c(theme::MUTED))
            .child(div().w(px(150.)).child("编号"))
            .child(div().w(px(50.)).child("次数"))
            .child(div().w(px(140.)).child("首次出现"))
            .child(div().flex_1().child("最近出现"))
            .child(div().w(px(22.)).child(""))
    }

    /// 历史库里的一条编号。
    pub(crate) fn history_code_row(
        &mut self,
        code: String,
        count: i64,
        first: String,
        last: String,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let code_for_remove = code.clone();
        div()
            .flex()
            .items_center()
            .gap_3()
            .px_2()
            .py_1()
            .rounded_sm()
            .bg(theme::c(theme::SHEET_BG))
            .child(
                div()
                    .w(px(150.))
                    .flex_none()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(theme::FONT_MONO)
                    .child(code),
            )
            .child(div().w(px(50.)).flex_none().child(format!("×{}", count)))
            .child(
                div()
                    .w(px(140.))
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(first),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(last),
            )
            // 一条条删：历史库是「打错一个也照记」的流水，
            // 清空太重、留着又碍眼
            .child(
                widgets::tool(
                    SharedString::from(format!("history-del-{code_for_remove}")),
                    "×",
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| this.history_remove(&code_for_remove, cx)),
                ),
            )
    }

    /// 底部：清空历史库 / 关闭。
    pub(crate) fn history_overlay_footer(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                widgets::button("history-clear", "清空历史库").on_click(cx.listener(
                    |this, _, window, cx| {
                        let answer = rfd::MessageDialog::new()
                            .set_title("确认")
                            .set_description("确定要清空历史编号库吗？此操作不可撤销。")
                            .set_buttons(rfd::MessageButtons::YesNo)
                            .show();
                        window.activate_window();
                        if answer == rfd::MessageDialogResult::Yes {
                            if let Err(err) = this.history.clear() {
                                this.set_status(format!("清空失败：{}", err));
                            } else {
                                this.set_status("历史库已清空");
                            }
                        }
                        cx.notify();
                    },
                )),
            )
            .child(
                widgets::button("history-close", "关闭").on_click(cx.listener(|this, _, _, cx| {
                    this.parser.show_history = false;
                    cx.notify();
                })),
            )
    }
}
