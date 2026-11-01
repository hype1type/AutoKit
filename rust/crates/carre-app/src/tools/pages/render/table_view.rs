//! `CarreApp` 里「table_view」这一块（从 render.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 表：编辑态是「一行一个输入框」，只读态还是排好的表格。
    ///
    /// 列不固定（模板只说「这页要一张表」）时，表头那一格本身就是输入框：
    /// 改名、每列后面的「×」、末尾的「＋ 列」，改的都是**这一条**的列 ——
    /// 同一条模板下，这条三列、那条五列，互不影响。
    /// 渲染一张表要用到的全部「算好的东西」。
    ///
    /// 以前这些值散在 `page_table_view` 的几百行里，改一处得上下翻；现在统一
    /// 在 `table_view()` 里算完，下面几个渲染函数只读不写。
    pub(crate) fn page_table_view(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(tv) = self.table_view() else {
            return div().into_any_element();
        };
        let header = self.table_header_row(&tv, cx);

        let body = if tv.editing {
            // 行键 chips 放在表上面：新建条目第一眼就看见「这一条按哪列对行」。
            // 列不固定时这一行同时也是「改列名的地方」（表头就在上面）。
            let mut body = self.table_edit_grid(&tv, header, cx);
            if let Some(key_row) = self.table_key_chips(&tv, cx) {
                body = div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .w_full()
                    .child(key_row)
                    .child(body);
            }
            // 这一条自己的展示偏好（整栏 / 列宽 / 行高 / 对齐 / 自适应列宽）
            let settings = self.page_table_settings_bar(&tv, cx);
            div()
                .flex()
                .flex_col()
                .gap_1()
                .w_full()
                .child(settings)
                .child(body)
        } else {
            self.table_readonly_grid(&tv, header, cx)
        };

        self.table_scroll_wrap(body, cx)
    }

    /// 把渲染一张表需要的值一次算好：列、列宽、行键、展示偏好。
    ///
    /// 返回 `None` 表示这一页没有模板 / 模板没有表 —— 调用方直接渲染空。
    pub(crate) fn table_view(&self) -> Option<TableView> {
        let template = self.page_tool.template.clone()?;
        let def = template.table.clone()?;

        let editing = self.page_tool.editing;
        let open_cols = def.columns_open();
        let show_grid = def.show_grid;
        // 只读要拿存下来的那条；编辑一律看草稿
        let entry = self.page_tool.active_id.clone().and_then(|id| {
            self.page_tool
                .current
                .as_ref()
                .and_then(|page| page.entry(&id))
                .cloned()
        });

        let TablePrefs {
            full_width,
            col_width,
            row_height,
            align,
            auto_width,
        } = table_prefs(&def, entry.as_ref(), self.page_tool.draft.as_ref(), editing);

        // 这一条实际的列：编辑态读草稿（列不固定时就是这一条自己的列），
        // 只读态读条目里存下来的。模板固定列时两边都是模板那份。
        let columns = table_columns(
            editing,
            open_cols,
            &def,
            &template,
            entry.as_ref(),
            self.page_tool.draft.as_ref(),
        );

        let needs = column_needs(
            &columns,
            editing,
            entry.as_ref(),
            self.page_tool.draft.as_ref(),
        );
        let widths = carre_core::layout::table_widths(
            &columns,
            &needs,
            carre_core::layout::WidthOpts {
                col_width,
                auto_width,
                editing,
                open_cols,
            },
        );
        let total = carre_core::layout::content_width(&widths);

        // 这一条实际按哪一列对行：模板定死的优先，否则看这一条自己挑的。
        let entry_key = if editing {
            self.page_tool
                .draft
                .as_ref()
                .map(|draft| draft.key_column.clone())
                .unwrap_or_default()
        } else {
            entry
                .as_ref()
                .map(|item| item.key_column.clone())
                .unwrap_or_default()
        };
        let key_now = entry_key.trim().to_string();
        let key_effective = def.effective_key_column_in(&columns, &key_now);

        Some(TableView {
            def,
            editing,
            open_cols,
            show_grid,
            columns,
            widths,
            total,
            full_width,
            col_width,
            row_height,
            align,
            auto_width,
            key_now,
            key_effective,
            entry,
        })
    }

    /// 表头：编辑态且列不固定时，每格是一个「列名」输入框，后面跟一个删列按钮；
    /// 其余时候就是一行字（列名 / 表头）。
    ///
    /// 这里**不能**再写 px_2：外层那个表头行已经有 px_2 了，再叠一层会让表头
    /// 比数据行右移 8px —— 看着就是「表头和下面几行不一样宽」。
    pub(crate) fn table_header_row(&mut self, tv: &TableView, cx: &mut Context<Self>) -> gpui::Div {
        let mut header = div().flex().items_center().gap_2();
        let picked_col = self.page_tool.table_col;
        for (index, column) in tv.columns.iter().enumerate() {
            let is_key = !column.key.is_empty() && column.key == tv.key_effective;
            let is_last = index + 1 == tv.columns.len();
            let mut cell = div()
                .w(px(tv.widths[index]))
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .px_1()
                .overflow_hidden()
                // 整列高亮：表头这一格也跟着染色，一眼看出点的是哪一列
                .when(picked_col == Some(index), |d| {
                    d.bg(theme::c(theme::SELECTION_BG)).rounded_xs()
                })
                // 竖线：表头格与格之间也跟数据行一样分栏（最后一列靠外框收边）
                .when(tv.show_grid && !is_last, |d| {
                    d.border_r_1().border_color(theme::c(theme::BORDER))
                });
            if tv.editing && tv.open_cols {
                cell = cell.child(self.table_col_name_editor(index, cx)).child(
                    widgets::tool(SharedString::from(format!("table-col-rm-{index}")), "×")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.page_table_remove_column(index, cx)
                        })),
                );
            } else {
                cell = cell.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(11.))
                        .when(is_key, |d| d.font_weight(gpui::FontWeight::MEDIUM))
                        .text_color(theme::c(theme::MUTED))
                        .child(if column.key.trim().is_empty() {
                            "（列名）".to_string()
                        } else {
                            column.header_text()
                        }),
                );
            }
            header = header.child(cell);
        }
        if tv.editing && tv.open_cols {
            header = header.child(
                widgets::tool("table-add-col", "＋ 列")
                    .on_click(cx.listener(|this, _, _, cx| this.page_table_add_column(cx))),
            );
        }
        header
    }

    /// 表头里那一格「列名」输入框（列不固定时才有）。
    pub(crate) fn table_col_name_editor(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let focused = self.focus == FocusTarget::TableColName(index);
        let element = self
            .page_tool
            .draft
            .as_ref()
            .and_then(|draft| draft.table_cols.get(index))
            .map(|editor| {
                editor.element_focused(SharedString::from(format!("table-col-{index}")), focused)
            })
            .unwrap_or_else(|| div().id(SharedString::from(format!("table-col-empty-{index}"))));
        div()
            .flex_1()
            .min_w_0()
            .h(px(22.))
            .px_1()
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
                cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                    this.focus_editor(FocusTarget::TableColName(index), ev.position, window, cx);
                }),
            )
    }

    /// 「这一条按哪列对行」那排 chips：只有模板把行键留空（不固定的表）时才出现，
    /// 而且只在编辑态。
    pub(crate) fn table_key_chips(
        &mut self,
        tv: &TableView,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        if !tv.editing || tv.def.key_fixed() || tv.columns.is_empty() {
            return None;
        }
        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child("这一条按哪列对行"),
            );
        for (index, column) in tv.columns.iter().enumerate() {
            let name = column.header_text();
            if name.trim().is_empty() {
                continue;
            }
            let on = column.key == tv.key_now;
            let key = column.key.clone();
            row = row.child(
                widgets::tool_toggle(SharedString::from(format!("table-key-{index}")), name, on)
                    .on_click(cx.listener(move |this, _, _, cx| this.page_table_set_key(&key, cx))),
            );
        }
        if tv.key_now.is_empty() {
            row = row.child(widgets::hint("没挑就先按第一列对行，不影响填数"));
        }
        Some(row)
    }

    /// 只读表格：直接读文件里存下来的行。
    ///
    /// 宽度：整栏才撑满；非整栏就按列宽总和排（以前写死 w_1_2，列少时右边
    /// 空一大片，看着像表格少画了一半）。
    pub(crate) fn table_readonly_grid(
        &mut self,
        tv: &TableView,
        header: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let rows = tv
            .entry
            .as_ref()
            .and_then(|item| item.table.clone())
            .and_then(|value| value.get("行").and_then(Value::as_array).cloned())
            .unwrap_or_default();

        let picked = self.page_tool.table_row;
        let picked_col = self.page_tool.table_col;
        let mut grid = div()
            .flex()
            .flex_col()
            .when(tv.full_width, |d| d.w_full())
            .min_w(px(tv.total))
            .rounded_sm()
            .when(tv.show_grid, |d| {
                d.border_1().border_color(theme::c(theme::BORDER))
            })
            .child(table_grid_header(header, tv.show_grid));
        if rows.is_empty() {
            grid = grid.child(div().p_2().child(widgets::hint("（这条还没有表数据）")));
        }
        for (index, row) in rows.iter().enumerate() {
            let in_row = picked == Some(index);
            let mut line = table_row_line(index, in_row, tv.show_grid, tv.row_height)
                .on_click(cx.listener(move |this, _, _, cx| this.page_table_pick_row(index, cx)));
            for (col, column) in tv.columns.iter().enumerate() {
                let text = row
                    .get(&column.key)
                    .map(|value| block::as_text(Some(value)))
                    .unwrap_or_default();
                line = line.child(self.table_readonly_cell(
                    index,
                    col,
                    text,
                    (in_row, picked_col == Some(col)),
                    tv,
                    cx,
                ));
            }
            grid = grid.child(line);
        }
        // 行键不是第一列时，说一句 —— 否则看不出这张表按哪一列对行
        if !tv.def.key_fixed() && !tv.key_now.is_empty() && tv.key_effective == tv.key_now {
            grid = div()
                .flex()
                .flex_col()
                .gap_1()
                .w_full()
                .child(widgets::hint(format!("这一条按「{}」对行", tv.key_now)))
                .child(grid);
        }
        grid
    }

    /// 只读表格里的一个格子：十字高亮 + 点一下选中整行整列。
    pub(crate) fn table_readonly_cell(
        &mut self,
        row: usize,
        col: usize,
        text: String,
        picked: (bool, bool),
        tv: &TableView,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let (in_row, in_col) = picked;
        let is_last = col + 1 == tv.columns.len();
        div()
            .id(SharedString::from(format!("page-table-cell-{row}-{col}")))
            .w(px(tv.widths[col]))
            .flex_none()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .flex()
            // 竖线：格与格之间一根细线（最后一列靠外框收边）
            .when(tv.show_grid && !is_last, |d| {
                d.border_r_1().border_color(theme::c(theme::BORDER))
            })
            .when(in_row || in_col, |d| d.bg(theme::c(theme::ACCENT_SOFT)))
            .when(in_row && in_col, |d| d.bg(theme::c(theme::SELECTION_BG)))
            .when(tv.align == carre_core::template::TableAlign::Center, |d| {
                d.justify_center()
            })
            .when(tv.align == carre_core::template::TableAlign::Right, |d| {
                d.justify_end()
            })
            .when(tv.align == carre_core::template::TableAlign::Left, |d| {
                d.justify_start()
            })
            .px_1()
            .text_size(px(12.))
            .when(in_row, |d| d.font_weight(gpui::FontWeight::MEDIUM))
            .cursor_pointer()
            .child(text)
            // 点格子：整行 + 整列一起高亮（stop_propagation 防止冒到行上把纵向清掉）
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.page_table_pick_cell(row, col, cx)
            }))
    }

    /// 编辑表格：行 × 列，一格一个输入框。
    pub(crate) fn table_edit_grid(
        &mut self,
        tv: &TableView,
        header: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let row_count = self
            .page_tool
            .draft
            .as_ref()
            .map(|draft| draft.table.len())
            .unwrap_or(0);
        let active_row = match self.focus {
            FocusTarget::TableCell(row, _) => Some(row),
            _ => self.page_tool.table_row,
        };
        // 编辑态的十字高亮：光标所在列（或只读时点中的列）也一起染色
        let active_col = match self.focus {
            FocusTarget::TableCell(_, col) => Some(col),
            _ => self.page_tool.table_col,
        };
        let mut grid = div()
            .flex()
            .flex_col()
            .w_full()
            .min_w(px(tv.total))
            .rounded_sm()
            .when(tv.show_grid, |d| {
                d.border_1().border_color(theme::c(theme::BORDER))
            })
            .child(table_grid_header(header, tv.show_grid));

        if tv.columns.is_empty() {
            grid = grid.child(div().p_2().child(widgets::hint(
                "这张表还没有列：点上面「＋ 列」定一列，再往里填",
            )));
        } else if row_count == 0 {
            grid = grid.child(
                div()
                    .p_2()
                    .child(widgets::hint("（空表）点下面「＋ 加一行」")),
            );
        }
        for row in 0..row_count {
            let in_row = active_row == Some(row);
            let mut line = div()
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .py_0p5()
                .when(tv.show_grid, |d| {
                    d.border_b_1().border_color(theme::c(theme::BORDER))
                })
                .when(in_row, |d| d.bg(theme::c(theme::ACCENT_SOFT)).rounded_sm());
            for col in 0..tv.columns.len() {
                line = line.child(self.table_edit_cell(row, col, active_col == Some(col), tv, cx));
            }
            line = line.child(
                widgets::tool(SharedString::from(format!("table-del-{row}")), "×").on_click(
                    cx.listener(move |this, _, _, cx| this.page_table_remove_row(row, cx)),
                ),
            );
            grid = grid.child(line);
        }
        grid = grid.child(
            div().p_1().child(
                widgets::button("table-add-row", "＋ 加一行")
                    .on_click(cx.listener(|this, _, _, cx| this.page_table_add_row(cx))),
            ),
        );
        grid
    }

    /// 编辑表格里的一个输入格。
    pub(crate) fn table_edit_cell(
        &mut self,
        row: usize,
        col: usize,
        in_col: bool,
        tv: &TableView,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let focused = self.focus == FocusTarget::TableCell(row, col);
        let element = self
            .page_tool
            .draft
            .as_ref()
            .and_then(|draft| draft.table.get(row))
            .and_then(|cells| cells.get(col))
            .map(|editor| {
                editor.element_focused(SharedString::from(format!("table-{row}-{col}")), focused)
            })
            .unwrap_or_else(|| div().id(SharedString::from(format!("table-empty-{row}-{col}"))));
        div()
            .w(px(tv.widths[col]))
            .flex_none()
            .h(px(24.))
            .border_1()
            .border_color(theme::c(if focused {
                theme::ACCENT
            } else {
                theme::BORDER
            }))
            .rounded_sm()
            .overflow_hidden()
            .cursor_text()
            .when(in_col, |d| d.bg(theme::c(theme::ACCENT_SOFT)))
            .child(element)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                    this.focus_editor(FocusTarget::TableCell(row, col), ev.position, window, cx);
                }),
            )
    }

    /// 这一条的表格展示偏好条：整栏开关 + 列宽 / 行高的步进调节。
    ///
    /// 这些是「这一份数据怎么看」的设置，跟行键一样记在条目上（模板值只是
    /// 新建时的起点）。用 ‹ › 步进而不是输入框：数值都是几到几百，点两下比
    /// 打字快，也省一套焦点状态。
    pub(crate) fn page_table_settings_bar(
        &mut self,
        tv: &TableView,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut bar = div()
            .flex()
            .items_center()
            .gap_1()
            .flex_wrap()
            .px_2()
            .py_1()
            .rounded_sm()
            .bg(theme::c(theme::PANEL))
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child("这一条的表："),
            );
        if tv.editing {
            // 闭包要 move，先把这两个 Copy 的值抄出来（不能把 &TableView 搬进去）
            let full_width = tv.full_width;
            let auto_width = tv.auto_width;
            bar = bar
                .child(
                    widgets::checkbox("entry-table-full", "整栏", full_width).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.page_table_set_full_width(!full_width, cx)
                        }),
                    ),
                )
                .child(
                    widgets::checkbox("entry-table-auto-width", "自适应列宽", auto_width).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.page_table_set_auto_width(!auto_width, cx)
                        }),
                    ),
                )
                // 自适应开着时列宽数值不起作用，就不给步进，免得白点
                .child(if tv.auto_width {
                    div()
                        .flex()
                        .items_center()
                        .text_size(px(11.))
                        .text_color(theme::c(theme::MUTED))
                        .child("列宽按内容")
                        .into_any_element()
                } else {
                    self.table_stepper(
                        "entry-col-width",
                        "列宽",
                        tv.col_width,
                        10.0,
                        Self::page_table_set_col_width,
                        cx,
                    )
                    .into_any_element()
                })
                .child(self.table_stepper(
                    "entry-row-height",
                    "行高",
                    tv.row_height,
                    4.0,
                    Self::page_table_set_row_height,
                    cx,
                ))
                .child(self.table_align_toggles(tv.align, cx));
        } else {
            bar = bar.child(self.table_settings_summary(tv));
        }
        bar
    }

    /// 只读态的偏好摘要：整栏 / 列宽 / 行高 / 对齐 各一句。
    pub(crate) fn table_settings_summary(&self, tv: &TableView) -> gpui::Div {
        let col_label = if tv.col_width > 0.0 {
            format!("列宽 {:.0}", tv.col_width)
        } else {
            "列宽默认".to_string()
        };
        let row_label = if tv.row_height > 0.0 {
            format!("行高 {:.0}", tv.row_height)
        } else {
            "行高默认".to_string()
        };
        let width_label = if tv.auto_width {
            "列宽自适应".to_string()
        } else {
            col_label
        };
        div()
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(11.))
            .text_color(theme::c(theme::TEXT))
            .child(if tv.full_width { "整栏" } else { "非整栏" })
            .child(widgets::hint(format!(
                "{width_label} · {row_label} · 对齐{}",
                tv.align.as_str()
            )))
    }

    /// 一个「‹ 标签 › 回默认」的步进器。
    ///
    /// `set` 是 setter 的函数指针（`page_table_set_col_width` 这一类），
    /// 这样列宽和行高共用一套代码，不用把整段 div 抄两遍。
    pub(crate) fn table_stepper(
        &mut self,
        prefix: &'static str,
        label: &'static str,
        value: f32,
        step: f32,
        set: fn(&mut Self, &str, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let shown = if value > 0.0 {
            format!("{label} {value:.0}")
        } else {
            format!("{label}默认")
        };
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                widgets::tool(SharedString::from(format!("{prefix}-dec")), "‹").on_click(
                    cx.listener(move |this, _, _, cx| {
                        let next = (value - step).max(0.0);
                        set(this, &format!("{next:.0}"), cx)
                    }),
                ),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .px_1()
                    .text_color(theme::c(theme::TEXT))
                    .child(shown),
            )
            .child(
                widgets::tool(SharedString::from(format!("{prefix}-inc")), "›").on_click(
                    cx.listener(move |this, _, _, cx| {
                        let next = value + step;
                        set(this, &format!("{next:.0}"), cx)
                    }),
                ),
            )
            .child(
                widgets::tool(SharedString::from(format!("{prefix}-reset")), "回默认")
                    .on_click(cx.listener(move |this, _, _, cx| set(this, "", cx))),
            )
    }

    /// 「对齐」三个按钮：居左 / 居中 / 居右，只作用于这一条。
    pub(crate) fn table_align_toggles(
        &mut self,
        align: carre_core::template::TableAlign,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        use carre_core::template::TableAlign;
        let mut row = div().flex().items_center().gap_1().child(
            div()
                .text_size(px(11.))
                .text_color(theme::c(theme::MUTED))
                .child("对齐"),
        );
        for (id, label, value) in [
            ("left", "居左", TableAlign::Left),
            ("center", "居中", TableAlign::Center),
            ("right", "居右", TableAlign::Right),
        ] {
            row = row.child(
                widgets::tool_toggle(
                    SharedString::from(format!("entry-align-{id}")),
                    label,
                    align == value,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.page_table_set_align(value, cx))),
            );
        }
        row
    }

    /// 表外面套的那层：限高（按窗口算，不写死）+ 两个方向各一条自绘滚动条。
    ///
    /// 以前写死 `max_h(420)`：窗口一万高也就显示十一行，窗口一小又顶着屏幕外；
    /// 而且 gpui 0.2 的 `overflow_scroll` 只让滚、不画条，看着根本不像能滚。
    pub(crate) fn table_scroll_wrap(
        &mut self,
        grid: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        // 能长多高跟窗口走：高了多显示几行，矮了早点出滚动条
        let area = (self.view_h * 0.55).clamp(220.0, 780.0);
        // 这一帧还没量过尺寸（句柄里是 0）就补一帧：滚动条的长度/位置全靠
        // 布局结果算，不补这一帧，条要等用户碰一下鼠标才肯出现。
        if self.page_tool.table_scroll.bounds().size.height <= px(0.5) {
            self.repaint_soon = true;
        }
        // 布局：上面「内容 + 竖条」一行，下面「横条」一行。
        // 两条都**占地方**，不盖在表格上 —— 盖着的话按条会同时点到下面的单元格，
        // 光标跳进去、还开始拖选，条就拖不动了（这个坑踩过一次）。
        div()
            .flex()
            .flex_col()
            // 外层始终占满可用宽度：表格本身（grid）按列宽排，宽窄由它自己决定，
            // 这样列少时表格不会被拉成一整片空白，列多时又能横向滚。
            // `items_start` 让 grid 不被 stretch 拉满（默认会拉伸成整行宽）。
            .items_start()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .w_full()
                    .min_w_0()
                    .child(
                        div()
                            .id("page-table-scroll")
                            .flex()
                            .flex_col()
                            // 同样不让 grid 被拉满：非整栏时表格按自己的列宽排
                            .items_start()
                            .flex_1()
                            .w_full()
                            // 窗口变窄时让这一层先缩，列宽撑出去的部分交给横向滚动条
                            .min_w_0()
                            .max_h(px(area))
                            .overflow_scroll()
                            .track_scroll(&self.page_tool.table_scroll)
                            .child(grid),
                    )
                    .child(
                        widgets::scroll_bar("page-table-bar-v", &self.page_tool.table_scroll, true)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, ev: &gpui::MouseDownEvent, _, cx| {
                                    let handle = this.page_tool.table_scroll.clone();
                                    this.scroll_bar_press(handle, true, ev, cx);
                                }),
                            ),
                    ),
            )
            .child(
                div().flex().w_full().min_w_0().child(
                    widgets::scroll_bar("page-table-bar-h", &self.page_tool.table_scroll, false)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, ev: &gpui::MouseDownEvent, _, cx| {
                                let handle = this.page_tool.table_scroll.clone();
                                this.scroll_bar_press(handle, false, ev, cx);
                            }),
                        ),
                ),
            )
            .into_any_element()
    }
}
