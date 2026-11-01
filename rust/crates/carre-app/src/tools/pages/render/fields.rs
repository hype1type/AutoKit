//! `CarreApp` 里「fields」这一块（从 render.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 一个块的表单项。
    ///
    /// 排版交给模板里的「占宽 / 对齐 / 字号 / 加粗」：
    /// - 半栏的相邻两块由 `page_form_body` 并排放，这里只管自己那一格怎么排；
    /// - 对齐是「内容对齐」——输入框里的字、标签、下面的缩略图一起跟着走，
    ///   不然居中一个 `标准号` 只有字在中间、框还是从左往右写，看着别扭。
    pub(crate) fn page_field(
        &mut self,
        index: usize,
        block: &BlockDef,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        if let Some(decor) = field_decor(block) {
            return decor;
        }

        let height = field_height(block);
        let stacked = field_stacked(block, compact);
        let label_row = field_label_row(block, compact);

        let focused = self.focus == FocusTarget::EntryBlock(index);
        let readonly = !self.page_tool.editing;
        let readonly_text = self.field_readonly_text(index, block, readonly);

        let content = match block.kind {
            BlockKind::Select => self.page_field_select(index, block, readonly_text.as_ref(), cx),
            BlockKind::Parts => self
                .page_parts_field(index, block, readonly_text.is_some(), cx)
                .into_any_element(),
            _ => self.page_field_input(index, block, height, focused, readonly_text.as_ref(), cx),
        };

        // 图片块：把已经填进去的路径画成缩略图（点开看大图）
        // 只读时不给「从这一条去掉」—— 只读就该只读。
        let thumbs = if block.kind == BlockKind::Image {
            self.page_image_thumbs(index, block, !readonly, cx)
        } else {
            None
        };

        let mut row = div().flex().flex_col().gap_1();
        if stacked {
            row = row.child(label_row);
        } else {
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(label_row)
                    .child(div().flex_1()),
            );
        }
        row = row.child(content);
        if let Some(thumbs) = thumbs {
            row = row.child(thumbs);
        }
        let list_hint = match block.kind {
            BlockKind::Link => "一行一个链接",
            _ => "",
        };
        row.when(!list_hint.is_empty(), |d| d.child(widgets::hint(list_hint)))
            .into_any_element()
    }

    /// 只读时这一块要显示的文字（下拉读 `selects`，其它读草稿正文）。
    pub(crate) fn field_readonly_text(
        &self,
        index: usize,
        block: &BlockDef,
        readonly: bool,
    ) -> Option<String> {
        if !readonly {
            return None;
        }
        Some(if block.kind == BlockKind::Select {
            self.page_tool
                .draft
                .as_ref()
                .and_then(|d| d.selects.get(index).cloned())
                .unwrap_or_default()
        } else {
            self.page_tool
                .draft
                .as_ref()
                .and_then(|d| d.blocks.get(index))
                .map(|editor| editor.text.clone())
                .unwrap_or_default()
        })
    }

    /// 下拉块：候选 chips + （可选的）「＋ 新值」输入行。
    pub(crate) fn page_field_select(
        &mut self,
        index: usize,
        block: &BlockDef,
        readonly_text: Option<&String>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        if let Some(text) = readonly_text {
            return self
                .readonly_body(index, block, text, cx)
                .into_any_element();
        }
        let picked = self
            .page_tool
            .draft
            .as_ref()
            .and_then(|d| d.selects.get(index).cloned())
            .unwrap_or_default();
        let options = block.options.clone();
        let mut chips = div().flex().flex_wrap().items_center().gap_1();
        if options.is_empty() {
            chips = chips.child(widgets::hint("还没有候选值：点「＋ 新值」加一个"));
        }
        for option in options.iter() {
            let active = *option == picked;
            let picked_value = option.clone();
            chips = chips.child(
                widgets::chip(
                    SharedString::from(format!("opt-{index}-{option}")),
                    option.clone(),
                    active,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.page_pick_option(index, &picked_value, cx)
                })),
            );
        }
        // 存进来的值可能不在候选里（老数据 / 别处加的）：也要显示成「选中」
        if !picked.is_empty() && !options.iter().any(|option| option == &picked) {
            chips = chips.child(widgets::chip(
                SharedString::from(format!("opt-{index}-custom")),
                picked.clone(),
                true,
            ));
        }
        // ＋ 新值：临时加一个候选（只在本页本次运行内有效）
        let editing_new = self
            .page_tool
            .select_new
            .as_ref()
            .map(|(active, _)| *active == index)
            .unwrap_or(false);
        if !editing_new {
            return chips
                .child(
                    widgets::tool(SharedString::from(format!("opt-new-{index}")), "＋ 新值")
                        .on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.page_select_new_start(index, cx)
                            }),
                        ),
                )
                .into_any_element();
        }
        self.select_new_row(index, chips, cx)
    }

    /// 下拉「＋ 新值」那一行：输入框 + 确定 / 取消。
    pub(crate) fn select_new_row(
        &mut self,
        index: usize,
        chips: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let focused_new = self.focus == FocusTarget::EntrySelectNew(index);
        let input = self
            .page_tool
            .select_new
            .as_ref()
            .map(|(_, editor)| {
                editor.element_focused(
                    SharedString::from(format!("select-new-{index}")),
                    focused_new,
                )
            })
            .unwrap_or_else(|| div().id(SharedString::from(format!("select-new-empty-{index}"))));
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(chips)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(180.))
                            .h(px(26.))
                            .border_1()
                            .border_color(theme::c(if focused_new {
                                theme::ACCENT
                            } else {
                                theme::BORDER
                            }))
                            .rounded_sm()
                            .overflow_hidden()
                            .cursor_text()
                            .child(input)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                                    this.focus_editor(
                                        FocusTarget::EntrySelectNew(index),
                                        ev.position,
                                        window,
                                        cx,
                                    );
                                }),
                            ),
                    )
                    .child(
                        widgets::primary_button(
                            SharedString::from(format!("select-new-ok-{index}")),
                            "确定",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.page_select_new_confirm(index, cx)
                        })),
                    )
                    .child(
                        widgets::button(
                            SharedString::from(format!("select-new-cancel-{index}")),
                            "取消",
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.page_select_new_cancel(cx))),
                    )
                    .child(widgets::hint("回车确认")),
            )
            .into_any_element()
    }

    /// 普通输入块（文本 / 数值 / 日期 / 链接 / 图片）。
    pub(crate) fn page_field_input(
        &mut self,
        index: usize,
        block: &BlockDef,
        height: f32,
        focused: bool,
        readonly_text: Option<&String>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        if let Some(text) = readonly_text {
            return if block.kind == BlockKind::Image {
                // 只读的图片块：只剩缩略图，连一个按钮都不给
                div().into_any_element()
            } else if block.kind == BlockKind::Link {
                // 链接块在只读态要**能点**：记下来的就是给人点开看的
                self.readonly_links(block, text, cx).into_any_element()
            } else {
                self.readonly_body(index, block, text, cx)
                    .into_any_element()
            };
        }

        let border = if focused {
            theme::ACCENT
        } else {
            theme::BORDER
        };
        let element = self
            .page_tool
            .draft
            .as_ref()
            .and_then(|d| d.blocks.get(index))
            .map(|editor| {
                editor.element_focused(SharedString::from(format!("entry-block-{index}")), focused)
            })
            .unwrap_or_else(|| div().id(SharedString::from(format!("entry-block-empty-{index}"))));
        let text_box = div()
            .flex_1()
            .min_w_0()
            .h(px(height))
            .border_1()
            .border_color(theme::c(border))
            .rounded_sm()
            .overflow_hidden()
            .cursor_text()
            .child(element)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                    this.focus_editor(FocusTarget::EntryBlock(index), ev.position, window, cx);
                }),
            );

        match block.kind {
            BlockKind::Image => self.field_image_body(index, text_box, cx),
            BlockKind::Date => div()
                .flex()
                .items_center()
                .gap_2()
                .child(text_box)
                .child(
                    widgets::button(SharedString::from(format!("entry-date-{index}")), "选日期…")
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.page_date_start(index, cx)),
                        ),
                )
                .child(
                    widgets::tool(
                        SharedString::from(format!("entry-date-today-{index}")),
                        "今天",
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.page_date_start(index, cx);
                        this.page_date_today(cx);
                    })),
                )
                .into_any_element(),
            _ => div()
                .flex()
                .items_end()
                .gap_2()
                .child(text_box)
                .into_any_element(),
        }
    }

    /// 编辑态的图片块：工具条（选图 / 粘贴 / 路径开关）+ 可选的路径输入框。
    pub(crate) fn field_image_body(
        &mut self,
        index: usize,
        text_box: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        // 图片块平时不显示路径文本：那串 `C:/…/Q110.png` 对看的人没用，
        // 用户要看的是图。缩略图在下面画，这里只留「＋ 选图」
        // 和一个「手动改路径」的小开关（要粘链接时才用）。
        let editing = self.page_tool.image_path_edit == Some(index);
        let count = self
            .page_tool
            .draft
            .as_ref()
            .and_then(|d| d.blocks.get(index))
            .map(|e| {
                e.text
                    .lines()
                    .filter(|line| !line.trim().is_empty())
                    .count()
            })
            .unwrap_or(0);
        let mut bar = div().flex().items_center().gap_2().child(
            widgets::button(
                SharedString::from(format!("entry-image-{index}")),
                "＋ 选图",
            )
            .on_click(cx.listener(move |this, _, _, cx| this.page_pick_image(index, cx))),
        );
        // 「＋ 粘贴」：录检测记录时图多是截的，直接吃剪贴板
        bar = bar.child(
            widgets::button(
                SharedString::from(format!("entry-image-paste-{index}")),
                "＋ 粘贴",
            )
            .on_click(cx.listener(move |this, _, _, cx| this.page_paste_image(index, cx))),
        );
        bar = bar.child(widgets::hint(if count == 0 {
            "还没选图".to_string()
        } else {
            format!("已选 {count} 张")
        }));
        bar = bar.child(
            div()
                .id(SharedString::from(format!("entry-image-path-{index}")))
                .text_size(px(11.))
                .text_color(theme::c(theme::ACCENT))
                .cursor_pointer()
                .hover(|s| s.text_color(theme::c(theme::ACCENT_DEEP)))
                .on_click(cx.listener(move |this, _, _, cx| this.page_toggle_image_path(index, cx)))
                .child(if editing {
                    "收起路径"
                } else {
                    "手动改路径"
                }),
        );
        let mut body = div().flex().flex_col().gap_2().child(bar);
        if editing {
            body = body.child(div().flex().child(text_box));
        }
        body.into_any_element()
    }

    /// 只读的链接块：一行一个**能点的**链接。
    ///
    /// 以前只读态和普通文字一样是死的 —— 链接是记下来给人点开的，只读时点不动
    /// 等于白存。这里点一下交给系统默认浏览器 / 关联程序。
    pub(crate) fn readonly_links(
        &mut self,
        block: &BlockDef,
        text: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let align = block.align;
        let mut body = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .text_size(px(block.size.px()))
            .when(block.bold, |d| d.font_weight(gpui::FontWeight::BOLD));
        let lines: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        if lines.is_empty() {
            return body.child(
                div()
                    .when(align == Align::Center, |d| d.text_center())
                    .when(align == Align::Right, |d| d.text_right())
                    .text_color(theme::c(theme::HINT_TEXT))
                    .child("（空）"),
            );
        }
        for (position, line) in lines.iter().enumerate() {
            let url = line.to_string();
            body = body.child(
                div()
                    .id(SharedString::from(format!("page-link-{position}-{url}")))
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(align == Align::Right, |d| d.justify_end())
                    .when(align == Align::Center, |d| d.justify_center())
                    .text_color(theme::c(theme::ACCENT))
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme::c(theme::ACCENT_DEEP)))
                    .on_click(cx.listener(move |this, _, _, cx| this.page_open_link(&url, cx)))
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(line.to_string()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(theme::c(theme::MUTED))
                            .child("↗"),
                    ),
            );
        }
        body
    }

    /// 只读态的一块内容：就是一个排版好的文本，没有框、没有按钮。
    ///
    /// 空值也给一个「（空）」，否则只读时整行塌成一条线，看不出这里有个字段。
    pub(crate) fn readonly_body(
        &mut self,
        index: usize,
        block: &BlockDef,
        text: &str,
        _cx: &mut Context<Self>,
    ) -> gpui::Div {
        let _ = index;
        let mut body = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .text_size(px(block.size.px()))
            .when(block.bold, |d| d.font_weight(gpui::FontWeight::BOLD))
            .text_color(theme::c(if text.trim().is_empty() {
                theme::HINT_TEXT
            } else {
                theme::TEXT
            }));
        let align = block.align;
        if text.trim().is_empty() {
            body = body.child(
                div()
                    .when(align == Align::Center, |d| d.text_center())
                    .when(align == Align::Right, |d| d.text_right())
                    .child("（空）"),
            );
        } else if block.kind.is_multiline() {
            for line in text.lines() {
                body = body.child(
                    div()
                        .when(align == Align::Center, |d| d.text_center())
                        .when(align == Align::Right, |d| d.text_right())
                        .child(line.to_string()),
                );
            }
        } else {
            body = body.child(
                div()
                    .when(align == Align::Center, |d| d.text_center())
                    .when(align == Align::Right, |d| d.text_right())
                    .child(text.to_string()),
            );
        }
        body
    }

    /// 图片块下面那一排缩略图；点一张看大图。
    /// `allow_remove` 为假（只读态）时不给「从这一条去掉」。
    pub(crate) fn page_image_thumbs(
        &mut self,
        index: usize,
        block: &BlockDef,
        allow_remove: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let text = self
            .page_tool
            .draft
            .as_ref()
            .and_then(|d| d.blocks.get(index))
            .map(|e| e.text.clone())
            .unwrap_or_default();
        let paths: Vec<String> = text
            .lines()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect();
        if paths.is_empty() {
            return None;
        }
        let align = block.align;
        // 整栏的图片块占一整行，缩略图应该大一号、按原图比例铺开（Contain 保持
        // 比例不拉伸）；半栏块挤在另一半，维持小缩略图。这样整栏的示意图 / 大图
        // 一眼能看清，又不会大到撑满整个录入区。
        let geom = ThumbGeom::for_block(block);
        let mut strip = div().flex().flex_wrap().items_end().gap_2();
        if align == Align::Center {
            strip = strip.justify_center();
        } else if align == Align::Right {
            strip = strip.justify_end();
        }
        for path in &paths {
            strip = strip.child(self.image_thumb(index, path, &paths, geom, allow_remove, cx));
        }
        Some(strip.into_any_element())
    }

    /// 一张缩略图：图 + 文件名 +（编辑态）「从这一条去掉」。
    pub(crate) fn image_thumb(
        &mut self,
        index: usize,
        path: &str,
        paths: &[String],
        geom: ThumbGeom,
        allow_remove: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let ThumbGeom {
            thumb_w,
            thumb_h,
            cell_w,
        } = geom;
        // 块里存的可能是相对路径（新数据），也可能是绝对路径（老数据）
        let shown = carre_core::media::resolve(path);
        let mut cell = div()
            .id(SharedString::from(format!("page-thumb-{index}-{path}")))
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .w(px(cell_w))
            .rounded_sm()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .overflow_hidden()
            .cursor_pointer()
            .hover(|s| s.border_color(theme::c(theme::ACCENT)))
            .child(
                div()
                    .w(px(thumb_w))
                    .h(px(thumb_h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(theme::c(theme::SHEET_BG))
                    .child(match crate::image_view::page_thumb_async(&shown, cx) {
                        crate::image_view::PageThumb::Ready(texture) => gpui::img(texture)
                            .w(px(thumb_w))
                            .h(px(thumb_h))
                            .object_fit(gpui::ObjectFit::Contain)
                            .into_any_element(),
                        // 后台解码中：占位，别显示成「读不出来」
                        crate::image_view::PageThumb::Pending => div()
                            .text_size(px(10.))
                            .text_color(theme::c(theme::MUTED))
                            .child("解码中…")
                            .into_any_element(),
                        crate::image_view::PageThumb::Failed => div()
                            .text_size(px(10.))
                            .text_color(theme::c(theme::DANGER))
                            .child("读不出来")
                            .into_any_element(),
                    }),
            )
            .child(
                div()
                    .w(px(cell_w - 4.0))
                    .px_1()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::MUTED))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .child(
                        shown
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| path.to_string()),
                    ),
            );
        // 打开看大图：交给预览的路径要解析过（块里存的是相对路径）
        let open_at = shown.clone();
        let all_paths: Vec<std::path::PathBuf> = paths
            .iter()
            .map(|p| carre_core::media::resolve(p))
            .collect();
        let open_index = all_paths.iter().position(|p| *p == open_at).unwrap_or(0);
        let path_for_drop = path.to_string();
        cell = cell.on_click(cx.listener(move |this, _, _, cx| {
            this.open_image_preview(
                all_paths.clone(),
                open_index,
                "数据页 · 图片块".to_string(),
                String::new(),
                cx,
            )
        }));
        if allow_remove {
            cell = cell.child(
                div()
                    .id(SharedString::from(format!(
                        "page-thumb-drop-{index}-{path}"
                    )))
                    .w(px(108.))
                    .h(px(18.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::MUTED))
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme::c(theme::DANGER)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.page_drop_image(index, &path_for_drop, cx)
                    }))
                    .child("从这一条去掉"),
            );
        }
        cell
    }

    /// 列表顶部那个窄输入框（搜索）。
    pub(crate) fn page_input_row(
        &mut self,
        target: FocusTarget,
        id: &'static str,
        height: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let focused = self.focus == target;
        let element = match self.editor_for(target) {
            Some(editor) => editor.element_focused(id, focused),
            None => return div(),
        };
        div()
            .h(px(height))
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
            )
    }
}
