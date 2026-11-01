//! `CarreApp` 里「drag」这一块（从 pdf_window.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl PdfWindow {
    /// 拖动中的移动：框选或平移，看当前是哪一种。
    pub(crate) fn drag_move(&mut self, x: f32, y: f32) -> bool {
        // 左键已经松了（松在窗口外，up 没收到）：按松手收尾，别让框一直跟着鼠标跑
        if !crate::platform::left_button_down() && !crate::platform::right_button_down() {
            self.end_drag_now();
            return true;
        }
        let position = gpui::point(px(x), px(y));
        if self.pane.crop_drag.is_some() {
            self.pane.drag_crop(position)
        } else {
            self.pane.drag_pan(position)
        }
    }

    pub(crate) fn end_drag_now(&mut self) {
        if self.pane.crop_drag.is_some() {
            if let Some(rect) = self.pane.end_crop() {
                self.rects.push(PdfRect {
                    page: self.index,
                    x: rect.0,
                    y: rect.1,
                    w: rect.2,
                    h: rect.3,
                    slot: self.slot,
                });
            }
        } else {
            self.pane.end_pan();
        }
    }

    pub(crate) fn end_drag(&mut self, cx: &mut Context<Self>) {
        if self.pane.crop_drag.is_some() {
            if let Some(rect) = self.pane.end_crop() {
                self.push_rect(rect, cx);
                return;
            }
        } else {
            self.pane.end_pan();
        }
        cx.notify();
    }
}
