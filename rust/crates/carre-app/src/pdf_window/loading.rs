//! `CarreApp` 里「loading」这一块（从 pdf_window.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl PdfWindow {
    pub(crate) fn start_load(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        let Some(window) = self.handle.or_else(|| crate::tick::window(cx)) else {
            return;
        };
        self.loading = true;
        let path = self.path.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let opened = cx
                .background_executor()
                .spawn({
                    let path = path.clone();
                    async move { PdfDoc::open(&path) }
                })
                .await;
            deliver(window, &weak, cx, |this, cx| this.finish_load(&opened, cx)).await;
        })
        .detach();
    }

    pub(crate) fn finish_load(&mut self, result: &Result<PdfDoc, String>, cx: &mut Context<Self>) {
        self.loading = false;
        match result {
            Ok(doc) => {
                self.pages = doc.pages();
                self.doc = Some(doc.clone());
                self.prefs.remember(&self.path);
                let _ = self.prefs.save();
                self.index = pdf::index_of_page(self.page_no, self.offset, self.pages)
                    .unwrap_or(0)
                    .min(self.pages.saturating_sub(1));
                self.rendered = None;
                self.error = None;
                self.status = self.page_line();
                self.start_render(cx);
            }
            Err(err) => {
                self.error = Some(format!("PDF 打不开：{err}"));
                self.status = "换一份 PDF 试试（点上面「打开 PDF…」）".to_string();
            }
        }
        cx.notify();
    }

    pub(crate) fn start_render(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc.clone() else {
            return;
        };
        let index = self.index;
        if self.rendered == Some(index) || self.rendering == Some(index) {
            return;
        }
        let Some(window) = self.handle else {
            return;
        };
        self.rendering = Some(index);
        self.request += 1;
        let request = self.request;
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let rendered = cx
                .background_executor()
                .spawn(async move { doc.render(index, RENDER_SCALE) })
                .await;
            deliver(window, &weak, cx, |this, cx| {
                this.finish_render(request, index, &rendered, cx)
            })
            .await;
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn finish_render(
        &mut self,
        request: u64,
        index: usize,
        result: &Result<Rendered, String>,
        cx: &mut Context<Self>,
    ) {
        self.rendering = None;
        // 已经翻到别的页了：这份结果作废（否则会把新页覆盖成旧页）
        if request != self.request {
            return;
        }
        self.rendered = Some(index);
        match result {
            Ok(out) => {
                let (w, h) = (out.image.width(), out.image.height());
                self.error = None;
                self.pane
                    .set_raster(out.image.clone(), format!("第 {} 页 · {w}×{h}", index + 1));
                // 手册页是竖版：换页后按「整页放进窗口」重算一次，不然只看得见半页
                self.fit_page = true;
                self.fitted_view = (0.0, 0.0);
                self.status = format!(
                    "第 {} 页 {w}×{h}（{:.0}% 倍率）· 拖出区域即可裁剪",
                    index + 1,
                    out.scale * 100.0
                );
            }
            Err(err) => {
                self.error = Some(format!("第 {} 页渲染失败：{err}", index + 1));
            }
        }
        cx.notify();
    }

    /// 状态栏那句「手册 P? = PDF 第 ? 页」。
    pub(crate) fn page_line(&self) -> String {
        let pdf_page = self.index + 1;
        if self.page_no > 0 {
            format!(
                "手册 P{} → PDF 第 {} 页（偏移 {:+}）",
                self.page_no, pdf_page, self.offset
            )
        } else {
            format!("PDF 第 {pdf_page} 页 · 这个编号没有页次，自己翻到那页再「对齐」")
        }
    }

    /// 把整页放进窗口：竖版手册页按宽度适应只会露出中间一段，看不全。
    ///
    /// `ImagePane::scale()` 的基准是「按宽度适应」（`min(视宽/图宽, 1) * zoom`），
    /// 所以这里反推一个 zoom，让宽度和高度**同时**装得下。
    pub(crate) fn apply_fit_page(&mut self) {
        let bounds = self.pane.bounds.get();
        let (vw, vh) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let (nw, nh) = self.pane.natural();
        if nw <= 0.0 || nh <= 0.0 || vw < 8.0 || vh < 8.0 {
            return;
        }
        let base = (vw / nw).min(1.0);
        if base <= 0.0 {
            return;
        }
        let want = (vw / nw).min(vh / nh);
        self.pane.zoom = (want / base).clamp(0.05, 8.0);
        self.pane.manual_zoom = true;
        self.pane.pan = gpui::point(0.0, 0.0);
        self.pane.pan_goal = gpui::point(0.0, 0.0);
    }

    pub(crate) fn goto(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.pages == 0 {
            return;
        }
        let index = index.min(self.pages - 1);
        if index == self.index && self.rendered == Some(index) {
            return;
        }
        self.index = index;
        self.status = self.page_line();
        self.start_render(cx);
        cx.notify();
    }

    /// 主窗口切到另一个编号时调：跟着换编号、换名称、翻到新编号的页次。
    ///
    /// 这是「PDF 取图跟着目录走」的关键：原来切编号得手动关掉重开，或者自己
    /// 在 PDF 里翻几十页。现在主窗口 `catalog_select` 会通过窗口句柄喊过来。
    pub fn jump_to(&mut self, code: String, name: String, page_no: i64, cx: &mut Context<Self>) {
        self.code = code;
        self.name = name;
        self.page_no = page_no;
        // 裁剪框是「从旧编号那张图框出来的」：换编号就作废，别把 A 的框挂到 B
        self.rects.clear();

        if self.pages == 0 {
            // PDF 还没加载完：只改标题里的编号，加载完 finish_load 会按新页次跳
            self.status = "正在打开 PDF…（加载完会跳到这个编号的页次）".to_string();
            cx.notify();
            return;
        }
        let index = pdf::index_of_page(self.page_no, self.offset, self.pages)
            .unwrap_or(0)
            .min(self.pages.saturating_sub(1));
        self.index = index;
        self.rendered = None; // 逼着重渲染这一页（旧编号的图不能复用）
        self.status = self.page_line();
        self.start_render(cx);
        cx.notify();
    }
}
