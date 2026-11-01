//! `CarreApp` 上属于「crop」这一块的方法（从 catalog.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆四千行。

use super::*;

impl CarreApp {
    /// 裁剪面板（只在裁剪模式出现）：当前组、各组指派的槽位、生成按钮。
    ///
    /// 放在工具栏下面而不是弹窗里：裁的时候要一边看框一边改组号，
    /// 弹窗一挡，图上框了什么就看不见了。
    pub(crate) fn crop_bar(&mut self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let crop = self.catalog_tool.crop.as_ref()?;
        let current = crop.group;
        let total = crop.total();
        let max = crop.max_group();
        let code = crop.code.clone();
        // 这次裁剪碰过哪几张图（每张一个 chip，点一下把那一栏切过去）
        let left_path = self.catalog_tool.left.path.clone();
        let right_path = self.catalog_tool.right.path.clone();
        let sources: Vec<(usize, String, String, usize, bool)> = crop
            .sources
            .iter()
            .enumerate()
            .filter(|(index, _)| crop.count_on(*index) > 0)
            .map(|(index, source)| {
                // 「哪张正在看」只能比路径：技术条件和规格同在右栏，比栏位分不出来
                let shown = if source.pane == 0 {
                    left_path.as_ref()
                } else {
                    right_path.as_ref()
                };
                (
                    index,
                    source.label.clone(),
                    source.slot.clone(),
                    crop.count_on(index),
                    shown == Some(&source.path),
                )
            })
            .collect();
        let groups: Vec<(usize, usize, String)> = (1..=max)
            .map(|group| (group, crop.count_of(group), crop.slot_of(group).to_string()))
            .collect();

        let head = self.crop_head(total, current, &code, cx);
        let source_row = Self::crop_source_row(sources, cx);
        let chips_row = self.crop_group_chips(groups, current, cx);

        Some(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .px_2()
                .py_1()
                .rounded_sm()
                .border_1()
                .border_color(theme::c(theme::ACCENT))
                .bg(theme::c(theme::ACCENT_SOFT))
                .child(head)
                .child(source_row)
                .child(chips_row),
        )
    }

