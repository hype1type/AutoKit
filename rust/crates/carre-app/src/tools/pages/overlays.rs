//! 数据页的几个确认弹层：删除条目、换模板、删除整页。

use gpui::prelude::*;
use gpui::{div, px, Context};

use crate::state::CarreApp;
use crate::theme;
use crate::widgets;

use super::*;

impl CarreApp {
    // ------------------------------------------------------------------
    // 弹窗
    // ------------------------------------------------------------------

    pub fn page_delete_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        // 名字跟列表同一个说法：没写标题就退到第一个有值的块，别在这里显示成「未命名」
        let template = self.page_tool.template.clone();
        let title = self
            .page_tool
            .draft
            .as_ref()
            .map(|d| {
                let typed = d.title.text.trim();
                if !typed.is_empty() {
                    return typed.to_string();
                }
                match template.as_ref() {
                    Some(template) => draft_to_entry(d, template).display_title(Some(template)),
                    None => String::new(),
                }
            })
            .unwrap_or_default();
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::hint(format!(
                "删除条目「{}」？文件里就没了（页面会立刻存盘）。",
                if title.is_empty() {
                    "未命名"
                } else {
                    &title
                }
            )))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        widgets::danger_button("entry-del-ok", "删除")
                            .on_click(cx.listener(|this, _, _, cx| this.page_delete_entry(cx))),
                    )
                    .child(
                        widgets::button("entry-del-cancel", "取消").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.page_tool.confirm_delete = false;
                                cx.notify();
                            },
                        )),
                    ),
            );
        self.overlay_frame("删除条目".to_string(), 440.0, body)
    }

    pub fn page_template_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let templates = carre_core::template::list_templates();
        let current = self
            .page_tool
            .current
            .as_ref()
            .map(|p| p.template.clone())
            .unwrap_or_default();
        let mut list = div().flex().flex_col().gap_1();
        for meta in &templates {
            let name = meta.name.clone();
            let title = meta.title.clone();
            let active = name == current;
            let subtitle = if meta.has_table {
                format!("{} 块 · 带表", meta.blocks)
            } else {
                format!("{} 块", meta.blocks)
            };
            list = list.child(
                div()
                    .id(SharedString::from(format!("pick-tpl-{name}")))
                    .flex()
                    .items_center()
                    .gap_2()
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
                    .border_color(theme::c(theme::BORDER))
                    .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| this.page_use_template(&name, cx)))
                    .child(div().flex_1().child(title))
                    .child(widgets::hint(subtitle)),
            );
        }
        if templates.is_empty() {
            list = list.child(widgets::hint(
                "还没有模板。先去「数据模板」建一个（比如「标准条文」「零件数据」）。",
            ));
        }
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::hint(
                "换模板只影响以后怎么显示和录入，已有条目的数据不动。",
            ))
            .child(
                div()
                    .id("pick-tpl-list")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .max_h(px(360.))
                    .overflow_y_scroll()
                    .child(list),
            )
            .child(
                widgets::button("pick-tpl-cancel", "取消").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.page_tool.template_picker = false;
                        cx.notify();
                    },
                )),
            );
        self.overlay_frame("选模板".to_string(), 520.0, body)
    }

    pub fn page_delete_page_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let (name, page_name, entries, locked) = match self.page_tool.current.as_ref() {
            Some(page) => (
                page.title(),
                page.name.clone(),
                page.entries.len(),
                self.page_tool.template_locked(),
            ),
            None => return div(),
        };
        // 这一页有没有挂图：有就说清「图也一起走」，别让人以为图还留着
        let images = std::fs::read_dir(carre_core::media::media_dir(&page_name))
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false);
        let mut body = div().flex().flex_col().gap_2().child(
            div()
                .text_size(px(12.))
                .text_color(theme::c(theme::DANGER))
                .child(format!(
                    "「{name}」和它的 {entries} 条数据都会挪进回收目录。"
                )),
        );
        if images {
            body = body.child(widgets::hint(format!(
                "这一页的图片（pages/media/{name}/）也一起挪进 pages/media/.trash —— 页面没了，图就没人引用了。"
            )));
        }
        body = body
            .child(widgets::hint(if locked {
                "它的模板是随页锁定的，也一起挪走；文件都还在 pages/.trash 和 templates/.trash 里。"
                    .to_string()
            } else {
                "模板不是锁定的，会留在「数据模板」里不动（别的页可能还在用）。".to_string()
            }))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        widgets::danger_button("page-del-ok", "删除这一页")
                            .on_click(cx.listener(|this, _, _, cx| this.page_delete_page(cx))),
                    )
                    .child(
                        widgets::button("page-del-cancel", "取消").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.page_tool.confirm_delete_page = false;
                                cx.notify();
                            },
                        )),
                    ),
            );
        self.overlay_frame("删除工具页".to_string(), 480.0, body)
    }

    // ------------------------------------------------------------------
    // 日期块的小日历
    // ------------------------------------------------------------------
    /// 一个月一屏的日历：翻月、点一天、关掉。
    ///
    /// 为什么不引原来的系统日期控件：本程序所有输入都是自绘的（输入框、下拉、
    /// 标准件搜索），弹一个 Windows 原生对话框会突然换一套字体和配色，还常常
    /// 把主窗口挡住。自己画一张月历，三百行不到，样式也跟着主题走。
    pub fn page_date_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let Some(pick) = self.page_tool.date_pick else {
            return div();
        };
        use chrono::Datelike;
        let today = chrono::Local::now().date_naive();
        let (today_year, today_month, today_day) = (today.year(), today.month(), today.day());

        // 块里现有的值：日历上把它标出来（也可能空着 / 认不出来）
        let current = self
            .page_tool
            .draft
            .as_ref()
            .and_then(|draft| draft.blocks.get(pick.block))
            .map(|editor| editor.text.clone())
            .unwrap_or_default();
        let picked_day = parse_date_parts(&current)
            .filter(|(year, month, _)| *year == pick.year && *month == pick.month)
            .and_then(|(_, _, day)| day);

        let head = self.date_head(pick.year, pick.month, cx);
        let week_head = Self::date_week_head();
        let grid = self.date_grid(
            (pick.year, pick.month),
            picked_day,
            (today_year, today_month, today_day),
            cx,
        );
        let body = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(head)
            .child(week_head)
            .child(grid)
            .child(self.date_footer(cx));

        // 前导空格已经在铺格子的循环里补过了
        let field = date_field_title(self, pick.block);
        let title = if field.trim().is_empty() {
            "选日期".to_string()
        } else {
            format!("选日期 · {field}")
        };
        self.overlay_frame(title, 340.0, body)
    }

    /// 日历顶部：« ‹ 年月 › »。
    fn date_head(&mut self, year: i32, month: u32, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                widgets::tool("date-prev-year", "«")
                    .on_click(cx.listener(|this, _, _, cx| this.page_date_shift(-12, cx))),
            )
            .child(
                widgets::tool("date-prev-month", "‹")
                    .on_click(cx.listener(|this, _, _, cx| this.page_date_shift(-1, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .justify_center()
                    .text_size(px(15.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(format!("{year} 年 {month} 月")),
            )
            .child(
                widgets::tool("date-next-month", "›")
                    .on_click(cx.listener(|this, _, _, cx| this.page_date_shift(1, cx))),
            )
            .child(
                widgets::tool("date-next-year", "»")
                    .on_click(cx.listener(|this, _, _, cx| this.page_date_shift(12, cx))),
            )
    }

    /// 星期表头：周一开头（国内日历习惯）。
    fn date_week_head() -> gpui::Div {
        let mut week_head = div().flex().gap_1().mt_1();
        for label in ["一", "二", "三", "四", "五", "六", "日"] {
            week_head = week_head.child(
                div()
                    .w(px(38.))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(label),
            );
        }
        week_head
    }

    /// 日期格子。`today` 是（年、月、日），用来标「今天」。
    fn date_grid(
        &mut self,
        (year, month): (i32, u32),
        picked_day: Option<u32>,
        (today_year, today_month, today_day): (i32, u32, u32),
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let offset = month_offset(year, month);
        let days = month_days(year, month);
        let mut grid = div().flex().flex_col().gap_1().mt_1();
        // 一格一天，前面用空格把 1 号推到它该在的星期上
        let cells = offset + days;
        let rows = cells.div_ceil(7);
        let mut cell = 0u32;
        for _ in 0..rows {
            let mut line = div().flex().gap_1();
            for _ in 0..7 {
                let in_month = cell >= offset && cell < cells;
                if in_month {
                    let day = cell - offset + 1;
                    line = line.child(day_cell(
                        year,
                        month,
                        day,
                        Some(day) == picked_day,
                        year == today_year && month == today_month && day == today_day,
                        cx,
                    ));
                } else {
                    line = line.child(div().w(px(38.)).h(px(30.)).flex_none());
                }
                cell += 1;
            }
            grid = grid.child(line);
        }
        grid
    }

    /// 日历底部：今天 / 清空 / 关闭。
    fn date_footer(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .mt_2()
            .child(
                widgets::primary_button("date-today", "今天")
                    .on_click(cx.listener(|this, _, _, cx| this.page_date_today(cx))),
            )
            .child(
                widgets::button("date-clear", "清空").on_click(cx.listener(|this, _, _, cx| {
                    if let Some(pick) = this.page_tool.date_pick {
                        if let Some(editor) = this
                            .page_tool
                            .draft
                            .as_mut()
                            .and_then(|draft| draft.blocks.get_mut(pick.block))
                        {
                            editor.set_text("");
                        }
                    }
                    this.page_date_cancel(cx);
                })),
            )
            .child(div().flex_1())
            .child(
                widgets::button("date-close", "关闭")
                    .on_click(cx.listener(|this, _, _, cx| this.page_date_cancel(cx))),
            )
    }

    // ------------------------------------------------------------------
    // 导出 / 导入
    // ------------------------------------------------------------------
    /// 「给工具页改名」：改名 = 换文件名 + 换图片目录 + 重写块里的图片路径。
    pub fn page_rename_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        if self.page_tool.rename.is_none() {
            return div();
        }
        let focused = self.focus == FocusTarget::PageRename;
        let element = match self.editor_for(FocusTarget::PageRename) {
            Some(editor) => editor.element_focused("page-rename-input", focused),
            None => return div(),
        };
        let old = self
            .page_tool
            .rename
            .as_ref()
            .map(|(name, _)| name.clone())
            .unwrap_or_default();
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::hint(format!(
                "现在叫「{old}」。名字就是文件名，也会成为图片目录名。"
            )))
            .child(
                div()
                    .h(px(30.))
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
                        cx.listener(|this, ev: &gpui::MouseDownEvent, window, cx| {
                            this.focus_editor(FocusTarget::PageRename, ev.position, window, cx);
                        }),
                    ),
            )
            .child(widgets::hint(
                "回车确定。改完侧栏名字会跟着变，录进去的图片也还在。",
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        widgets::primary_button("page-rename-ok", "改名")
                            .on_click(cx.listener(|this, _, _, cx| this.page_rename_confirm(cx))),
                    )
                    .child(
                        widgets::button("page-rename-cancel", "取消")
                            .on_click(cx.listener(|this, _, _, cx| this.page_rename_cancel(cx))),
                    ),
            );
        self.overlay_frame("给这一页改名".to_string(), 460.0, body)
    }

    pub fn page_export_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let rows = [
            (
                "export-md",
                "导出 Markdown（.md）",
                "给人看 / 打印：图片按相对路径写，Typora、Word、VS Code 都能打开。不能再导入。",
            ),
            (
                "export-json",
                "导出数据（.json）",
                "给机器看：连模板一起带走，换台机器用「导入」读回来，字段、表、图片路径都还在。",
            ),
            (
                "import-json",
                "导入数据（.json）…",
                "并进当前这一页：新增的条目加进来，内容一样的自动跳过，不会重复、也不会覆盖。",
            ),
        ];
        let mut list = div().flex().flex_col().gap_2();
        for (id, title, note) in rows {
            let action = match id {
                "export-md" => 0,
                "export-json" => 1,
                _ => 2,
            };
            list = list.child(
                div()
                    .id(SharedString::from(format!("page-io-{id}")))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| match action {
                        0 => this.page_export_markdown(cx),
                        1 => this.page_export_json(cx),
                        _ => this.page_import_json(cx),
                    }))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme::c(theme::MUTED))
                            .child(note),
                    ),
            );
        }
        let body = div().flex().flex_col().gap_2().child(list).child(
            widgets::button("page-io-cancel", "取消").on_click(cx.listener(|this, _, _, cx| {
                this.page_tool.export_menu = false;
                cx.notify();
            })),
        );
        self.overlay_frame("导出 / 导入".to_string(), 520.0, body)
    }

    /// 单条导入撞了相同条目：列出页里那几条，问「覆盖还是跳过」。
    ///
    /// 相同条目可能不止一条（同内容重复录过），列表用滚动条；覆盖 = 删掉
    /// 这些重复的、再导入新的，跳过 = 什么都不动。
    pub fn page_import_conflict_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let Some(conflict) = self.page_tool.import_conflict.clone() else {
            return div();
        };
        let count = conflict.duplicates.len();
        let mut list = div()
            .id("import-conflict-list")
            .flex()
            .flex_col()
            .gap_1()
            .max_h(px(220.))
            .overflow_y_scroll();
        for (index, title) in conflict.duplicates.iter().enumerate() {
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme::c(theme::MUTED))
                            .child(format!("{}", index + 1)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.))
                            .child(title.clone()),
                    ),
            );
        }
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::hint(format!(
                "要导入的这条和页里 {count} 条内容相同：覆盖会删掉这些、换成新导入的；跳过就不导入。"
            )))
            .child(list)
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        widgets::danger_button("import-conflict-overwrite", "覆盖").on_click(
                            cx.listener(|this, _, _, cx| this.page_import_conflict_overwrite(cx)),
                        ),
                    )
                    .child(widgets::button("import-conflict-skip", "跳过").on_click(
                        cx.listener(|this, _, _, cx| this.page_import_conflict_skip(cx)),
                    ))
                    .child(widgets::button("import-conflict-cancel", "取消").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.page_tool.import_conflict = None;
                            cx.notify();
                        }),
                    )),
            );
        self.overlay_frame("导入撞了相同条目".to_string(), 440.0, body)
    }
}

/// 日历里的一格。
fn day_cell(
    year: i32,
    month: u32,
    day: u32,
    selected: bool,
    today: bool,
    cx: &mut Context<CarreApp>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(format!("date-day-{year}-{month}-{day}")))
        .w(px(38.))
        .h(px(30.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .text_size(px(12.))
        .cursor_pointer()
        .bg(if selected {
            theme::accent_fill()
        } else {
            theme::c(theme::PANEL)
        })
        .text_color(if selected {
            theme::fixed(theme::TEXT_ON_ACCENT)
        } else {
            theme::c(if today { theme::ACCENT } else { theme::TEXT })
        })
        .when(!selected, |d| {
            d.hover(|s| s.bg(theme::c(theme::ACCENT_SOFT)))
        })
        .child(day.to_string())
        .on_click(cx.listener(move |this, _, _, cx| this.page_date_set(day, cx)))
}

/// 日历标题里那句「给哪个字段挑日期」。
fn date_field_title(app: &CarreApp, block: usize) -> String {
    app.page_tool
        .template
        .as_ref()
        .and_then(|template| template.blocks.get(block))
        .map(|block| block.title().to_string())
        .unwrap_or_default()
}
