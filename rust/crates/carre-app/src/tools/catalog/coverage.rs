//! `CarreApp` 上属于「coverage」这一块的方法（从 catalog.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆四千行。

use super::*;

impl CarreApp {
    /// 「挂图进度」看板：目录 321 条按**手册页次**分组，一组一个框。
    ///
    /// 为什么按页分组：手册同一页上的 2~3 个编号用的是**同一张扫描件**，
    /// 挂一套图就等于全组都有 —— 分开展示会让人重复挂好几遍。
    pub fn coverage_view(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let mode = self.catalog_tool.coverage_mode;
        let snapshot = self.coverage_snapshot(mode);
        let cov = snapshot.coverage.clone();
        let groups = snapshot.groups.clone();

        let stats = coverage_stats(&cov);
        let toolbar = self.coverage_toolbar(mode, &groups, &cov, cx);

        // ---- 一组一个框 ----
        let mut list = div().flex().flex_col().gap_2().p_2();
        if groups.is_empty() {
            list = list.child(
                div()
                    .p_3()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child("这个筛选下没有条目"),
            );
        }
        for group in &groups {
            list = list.child(self.coverage_group_card(group, cx));
        }

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(stats)
            .child(toolbar)
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(COVERAGE_NOTE),
            )
            .child(
                div()
                    .id("coverage-scroll")
                    .flex_1()
                    .min_h_0()
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .rounded_md()
                    .bg(theme::c(theme::BG))
                    .overflow_y_scroll()
                    .child(list),
            )
    }

    /// 筛选条：模式开关 + 分组模式 + 分组操作 + 统计 + 导出。
    pub(crate) fn coverage_toolbar(
        &mut self,
        mode: usize,
        groups: &[PageGroup],
        cov: &carre_core::specs::Coverage,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        // 模式号沿用原来的 2/3（缺规格 / 缺技术条件），「缺标准件图」排第三但用 4
        let modes = [
            ("全部", 0usize),
            ("一张都没挂", 1),
            ("缺标准件图", 4),
            ("缺规格图", 2),
            ("缺技术条件图", 3),
        ];
        let mut mode_row = div().flex().items_center().gap_1();
        for (label, m) in modes {
            mode_row = mode_row.child(
                widgets::tool_toggle(
                    SharedString::from(format!("cov-mode-{m}")),
                    label,
                    mode == m,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.catalog_tool.coverage_mode = m;
                    this.catalog_tool.coverage_cache = None;
                    cx.notify();
                })),
            );
        }
        let mut toolbar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(mode_row)
            .child(tool_sep())
            .child(
                widgets::tool_toggle("cov-group-mode", "分组", self.catalog_tool.group_mode)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_group_mode(cx))),
            );
        // 分组模式下的操作条：勾了几个、并成一组 / 各自独立 / 恢复自动
        if self.catalog_tool.group_mode {
            toolbar = toolbar.child(self.coverage_group_actions(cx));
        }
        toolbar
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(format!(
                        "{} 组 · 缺 {} 条 · 槽位完成度 {:.0}%",
                        groups.len(),
                        cov.missing(),
                        cov.ratio() * 100.0
                    )),
            )
            .child(
                widgets::button("cov-export", "导出缺图清单").on_click(
                    cx.listener(|this, _, window, cx| this.export_missing_list(window, cx)),
                ),
            )
    }

    /// 分组模式下的「并成一组 / 各自独立 / 恢复自动」三个按钮 + 已勾数量。
    pub(crate) fn coverage_group_actions(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let picked = self.catalog_tool.group_pick.len();
        div()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .py_0p5()
            .rounded_sm()
            .border_1()
            .border_color(theme::c(theme::ACCENT))
            .bg(theme::c(theme::ACCENT_SOFT))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::ACCENT))
                    .child(if picked == 0 {
                        "点编号勾选…".to_string()
                    } else {
                        format!("已勾 {picked} 个")
                    }),
            )
            .child(
                widgets::button("cov-merge", "并成一组")
                    .on_click(cx.listener(|this, _, _, cx| this.merge_picked_group(cx))),
            )
            .child(
                widgets::button("cov-split", "各自独立")
                    .on_click(cx.listener(|this, _, _, cx| this.split_picked_group(cx))),
            )
            .child(
                widgets::button("cov-reset", "恢复自动")
                    .on_click(cx.listener(|this, _, _, cx| this.reset_picked_group(cx))),
            )
    }

    /// 一个同页组的小卡片（框子把组与组分开）。
    pub(crate) fn coverage_group_card(
        &self,
        group: &PageGroup,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        // 组与组之间必须有「框」的区别：只靠 1px 浅灰边线在浅底上几乎看不出来，
        // 所以每条卡再加一条 3px 的顶条 —— 全齐是绿，缺图是橙，一张没挂是红。
        let attached = group.slots.iter().filter(|v| **v).count();
        let stripe = if attached == 0 {
            theme::CARD_BORDER_DUP
        } else if attached == group.slots.len() {
            theme::SPEC_OK
        } else {
            theme::CARD_BORDER_WARN
        };
        div()
            .flex()
            .flex_col()
            .rounded_md()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::PANEL))
            .overflow_hidden()
            .child(div().h(px(3.)).w_full().bg(theme::c(stripe)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .child(self.coverage_group_header(group, cx))
                    .child(self.coverage_group_chips(group, cx)),
            )
    }

    /// 卡片顶行：页次徽章 + 编号数 +（手动组的组键）+ 三槽位标记 + 图来源 + 去重。
    pub(crate) fn coverage_group_header(
        &self,
        group: &PageGroup,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        // 三张图的状态：直接用组里第一个编号的「有效」结果
        let marks = self.slot_marks(group.slots);
        let mut header = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .px_1p5()
                    .py_0p5()
                    .rounded_sm()
                    .bg(theme::c(theme::ACCENT_SOFT))
                    .text_color(theme::c(theme::ACCENT))
                    .font_family(theme::FONT_MONO)
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .child(if group.page > 0 {
                        format!("P{}", group.page)
                    } else {
                        "无页次".to_string()
                    }),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(format!("{} 个编号", group.codes.len())),
            );
        // 手动并组/拆组的卡片把组键也写出来，一眼能看出「这组不是按页自动分的」
        if group.manual {
            header = header.child(
                div()
                    .px_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme::c(theme::ACCENT))
                    .font_family(theme::FONT_MONO)
                    .text_size(px(10.))
                    .text_color(theme::c(theme::ACCENT))
                    .child(format!("手动 · {}", group.key)),
            );
        }
        let mut header = header.child(div().flex_1()).child(marks);
        if let Some(source) = &group.source {
            header = header.child(
                div()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::MUTED))
                    .child(format!("图来自 {source}")),
            );
        }
        // 组内去重：同页扫描件被复制成好几份，「借用了但文件夹还在」的观感
        // 就是它们造成的。只清逐字节相同的副本（确认后移入回收站）。
        if let Some(first) = group.codes.first().cloned() {
            let id = SharedString::from(format!("cov-dedupe-{}", group.key));
            header =
                header.child(widgets::tool(id, "去重…").on_click(
                    cx.listener(move |this, _, _, cx| this.plan_group_dedupe(&first, cx)),
                ));
        }
        header
    }

    /// 卡片里的编号 chips：分组模式下点一下是勾选，平时点一下跳去目录看原图。
    pub(crate) fn coverage_group_chips(
        &self,
        group: &PageGroup,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut chips = div().flex().flex_wrap().items_center().gap_1();
        let group_mode = self.catalog_tool.group_mode;
        for code in &group.codes {
            let name = self
                .catalog
                .get(code)
                .map(|e| e.name.clone())
                .unwrap_or_default();
            let is_source = group.source.as_deref() == Some(code.as_str());
            let picked = self.catalog_tool.group_pick.contains(code);
            // 分组模式下前面多一个方框：点一下是勾选，不会跳走
            let label = if group_mode {
                format!("{} {code} {name}", if picked { "☑" } else { "☐" })
            } else if name.is_empty() {
                code.clone()
            } else {
                format!("{code} {name}")
            };
            let code_for = code.clone();
            let chip = widgets::chip(
                SharedString::from(format!("cov-{code}")),
                label,
                picked || is_source,
            )
            .when(!is_source || group_mode, |d| d.cursor_pointer());
            chips = chips.child(if group_mode {
                chip.on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_group_pick(code_for.clone(), cx);
                }))
            } else {
                chip.on_click(cx.listener(move |this, _, _, cx| {
                    // 点一下跳去目录看原图：省掉「复制编号 → 切工具 → 搜索」三步
                    this.switch_tool(TOOL_CATALOG, cx);
                    this.catalog_show(&code_for, cx);
                }))
            });
        }
        chips
    }

    /// 三个槽位的小标记（`✓` 有 / `·` 没有）。
    pub(crate) fn slot_marks(&self, slots: [bool; 3]) -> gpui::Div {
        let labels = ["标准件", "规格", "技术条件"];
        let mut row = div().flex().items_center().gap_2();
        for i in 0..slots.len() {
            // slots 的顺序是 IMAGE_SLOTS（标准件 / 技术条件 / 规格），这里按展示习惯重排
            let idx = [0, 2, 1][i];
            row = row.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(if slots[idx] {
                        theme::SPEC_OK
                    } else {
                        theme::MUTED
                    }))
                    .child(format!(
                        "{} {}",
                        if slots[idx] { "✓" } else { "·" },
                        labels[i]
                    )),
            );
        }
        row
    }

    /// 按页分组后的看板数据（缓存：切换筛选或重读规格时才重算）。
    pub fn coverage_snapshot(&mut self, mode: usize) -> std::rc::Rc<CoverageSnapshot> {
        if let Some(cached) = self.catalog_tool.coverage_cache.clone() {
            if self.catalog_tool.coverage_mode_cache == mode {
                return cached;
            }
        }
        // 1) 分组（与目录页「同页 N 个」共用同一个口径：同一组 = 同一个规格；
        //    组可以是按页次自动生成的，也可以是用户在界面上手动合并/拆开的）
        let all = carre_core::standards::groups(&self.catalog);

        let codes: Vec<String> = self.catalog.codes().cloned().collect();
        let coverage =
            carre_core::standards::coverage_of_effective(&self.catalog, &self.specs, &codes);

        let mut groups: Vec<PageGroup> = Vec::new();
        for group in all {
            let codes = group.codes;
            // 组的三张图状态 = 组里第一个编号的**有效**槽位（借用在组内是等价的）
            let slots = codes
                .first()
                .map(|code| {
                    carre_core::standards::effective_slots(&self.catalog, &self.specs, code)
                })
                .unwrap_or([false; 3]);
            // 组内真正存了图的那个编号（界面写「图来自 X」）
            let source = codes
                .iter()
                .find(|code| {
                    self.specs
                        .get(code)
                        .map(|part| {
                            carre_core::specs::IMAGE_SLOTS.iter().any(|slot| {
                                carre_core::specs::part_image_decl(part, slot).is_some()
                            })
                        })
                        .unwrap_or(false)
                })
                .cloned();
            let keep = match mode {
                1 => !slots.iter().any(|v| *v),
                2 => !slots[2],
                3 => !slots[1],
                4 => !slots[0],
                _ => true,
            };
            if !keep {
                continue;
            }
            groups.push(PageGroup {
                key: group.key,
                page: group.page,
                manual: group.manual,
                codes,
                source,
                slots,
            });
        }

        let snapshot = std::rc::Rc::new(CoverageSnapshot { groups, coverage });
        self.catalog_tool.coverage_cache = Some(snapshot.clone());
        self.catalog_tool.coverage_mode_cache = mode;
        snapshot
    }

    /// 导出缺图清单（TXT）：按页分组列出，一行一个编号，交给挂图的人照着补。
    pub fn export_missing_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let snapshot = self.coverage_snapshot(1);
        let mut lines: Vec<String> = Vec::new();
        for group in &snapshot.groups {
            let page = if group.page > 0 {
                format!("P{}", group.page)
            } else {
                "无页次".to_string()
            };
            for code in &group.codes {
                let name = self
                    .catalog
                    .get(code)
                    .map(|e| e.name.clone())
                    .unwrap_or_default();
                lines.push(format!("{code}\t{name}\t{page}\t标准件/规格/技术条件 都缺"));
            }
        }
        if lines.is_empty() {
            self.set_status("没有缺图的条目（每个组三个槽位至少都挂了一张）");
            cx.notify();
            return;
        }
        window.activate_window();
        let Some(path) = rfd::FileDialog::new()
            .set_title("保存缺图清单")
            .set_file_name("缺图清单.txt")
            .add_filter("文本文件", &["txt"])
            .save_file()
        else {
            window.activate_window();
            return;
        };
        let text = format!("编号\t产品名称\t页次\t缺什么\n{}\n", lines.join("\n"));
        match std::fs::write(&path, text) {
            Ok(_) => self.set_status(format!(
                "已导出 {} 条缺图清单：{}",
                lines.len(),
                path.display()
            )),
            Err(err) => self.set_status(format!("导出失败：{err}")),
        }
        window.activate_window();
        cx.notify();
    }
}
