//! `CarreApp` 里「zoom」这一块（从 image_view.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl ImagePane {
    pub fn natural(&self) -> (f32, f32) {
        match &self.rgba {
            Some(rgba) => (rgba.width() as f32, rgba.height() as f32),
            None => (0.0, 0.0),
        }
    }

    pub fn rotate(&mut self) {
        if self.rgba.is_none() {
            return;
        }
        self.apply_rotation(90);
        self.rotation = (self.rotation + 90) % 360;
        self.zoom = 1.0;
        self.manual_zoom = false;
        self.pan = gpui::point(0.0, 0.0);
        self.pan_goal = gpui::point(0.0, 0.0);
        self.note = format!(
            "旋转 {}° · {} × {}",
            self.rotation,
            self.natural().0 as u32,
            self.natural().1 as u32
        );
    }

    pub(crate) fn apply_rotation(&mut self, degrees: u32) {
        let Some(rgba) = &self.rgba else { return };
        let rotated = match degrees % 360 {
            90 => imageops::rotate90(rgba.as_ref()),
            180 => imageops::rotate180(rgba.as_ref()),
            270 => imageops::rotate270(rgba.as_ref()),
            _ => rgba.as_ref().clone(),
        };
        self.rgba = Some(Arc::new(rotated));
        self.invalidate_texture();
        // 钉住点与导引线按增量换算到新坐标系
        if let Some((x, y)) = self.pinned {
            let (w, h) = self.natural();
            let next = match degrees % 360 {
                90 => (h - y, x),
                180 => (w - x, h - y),
                270 => (y, w - x),
                _ => (x, y),
            };
            self.pinned = Some(next);
        }
        self.cursor = None;
    }

    pub fn fit(&mut self) {
        self.zoom = 1.0;
        self.manual_zoom = false;
        self.pan = gpui::point(0.0, 0.0);
        self.pan_goal = gpui::point(0.0, 0.0);
    }

    pub fn zoom_by(&mut self, direction: i32) {
        if !self.has_image() {
            return;
        }
        let factor = if direction > 0 { 1.15 } else { 1.0 / 1.15 };
        self.zoom = (self.zoom * factor).clamp(0.05, 8.0);
        self.manual_zoom = true;
        // 缩放后能平移的范围变了，目标位置要跟着收回来
        self.clamp_goal();
        self.clamp_pan();
    }

    /// 可平移范围（各方向的绝对值上限）。
    ///
    /// 基准是「图片边缘不出框」，但图片一装得下这个基准就掉到几像素
    /// （按适应宽度显示时横向甚至是 0），用户按住拖半天画面不动，只会
    /// 认为「图片不能用鼠标移动」。所以给它兜一个最小幅度：装得下的图
    /// 也能被拖开小半幅，既跟手，又不会把图拖丢（总能拖回来）。
    pub(crate) fn pan_limit(&self) -> (f32, f32) {
        let (dx, dy) = self.displayed_size();
        let view = self.bounds.get();
        let (vw, vh) = (f32::from(view.size.width), f32::from(view.size.height));
        let slack = (vw.min(vh) * 0.45).clamp(36.0, 180.0);
        (((dx - vw) / 2.0).max(slack), ((dy - vh) / 2.0).max(slack))
    }

    /// 把平移目标夹进可移动范围。
    pub(crate) fn clamp_goal(&mut self) {
        let (lx, ly) = self.pan_limit();
        self.pan_goal.x = self.pan_goal.x.clamp(-lx, lx);
        self.pan_goal.y = self.pan_goal.y.clamp(-ly, ly);
    }

    pub(crate) fn clamp_pan(&mut self) {
        let (lx, ly) = self.pan_limit();
        self.pan.x = self.pan.x.clamp(-lx, lx);
        self.pan.y = self.pan.y.clamp(-ly, ly);
    }

    /// 图片在屏幕上的尺寸（含缩放）。
    pub(crate) fn displayed_size(&self) -> (f32, f32) {
        let (w, h) = self.natural();
        let scale = self.scale();
        (w * scale, h * scale)
    }

    pub fn scale(&self) -> f32 {
        let view_w = f32::from(self.bounds.get().size.width);
        let (natural_w, _) = self.natural();
        if view_w <= 1.0 || natural_w <= 0.0 {
            return 1.0;
        }
        (view_w / natural_w).min(1.0) * self.zoom
    }

    /// 图片在窗格内的原点（未加 pan）。
    pub fn image_origin(&self) -> Point<f32> {
        let bounds = self.bounds.get();
        let scale = self.scale();
        let (w, h) = self.natural();
        let (dw, dh) = (w * scale, h * scale);
        gpui::point(
            f32::from(bounds.origin.x) + (f32::from(bounds.size.width) - dw) / 2.0 + self.pan.x,
            f32::from(bounds.origin.y) + (f32::from(bounds.size.height) - dh) / 2.0 + self.pan.y,
        )
    }
}
