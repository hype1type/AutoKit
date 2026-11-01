//! 「看大图」弹层：缩放 / 平移 / 翻页，以及它在后台解码的那点事。
//!
//! 从 `catalog.rs` 拆出来的。它有三个入口（历史 / 回收站 / 数据页的图片块），
//! 但状态与交互只有这一份，单独放一个文件最省心。

use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    canvas, div, px, Bounds, Context, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ScrollWheelEvent,
};

use crate::state::CarreApp;
use crate::theme;
use crate::widgets;

use super::*;

pub(crate) struct PreviewSnapshot {
    texture: Option<Arc<gpui::RenderImage>>,
    natural: (f32, f32),
    view: std::rc::Rc<std::cell::Cell<PreviewView>>,
    /// 画布尺寸要等第一帧 layout 完才知道，而顶部百分数在**建界面时**就要算。
    /// 首帧量到尺寸后补一次重绘，读数才不会一直停在「100%」。
    owner: gpui::Entity<CarreApp>,
}

impl PreviewSnapshot {
    pub(crate) fn canvas(&self) -> gpui::AnyElement {
        let texture = self.texture.clone();
        let natural = self.natural;
        let view = self.view.clone();
        let view_paint = self.view.clone();
        let owner = self.owner.clone();
        canvas(
            move |bounds, _, cx| {
                let mut state = view.get();
                let resized = (f32::from(state.bounds.size.width) - f32::from(bounds.size.width))
                    .abs()
                    > 1.0
                    || (f32::from(state.bounds.size.height) - f32::from(bounds.size.height)).abs()
                        > 1.0;
                state.bounds = bounds;
                view.set(state);
                if resized {
                    // 只在这一帧的尺寸真的变了时才补：否则每次重绘都 notify 会自转
                    let owner = owner.clone();
                    cx.defer(move |cx| {
                        owner.update(cx, |_, cx| cx.notify());
                    });
                }
                bounds
            },
            move |bounds, _, window, _| {
                let Some(texture) = texture.as_ref() else {
                    return;
                };
                let (bw, bh) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                if bw <= 1.0 || bh <= 1.0 {
                    return;
                }
                let state = view_paint.get();
                // 等比塞进容器，再乘缩放倍数
                let scale = (bw / natural.0).min(bh / natural.1) * state.zoom;
                let (dw, dh) = (natural.0 * scale, natural.1 * scale);
                let dest = Bounds::new(
                    gpui::point(
                        px(f32::from(bounds.origin.x) + (bw - dw) / 2.0 + state.pan.0),
                        px(f32::from(bounds.origin.y) + (bh - dh) / 2.0 + state.pan.1),
                    ),
                    gpui::size(px(dw), px(dh)),
                );
                let _ = window.paint_image(dest, Corners::default(), texture.clone(), 0, false);
            },
        )
        .size_full()
        .into_any_element()
    }
}

/// 缩略图小方块：**等比**塞进方框（不拉伸），没有图就留一块空底。
///
/// 历史 / 回收站列表里一行一个，40px 见方。小图本身是 96px 的 PNG，
/// 由 `carre_core::thumb` 在备份 / 移入回收站时顺手生成，读起来是毫秒级。
///
/// `clickable` 只是光标与描边（点开看大图）：小图只有 96px，光凭它分不清
/// 「这一张是不是我要回滚的那张」，所以点得开是必须的。返回 `Stateful<Div>`
/// 是为了让调用方往上挂 `on_click`（元素 id 由 `id` 参数给）。

#[derive(Clone, Copy)]
struct PreviewView {
    zoom: f32,
    pan: (f32, f32),
    bounds: Bounds<gpui::Pixels>,
}

impl Default for PreviewView {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: (0.0, 0.0),
            bounds: Bounds::default(),
        }
    }
}

