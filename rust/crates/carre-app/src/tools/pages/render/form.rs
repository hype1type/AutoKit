//! `CarreApp` 里「form」这一块（从 render.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    pub(crate) fn page_form_panel(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(_page) = self.page_tool.current.as_ref() else {
            return div()
                .id("page-form-empty")
                .flex()
                .flex_col()
                .gap_2()
                .flex_1()
                .p_3()
                .rounded_md()
                .border_1()
                .border_color(theme::c(theme::BORDER))
                .bg(theme::c(theme::PANEL))
                .child(widgets::hint(
                    "左边还没有工具页。点侧栏「＋ 新建工具页」，先定它能录哪些字段。",
                ));
        };

        // 页级头部（页名 / 模板名 / 换模板 / 改名 / 导出 / 删除）已经移到
        // 左侧条目栏上方和侧栏右键菜单里，这里只放条目表单本身。

        // 这一层**不能**给 `flex_1`（flex-basis 0），也不能让它被压缩：
        // 两种写法都会把它的高度压到「正好等于可视高度」，于是外面的滚动
        // 容器认为内容就一屏高 —— 整页滚不动，超出部分被裁掉（标准件块
        // 右侧的规格图、螺纹名生成器就是这么「消失」的）。
        // 用「最小高度撑满窗口 + 不收缩」：内容矮时铺满，内容高了就照实长
        // 出去，滚动条才有东西可滚。
        let mut body = div()
            .flex()
            .flex_col()
            .gap_2()
            .min_w_0()
            .min_h_full()
            .flex_shrink_0()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::PANEL));

        body = body.child(self.page_form_body(cx));

        // 编辑按钮固定在条目页右上角（不随表单滚动），只读时才有意义。
        let top_bar = self.page_form_top_bar(cx);

        div()
            .id("page-form-panel")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap_1()
            .children(top_bar)
            .child(
                div()
                    .id("page-form-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body),
            )
    }

    /// 条目页右上角的动作条：只读态显示「编辑」（删除 / 导出仍在条目右键菜单里）。
    pub(crate) fn page_form_top_bar(&mut self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        if self.page_tool.draft.is_none() || self.page_tool.editing {
            return None;
        }
        Some(
            div().flex().items_center().justify_end().gap_2().child(
                widgets::primary_button("entry-edit", "编辑")
                    .on_click(cx.listener(|this, _, _, cx| this.page_start_edit(cx))),
            ),
        )
    }

    pub(crate) fn page_form_body(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(template) = self.page_tool.template.clone() else {
            return div().child(widgets::hint(
                "选一个模板之后，这里会按模板的块生成录入表单。",
            ));
        };
        if self.page_tool.draft.is_none() {
            return div().child(widgets::hint("左边点一条（或「＋ 新条目」）开始录。"));
        }
        // `min_w_0` 一路往下传：不然块里那张宽表格的「最小内容宽度」会把
        // 整个表单顶宽，横向滚动条永远出不来，右边被外层裁掉。
        let mut form = div().flex().flex_col().gap_2().min_w_0();

        form = form.child(self.page_title_row(&template, cx));
        form = form.child(self.page_blocks_grid(&template, cx));
        if template.table.is_some() {
            form = form.child(self.page_table_section(&template, cx));
        }
        if let Some(problems) = self.page_problem_list() {
            form = form.child(problems);
        }

        form
    }

    /// 标题行：文档式的大字（列表上显示的就是它）+ 编辑态的保存 / 放弃。
    ///
    /// 只读时是一个字，不给输入框；「编辑」在页右上角，「删除 / 导出」在
    /// 条目右键菜单里 —— 这一行不再挂按钮。
    pub(crate) fn page_title_row(
        &mut self,
        template: &carre_core::template::Template,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let readonly = !self.page_tool.editing;
        let is_new = self
            .page_tool
            .draft
            .as_ref()
            .map(|d| d.is_new)
            .unwrap_or(false);
        let title_focused = self.focus == FocusTarget::EntryTitle && !readonly;
        let mut title_text = self
            .page_tool
            .draft
            .as_ref()
            .map(|d| d.title.text.clone())
            .unwrap_or_default();
        // 只读时标题要跟左边列表那行同一个说法：没写标题就退到第一个有值的块
        // （列表走 `Entry::display_title`，这里照它的规则来，不然同一屏两个名字）
        if readonly && title_text.trim().is_empty() {
            if let Some(draft) = self.page_tool.draft.as_ref() {
                title_text = draft_to_entry(draft, template).display_title(Some(template));
            }
        }
        let title_area: gpui::AnyElement = if readonly {
            div()
                .flex_1()
                .min_w_0()
                .h(px(34.))
                .flex()
                .items_center()
                .text_size(px(17.))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::c(if title_text.trim().is_empty() {
                    theme::MUTED
                } else {
                    theme::TEXT
                }))
                .child(if title_text.trim().is_empty() {
                    "（没标题）".to_string()
                } else {
                    title_text.clone()
                })
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_w_0()
                .h(px(34.))
                .border_1()
                .border_color(theme::c(if title_focused {
                    theme::ACCENT
                } else {
                    theme::BORDER
                }))
                .rounded_sm()
                .overflow_hidden()
                .cursor_text()
                .child(
                    self.page_tool
                        .draft
                        .as_ref()
                        .map(|d| d.title.element_focused("entry-title", title_focused))
                        .unwrap_or_else(|| div().id("entry-title-empty")),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &gpui::MouseDownEvent, window, cx| {
                        this.focus_editor(FocusTarget::EntryTitle, ev.position, window, cx);
                    }),
                )
                .into_any_element()
        };
        let mut title_line = div().flex().items_center().gap_2().child(title_area);
        if !readonly {
            title_line = title_line
                .child(
                    widgets::primary_button(
                        "entry-save",
                        if is_new { "保存新条目" } else { "保存" },
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.page_save_entry(cx))),
                )
                .child(
                    widgets::button("entry-cancel", if is_new { "放弃" } else { "放弃修改" })
                        .on_click(cx.listener(|this, _, _, cx| this.page_cancel_edit(cx))),
                );
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .min_w_0()
            .child(title_line)
            .child(widgets::hint(if readonly {
                "这一条现在是只读。要改点右上角「编辑」，改完记得保存。"
            } else {
                "标题是列表上显示的那行；留空就自动用第一个有值的块。Ctrl+S 保存。"
            }))
    }

    /// 模板里的块按排版分行：相邻的两个「半栏」并排放，整栏 / 小标题 /
    /// 分隔线独占一行。
    pub(crate) fn page_blocks_grid(
        &mut self,
        template: &carre_core::template::Template,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut grid = div().flex().flex_col().gap_2().min_w_0();
        for row in group_blocks(template.blocks.as_slice()) {
            if row.len() == 1 {
                let index = row[0];
                grid = grid.child(self.page_field(index, &template.blocks[index], false, cx));
            } else {
                let mut line = div().flex().items_start().gap_3();
                for index in row {
                    line = line.child(div().flex_1().min_w_0().child(self.page_field(
                        index,
                        &template.blocks[index],
                        true,
                        cx,
                    )));
                }
                grid = grid.child(line);
            }
        }
        grid
    }

    /// 表格那一段：小标题 + 表本身 + 一句操作说明。
    pub(crate) fn page_table_section(
        &mut self,
        template: &carre_core::template::Template,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let Some(table) = template.table.as_ref() else {
            return div();
        };
        let open_cols = table.columns_open();
        // 列不固定时「模板里几列」不算数，要数这一条实际有几列
        let count = if !open_cols {
            table.columns.len()
        } else if self.page_tool.editing {
            self.page_tool
                .draft
                .as_ref()
                .map(|draft| draft.table_cols.len())
                .unwrap_or(0)
        } else {
            let template = template.clone();
            self.page_tool
                .active_id
                .clone()
                .and_then(|id| {
                    self.page_tool
                        .current
                        .as_ref()
                        .and_then(|page| page.entry(&id))
                        .map(|entry| entry.effective_columns(Some(&template)).len())
                })
                .unwrap_or(0)
        };
        let hint = match (self.page_tool.editing, open_cols) {
            (true, true) => {
                "表头就是列名，能直接改；末尾「＋ 列」加一列，列后面「×」删。改完点「保存」。"
            }
            (true, false) => "一格一个输入框：填完点「保存」才写文件；整行空着的不会存。",
            (false, true) => {
                "这一条的列是它自己定的（同一页其他条目可以不一样）；要改列就点「编辑」。"
            }
            (false, false) => "表的列在模板里定好了（随页锁定）；要填就点「编辑」。",
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .min_w_0()
            .child(widgets::section_title(if open_cols {
                format!("表（{count} 列 · 每条自定）")
            } else {
                format!("表（{count} 列）")
            }))
            .child(self.page_table_view(cx))
            .child(widgets::hint(hint))
    }

    /// 校验问题的列表：有问题才返回。
    pub(crate) fn page_problem_list(&self) -> Option<gpui::Div> {
        if self.page_tool.problems.is_empty() {
            return None;
        }
        let mut list = div().flex().flex_col().gap_1();
        for problem in &self.page_tool.problems {
            let color = if problem.level == Level::Error {
                theme::DANGER
            } else {
                theme::MUTED
            };
            list = list.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(color))
                    .child(format!("· {}", problem.text)),
            );
        }
        Some(list)
    }
}
