//! `CarreApp` 上属于「detail」这一块的方法（从 catalog.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆四千行。

use super::*;

impl CarreApp {
    /// 右栏信息区要显示的「字段 : 值」列表（编号 / 名称 / 标准 / 页次 / 备注 / 借用来源）。
    pub(crate) fn catalog_info(
        &self,
        entry: &carre_core::catalog::CatalogEntry,
        sources: &carre_core::standards::Sources,
    ) -> Vec<(String, String)> {
        let mut info = Vec::new();
        info.push(("编号".into(), entry.code.clone()));
        info.push(("产品名称".into(), entry.name.clone()));
        info.push((
            "采用标准".into(),
            if entry.standard.is_empty() {
                "（未收录）".into()
            } else {
                entry.standard.clone()
            },
        ));
        if entry.page > 0 {
            info.push(("页次".into(), format!("P{}", entry.page)));
        }
        if !entry.remark.is_empty() {
            info.push(("目录备注".into(), entry.remark.clone()));
        }
        let borrowed = standards::borrowed_from(sources, &entry.code);
        if !borrowed.is_empty() {
            info.push((
                "借用来源".into(),
                format!("表/图借自 {}", borrowed.join("、")),
            ));
        }
        info
    }

    /// 把这一条的三张图装进对应的栏：标准件图固定走左栏，技术条件 / 规格走右栏。
    pub(crate) fn catalog_load_panes(
        &mut self,
        entry: &carre_core::catalog::CatalogEntry,
        sources: &carre_core::standards::Sources,
    ) {
        let mut has_spec_image = false;
        let mut has_tech_image = false;
        for slot in [SLOT_PART, SLOT_TECH, SLOT_SPEC] {
            let source = sources
                .slot_source(slot)
                .cloned()
                .unwrap_or_else(|| entry.code.clone());
            let path = self
                .specs
                .get(&source)
                .and_then(|part| part_image_path(part, slot, Some(&source)));
            match slot {
                SLOT_PART => match path {
                    Some(path) => {
                        // 记录过的角度优先（转正一次就一直正着），没记录才用默认 90°
                        let rotate = carre_core::specs::rotation_of(&path).unwrap_or(PART_ROTATION);
                        self.catalog_tool.left.load(path, rotate, String::new())
                    }
                    None => {
                        self.catalog_tool.left.clear();
                        self.catalog_tool.left.note = self.slot_hint(slot, &entry.code);
                    }
                },
                SLOT_TECH => {
                    has_tech_image = path.is_some();
                    if self.catalog_tool.right_slot == SLOT_TECH {
                        self.load_right(slot, path, &entry.code, &source);
                    }
                }
                SLOT_SPEC => {
                    has_spec_image = path.is_some();
                    if self.catalog_tool.right_slot == SLOT_SPEC {
                        self.load_right(slot, path, &entry.code, &source);
                    }
                }
                _ => {}
            }
        }

        // 右栏自动显示有图的那一个（规格优先）
        let preferred = if has_spec_image {
            SLOT_SPEC
        } else if has_tech_image {
            SLOT_TECH
        } else {
            SLOT_SPEC
        };
        if self.catalog_tool.right_slot != preferred
            && (has_spec_image || has_tech_image || self.catalog_tool.right_slot.is_empty())
        {
            self.catalog_tool.right_slot = preferred.to_string();
            let slot = preferred;
            let source = sources
                .slot_source(slot)
                .cloned()
                .unwrap_or_else(|| entry.code.clone());
            let path = self
                .specs
                .get(&source)
                .and_then(|part| part_image_path(part, slot, Some(&source)));
            self.load_right(slot, path, &entry.code, &source);
        } else if !has_spec_image && !has_tech_image {
            let slot = self.catalog_tool.right_slot.clone();
            self.load_right(slot.as_str(), None, &entry.code, &entry.code);
        }
    }

    /// 目录切到新编号时，让开着的 PDF 取图窗口跟着跳到这个编号的页次。
    ///
    /// 没有 PDF 窗口就什么都不做；窗口已经关了句柄会被清掉（PdfWindow::close
    /// 回调 clear），这里用 `update` 失败也静默跳过 —— 跳不过去不是错，只是
    /// 得手动翻页。
    pub(crate) fn sync_pdf_window(
        &mut self,
        entry: &carre_core::catalog::CatalogEntry,
        cx: &mut Context<Self>,
    ) {
        let Some(handle) = self.pdf_handle else {
            return;
        };
        let code = entry.code.clone();
        let name = entry.name.clone();
        let page_no = entry.page;
        // PdfWindow 是独立窗口的根视图；通过它的句柄直接改状态
        let _ = handle.update(cx, |pdf: &mut crate::pdf_window::PdfWindow, _window, cx| {
            pdf.jump_to(code, name, page_no, cx);
        });
    }