/// 「点缩略图看大图」的弹层。
///
/// 40px 的缩略图只能看出「这是一页扫描件」，看不出字；要决定回滚到哪一张，
/// 得能把那张图真的看一眼。这里没有复用 `ImagePane`：那个控件的尺寸/缩放是
/// 按目录两栏的布局写死的（`scale` 还要跟栏宽、DPI、纹理重建联动），放进
/// 弹层里会算成 3 倍多（实测「4140 × 2948 · 348%」），这里自己算
/// 「等比塞进容器 + 滚轮缩放」，几十行、行为完全可预期。
pub struct ImagePreview {
    pub title: String,
    /// 副标题：编号 · 槽位 · 动作 · 时间 · 文件大小
    pub info: String,
    /// 同一条里的所有图：数据页一个块能挂好几张，历史 / 回收站只有一张
    paths: Vec<std::path::PathBuf>,
    /// 当前第几张（0 起）
    index: usize,
    /// 换图 / 关掉都会 ++：后台解码回来对不上号就丢掉（用户已经翻页了）
    request: u64,
    /// 交给 GPU 的纹理（按最长边 2400 降采样过，滚到 1:1 也不会糊成一团）
    texture: Option<Arc<gpui::RenderImage>>,
    /// 原图像素尺寸（画布按它算比例）
    natural: (f32, f32),
    /// 缩放 / 平移 / 上一帧画布尺寸
    view: std::rc::Rc<std::cell::Cell<PreviewView>>,
    /// 拖动中：(按下时的窗口坐标, 按下时的 pan)
    drag: Option<((f32, f32), (f32, f32))>,
    /// 打不开时的说明
    error: Option<String>,
    /// 后台解码中（大图几百毫秒，不能把界面钉在那一帧）
    loading: bool,
}

impl ImagePreview {
    pub(crate) fn new(
        paths: Vec<std::path::PathBuf>,
        index: usize,
        title: String,
        info: String,
    ) -> Self {
        Self {
            title,
            info,
            index: index.min(paths.len().saturating_sub(1)),
            paths,
            request: 0,
            texture: None,
            natural: (1.0, 1.0),
            view: std::rc::Rc::new(std::cell::Cell::new(PreviewView::default())),
            drag: None,
            error: None,
            loading: true,
        }
    }

    pub(crate) fn total(&self) -> usize {
        self.paths.len()
    }

    pub(crate) fn current(&self) -> Option<&std::path::PathBuf> {
        self.paths.get(self.index)
    }

    /// 翻到上/下一张。翻动了就返回 true（调用方接着去派解码）。
    pub(crate) fn go(&mut self, delta: isize) -> bool {
        if self.paths.len() < 2 {
            return false;
        }
        let last = self.paths.len() - 1;
        let target = (self.index as isize + delta).clamp(0, last as isize) as usize;
        if target == self.index {
            return false;
        }
        self.index = target;
        self.texture = None;
        self.error = None;
        self.loading = true;
        self.drag = None;
        let mut view = self.view.get();
        view.zoom = 1.0;
        view.pan = (0.0, 0.0);
        self.view.set(view);
        true
    }

    /// 开始解码当前这张：把请求号、路径、旋转角交给调用方去派后台任务。
    pub(crate) fn begin(&mut self) -> Option<(u64, std::path::PathBuf, u32)> {
        let path = self.current()?.clone();
        self.request += 1;
        self.loading = true;
        self.texture = None;
        self.error = None;
        let rotate = carre_core::specs::rotation_of(&path).unwrap_or(0);
        Some((self.request, path, rotate))
    }

    /// 解码回来了。请求号对不上（翻页了 / 关掉了）就丢掉。
    pub(crate) fn finish(
        &mut self,
        request: u64,
        result: Result<(u32, u32, image::RgbaImage), String>,
    ) -> bool {
        if request != self.request {
            return false;
        }
        self.loading = false;
        match result {
            Ok((w, h, rgba)) => {
                self.texture = Some(crate::image_view::render_of(&rgba));
                self.natural = (w.max(1) as f32, h.max(1) as f32);
                self.error = None;
                let mut view = self.view.get();
                view.zoom = 1.0;
                view.pan = (0.0, 0.0);
                self.view.set(view);
            }
            Err(err) => {
                self.texture = None;
                self.error = Some(err);
            }
        }
        true
    }

    pub(crate) fn fit(&mut self) {
        let mut view = self.view.get();
        view.zoom = 1.0;
        view.pan = (0.0, 0.0);
        self.view.set(view);
    }

    /// 正在按住拖？根节点只在拖动期间挂窗口级 `on_mouse_move`。
    pub(crate) fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub(crate) fn end_drag(&mut self) {
        self.drag = None;
    }

    pub(crate) fn zoom_by(&mut self, direction: i32) {
        let factor = if direction > 0 { 1.2 } else { 1.0 / 1.2 };
        let mut view = self.view.get();
        view.zoom = (view.zoom * factor).clamp(0.2, 10.0);
        self.view.set(view);
        self.clamp_pan();
    }

