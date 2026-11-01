//! `CarreApp` 里「pan」这一块（从 image_view.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl ImagePane {
    pub fn set_cursor_from_screen(&mut self, position: Point<Pixels>) {
        if !self.has_image() {
            return;
        }
        let scale = self.scale();
        let origin = self.image_origin();
        let (w, h) = self.natural();
        let x = (f32::from(position.x) - origin.x) / scale;
        let y = (f32::from(position.y) - origin.y) / scale;
        if x >= 0.0 && y >= 0.0 && x <= w && y <= h {
            self.cursor = Some((x, y));
        } else {
            self.cursor = None;
        }
    }

    pub fn toggle_pin(&mut self) -> bool {
        if self.pinned.is_some() {
            self.pinned = None;
            return true;
        }
        let (w, h) = self.natural();
        let point = self.cursor.or(Some((w / 2.0, h / 2.0)));
        self.pinned = point;
        self.pinned.is_some()
    }

    /// 按下左键：记下起点（真正的位移等 `drag_pan` 来了再算）。
    pub fn begin_pan(&mut self, position: Point<Pixels>) -> bool {
        if !self.has_image() {
            return false;
        }
        self.pan_drag = Some(PanDrag {
            start: (f32::from(position.x), f32::from(position.y)),
            pan: self.pan,
            moved: false,
        });
        true
    }

    /// 拖动中：`pan` 直接跟手（不走缓动 —— 缓动会让人觉得「拖不动」）。
    /// 返回是否真的移动了（没有位移就不必重绘）。
    pub fn drag_pan(&mut self, position: Point<Pixels>) -> bool {
        let Some(drag) = self.pan_drag else {
            return false;
        };
        let dx = f32::from(position.x) - drag.start.0;
        let dy = f32::from(position.y) - drag.start.1;
        if !drag.moved && dx.abs() < Self::DRAG_SLOP && dy.abs() < Self::DRAG_SLOP {
            return false;
        }
        self.pan_drag = Some(PanDrag {
            moved: true,
            ..drag
        });
        self.pan = gpui::point(drag.pan.x + dx, drag.pan.y + dy);
        self.clamp_pan();
        self.pan_goal = self.pan;
        true
    }

    /// 松开左键：返回「这算不算点了一下」（没怎么动 → 沿用原来的钉住/松开）。
    pub fn end_pan(&mut self) -> bool {
        let moved = self.pan_drag.map(|d| d.moved).unwrap_or(false);
        self.pan_drag = None;
        !moved
    }

    // ------------------------------------------------------------------
    // 裁剪：在图上框区域（图像坐标），交给上层分组与合并
    // ------------------------------------------------------------------
    /// 窗口坐标 → 图像坐标（夹在图像范围内；没有图时返回 None）。
    pub fn image_point(&self, position: Point<Pixels>) -> Option<(f32, f32)> {
        if !self.has_image() {
            return None;
        }
        let scale = self.scale();
        if scale <= 0.0 {
            return None;
        }
        let origin = self.image_origin();
        let (w, h) = self.natural();
        let x = ((f32::from(position.x) - origin.x) / scale).clamp(0.0, w);
        let y = ((f32::from(position.y) - origin.y) / scale).clamp(0.0, h);
        Some((x, y))
    }

    pub fn begin_crop(&mut self, position: Point<Pixels>) -> bool {
        let Some(p) = self.image_point(position) else {
            return false;
        };
        self.crop_drag = Some((p, p));
        true
    }

    pub fn drag_crop(&mut self, position: Point<Pixels>) -> bool {
        let Some((start, _)) = self.crop_drag else {
            return false;
        };
        let Some(p) = self.image_point(position) else {
            return false;
        };
        if self.crop_drag == Some((start, p)) {
            return false;
        }
        self.crop_drag = Some((start, p));
        true
    }

    /// 松开左键：归一化成 `(x, y, w, h)`；太小（误点）时返回 None。
    pub fn end_crop(&mut self) -> Option<(f32, f32, f32, f32)> {
        let (start, end) = self.crop_drag.take()?;
        let x = start.0.min(end.0);
        let y = start.1.min(end.1);
        let w = (start.0 - end.0).abs();
        let h = (start.1 - end.1).abs();
        // 小于 6px 的框（图像坐标）当误触：裁剪出来也没意义
        if w < 6.0 || h < 6.0 {
            return None;
        }
        Some((x, y, w, h))
    }

    pub fn add_guide(&mut self, horizontal: bool) {
        if let Some((x, y)) = self.cursor.or(self.pinned) {
            if horizontal {
                self.guides.0 = Some(y);
            } else {
                self.guides.1 = Some(x);
            }
        }
    }

    pub fn clear_guides(&mut self) {
        self.guides = (None, None);
    }

    /// 滚轮：没按 Ctrl 时平移图片，按住 Ctrl 缩放。
    ///
    /// 不直接改 `pan`，而是改 `pan_goal`，让界面用几十毫秒缓动追上去 ——
    /// 一格滚轮就是一个 120px 的硬跳变，看起来「一卡一卡」的，缓动后是连续滑动。
    /// 返回是否需要启动缓动。
    pub fn wheel(&mut self, delta: gpui::ScrollDelta, modifiers: gpui::Modifiers) -> bool {
        let (dx, dy) = match delta {
            gpui::ScrollDelta::Lines(p) => (p.x, p.y),
            gpui::ScrollDelta::Pixels(p) => (f32::from(p.x) / 20.0, f32::from(p.y) / 20.0),
        };
        // `wheel_zoom` = 这个画布允许滚轮缩放；`wheel_pan` = 单独滚轮留给「滚动」，
        // 要缩放得按住 Ctrl。目录和 PDF 都是后者：用户十次有九次是想挪画面。
        // 缩放不另设开关（工具栏上的 － / ＋ 已经去掉）：Ctrl + 滚轮随时可用。
        let zoom_mod = modifiers.control || modifiers.platform;
        if self.wheel_zoom && (!self.wheel_pan || zoom_mod) {
            self.zoom = (self.zoom * (1.0 + dy * 0.12)).clamp(0.05, 8.0);
            self.manual_zoom = true;
            self.clamp_goal();
            self.clamp_pan();
            return false;
        }
        let step = 40.0;
        if modifiers.shift {
            self.pan_goal.x += dx * step + dy * step;
        } else {
            self.pan_goal.y += dy * step;
            self.pan_goal.x += dx * step;
        }
        self.clamp_goal();
        (self.pan_goal.x - self.pan.x).abs() > 0.5 || (self.pan_goal.y - self.pan.y).abs() > 0.5
    }

    /// 缓动一步（`dt` 秒）；返回是否还在动。
    pub fn tick_pan(&mut self, dt: f32) -> bool {
        let (dx, dy) = (self.pan_goal.x - self.pan.x, self.pan_goal.y - self.pan.y);
        if dx.abs() < 0.4 && dy.abs() < 0.4 {
            if dx != 0.0 || dy != 0.0 {
                self.pan = self.pan_goal;
                return true;
            }
            return false;
        }
        let k = (dt * 26.0).clamp(0.15, 1.0);
        self.pan.x += dx * k;
        self.pan.y += dy * k;
        true
    }
}
