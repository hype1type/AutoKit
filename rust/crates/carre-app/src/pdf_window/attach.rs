//! `CarreApp` 里「attach」这一块（从 pdf_window.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl PdfWindow {
    /// 通知主窗口「我关掉了」，让它清掉存的句柄，免得以后朝空窗口喊。
    pub(crate) fn notify_main_closed(&self, cx: &mut Context<Self>) {
        if let Some(main) = self.main.clone().and_then(|w| w.upgrade()) {
            main.update(cx, |app, _| app.pdf_handle = None);
        }
    }

    /// 校准：把当前这一页认作「手册 P{页次}」。
    pub(crate) fn calibrate(&mut self, cx: &mut Context<Self>) {
        if self.page_no <= 0 {
            self.status = "这个编号没有页次，校准不了（在「编辑条目…」里补一下页次）".to_string();
            cx.notify();
            return;
        }
        self.offset = self.index as i64 + 1 - self.page_no;
        self.prefs.set_offset(&self.path, self.offset);
        let _ = self.prefs.save();
        self.status = format!(
            "已校准：手册 P{} = PDF 第 {} 页（这份 PDF 以后都按这个偏移）",
            self.page_no,
            self.index + 1
        );
        cx.notify();
    }

    pub(crate) fn nudge_offset(&mut self, delta: i64, cx: &mut Context<Self>) {
        self.offset += delta;
        self.prefs.set_offset(&self.path, self.offset);
        let _ = self.prefs.save();
        let target = pdf::index_of_page(self.page_no, self.offset, self.pages);
        match target {
            Some(index) => {
                self.status = format!("偏移 {:+} → 跳到 PDF 第 {} 页", self.offset, index + 1);
                self.goto(index, cx);
            }
            None => {
                self.status = format!(
                    "偏移 {:+} 时页次 P{} 落在文件外面了（共 {} 页）",
                    self.offset, self.page_no, self.pages
                );
                cx.notify();
            }
        }
    }

    pub(crate) fn marks(&self) -> Vec<CropMark> {
        let mut marks: Vec<CropMark> = self
            .rects
            .iter()
            .filter(|rect| rect.page == self.index)
            .map(|rect| CropMark {
                x: rect.x,
                y: rect.y,
                w: rect.w,
                h: rect.h,
                color: theme::crop_color(rect.slot + 1),
            })
            .collect();
        if let Some((start, end)) = self.pane.crop_drag {
            marks.push(CropMark {
                x: start.0.min(end.0),
                y: start.1.min(end.1),
                w: (start.0 - end.0).abs(),
                h: (start.1 - end.1).abs(),
                color: theme::ACCENT,
            });
        }
        marks
    }

    /// 每个框左上角的小徽章：点一下删掉这块。
    pub(crate) fn badges(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let bounds = self.pane.bounds.get();
        let origin = self.pane.image_origin();
        let scale = self.pane.scale();
        let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
        let mut out = Vec::new();
        for (index, rect) in self.rects.iter().enumerate() {
            if rect.page != self.index {
                continue;
            }
            let left = origin.x - ox + rect.x * scale;
            let top = origin.y - oy + rect.y * scale;
            let color: gpui::Hsla = gpui::rgb(theme::crop_color(rect.slot + 1)).into();
            out.push(
                div()
                    .id(SharedString::from(format!("pdf-crop-{index}")))
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .h(px(16.))
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .rounded_sm()
                    .bg(color)
                    .text_size(px(10.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(gpui::rgb(theme::TEXT_ON_ACCENT))
                    .cursor_pointer()
                    .child(format!("{} ×", SLOTS[rect.slot]))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if index < this.rects.len() {
                                this.rects.remove(index);
                                this.status = format!("已删掉第 {} 块", index + 1);
                            }
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
            );
        }
        out
    }

    pub(crate) fn push_rect(&mut self, rect: (f32, f32, f32, f32), cx: &mut Context<Self>) {
        self.rects.push(PdfRect {
            page: self.index,
            x: rect.0,
            y: rect.1,
            w: rect.2,
            h: rect.3,
            slot: self.slot,
        });
        let slot = SLOTS[self.slot];
        let count = self.rects.len();
        self.status = format!(
            "第 {count} 块 → {slot}（{}×{}）· 同一槽位的多块会上下拼成一张",
            rect.2 as u32, rect.3 as u32
        );
        cx.notify();
    }

    pub(crate) fn slot_count(&self, slot: usize) -> usize {
        self.rects.iter().filter(|rect| rect.slot == slot).count()
    }

    pub(crate) fn start_attach(&mut self, cx: &mut Context<Self>) {
        if self.attaching {
            return;
        }
        if self.rects.is_empty() {
            self.status = "还没有框任何区域：在页面上拖一下".to_string();
            cx.notify();
            return;
        }
        let Some(doc) = self.doc.clone() else {
            return;
        };
        let Some(window) = self.handle else {
            return;
        };
        let rects = self.rects.clone();
        let code = self.code.clone();
        let weak = cx.entity().downgrade();
        self.attaching = true;
        self.status = format!("正在合成 {} 块…", rects.len());
        cx.spawn(async move |_, cx| {
            let built = cx
                .background_executor()
                .spawn({
                    let code = code.clone();
                    async move { build_pieces(&doc, &code, &rects) }
                })
                .await;
            deliver(window, &weak, cx, |this, cx| this.finish_attach(&built, cx)).await;
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn finish_attach(
        &mut self,
        result: &Result<Vec<ReadyPiece>, String>,
        cx: &mut Context<Self>,
    ) {
        self.attaching = false;
        let pieces = match result {
            Ok(pieces) => pieces,
            Err(err) => {
                self.error = Some(format!("合成失败：{err}"));
                self.status = "合成失败，框还在，可以再试一次".to_string();
                cx.notify();
                return;
            }
        };
        let mut ok: Vec<String> = Vec::new();
        let mut failed: Vec<String> = Vec::new();
        let mut slots: Vec<String> = Vec::new();
        for piece in pieces {
            let name = format!("{}-{}-裁剪.png", self.code, piece.slot);
            let hist = carre_core::history::begin(&self.code, piece.slot);
            let result = carre_core::specs::attach_image(
                &self.code,
                piece.slot,
                &piece.path,
                Some(&name),
                Some(self.page_no).filter(|page| *page > 0),
                Some(&piece.note),
                Some(&self.name),
            );
            // 临时文件用完就删（attach_image 已经拷进 images/<编号>/ 了）
            let _ = std::fs::remove_file(&piece.path);
            match result {
                Ok(done) => {
                    carre_core::history::end(&self.code, piece.slot, "PDF 裁剪", &done.name, hist);
                    ok.push(format!(
                        "{} ← {}×{}（{} 块）",
                        piece.slot, piece.size.0, piece.size.1, piece.count
                    ));
                    slots.push(piece.slot.to_string());
                }
                Err(err) => {
                    carre_core::history::end(&self.code, piece.slot, "PDF 裁剪", "", hist);
                    failed.push(format!("{}：{err}", piece.slot));
                }
            }
        }
        if ok.is_empty() {
            self.error = Some(format!("挂图失败：{}", failed.join("；")));
            self.status = "一块都没挂上，框还留着".to_string();
        } else {
            self.rects.clear();
            self.error = if failed.is_empty() {
                None
            } else {
                Some(format!("部分失败：{}", failed.join("；")))
            };
            self.status = format!("已挂上：{}", ok.join(" · "));
            // 让目录那边立刻看到新图（同页的组员也一起更新）
            if let Some(main) = self.main.clone() {
                let code = self.code.clone();
                let _ = main.update(cx, |app, cx| app.after_pdf_attach(&code, &slots, cx));
            }
        }
        cx.notify();
    }

    pub(crate) fn pick_file(&mut self, cx: &mut Context<Self>) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("选一份标准手册 PDF")
            .add_filter("PDF", &["pdf"])
            .pick_file()
        else {
            return;
        };
        self.path = path;
        self.offset = self.prefs.offset_for(&self.path);
        self.prefs.remember(&self.path);
        let _ = self.prefs.save();
        self.doc = None;
        self.pages = 0;
        self.loading = false;
        self.rendered = None;
        self.rendering = None;
        self.rects.clear();
        self.index = 0;
        self.pane.clear();
        self.error = None;
        self.status = "正在打开 PDF…".to_string();
        self.start_load(cx);
        cx.notify();
    }

    pub(crate) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.notify_main_closed(cx);
        window.remove_window();
    }

    pub(crate) fn on_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        match key {
            "escape" => {
                if !self.rects.is_empty() {
                    self.rects.clear();
                    self.status = "已清空裁剪框（再按一次 Esc 关窗口）".to_string();
                    cx.notify();
                } else {
                    self.close(window, cx);
                }
            }
            "left" | "pageup" => {
                let back = self
                    .index
                    .saturating_sub(if key == "pageup" { 5 } else { 1 });
                self.goto(back, cx);
            }
            "right" | "pagedown" => {
                let step = if key == "pagedown" { 5 } else { 1 };
                self.goto(self.index + step, cx);
            }
            "+" | "=" => {
                self.fit_page = false;
                self.pane.zoom_by(1);
                cx.notify();
            }
            "-" | "_" => {
                self.fit_page = false;
                self.pane.zoom_by(-1);
                cx.notify();
            }
            "0" => {
                self.fit_page = true;
                self.fitted_view = (0.0, 0.0);
                self.pane.fit();
                cx.notify();
            }
            "r" if !ctrl => {
                if self.rects.is_empty() {
                    self.pane.rotate();
                    self.fit_page = true;
                    self.fitted_view = (0.0, 0.0);
                    self.status = "已顺着时针转 90°".to_string();
                } else {
                    self.status = "先清空裁剪框再旋转（转了之后框的位置就对不上了）".to_string();
                }
                cx.notify();
            }
            _ => {}
        }
    }
}