    /// 「1:1」：一个图像像素对屏幕上一个逻辑像素（原来只有「适合窗口」，
    /// 想核对细线到底糊不糊没有落点）。
    pub(crate) fn zoom_actual(&mut self) {
        let fit = self.fit_scale();
        let mut view = self.view.get();
        view.zoom = if fit > 0.0 {
            (1.0 / fit).clamp(0.2, 10.0)
        } else {
            1.0
        };
        self.view.set(view);
        self.clamp_pan();
    }

    /// 「整张图刚好塞满」那个比例（不含用户 zoom）。
    pub(crate) fn fit_scale(&self) -> f32 {
        let view = self.view.get();
        let (bw, bh) = (
            f32::from(view.bounds.size.width),
            f32::from(view.bounds.size.height),
        );
        if bw <= 1.0 || bh <= 1.0 {
            return 0.0;
        }
        (bw / self.natural.0).min(bh / self.natural.1)
    }

    /// 整张图在屏幕上的显示比例（1.0 = 刚好塞满）。
    pub(crate) fn fitted(&self) -> f32 {
        let fit = self.fit_scale();
        if fit <= 0.0 {
            return self.view.get().zoom;
        }
        fit * self.view.get().zoom
    }

    pub(crate) fn clamp_pan(&mut self) {
        let mut view = self.view.get();
        let (bw, bh) = (
            f32::from(view.bounds.size.width),
            f32::from(view.bounds.size.height),
        );
        let scale = if bw <= 1.0 || bh <= 1.0 {
            view.zoom
        } else {
            (bw / self.natural.0).min(bh / self.natural.1) * view.zoom
        };
        let (dw, dh) = (self.natural.0 * scale, self.natural.1 * scale);
        // 装得下就只能在多出来的那点余量里挪；放大了才有大范围可拖
        let limit_x = ((dw - bw) / 2.0).max(0.0) + bw * 0.05;
        let limit_y = ((dh - bh) / 2.0).max(0.0) + bh * 0.05;
        view.pan.0 = view.pan.0.clamp(-limit_x, limit_x);
        view.pan.1 = view.pan.1.clamp(-limit_y, limit_y);
        self.view.set(view);
    }
}

impl CarreApp {
    // ------------------------------------------------------------------
    // 看大图（历史 / 回收站的缩略图点开）
    // ------------------------------------------------------------------

