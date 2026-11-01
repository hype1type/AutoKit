//! `CarreApp` 里「panels」这一块（从 template.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    pub fn template_view(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(self.template_list_panel(cx))
            .child(self.template_detail_panel(cx))
            .into_any_element()
    }

    pub(crate) fn template_list_panel(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.template_list_rows(cx);
        let count = self.template_tool.list.len();
        div()
            .w(px(236.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::PANEL))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(widgets::section_title("数据模板"))
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                widgets::button("tpl-refresh", "重读").on_click(
                                    cx.listener(|this, _, _, cx| this.template_refresh(cx)),
                                ),
                            )
                            .child(widgets::primary_button("tpl-new", "+ 新建").on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.template_tool.starter_open = true;
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(list)
            .child(widgets::hint(format!("{count} 个模板")))
    }

    /// 模板列表（可滚）：一行一个模板，点一下打开。
    pub(crate) fn template_list_rows(
        &mut self,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let mut list = div()
            .id("tpl-list")
            .flex()
            .flex_col()
            .gap_1()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();

        let current = self.template_tool.origin.clone();
        // 先抄一份摘要再画：`template_list_row` 要 &mut self，借着 list 的引用会打架
        let metas: Vec<carre_core::template::TemplateMeta> = self.template_tool.list.clone();
        for meta in &metas {
            list = list.child(self.template_list_row(meta, &current, cx));
        }

        if self.template_tool.list.is_empty() {
            // 跟数据页、编号查询同一套空状态写法
            list = list.child(widgets::empty_block(
                "还没有模板",
                "点「＋ 新建」，从「标准条文」或「零件数据」起步",
            ));
        }
        list
    }

    /// 列表里的一行：模板名 +（块数 / 锁定 / 带表 / 读不出来）。
    pub(crate) fn template_list_row(
        &mut self,
        meta: &carre_core::template::TemplateMeta,
        current: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let active = meta.name == *current;
        let name = meta.name.clone();
        let title = meta.title.clone();
        let subtitle = if let Some(err) = &meta.error {
            format!("读不出来：{err}")
        } else if meta.locked {
            format!("{} 块 · 随页锁定", meta.blocks)
        } else if meta.has_table {
            format!("{} 块 · 带表", meta.blocks)
        } else {
            format!("{} 块", meta.blocks)
        };
        let broken = meta.error.is_some();
        div()
            .id(SharedString::from(format!("tpl-row-{}", meta.name)))
            .flex()
            .flex_col()
            .gap_1()
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .bg(theme::c(if active {
                theme::ACCENT_SOFT
            } else {
                theme::PANEL
            }))
            .border_1()
            .border_color(theme::c(if active { theme::ACCENT } else { theme::BORDER }))
            .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| this.template_open(&name, cx)))
            .child(
                div().flex().items_center().justify_between().child(
                    div()
                        .text_size(px(13.))
                        .when(active, |d| d.font_weight(gpui::FontWeight::BOLD))
                        .text_color(theme::c(if broken { theme::DANGER } else { theme::TEXT }))
                        .child(title),
                ),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(if broken { theme::DANGER } else { theme::MUTED }))
                    .child(subtitle),
            )
    }

    pub(crate) fn template_detail_panel(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let has_current = self.template_tool.current.is_some();
        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().child(self.tpl_input_row(
                "名称",
                "tpl-name",
                FocusTarget::TemplateName,
                40.,
                cx,
            )))
            .child(div().flex_1().child(self.tpl_input_row(
                "说明",
                "tpl-note",
                FocusTarget::TemplateNote,
                40.,
                cx,
            )));

        let actions = self.template_detail_actions(cx);

        let mut body = div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::PANEL))
            .child(header)
            .child(actions);

        if has_current {
            body = body
                .child(self.template_blocks_section(cx))
                .child(self.template_table_section(cx))
                .child(self.template_problems_section());
        } else {
            body = body.child(widgets::hint("左边点一个模板开始改；没有就点「＋ 新建」。"));
        }

        div()
            .id("tpl-detail")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .child(body)
    }

    /// 详情页的按钮行：保存 / 删除（锁定时换成锁定标记）+ 副本 / 建页 + 文件名 + 脏标记。
    fn template_detail_actions(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        // 文件名放按钮那一行：名称输入框要占满上半行，跟按钮挤一行会把它压窄
        let file_hint = if self.template_tool.origin.is_empty() {
            "还没保存过".to_string()
        } else {
            format!("模板文件：{}.json", self.template_tool.origin)
        };
        let locked = self.template_tool.locked();
        let mut row = div().flex().items_center().gap_2();
        if locked {
            // 锁定的模板：只能看、只能复制一份当起点，不能存也不能删
            row = row.child(
                div()
                    .px_2()
                    .py(px(2.))
                    .rounded_sm()
                    .bg(theme::c(theme::ACCENT_SOFT))
                    .text_size(px(11.))
                    .text_color(theme::c(theme::ACCENT))
                    .child("🔒 随工具页锁定 · 字段不可改"),
            );
        } else {
            row = row
                .child(
                    widgets::primary_button("tpl-save", "保存")
                        .on_click(cx.listener(|this, _, _, cx| this.template_save(cx))),
                )
                .child(
                    widgets::danger_button("tpl-del", "删除").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.template_tool.confirm_delete = true;
                            cx.notify();
                        },
                    )),
                );
        }
        row.child(
            widgets::button("tpl-dup", "另存为副本")
                .on_click(cx.listener(|this, _, _, cx| this.template_duplicate(cx))),
        )
        .child(
            widgets::button("tpl-make-page", "用它建一页")
                .on_click(cx.listener(|this, _, _, cx| this.template_make_page(cx))),
        )
        .child(widgets::hint(file_hint))
        .when(self.template_tool.is_dirty(), |d| {
            d.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::ACCENT))
                    .child("● 有改动没保存"),
            )
        })
    }

    pub(crate) fn template_blocks_section(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let blocks: Vec<BlockDef> = self
            .template_tool
            .current
            .as_ref()
            .map(|t| t.blocks.clone())
            .unwrap_or_default();
        let locked = self.template_tool.locked();
        let mut rows = div().flex().flex_col().child(template_block_head_row());
        for (index, block) in blocks.iter().enumerate() {
            rows = rows.child(self.template_block_row(index, block, locked, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(widgets::section_title(format!("块（{}）", blocks.len())))
                    .child(widgets::hint(if locked {
                        "随工具页锁定：字段只能看，不能改"
                    } else {
                        "点一行改：显示名 / 键 / 类型 / 排版 / 必填"
                    })),
            )
            .child(self.template_block_adders(locked, cx))
            .child(rows)
    }

    /// 「＋ 字段类型」那一排。锁定的模板不给加块：字段是这一页「定死的形状」。
    pub(crate) fn template_block_adders(
        &mut self,
        locked: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut adders = div().flex().flex_wrap().gap_1();
        if locked {
            return adders;
        }
        for kind in [
            BlockKind::Text,
            BlockKind::LongText,
            BlockKind::Number,
            BlockKind::Date,
            BlockKind::Select,
            BlockKind::Link,
            BlockKind::Image,
            BlockKind::Parts,
            BlockKind::Heading,
            BlockKind::Divider,
        ] {
            let label = format!("+ {}", kind.as_str());
            let kind_for_click = kind.clone();
            adders = adders.child(
                widgets::tool_toggle(
                    SharedString::from(format!("tpl-add-{}", kind.as_str())),
                    label,
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.template_add_block(kind_for_click.clone(), cx)
                })),
            );
        }
        adders
    }

    /// 块列表里的一行：显示名 / 键 / 类型 / 排版 / 必填 +（未锁定时）上移下移删除。
    pub(crate) fn template_block_row(
        &mut self,
        index: usize,
        block: &BlockDef,
        locked: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let kind_text = block.kind.as_str().to_string();
        // 排版一栏用「中·大·粗·整栏」这种短标记，一眼看出这块长什么样
        let mut layout = String::new();
        if block.align != Align::Left {
            layout.push_str(if block.align == Align::Center {
                "居中 "
            } else {
                "靠右 "
            });
        }
        if block.size != FontScale::Normal {
            layout.push_str(if block.size == FontScale::Large {
                "大字 "
            } else {
                "小字 "
            });
        }
        if block.bold {
            layout.push_str("粗 ");
        }
        if block.width == BlockWidth::Full {
            layout.push_str("整栏");
        }
        let row = div()
            .id(SharedString::from(format!("tpl-block-{index}")))
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded_sm()
            .text_size(px(12.))
            .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
            .child(div().w(px(150.)).child(block.title().to_string()))
            .child(
                div()
                    .w(px(120.))
                    .text_color(theme::c(theme::MUTED))
                    .child(block.key.clone()),
            )
            .child(div().w(px(52.)).child(kind_text))
            .child(
                div()
                    .w(px(96.))
                    .text_size(px(11.))
                    .text_color(theme::c(theme::ACCENT))
                    .child(layout),
            )
            .child(
                div()
                    .w(px(32.))
                    .text_color(theme::c(theme::ACCENT))
                    .child(if block.required { "必填" } else { "" }),
            );
        if locked {
            return row.child(div().flex_1());
        }
        row.cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.template_open_block(index, cx)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .justify_end()
                    .gap_1()
                    .child(
                        mini_button(SharedString::from(format!("tpl-up-{index}")), "↑").on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.template_move_block(index, -1, cx);
                            }),
                        ),
                    )
                    .child(
                        mini_button(SharedString::from(format!("tpl-down-{index}")), "↓").on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.template_move_block(index, 1, cx);
                            }),
                        ),
                    )
                    .child(
                        mini_button(SharedString::from(format!("tpl-rm-{index}")), "×").on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.template_remove_block(index, cx);
                            }),
                        ),
                    ),
            )
    }

    /// 列定义列表（可滚）：列名 / 表头 / 单位 / 宽度，右端是上移下移删除。
    pub(crate) fn template_column_rows(
        &mut self,
        table: &carre_core::template::TableDef,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        // 列多了要能滚：一个模板十几列是常事，全摊出来会把整页顶长
        let mut rows = div()
            .id("tpl-col-list")
            .flex()
            .flex_col()
            .max_h(px(320.))
            .overflow_y_scroll();
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .text_size(px(11.))
                .text_color(theme::c(theme::MUTED))
                .child(cell_text(130., "键"))
                .child(cell_text(180., "表头（空格分段）"))
                .child(cell_text(50., "单位"))
                .child(cell_text(50., "宽度"))
                .child(div().flex_1().child("")),
        );
        let picked = self.template_tool.col_pick;
        for (index, column) in table.columns.iter().enumerate() {
            let header = column.header_text();
            let selected = picked == Some(index);
            rows = rows.child(
                div()
                    .id(SharedString::from(format!("tpl-col-{index}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .text_size(px(12.))
                    .when(selected, |d| d.bg(theme::c(theme::ACCENT_SOFT)))
                    .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.template_open_column(index, cx)),
                    )
                    .child(cell_text(130., &column.key))
                    .child(cell_text(180., &header))
                    .child(cell_mono(50., &column.unit))
                    .child(cell_mono(
                        50.,
                        &if column.width > 0.0 {
                            format!("{:.0}", column.width)
                        } else {
                            String::new()
                        },
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .justify_end()
                            .gap_1()
                            .child(
                                mini_button(SharedString::from(format!("tpl-col-up-{index}")), "↑")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.template_move_column(index, -1, cx);
                                    })),
                            )
                            .child(
                                mini_button(
                                    SharedString::from(format!("tpl-col-down-{index}")),
                                    "↓",
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.template_move_column(index, 1, cx);
                                    },
                                )),
                            )
                            .child(
                                mini_button(SharedString::from(format!("tpl-col-rm-{index}")), "×")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.template_remove_column(index, cx);
                                    })),
                            ),
                    ),
            );
        }
        rows
    }

    pub(crate) fn template_table_section(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let table = self
            .template_tool
            .current
            .as_ref()
            .and_then(|t| t.table.clone());

        let Some(table) = table else {
            return div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    widgets::checkbox("tpl-table-on", "这个模板带表格", false).on_click(
                        cx.listener(|this, _, _, cx| this.template_toggle_table(true, cx)),
                    ),
                )
                .child(widgets::hint(
                    "尺寸表这类多行数据放这里：列定义一次，所有条目共用",
                ));
        };

        let rows = self.template_column_rows(&table, cx);
        let open_cols = table.columns_open();
        let key_open = table.key_column.trim().is_empty();

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.template_table_head_bar(&table, open_cols, key_open, cx))
            .child(self.template_key_section(&table, open_cols, cx))
            .child(self.template_table_sizes(cx))
            .child(self.template_table_display(&table, cx))
            .child(rows)
    }

    /// 表格这一段的标题行：列数 / 带表格 / 列由条目自定 / ＋列 / 一句说明。
    pub(crate) fn template_table_head_bar(
        &mut self,
        table: &carre_core::template::TableDef,
        open_cols: bool,
        key_open: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(widgets::section_title(if open_cols {
                "表（列由条目定）".to_string()
            } else {
                format!("表（{} 列）", table.columns.len())
            }))
            .child(
                widgets::checkbox("tpl-table-on", "带表格", true)
                    .on_click(cx.listener(|this, _, _, cx| this.template_toggle_table(false, cx))),
            )
            // 列固定的表：列在这里定一次，整页共用；
            // 打开这个开关就变成「模板只声明要一张表」，列每条自己定。
            .child(
                widgets::checkbox("tpl-cols-open", "列由条目自定", open_cols).on_click(
                    cx.listener(|this, _, _, cx| {
                        let on = !this.tpl_table_flag(|t| t.columns_open(), false);
                        this.template_toggle_open_columns(on, cx)
                    }),
                ),
            )
            .child(
                widgets::button("tpl-col-add", if open_cols { "+ 初始列" } else { "+ 列" })
                    .on_click(cx.listener(|this, _, _, cx| this.template_add_column(cx))),
            )
            .child(widgets::hint(if open_cols {
                "每条数据自己定列；这里留着的列只是新建条目时的初始列"
            } else if key_open {
                "行键留空 = 不固定的表：新建条目时再挑一列，挑之前按第一列"
            } else {
                "行键是这一列在每条数据里的「身份」，按它对行"
            }))
    }

    /// 行键（固定列时）/ 一句说明（列由条目自定时）。
    pub(crate) fn template_key_section(
        &mut self,
        table: &carre_core::template::TableDef,
        open_cols: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        if open_cols {
            // 列都可能不一样，模板这一层定行键没有意义 —— 换成一句说明，
            // 免得有人对着「不固定」按钮点半天
            return div().child(widgets::hint(
                "行键在每条数据里挑（表头上方那一行），模板这里不用定",
            ));
        }
        let key_column = self.tpl_input_row(
            "行键列",
            "tpl-key-column",
            FocusTarget::TemplateKeyColumn,
            56.,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.template_key_chips(table, cx))
            .child(div().w(px(280.)).child(key_column))
    }

    /// 行键 chip：点一列就定成它；「不固定」= 留空，新建条目时再选。
    pub(crate) fn template_key_chips(
        &mut self,
        table: &carre_core::template::TableDef,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut key_chips = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child("行键"),
            )
            .child(
                widgets::tool_toggle("tpl-key-open", "不固定", table.key_column.trim().is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.template_set_key_column("", cx))),
            );
        for (index, column) in table.columns.iter().enumerate() {
            let on = column.key == table.key_column;
            let key = column.key.clone();
            key_chips = key_chips.child(
                widgets::tool_toggle(
                    SharedString::from(format!("tpl-key-{index}")),
                    column.header_text(),
                    on,
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| this.template_set_key_column(&key, cx)),
                ),
            );
        }
        key_chips
    }

    /// 默认列宽 / 默认行高（新建条目时的起点，每条数据可以再单独改）。
    pub(crate) fn template_table_sizes(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let col_width = self.tpl_input_row(
            "默认列宽",
            "tpl-col-width",
            FocusTarget::TemplateColWidth,
            56.,
            cx,
        );
        let row_height = self.tpl_input_row(
            "默认行高",
            "tpl-row-height",
            FocusTarget::TemplateRowHeight,
            56.,
            cx,
        );
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w(px(160.)).child(col_width))
            .child(div().w(px(120.)).child(row_height))
            .child(widgets::hint(
                "默认列宽 0=90；默认行高 0=随内容。每条数据可单独改",
            ))
    }

    /// 表格线 / 内容对齐 / 默认整栏：三个展示选项，跟列定义无关。
    ///
    /// 它们会改到所有引用此模板的页面，所以锁定的模板也锁住。
    pub(crate) fn template_table_display(
        &mut self,
        table: &carre_core::template::TableDef,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        use carre_core::template::TableAlign;
        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                widgets::checkbox("tpl-grid", "显示表格线", table.show_grid).on_click(cx.listener(
                    |this, _, _, cx| {
                        let on = !this.tpl_table_flag(|t| t.show_grid, true);
                        this.template_toggle_grid(on, cx)
                    },
                )),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child("内容对齐"),
            );
        for (id, label, value) in [
            ("left", "居左", TableAlign::Left),
            ("center", "居中", TableAlign::Center),
            ("right", "居右", TableAlign::Right),
        ] {
            row = row.child(
                widgets::tool_toggle(
                    SharedString::from(format!("tpl-align-{id}")),
                    label,
                    table.align == value,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.template_set_align(value, cx))),
            );
        }
        row.child(
            widgets::checkbox("tpl-full", "默认整栏", table.full_width).on_click(cx.listener(
                |this, _, _, cx| {
                    let on = !this.tpl_table_flag(|t| t.full_width, false);
                    this.template_toggle_full_width(on, cx)
                },
            )),
        )
    }

    /// 模板表格某个开关的当前值（模板还没表时用 `fallback`）。
    pub(crate) fn tpl_table_flag(
        &self,
        read: impl Fn(&carre_core::template::TableDef) -> bool,
        fallback: bool,
    ) -> bool {
        self.template_tool
            .current
            .as_ref()
            .and_then(|t| t.table.as_ref())
            .map(read)
            .unwrap_or(fallback)
    }

    pub(crate) fn template_problems_section(&mut self) -> impl IntoElement {
        if self.template_tool.problems.is_empty() {
            return div().child(widgets::hint("校验通过：没有发现问题"));
        }
        let mut list = div().flex().flex_col().gap_1();
        for problem in &self.template_tool.problems {
            let color = if problem.level == Level::Error {
                theme::DANGER
            } else {
                theme::MUTED
            };
            list = list.child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::c(color))
                    .child(format!(
                        "{} {}",
                        if problem.level == Level::Error {
                            "×"
                        } else {
                            "·"
                        },
                        problem.text
                    )),
            );
        }
        let errors = self
            .template_tool
            .problems
            .iter()
            .filter(|p| p.level == Level::Error)
            .count();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(widgets::section_title(if errors > 0 {
                format!("校验：{errors} 个问题挡着保存")
            } else if self.template_tool.locked() {
                "校验：只看不改，下面只是提醒".to_string()
            } else {
                "校验：可以保存，下面只是提醒".to_string()
            }))
            .child(list)
    }

    /// 弹窗里的一行「标签 + 输入框」（弹窗宽度固定，跟编辑目录条目一个样式）。
    ///
    /// 高度必须给在**根节点**上：`Editor` 内部是 `size_full()`，父容器高度不定时
    /// 会塌成一条线（gpui 里 `h_full` 撑不起未定高度的父级）。
    pub(crate) fn tpl_input_row(
        &mut self,
        label: &str,
        id: &'static str,
        target: FocusTarget,
        label_width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let focused = self.focus == target;
        let element = match self.editor_for(target) {
            Some(editor) => editor.element_focused(id, focused),
            None => return div(),
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(26.))
            .child(
                div()
                    .w(px(label_width))
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child(label.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .rounded_sm()
                    .overflow_hidden()
                    .cursor_text()
                    .child(element)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                            this.focus_editor(target, ev.position, window, cx);
                        }),
                    ),
            )
    }
}