    /// 第一行：说明 + 新组 / 撤回 / 清空 + 「生成并挂图」。
    ///
    /// 以前全塞一行 flex_wrap，组一多就把「生成并挂图」挤出可视区，
    /// 用户看不到确认按钮，白框了一堆区域，所以这里分了三行。
    pub(crate) fn crop_head(
        &mut self,
        total: usize,
        current: usize,
        code: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .min_w_0()
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::ACCENT))
                    .child(format!(
                        "裁剪 · {} · 已框 {total} 块 · 在图上拖出区域（右键删框）",
                        code
                    )),
            )
            .child(tool_sep())
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(format!("新框归组 {current}")),
            )
            .child(
                widgets::button("crop-new-group", "＋ 新组")
                    .on_click(cx.listener(|this, _, _, cx| this.crop_next_group(cx))),
            )
            .child(
                widgets::button("crop-undo", "撤回一块")
                    .on_click(cx.listener(|this, _, _, cx| this.crop_undo(cx))),
            )
            .child(
                widgets::button("crop-clear", "清空")
                    .on_click(cx.listener(|this, _, _, cx| this.crop_clear(cx))),
            )
            .child(div().flex_1())
            .child(
                widgets::primary_button("crop-apply", format!("生成并挂图（{total} 块）"))
                    .flex_none()
                    .on_click(cx.listener(|this, _, _, cx| this.apply_crops(cx))),
            )
    }

    /// 每组一个标签：组号 + 块数 + 槽位选择。点标签 = 之后画的区域归这组。
    pub(crate) fn crop_group_chips(
        &mut self,
        groups: Vec<(usize, usize, String)>,
        current: usize,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut chips_row = div().flex().flex_wrap().items_center().gap_2();
        for (group, count, assigned) in groups {
            let focus = group == current;
            let mut chips = div()
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .py_0p5()
                .rounded_sm()
                .border_1()
                .border_color(if focus {
                    gpui::rgb(theme::ACCENT)
                } else {
                    gpui::rgb(theme::crop_color(group))
                })
                .cursor(gpui::CursorStyle::PointingHand)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        this.crop_focus_group(group, cx)
                    }),
                )
                .child(
                    div()
                        .px_1()
                        .rounded_sm()
                        .bg(gpui::rgb(theme::crop_color(group)))
                        .text_color(gpui::rgb(theme::TEXT_ON_ACCENT))
                        .text_size(px(10.))
                        .font_weight(FontWeight::BOLD)
                        .child(format!("{group}")),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme::c(if focus { theme::TEXT } else { theme::MUTED }))
                        .child(format!("{count} 块")),
                );
            for slot in [SLOT_TECH, SLOT_SPEC, SLOT_PART] {
                let on = assigned == slot;
                chips = chips.child(
                    widgets::tool_toggle(
                        SharedString::from(format!("crop-slot-{group}-{slot}")),
                        slot,
                        on,
                    )
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.crop_set_slot(group, slot, cx)),
                    ),
                );
            }
            chips_row = chips_row.child(chips);
        }
        chips_row
    }

    /// 「哪张图上框了几块」：技术条件与规格是两张图，切过去框的时候
    /// 需要一眼知道另一边还有多少块、点一下就能切回去。
    pub(crate) fn crop_source_row(
        sources: Vec<(usize, String, String, usize, bool)>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut source_row = div().flex().flex_wrap().items_center().gap_1().child(
            div()
                .text_size(px(11.))
                .text_color(theme::c(theme::MUTED))
                .child("源图"),
        );
        if sources.is_empty() {
            source_row = source_row.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::HINT_TEXT))
                    .child("（还在图上框第一块）"),
            );
        }
        for (index, label, _slot, count, on) in sources {
            source_row = source_row.child(
                widgets::chip(
                    SharedString::from(format!("crop-src-{index}")),
                    format!("{label} · {count} 块"),
                    on,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.crop_focus_source(index, cx))),
            );
        }
        source_row
    }

    /// 进 / 出裁剪模式。
    ///
    /// 裁的是**图上正在显示的那张图**，而且两张图可以一起裁：右栏在
    /// 「技术条件 / 规格」之间切换，切过去再框几块 —— 每块都记着自己来自哪张图，
    /// 切回来框还在，不会串到另一张图上。
    pub fn toggle_crop_mode(&mut self, cx: &mut Context<Self>) {
        if self.catalog_tool.crop.take().is_some() {
            self.set_status("已退出裁剪");
            cx.notify();
            return;
        }
        let Some(code) = self.catalog_tool.active_code.clone() else {
            self.set_status("先在左边选一个编号，再裁图");
            cx.notify();
            return;
        };
        // 默认裁的是「当前栏」，但用户常常没点图就按了裁剪 ——
        // 那栏要是空的就自动挪到有图的那栏去，别让人先切栏再回来重按。
        let mut index = self.catalog_tool.active_pane.min(1);
        if !self.catalog_tool.pane_mut(index).has_image() {
            let other = 1 - index;
            if self.catalog_tool.pane_mut(other).has_image() {
                index = other;
                self.catalog_tool.active_pane = other;
            }
        }
        let (path, rotate) = {
            let pane = self.catalog_tool.pane_mut(index);
            if !pane.has_image() {
                (None, 0)
            } else {
                (pane.path.clone(), pane.rotation)
            }
        };
        let Some(path) = path else {
            self.set_status("这一栏还没有图片：先挂一张，或切到有图的那一栏再裁");
            cx.notify();
            return;
        };
        let slot = if index == 0 {
            SLOT_PART.to_string()
        } else {
            self.catalog_tool.right_slot.clone()
        };
        let source = CropSource {
            path,
            label: format!("{code} · {slot}"),
            slot: slot.clone(),
            pane: index,
            rotate,
        };
        self.catalog_tool.crop = Some(CropState::new(code, slot, source));
        self.set_status(
            "裁剪：在图上拖出区域（右键删框）· 同组的多块会拼成一张图 · \
             右栏切到另一张图还能继续框，两组图各自成立",
        );
        cx.notify();
    }

    /// 拖完一块：按当前组号记下来（组号由「＋ 新组」推进）。
    ///
    /// `source` 是这块区域所在的**那张图**。组里第一块决定这一组挂哪个槽位：
    /// 在技术条件图上框的第一块，默认就挂技术条件 —— 这正是以前「技术条件的框
    /// 跑到规格图上」的根因（组槽位当初是跟着右栏当前槽位定的）。
    ///
    /// 切到另一张图（技术条件 → 规格）接着框时，如果当前组已经指派给前一张图
    /// 的槽位，会**自动开一组**：两张图各成一组、各挂各的槽位，一次「生成并挂图」
    /// 就能同时挂上（以前会挤进同一组，拼成一张全挂到前一个槽位）。
    pub fn push_crop_rect(
        &mut self,
        rect: (f32, f32, f32, f32),
        source: CropSource,
        cx: &mut Context<Self>,
    ) {
        let Some(crop) = self.catalog_tool.crop.as_mut() else {
            return;
        };
        let slot = source.slot.clone();
        let label = source.label.clone();
        let src = crop.source_index(source);
        let (group, forked) = crop.group_for_new_rect(&slot);
        let first_of_group = crop.count_of(group) == 0;
        if first_of_group && matches!(slot.as_str(), SLOT_TECH | SLOT_SPEC | SLOT_PART) {
            crop.set_slot(group, &slot);
        }
        crop.rects.push(CropRect {
            x: rect.0,
            y: rect.1,
            w: rect.2,
            h: rect.3,
            group,
            src,
        });
        let count = crop.total();
        let in_group = crop.count_of(group);
        let on_image = crop.count_on(src);
        let others = crop.other_sources(src);
        let assigned = crop.slot_of(group).to_string();
        self.set_status(format!(
            "已框 {count} 块（{label} 上 {on_image} 块 · 组 {group} 共 {in_group} 块 → {assigned}）{}{}",
            if forked {
                format!("；换了一张图，已自动开组 {group}（两张图各挂各的槽位）")
            } else {
                String::new()
            },
            if others > 0 {
                "；另一张图上还有框，切过去继续框"
            } else {
                ""
            }
        ));
        cx.notify();
    }

    pub fn crop_next_group(&mut self, cx: &mut Context<Self>) {
        let Some(crop) = self.catalog_tool.crop.as_mut() else {
            return;
        };
        let group = crop.max_group() + 1;
        crop.group = group;
        // 新组的默认槽位：跟上一组错开（技术条件 ⇄ 规格），少改一次
        let previous = crop
            .slots
            .get(group.saturating_sub(2))
            .cloned()
            .unwrap_or_else(|| SLOT_SPEC.to_string());
        let slot = match previous.as_str() {
            SLOT_TECH => SLOT_SPEC,
            SLOT_SPEC => SLOT_TECH,
            _ => SLOT_SPEC,
        };
        crop.set_slot(group, slot);
        self.set_status(format!("新画的区域归到组 {group}（槽位默认 {slot}，可改）"));
        cx.notify();
    }

    /// 点组标签：把「之后画的区域归到哪组」切过去（不用逐块改组号）。
    pub fn crop_focus_group(&mut self, group: usize, cx: &mut Context<Self>) {
        let Some(crop) = self.catalog_tool.crop.as_mut() else {
            return;
        };
        crop.group = group;
        let slot = crop.slot_of(group).to_string();
        self.set_status(format!("新画的区域归到组 {group}（槽位 {slot}）"));
        cx.notify();
    }

    /// 点「源图」标签：把那张图切到对应栏上（技术条件 ⇄ 规格）。
    ///
    /// 两张图都能裁，但一次只看得到一张；这个按钮就是在两张之间来回跳，
    /// 旁边还写着另一张上已经框了几块，不怕漏。
    pub fn crop_focus_source(&mut self, src: usize, cx: &mut Context<Self>) {
        let Some(source) = self
            .catalog_tool
            .crop
            .as_ref()
            .and_then(|crop| crop.sources.get(src).cloned())
        else {
            return;
        };
        if source.pane == 0 {
            self.catalog_tool.active_pane = 0;
            self.set_status(format!("已切到左栏：{}", source.label));
            cx.notify();
            return;
        }
        self.catalog_tool.active_pane = 1;
        self.show_right_slot(&source.slot, cx);
        self.set_status(format!("已切到右栏：{}", source.label));
    }

    /// 点框上的组号徽章：在 1..=最大组 之间循环（区域归错组时不用重画）。
    pub fn crop_cycle_group(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(crop) = self.catalog_tool.crop.as_mut() else {
            return;
        };
        let Some(rect) = crop.rects.get(index).copied() else {
            return;
        };
        let max = crop.max_group();
        let next = if rect.group >= max { 1 } else { rect.group + 1 };
        if let Some(rect) = crop.rects.get_mut(index) {
            rect.group = next;
        }
        self.set_status(format!("第 {} 块改到组 {next}", index + 1));
        cx.notify();
    }

    pub fn crop_delete_rect(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(crop) = self.catalog_tool.crop.as_mut() else {
            return;
        };
        if index < crop.rects.len() {
            crop.rects.remove(index);
            self.set_status(format!("已删掉第 {} 块", index + 1));
        }
        cx.notify();
    }

    /// 撤回：删掉最后画的那一块。
    pub fn crop_undo(&mut self, cx: &mut Context<Self>) {
        let Some(crop) = self.catalog_tool.crop.as_mut() else {
            return;
        };
        match crop.rects.pop() {
            Some(rect) => {
                let index = crop.rects.len() + 1;
                self.set_status(format!("已撤回第 {index} 块（组 {}）", rect.group));
            }
            None => self.set_status("还没有框过区域"),
        }
        cx.notify();
    }

    pub fn crop_clear(&mut self, cx: &mut Context<Self>) {
        if let Some(crop) = self.catalog_tool.crop.as_mut() {
            crop.rects.clear();
            crop.group = 1;
        }
        self.set_status("已清空裁剪框");
        cx.notify();
    }

    pub fn crop_set_slot(&mut self, group: usize, slot: &str, cx: &mut Context<Self>) {
        if let Some(crop) = self.catalog_tool.crop.as_mut() {
            crop.set_slot(group, slot);
        }
        self.set_status(format!("组 {group} → {slot}"));
        cx.notify();
    }

    /// 把框出来的区域合并成图，挂到各自的槽位。
    ///
    /// 每块区域**从它自己那张源图**里裁（同一槽位内按组号、再按画框顺序上下拼接）。
    /// 一次会话可以裁**两张图**：技术条件和规格各框几块，两组各挂各的槽位，
    /// 按一次「生成并挂图」就都挂上了。
    ///
    /// 循环按**槽位**走、不是按组：同一个槽位可能被分成好几组（分段框、补框），
    /// 它们本来就该拼成这一槽位的一张图。以前按组循环，一个组对应一个槽位，
    /// 谁在后谁把前面那张顶掉 —— 「同时挂技术条件和规格」就是这么挂不上的。
    ///
    /// 挂完之后把「本组共用来源」指到当前编号 —— 同一页的兄弟编号
    /// 立刻读到同一套图（以前各自那份副本会一直压在上面，裁了也不变）。
    pub fn apply_crops(&mut self, cx: &mut Context<Self>) {
        let Some(crop) = self.catalog_tool.crop.clone() else {
            return;
        };
        if crop.rects.is_empty() {
            self.set_status("还没有框任何区域");
            cx.notify();
            return;
        }
        let code = crop.code.clone();
        let mut ok: Vec<String> = Vec::new();
        let mut failed: Vec<String> = Vec::new();
        // 同一张源图只读一次（一页扫描件可能 5000×8800）
        let mut rasters: std::collections::BTreeMap<usize, image::RgbaImage> =
            std::collections::BTreeMap::new();
        for slot in crop.slots_in_use() {
            let rects = crop.rects_for_slot(&slot);
            if rects.is_empty() {
                continue;
            }
            let mut pieces: Vec<image::RgbaImage> = Vec::new();
            let mut error: Option<String> = None;
            for rect in &rects {
                let Some(source) = crop.sources.get(rect.src) else {
                    error = Some("这块区域找不到源图".to_string());
                    break;
                };
                if let std::collections::btree_map::Entry::Vacant(slot) = rasters.entry(rect.src) {
                    match crate::image_view::load_raster(&source.path, source.rotate) {
                        Ok(raster) => {
                            slot.insert(raster);
                        }
                        Err(err) => {
                            error = Some(format!("{} 打不开：{err}", source.label));
                            break;
                        }
                    }
                }
                let raster = &rasters[&rect.src];
                pieces.push(crate::crop::piece(raster, rect.x, rect.y, rect.w, rect.h));
            }
            if let Some(err) = error {
                failed.push(format!("{slot}：{err}"));
                continue;
            }
            let merged = crate::crop::stitch(pieces);
            match self.crop_attach_slot(&code, &slot, merged, rects.len()) {
                Ok(note) => ok.push(note),
                Err(err) => failed.push(format!("{slot}：{err}")),
            }
        }
        let shared = !ok.is_empty();
        if shared {
            if let Err(err) = self.catalog.save_groups() {
                failed.push(format!("组共用来源没写进 page_groups.json：{err}"));
            }
        }
        self.reload_specs();
        self.rebuild_row_items();
        self.catalog_tool.coverage_cache = None;
        if !ok.is_empty() {
            self.catalog_tool.crop = None;
            // 文件名可能和上一张一样（重裁同一组）：先清掉，逼着重新读盘
            self.catalog_tool.left.clear();
            self.catalog_tool.right.clear();
            self.catalog_select(&code, cx);
        }
        let report = if failed.is_empty() {
            format!(
                "裁剪完成：{}{}",
                ok.join(" · "),
                if shared {
                    "；同一页的组员已共用这一套图"
                } else {
                    ""
                }
            )
        } else if ok.is_empty() {
            format!("裁剪失败：{}", failed.join("；"))
        } else {
            format!("部分成功：{}；失败：{}", ok.join(" · "), failed.join("；"))
        };
        self.set_status(report);
        cx.notify();
    }

    /// 把拼好的一张图挂到某个槽位上，并把这一组指到它。返回给用户看的一句话。
    ///
    /// 一个槽位只留一张裁剪图：重裁就是**换掉这一张**，名字固定，不会越裁越多
    /// （以前名字带组号，两个槽位裁完各留一份，还容易认错）。
    pub(crate) fn crop_attach_slot(
        &mut self,
        code: &str,
        slot: &str,
        merged: image::RgbaImage,
        count: usize,
    ) -> Result<String, String> {
        let (w, h) = merged.dimensions();
        let tmp = std::env::temp_dir().join(format!(
            "carre-crop-{}-{}-{}-{}.png",
            code,
            count,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        if let Err(err) = merged.save_with_format(&tmp, image::ImageFormat::Png) {
            return Err(format!("写临时文件失败（{err}）"));
        }
        let name = format!("{code}-{slot}-裁剪.png");
        let note = format!("裁剪合并（{count} 块）");
        // 重裁会算出**同一个文件名**，上一张被原地盖掉 —— 先备份
        let hist = carre_core::history::begin(code, slot);
        let result =
            carre_core::specs::attach_image(code, slot, &tmp, Some(&name), None, Some(&note), None);
        let _ = std::fs::remove_file(&tmp);
        match result {
            Ok(done) => {
                carre_core::history::end(code, slot, "裁剪", &done.name, hist);
                // 整组共用这一份：组里其它编号马上读同一张图
                self.catalog.set_group_share(code, slot);
                Ok(format!("{slot} ← {}×{}（{}）", w, h, done.name))
            }
            Err(err) => {
                carre_core::history::end(code, slot, "裁剪", "", hist);
                Err(err)
            }
        }
    }
}