    /// 打开大图预览。`paths` 是同一条里的所有图（能左右翻），`index` 是先看第几张。
    pub fn open_image_preview(
        &mut self,
        paths: Vec<std::path::PathBuf>,
        index: usize,
        title: String,
        info: String,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            self.set_status("这张图已经不在了");
            cx.notify();
            return;
        }
        self.catalog_tool.preview = Some(ImagePreview::new(paths, index, title, info));
        self.set_status("看大图：滚轮缩放 · 按住拖动看别处 · ← → 换图 · Esc 关闭");
        self.preview_begin_decode(cx);
        cx.notify();
    }

    pub fn close_image_preview(&mut self, cx: &mut Context<Self>) {
        self.catalog_tool.preview = None;
        cx.notify();
    }

    /// 派后台解码当前这张图（大图解码几百毫秒，不能钉住界面）。
    pub(crate) fn preview_begin_decode(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.catalog_tool.preview.as_mut() else {
            return;
        };
        let Some((request, path, rotate)) = preview.begin() else {
            return;
        };
        let Some(window) = crate::tick::window(cx) else {
            // 没窗口句柄（理论上不会）：同步解，至少能看
            let result = crate::image_view::decode_preview(&path, rotate);
            if let Some(preview) = self.catalog_tool.preview.as_mut() {
                preview.finish(request, result);
            }
            return;
        };
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let decoded = cx
                .background_executor()
                .spawn(async move { crate::image_view::decode_preview(&path, rotate) })
                .await;
            let _ = crate::tick::run(window, &weak, cx, move |app: &mut CarreApp, cx| {
                let Some(preview) = app.catalog_tool.preview.as_mut() else {
                    return;
                };
                if preview.finish(request, decoded) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// ← / →：同一条里换一张图。
    pub fn preview_step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(preview) = self.catalog_tool.preview.as_mut() else {
            return;
        };
        if !preview.go(delta) {
            return;
        }
        let at = preview.index + 1;
        let total = preview.total();
        self.set_status(format!("第 {at} / {total} 张"));
        self.preview_begin_decode(cx);
        cx.notify();
    }

    pub fn preview_zoom(&mut self, direction: i32, cx: &mut Context<Self>) {
        if let Some(preview) = self.catalog_tool.preview.as_mut() {
            preview.zoom_by(direction);
        }
        cx.notify();
    }

    pub fn preview_fit(&mut self, cx: &mut Context<Self>) {
        if let Some(preview) = self.catalog_tool.preview.as_mut() {
            preview.fit();
        }
        cx.notify();
    }

    /// 「1:1」：一个图像像素对屏幕一个逻辑像素。
    pub fn preview_actual(&mut self, cx: &mut Context<Self>) {
        if let Some(preview) = self.catalog_tool.preview.as_mut() {
            preview.zoom_actual();
        }
        cx.notify();
    }

    /// 预览里按住拖动（平移）。
    pub fn preview_drag(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        // 左键其实已经松了（松在窗口外 / 收尾事件被弹层挡住）：这不是拖动，收工。
        // 不加这一句，一次「按一下」就可能把拖动状态永远留着，图跟着鼠标走。
        if !crate::platform::left_button_down() {
            self.preview_end_drag(cx);
            return;
        }
        if let Some(preview) = self.catalog_tool.preview.as_mut() {
            if let Some((start, pan)) = preview.drag {
                let mut view = preview.view.get();
                view.pan = (pan.0 + (x - start.0), pan.1 + (y - start.1));
                preview.view.set(view);
                preview.clamp_pan();
            }
        }
        cx.notify();
    }

    /// 松手：结束预览里的平移。
    ///
    /// **不能在根节点上收这一下** —— 弹层那片 `.occlude()` 插的是
    /// `HitboxBehavior::BlockMouse`，`Frame::hit_test` 走到它就 `break`，
    /// 根节点的监听器直接被排除在路径外。之前只在根节点收尾，于是：
    /// 在图上按一下（没拖动）→ 拖动状态永远留着 → 图从此跟着鼠标走。
    /// 所以弹层自己（遮罩 + 图面）各挂一个 `on_mouse_up`。
    pub fn preview_end_drag(&mut self, cx: &mut Context<Self>) {
        if let Some(preview) = self.catalog_tool.preview.as_mut() {
            if preview.is_dragging() {
                preview.end_drag();
                cx.notify();
            }
        }
    }
}

/// 弹层头部要显示的读数（建界面时算好，闭包里不再借 self）。
pub(crate) struct PreviewHead {
    title: String,
    loading: bool,
    nw: u32,
    nh: u32,
    percent: f32,
    total: usize,
    at: usize,
}

/// 图面这一块的状态：有没有解码好、失败原因、能不能拖。
pub(crate) struct PreviewStage {
    has_image: bool,
    loading: bool,
    error: Option<String>,
    dragging: bool,
}

impl CarreApp {
    pub(crate) fn preview_header(
        &mut self,
        head: &PreviewHead,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(head.title.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .font_family(theme::FONT_MONO)
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    // 还没解完时别报「1 × 1 · 100%」这种假读数
                    .child(if head.loading {
                        "解码中…".to_string()
                    } else {
                        format!("{} × {} · {:.0}%", head.nw, head.nh, head.percent)
                    }),
            );
        // 一个块挂了多张图时才有翻页：← → 也能翻
        if head.total > 1 {
            header = header
                .child(tool_sep())
                .child(
                    widgets::tool("preview-prev", "‹ 上一张")
                        .on_click(cx.listener(|this, _, _, cx| this.preview_step(-1, cx))),
                )
                .child(
                    div()
                        .flex_none()
                        .font_family(theme::FONT_MONO)
                        .text_size(px(11.))
                        .text_color(theme::c(theme::MUTED))
                        .child(format!("{} / {}", head.at, head.total)),
                )
                .child(
                    widgets::tool("preview-next", "下一张 ›")
                        .on_click(cx.listener(|this, _, _, cx| this.preview_step(1, cx))),
                );
        }
        header
            .child(tool_sep())
            .child(
                widgets::tool("preview-zoom-in", "＋ 放大")
                    .on_click(cx.listener(|this, _, _, cx| this.preview_zoom(1, cx))),
            )
            .child(
                widgets::tool("preview-zoom-out", "－ 缩小")
                    .on_click(cx.listener(|this, _, _, cx| this.preview_zoom(-1, cx))),
            )
            .child(
                widgets::tool("preview-actual", "1:1")
                    .on_click(cx.listener(|this, _, _, cx| this.preview_actual(cx))),
            )
            .child(
                widgets::tool("preview-fit", "适合窗口")
                    .on_click(cx.listener(|this, _, _, cx| this.preview_fit(cx))),
            )
            .child(
                widgets::button("preview-close", "关闭")
                    .on_click(cx.listener(|this, _, _, cx| this.close_image_preview(cx))),
            )
    }

    /// 图面：有图就挂画布 + 平移/缩放，没图就居中一句说明。
    pub(crate) fn preview_stage(
        &mut self,
        stage: &PreviewStage,
        snapshot: PreviewSnapshot,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let area = div()
            .id("preview-area")
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .rounded_sm()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::SHEET_BG))
            .cursor(if !stage.has_image {
                gpui::CursorStyle::Arrow
            } else if stage.dragging {
                gpui::CursorStyle::ClosedHand
            } else {
                gpui::CursorStyle::OpenHand
            });
        if stage.has_image {
            return area
                .child(snapshot.canvas())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                        let at = (f32::from(ev.position.x), f32::from(ev.position.y));
                        if let Some(preview) = this.catalog_tool.preview.as_mut() {
                            let pan = preview.view.get().pan;
                            preview.drag = Some((at, pan));
                        }
                        cx.notify();
                    }),
                )
                // 图面内松手：在这里收尾（根节点被 occlude 挡住了，收不到）
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseUpEvent, _, cx| this.preview_end_drag(cx)),
                )
                .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                    if this.preview_panning() {
                        this.preview_drag(f32::from(ev.position.x), f32::from(ev.position.y), cx);
                    }
                }))
                .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                    let dy = match ev.delta {
                        gpui::ScrollDelta::Lines(p) => p.y,
                        gpui::ScrollDelta::Pixels(p) => f32::from(p.y) / 20.0,
                    };
                    if dy != 0.0 {
                        this.preview_zoom(if dy > 0.0 { 1 } else { -1 }, cx);
                    }
                }));
        }
        let hint = if stage.loading {
            "解码中…".to_string()
        } else if let Some(err) = stage.error.as_deref() {
            // 说清楚「为什么打不开」，别把 image crate 的英文原样甩给用户
            format!("打不开这张图：{err}")
        } else {
            "这张图打不开".to_string()
        };
        let color = if stage.loading || !hint.contains("打不开") {
            theme::MUTED
        } else {
            theme::DANGER
        };
        area.child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .text_size(px(12.))
                .text_color(theme::c(color))
                .child(hint),
        )
    }

    pub fn preview_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let Some(preview) = self.catalog_tool.preview.as_ref() else {
            return div();
        };
        let head = PreviewHead {
            title: preview.title.clone(),
            loading: preview.loading,
            nw: preview.natural.0 as u32,
            nh: preview.natural.1 as u32,
            percent: preview.fitted() * 100.0,
            total: preview.total(),
            at: preview.index + 1,
        };
        let stage = PreviewStage {
            has_image: preview.texture.is_some(),
            loading: preview.loading,
            error: preview.error.clone(),
            dragging: preview.is_dragging(),
        };
        let info = preview.info.clone();
        // 画布快照：闭包里不能再借 self
        let snapshot = PreviewSnapshot {
            texture: preview.texture.clone(),
            natural: preview.natural,
            view: preview.view.clone(),
            owner: cx.entity(),
        };

        let header = self.preview_header(&head, cx);
        let area = self.preview_stage(&stage, snapshot, cx);

        // 弹层用**四条边绝对定位**，不靠 flex 撑：flex 里 `h_full` 的百分数
        // 一旦父容器高度不定，图片区就会缩成图片本身那么宽一条（实测过）。
        let panel = div()
            .absolute()
            .top(px(22.))
            .left(px(22.))
            .right(px(22.))
            .bottom(px(22.))
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_md()
            .bg(theme::c(theme::PANEL))
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .child(header)
            .child(area)
            .child(
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(info),
            )
            // 点在弹层上不要当成「点空白处关闭」（事件会冒泡到遮罩）
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _: &MouseDownEvent, _, cx| cx.stop_propagation()),
            );

        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim(0.4))
            .occlude()
            .child(panel)
            // 遮罩是所有弹层内容的祖先：松手落在这儿（标题行、边框、图面之外）
            // 也能收尾 —— 它自己就是那个 BlockMouse 命中框，监听器一定在路径上。
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.preview_end_drag(cx)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| this.close_image_preview(cx)),
            )
    }
}
