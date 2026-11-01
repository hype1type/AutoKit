//! `CarreApp` 里「list_panel」这一块（从 render.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    pub(crate) fn page_list_panel(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let keyword = self.page_tool.search.text.trim().to_lowercase();
        let active_id = self.page_tool.active_id.clone();
        let page_head = self.page_list_head(cx);
        let rows = self.page_entries_body(&keyword, active_id.as_ref(), cx);

        let count = self
            .page_tool
            .current
            .as_ref()
            .map(|p| p.entries.len())
            .unwrap_or(0);

        div()
            .w(px(260.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::PANEL))
            .child(page_head)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(widgets::section_title("条目"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                widgets::button("page-import-entry", "导入一条").on_click(
                                    cx.listener(|this, _, _, cx| this.page_import_entry(cx)),
                                ),
                            )
                            .child(
                                widgets::primary_button("page-new", "+ 新条目").on_click(
                                    cx.listener(|this, _, _, cx| this.page_new_entry(cx)),
                                ),
                            ),
                    ),
            )
            .child(self.page_input_row(FocusTarget::PageSearch, "page-search", 24., cx))
            .child(rows)
            .child(widgets::hint(format!("{count} 条")))
    }

    /// 左侧面板顶部：页名 / 条数 / 模板名（可点跳转）/ 锁定标记 / 换模板。
    pub(crate) fn page_list_head(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        // 页级信息（页名 / 模板名 / 换模板）移到条目侧边栏上方：条目表单区
        // 只留条目本身，页的归属信息一眼在左边看清。模板名可点击跳去「数据模板」。
        let (page_title, template_name, locked, entry_count) = self
            .page_tool
            .current
            .as_ref()
            .map(|page| {
                (
                    page.title(),
                    page.template.clone(),
                    self.page_tool.template_locked(),
                    page.entries.len(),
                )
            })
            .unwrap_or_else(|| ("还没选页".to_string(), String::new(), false, 0usize));
        let tpl_name_for_jump = template_name.clone();
        let mut head = div()
            .flex()
            .flex_col()
            .gap_1()
            .pb_1()
            .border_b_1()
            .border_color(theme::c(theme::BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(14.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(page_title),
                    )
                    .child(widgets::hint(format!("{entry_count} 条"))),
            );
        if template_name.is_empty() {
            return head.child(widgets::hint("没选模板"));
        }
        let tpl_label = template_name.clone();
        head = head.child(
            div().flex().items_center().gap_1().min_w_0().child(
                div()
                    .id("page-tpl-jump")
                    .flex_1()
                    .min_w_0()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme::c(theme::ACCENT)))
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.switch_tool(TOOL_TEMPLATE, cx);
                        this.template_open(&tpl_name_for_jump, cx);
                    }))
                    .child(format!("模板：{tpl_label}")),
            ),
        );
        if locked {
            head.child(locked_badge())
        } else {
            head.child(
                widgets::button("page-pick-template", "换模板…").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.page_tool.template_picker = true;
                        cx.notify();
                    },
                )),
            )
        }
    }

    /// 条目列表本体（含空状态）。
    pub(crate) fn page_entries_body(
        &mut self,
        keyword: &str,
        active_id: Option<&String>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let mut rows = div()
            .id("page-entry-list")
            .flex()
            .flex_col()
            .gap_1()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();

        let entries: Vec<(String, String, String)> = self
            .page_tool
            .current
            .as_ref()
            .map(|page| {
                page.entries
                    .iter()
                    .map(|entry| {
                        (
                            entry.id.clone(),
                            entry.display_title(self.page_tool.template.as_ref()),
                            entry.updated.clone(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut shown = 0usize;
        for (id, title, updated) in entries {
            if !keyword.is_empty() && !title.to_lowercase().contains(keyword) {
                continue;
            }
            shown += 1;
            rows = rows.child(self.page_entry_row(id, title, updated, active_id, cx));
        }

        if shown == 0 {
            // 跟「编号查询」的空状态同一套写法：一行说现状、一行说下一步，
            // 别只是左侧一行灰字（看着像加载失败）
            rows = rows.child(if keyword.is_empty() {
                widgets::empty_block("这一页还没有条目", "点上面「＋ 新条目」开始录")
            } else {
                widgets::empty_block("没有匹配的条目", "换个关键词试试，或清空搜索框")
            });
        }
        rows
    }

    /// 条目列表里的一行：标题 + 更新时间，左键选中、右键弹菜单。
    pub(crate) fn page_entry_row(
        &mut self,
        id: String,
        title: String,
        updated: String,
        active_id: Option<&String>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let active = Some(&id) == active_id;
        let click_id = id.clone();
        let menu_id = id.clone();
        div()
            .id(SharedString::from(format!("page-entry-{id}")))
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
            .on_click(cx.listener(move |this, _, _, cx| this.page_select(&click_id, cx)))
            // 右键弹菜单：编辑 / 删除 / 导出
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                    let pos = gpui::point(f32::from(ev.position.x), f32::from(ev.position.y));
                    this.entry_menu = Some((menu_id.clone(), pos));
                    cx.notify();
                }),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .when(active, |d| d.font_weight(gpui::FontWeight::BOLD))
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(if updated.is_empty() {
                        "还没存过".to_string()
                    } else {
                        updated
                    }),
            )
    }
}