    /// `code` 是当前选中的编号，`from` 是这张图**实际存在谁那儿**
    /// （组共用之后可能是隔壁编号，脚注里写清楚，免得以为挂错了）。
    pub(crate) fn load_right(
        &mut self,
        slot: &str,
        path: Option<std::path::PathBuf>,
        code: &str,
        from: &str,
    ) {
        match path {
            Some(path) => {
                // 右栏的图（技术条件 / 规格）也认记录过的角度：转正一次就记住
                let rotate = carre_core::specs::rotation_of(&path).unwrap_or(0);
                let hint = if from != code {
                    format!("{from} · {slot} 图（{code} 借用）")
                } else {
                    format!("{from} · {slot} 图")
                };
                self.catalog_tool.right.load(path, rotate, hint)
            }
            None => {
                self.catalog_tool.right.clear();
                self.catalog_tool.right.note = self.slot_hint(slot, code);
            }
        }
    }

    /// 右栏显示某个槽位的图（技术条件 ⇄ 规格）。裁剪时也用它来换图。
    pub fn show_right_slot(&mut self, slot: &str, cx: &mut Context<Self>) {
        self.catalog_tool.right_slot = slot.to_string();
        let Some(code) = self.catalog_tool.active_code.clone() else {
            cx.notify();
            return;
        };
        let sources = standards::sources_for(&self.catalog, &self.specs, &code);
        let source = sources
            .slot_source(slot)
            .cloned()
            .unwrap_or_else(|| code.clone());
        let path = self
            .specs
            .get(&source)
            .and_then(|part| part_image_path(part, slot, Some(&source)));
        self.load_right(slot, path, &code, &source);
        cx.notify();
    }

    pub(crate) fn slot_hint(&self, slot: &str, code: &str) -> String {
        let path_hint = format!("carre/data/specs/images/{}/", code);
        format!(
            "还没有{}图（把图片放到 {} 下，或用导入工具写入「图.{}」）",
            slot, path_hint, slot
        )
    }

