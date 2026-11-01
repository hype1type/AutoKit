//! `CarreApp` 里「texture」这一块（从 image_view.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl ImagePane {
    pub fn new() -> Self {
        Self {
            path: None,
            image: None,
            rgba: None,
            note: String::new(),
            rotation: 0,
            zoom: 1.0,
            manual_zoom: false,
            pan: gpui::point(0.0, 0.0),
            pan_goal: gpui::point(0.0, 0.0),
            cursor: None,
            pinned: None,
            guides: (None, None),
            wheel_zoom: false,
            wheel_pan: false,
            bounds: Rc::new(Cell::new(Bounds::default())),
            pan_drag: None,
            crop_drag: None,
            display_w: 0,
        }
    }

    pub fn clear(&mut self) {
        self.path = None;
        self.image = None;
        self.rgba = None;
        self.cursor = None;
        self.pinned = None;
        self.guides = (None, None);
        self.rotation = 0;
        self.zoom = 1.0;
        self.manual_zoom = false;
        self.pan = gpui::point(0.0, 0.0);
        self.pan_goal = gpui::point(0.0, 0.0);
        self.pan_drag = None;
        self.crop_drag = None;
        self.display_w = 0;
        self.note.clear();
    }

    pub fn has_image(&self) -> bool {
        self.rgba.is_some()
    }

    /// 载入图片；`rotate` 为默认旋转角度（标准件图默认 90°）。
    pub fn load(&mut self, path: PathBuf, rotate: u32, note: String) {
        if self.path.as_ref() == Some(&path) && self.has_image() && self.rotation == rotate % 360 {
            self.note = note;
            return;
        }
        match load_raster_cached(&path, rotate) {
            Ok(rgba) => {
                self.rgba = Some(rgba);
                self.rotation = rotate % 360;
                self.invalidate_texture();
                self.path = Some(path);
                self.note = note;
                self.zoom = 1.0;
                self.manual_zoom = false;
                self.pan = gpui::point(0.0, 0.0);
                self.pan_goal = gpui::point(0.0, 0.0);
                self.cursor = None;
                self.pinned = None;
                self.guides = (None, None);
                self.pan_drag = None;
                self.crop_drag = None;
            }
            Err(err) => {
                self.clear();
                self.note = format!("图片无法打开：{}", err);
            }
        }
    }

    /// 直接塞一张**内存里的位图**（PDF 渲染结果走这条，不经过文件）。
    ///
    /// 和 `load` 的区别只有来源：这里 `path` 留空，缓存键、旋转记录都不参与，
    /// 所以窗口每次换页只要调它，不用先落个临时 PNG。
    pub fn set_raster(&mut self, rgba: RgbaImage, note: String) {
        self.path = None;
        self.rgba = Some(Arc::new(rgba));
        self.rotation = 0;
        self.invalidate_texture();
        self.note = note;
        self.pan_drag = None;
        self.crop_drag = None;
        self.cursor = None;
        self.pinned = None;
        self.guides = (None, None);
        self.zoom = 1.0;
        self.manual_zoom = false;
        self.pan = gpui::point(0.0, 0.0);
        self.pan_goal = gpui::point(0.0, 0.0);
    }

    /// 丢掉当前纹理（换图 / 旋转后用），真正重建交给 `ensure_display_texture`。
    pub(crate) fn invalidate_texture(&mut self) {
        self.image = None;
        self.display_w = 0;
    }

    /// 按「屏幕上实际占多少像素」重建纹理。
    ///
    /// 只在缩放跨档时重建（有 2 倍回滞），平移、鼠标移动、旋转高亮带都不碰它，
    /// 所以滚动时每帧只有一次接近 1:1 的贴图，不会卡。
    pub fn ensure_display_texture(&mut self, view_w: f32, dpi: f32) {
        let Some(rgba) = self.rgba.clone() else {
            return;
        };
        let (nw, _nh) = rgba.dimensions();
        if nw == 0 {
            return;
        }
        // 图片在屏幕上实际占多少物理像素 = 原图宽 × 显示比例 × DPI
        // （首帧还量不到画布宽度时 scale() 恒为 1，先按 1000px 建一份，下一帧会被修正）
        let known = view_w > 8.0;
        let shown = if known {
            (self.natural().0 * self.scale() * dpi.max(1.0)).round()
        } else {
            1000.0
        };
        // 现有纹理在「比需要的大 2.2 倍」到「刚好够用」之间就继续用
        let cur = self.display_w as f32;
        if self.image.is_some() && shown <= cur && shown * 2.2 >= cur {
            return;
        }
        // 多留 1.6 倍余量：这一档缩放里再放大一两级都不用重建。
        // 注意不能写成 `clamp(64.0, nw)`：小图（缩略图 / 占位图，宽小于 64px）
        // 会让最小值大于最大值，`f32::clamp` 直接 panic（点一下图就闪退）。
        let target = (shown * 1.6).min(nw as f32).max(1.0);
        let factor = ((nw as f32 / target).round() as u32).max(1);
        let reduced = box_reduce(&rgba, factor);
        self.display_w = reduced.width();
        self.image = Some(to_render(&reduced));
    }

    /// 生成可视化控件（背景 / 边框由调用方补充）。
    ///
    /// `crops` 是裁剪模式下要画在图上的一组矩形（图像坐标 + 颜色）；
    /// 交给画布而不是叠 div，是因为叠了 div 就会挡住「在这块区域上继续拖」。
    pub fn element(&self, id: impl Into<gpui::ElementId>, crops: Vec<CropMark>) -> Stateful<Div> {
        let bounds_cell = self.bounds.clone();
        let pane = PaneSnapshot {
            image: self.image.clone(),
            scale: self.scale(),
            natural: self.natural(),
            origin: self.image_origin(),
            cursor: self.pinned.or(self.cursor),
            pinned: self.pinned.is_some(),
            guides: self.guides,
            crops,
        };
        div().id(id).size_full().min_h_0().overflow_hidden().child(
            canvas(
                move |bounds, _window, _cx| {
                    bounds_cell.set(bounds);
                    bounds
                },
                move |bounds, _state, window, _cx| {
                    if let Some(image) = &pane.image {
                        let image_bounds = Bounds::new(
                            gpui::point(px(pane.origin.x), px(pane.origin.y)),
                            gpui::size(
                                px(pane.natural.0 * pane.scale),
                                px(pane.natural.1 * pane.scale),
                            ),
                        );
                        let _ = window.paint_image(
                            image_bounds,
                            Corners::default(),
                            image.clone(),
                            0,
                            false,
                        );
                    }
                    // 直接画覆盖物（不依赖 self，坐标取自快照）
                    Self::paint_snapshot(&pane, bounds, window);
                },
            )
            .size_full(),
        )
    }
}