    pub(crate) fn image_mark(&self, code: &str) -> &'static str {
        let sources = standards::sources_for(&self.catalog, &self.specs, code);
        let has = |slot: &str| {
            sources
                .slot_source(slot)
                .and_then(|source| self.specs.get(source))
                .and_then(|part| part_image_path(part, slot, None))
                .is_some()
        };
        if has(SLOT_SPEC) {
            "✓"
        } else if has(SLOT_PART) {
            "·"
        } else {
            ""
        }
    }

    /// 右栏标题：第一行「编号 + 名称」，第二行是标准 / 页次 / 备注这类对照信息，
    /// 右端挂「加入选型」「刷新数据」。
    /// 标题行右端：「加入选型」和「刷新数据」。
    pub(crate) fn catalog_detail_actions(
        &mut self,
        title_line: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut title_line = title_line;
        if let Some(code) = self.catalog_tool.active_code.clone() {
            let picked = self.catalog_tool.is_picked(&code);
            title_line = title_line
                .child(div().flex_1())
                .child(
                    widgets::tool_toggle(
                        "cat-pick",
                        if picked {
                            "已在选型"
                        } else {
                            "加入选型"
                        },
                        picked,
                    )
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.catalog_toggle_pick(&code, cx)),
                    ),
                )
                .child(
                    widgets::tool("cat-refresh", "刷新数据").on_click(cx.listener(
                        |this, _, _, cx| {
                            if let Some(code) = this.catalog_tool.active_code.clone() {
                                this.catalog_select(&code, cx);
                            }
                            this.set_status("已重读规格数据");
                        },
                    )),
                );
        }
        title_line
    }

    pub(crate) fn catalog_detail_header(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        // 标题两行：第一行「编号 + 名称」，第二行才是标准/页次/备注这类对照信息。
        // 原来一行塞六段文字，编号还重复两遍，窗口一窄就挤成一条糊。
        let mut title_line = div().flex().items_center().gap_2().min_w_0();
        let mut meta_line = div()
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .overflow_hidden();
        let mut name_text = String::new();
        if let Some(code) = &self.catalog_tool.active_code {
            title_line = title_line
                .child(
                    div()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .bg(theme::c(theme::ACCENT_SOFT))
                        .text_color(theme::c(theme::ACCENT))
                        .font_family(theme::FONT_MONO)
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(13.))
                        .child(code.clone()),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme::c(theme::MUTED))
                        .child("·"),
                );
        }
        let mut meta_first = true;
        for (key, value) in &self.catalog_tool.info {
            match key.as_str() {
                "编号" => {}
                "产品名称" => name_text = value.clone(),
                _ => {
                    if !meta_first {
                        meta_line = meta_line.child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme::c(theme::SEP_TEXT))
                                .child("|"),
                        );
                    }
                    meta_first = false;
                    // 备注、借用来源是自由文本，长度不定。窗口宽时它们跟标准/页次并排；
                    // 窄了就让它们收缩并显示省略号，短字段（标准 / 页次）保持完整不被压。
                    let long = matches!(key.as_str(), "目录备注" | "借用来源");
                    let mut item = div().flex().gap_1().whitespace_nowrap();
                    item = if long {
                        item.min_w_0().overflow_hidden()
                    } else {
                        item.flex_shrink_0()
                    };
                    let label = div()
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .text_color(theme::c(theme::MUTED))
                        .child(key.clone());
                    let value_div = if long {
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_size(px(11.))
                            .child(value.clone())
                    } else {
                        div().text_size(px(11.)).child(value.clone())
                    };
                    meta_line = meta_line.child(item.child(label).child(value_div));
                }
            }
        }
        if !name_text.is_empty() {
            title_line = title_line.child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(name_text),
            );
        }
        let title_line = self.catalog_detail_actions(title_line, cx);

        let mut header = div().flex().flex_col().gap_1().min_w_0().child(title_line);
        // 一个元信息都没有时别留一行空盒子
        if !meta_first {
            header = header.child(meta_line);
        }
        header
    }

    /// 右栏槽位切换（技术条件 / 规格）：放在右栏标题行里，切的就是那一栏。
    pub(crate) fn catalog_slot_switch(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        // 右栏槽位切换（放在右栏标题行里：它切的就是那一栏）
        let mut slot_switch = div().flex().items_center().gap_1();
        if let Some(code) = self.catalog_tool.active_code.clone() {
            let sources = standards::sources_for(&self.catalog, &self.specs, &code);
            for slot in [SLOT_TECH, SLOT_SPEC] {
                let active = self.catalog_tool.right_slot == slot;
                let has = sources
                    .slot_source(slot)
                    .and_then(|src| self.specs.get(src))
                    .and_then(|part| part_image_path(part, slot, None))
                    .is_some();
                slot_switch = slot_switch.child(
                    {
                        let mut button = widgets::tool_toggle(
                            SharedString::from(format!("slot-{}", slot)),
                            slot,
                            active,
                        );
                        if has {
                            // 有图就在后面点一颗绿点，别把「✓」塞进文字里（容易被当成标题）
                            button = button.child(
                                div()
                                    .ml_1()
                                    .text_size(px(9.))
                                    .text_color(theme::c(theme::SPEC_OK))
                                    .child("●"),
                            );
                        }
                        button
                    }
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.show_right_slot(slot, cx);
                    })),
                );
            }
        }
        slot_switch
    }

    /// 「复制」按钮：把当前活动栏那张图复制到系统剪贴板（可粘贴到微信 / Word）。
    pub(crate) fn copy_active_image(&mut self, cx: &mut Context<Self>) {
        let index = self.catalog_tool.active_pane;
        let path = self
            .catalog_tool
            .pane_mut(index)
            .path
            .clone()
            .unwrap_or_default();
        if path.as_os_str().is_empty() || !path.is_file() {
            self.set_status("这一栏还没有图片，没得复制");
            cx.notify();
            return;
        }
        if crate::platform::clipboard_write_image(&path) {
            self.set_status(format!("已把这张图复制到剪贴板：{}", path.display()));
        } else {
            self.set_status("复制失败：图片写不进剪贴板");
        }
        cx.notify();
    }

    /// 「同组」那一行：同组就是同一个规格，共用一套图与表；点一下跳到那一条。
    pub(crate) fn catalog_group_bar(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        // 「同组」那一行：同一组就是**同一个规格**，共用一套图与表。
        // 默认按页次自动分组，也可以在「挂图进度」里手动合并/拆开（存 page_groups.json），
        // 两处口径完全一样。只在这个编号**有组员**时出现；点一下跳过去。
        let mut page_bar = div().flex().items_center().gap_1();
        if let Some(code) = self.catalog_tool.active_code.clone() {
            let members = standards::group_members_of(&self.catalog, &code);
            if members.len() >= 2 {
                let page = standards::page_of(&self.catalog, &code);
                let manual = self.catalog.is_manual_group(&code);
                let sources = standards::sources_for(&self.catalog, &self.specs, &code);
                let source_codes: Vec<String> = sources
                    .slots
                    .iter()
                    .filter_map(|(_, src)| src.clone())
                    .chain(sources.table.clone())
                    .collect();
                page_bar = page_bar
                    .child(
                        div()
                            .px_1p5()
                            .rounded_sm()
                            .bg(theme::c(theme::ACCENT_SOFT))
                            .text_color(theme::c(theme::ACCENT))
                            .font_family(theme::FONT_MONO)
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .child(if page > 0 {
                                format!("P{page}")
                            } else {
                                "无页次".to_string()
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme::c(theme::MUTED))
                            .child(format!("同组 {} 个：", members.len())),
                    );
                if manual {
                    page_bar = page_bar.child(
                        div()
                            .px_1()
                            .rounded_sm()
                            .border_1()
                            .border_color(theme::c(theme::ACCENT))
                            .text_size(px(10.))
                            .text_color(theme::c(theme::ACCENT))
                            .child("手动"),
                    );
                }
                for member in members {
                    let current = member == code;
                    // 数据来自别人时标「（数据）」，一眼看出借的是谁。
                    let label = if source_codes.contains(&member) {
                        format!("{member}（数据）")
                    } else {
                        member.clone()
                    };
                    let id = SharedString::from(format!("std-{member}"));
                    let chip = widgets::chip(id, label, current);
                    let chip = if current {
                        chip // 自己是当前条目，不做点击反馈
                    } else {
                        chip.on_click(cx.listener(move |this, _, _, cx| {
                            this.catalog_show(&member, cx);
                            this.set_status(format!("同组的另一个编号：{member}"));
                            cx.notify();
                        }))
                    };
                    page_bar = page_bar.child(chip);
                }
                // 手动指定「这一组用谁那一套」：给了之后整组都读它（真借用）。
                // 平时挂图 / 裁图会自动指过来，这里是可以反悔的入口。
                let mine = self
                    .catalog
                    .shares_of(&code)
                    .values()
                    .all(|src| src == &code)
                    && !self.catalog.shares_of(&code).is_empty();
                page_bar = page_bar.child(div().flex_1()).child(
                    widgets::tool_toggle("std-share-this", "整组用本编号", mine)
                        .on_click(cx.listener(|this, _, _, cx| this.share_group_with_active(cx))),
                );
            }
        }
        page_bar
    }

    /// 看图工具条：把图弄进来 / 调画面 / 换栏内容 / 维护数据。
    ///
    /// 按用途分组、中间用竖线隔开；宽度不够自然折行（写死两排窄窗口下反而空一片）。
    pub(crate) fn catalog_toolbar(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let crop_on = self.catalog_tool.crop.is_some();

        let toolbar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(
                widgets::tool("cat-fit", "适应").on_click(cx.listener(|this, _, _, cx| {
                    this.catalog_fit();
                    cx.notify();
                })),
            )
            .child(
                widgets::tool("cat-rot", "旋转").on_click(cx.listener(|this, _, _, cx| {
                    this.catalog_rotate();
                    cx.notify();
                })),
            )
            .child(tool_sep())
            .child(widgets::tool("cat-import", "文件…").on_click(cx.listener(
                |this, _, window, cx| {
                    let index = this.catalog_tool.active_pane;
                    this.import_slot_image(index, window, cx);
                },
            )))
            .child(
                widgets::tool("cat-paste", "粘贴").on_click(cx.listener(|this, _, _, cx| {
                    let index = this.catalog_tool.active_pane;
                    this.paste_slot_image(index, cx);
                })),
            )
            .child(
                widgets::tool("cat-copy", "复制").on_click(cx.listener(|this, _, _, cx| {
                    this.copy_active_image(cx);
                })),
            )
            .child(tool_sep())
            .child(
                widgets::tool_toggle("cat-crop", "裁剪", crop_on)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_crop_mode(cx))),
            )
            // 手册 PDF 里直接框图：单独开一个窗口（A4 页在两栏里缩到看不清）
            .child(
                widgets::tool("cat-pdf", "PDF 取图…")
                    .on_click(cx.listener(|this, _, window, cx| this.open_pdf_window(window, cx))),
            )
            .child(tool_sep())
            .child(
                widgets::tool("cat-detach", "移除").on_click(cx.listener(|this, _, _, cx| {
                    let index = this.catalog_tool.active_pane;
                    this.remove_slot_image(index, cx);
                })),
            )
            // 换这一栏显示什么、以及数据维护。
            // 「滚轮缩放」那个开关收成一句脚注（见每栏底部状态行）：单独滚轮＝平移、
            // 按住 Ctrl 滚轮＝缩放，两种随时都在，不必再切一次模式。
            .child(tool_sep())
            .child(
                widgets::tool("cat-swap", "技术条件⇄规格")
                    .on_click(cx.listener(|this, _, _, cx| this.swap_tech_spec(cx))),
            )
            .child(tool_sep())
            .child(
                widgets::tool("cat-folder", "打开文件夹").on_click(cx.listener(
                    |this, _, _, cx| {
                        let index = this.catalog_tool.active_pane;
                        this.open_image_folder(index, cx);
                    },
                )),
            )
            // 目录源数据（编号 / 名称 / 标准 / 页次 / 备注）的入口：
            // 放在这排按钮里而不是标题右侧 —— 标题那行被绘图区压着，点不到。
            .child(
                widgets::tool("cat-edit", "编辑条目…")
                    .on_click(cx.listener(|this, _, _, cx| this.open_edit_entry(cx))),
            )
            // 图片编辑流水：挂图 / 裁剪 / 移除都能从这里回滚
            .child(
                widgets::tool("cat-history", "历史…")
                    .on_click(cx.listener(|this, _, _, cx| this.open_image_history(cx))),
            )
            // 数据体检：借不到 / 文件丢了这类「不报错的错」
            .child(
                widgets::tool("cat-audit", "体检…")
                    .on_click(cx.listener(|this, _, _, cx| this.open_audit(cx))),
            );

        div()
            .px_2()
            .py_1()
            .rounded_sm()
            .bg(theme::c(theme::TOOLBAR_BG))
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .child(toolbar)
    }

    pub(crate) fn catalog_detail(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let header = self.catalog_detail_header(cx);

        let slot_switch = self.catalog_slot_switch(cx);

        let left_label = "标准件图片".to_string();
        let right_label = self.catalog_tool.right_slot.clone();
        // 两栏宽度按记住的比例分：总量取上一帧两栏画布宽之和（首帧还量不到就先对半，
        // 下一帧立刻按比例摆正）。比例可以是拖出来的，也可以是「设置」里点的。
        let measured = f32::from(self.catalog_tool.left.bounds.get().size.width)
            + f32::from(self.catalog_tool.right.bounds.get().size.width);
        let split = self.catalog_tool.split;
        let left_width = (measured > 80.0).then(|| (measured * split).round());
        let left = self.pane_view(0, &left_label, None, left_width, cx);
        let right = self.pane_view(1, &right_label, Some(slot_switch), None, cx);
        let divider = self.catalog_split_divider(cx);

        let page_bar = self.catalog_group_bar(cx);

        // 一套看图工具，作用于**点过的那一栏**（标题带竖条的就是它）。
        // 按用途分组、中间用竖线隔开：左半「把图弄进来 / 调整画面」，
        // 右半「换这一栏的内容、维护数据」。宽度不够就自然折行 —— 写死两排
        // 在窄窗口下反而会空出一大片，工具条自己会排。
        // 缩放不再占按钮：滚轮平移、Ctrl + 滚轮缩放（见 `ImagePane::wheel`），
        // 「适应」一键回到整幅 —— 少几个按钮，行也就不会挤到第二排去。
        let toolbar = self.catalog_toolbar(cx);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap_1()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .rounded_md()
            .bg(theme::c(theme::PANEL))
            .p_2()
            .child(header)
            .child(page_bar)
            .child(toolbar)
            .children(self.crop_bar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_2()
                    .child(left)
                    .child(divider)
                    .child(right),
            )
    }
}
