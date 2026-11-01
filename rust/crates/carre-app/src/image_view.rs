//! 原图控件：缩放 / 平移 / 十字高亮带 / 定位框 / 钉住 / 放大镜 / 旋转。
//!
//! gpui 没有现成的高亮带 alpha 图元，
//! 这里用 `window.paint_quad` + RGBA 颜色直接画半透明带子与定位框；
//! 图片本身用 `window.paint_image` 按「适应宽度 × 缩放」后的尺寸绘制。

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    canvas, div, outline, px, BorderStyle, Bounds, Corners, Div, Pixels, Point, RenderImage,
    Stateful, Window,
};
use image::{imageops, RgbaImage};

use crate::theme;

/// 超过该像素数的巨页按整数倍缩小后留在内存里（预算与早期实现一致）。
const PIXEL_BUDGET: u64 = 16_000_000;
const BAND_ALPHA: u32 = 0x1e;
const LOCATOR: f32 = 11.0;

fn to_render(image: &RgbaImage) -> Arc<RenderImage> {
    let mut buffer = image.clone();
    for pixel in buffer.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let frame = image::Frame::new(buffer);
    Arc::new(RenderImage::new(smallvec::smallvec![frame]))
}

/// 把一张内存里的位图转成可直接 `paint_image` 的纹理（看大图弹层用）。
pub fn render_of(image: &RgbaImage) -> Arc<RenderImage> {
    to_render(image)
}

/// 整数倍盒式平均缩小：一页手册往往 5000×8800，直接当纹理交给 GPU 时
/// 每帧都要做 6~8 倍的缩小采样 —— 又慢，细表格线还会在移动时「爬行」。
/// 这里先用整数倍平均降下来（一次遍历、只做加法和移位），
/// 剩下的不到 2 倍交给 GPU 的双线性采样，又快又稳。
fn box_reduce(src: &RgbaImage, factor: u32) -> RgbaImage {
    let (sw, sh) = src.dimensions();
    let factor = factor.clamp(1, sw.max(1));
    if factor <= 1 {
        return src.clone();
    }
    let (dw, dh) = ((sw / factor).max(1), (sh / factor).max(1));
    let raw = src.as_raw();
    let mut out = vec![0u8; dw as usize * dh as usize * 4];
    let divisor = factor * factor;
    for y in 0..dh {
        for x in 0..dw {
            let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
            for yy in 0..factor {
                let start = (((y * factor + yy) * sw + x * factor) * 4) as usize;
                for xx in 0..factor as usize {
                    let i = start + xx * 4;
                    r += raw[i] as u32;
                    g += raw[i + 1] as u32;
                    b += raw[i + 2] as u32;
                    a += raw[i + 3] as u32;
                }
            }
            let o = ((y * dw + x) * 4) as usize;
            out[o] = (r / divisor) as u8;
            out[o + 1] = (g / divisor) as u8;
            out[o + 2] = (b / divisor) as u8;
            out[o + 3] = (a / divisor) as u8;
        }
    }
    RgbaImage::from_raw(dw, dh, out).expect("尺寸与缓冲区匹配")
}

/// 把一张图读成「可以直接显示 / 裁剪」的位图：超预算先整数倍降采样，再按 `degrees` 转正。
///
/// 显示与**裁剪**必须用同一张位图：用户在图上框的坐标就是这一张上的像素，
/// 一边显示降采样后的图、一边从原图里按同样的坐标去裁，位置就全错位了。
pub fn load_raster(path: &std::path::Path, degrees: u32) -> Result<RgbaImage, String> {
    // 不能 `image::open`：那是**按扩展名**挑解码器的，而用户图库里一堆
    // `*_thumbnail.png` 其实是 WebP —— 一打开就报
    // `Format error decoding Png: Invalid PNG signature`（缩略图却是好的，
    // 因为缩略图走的是看文件头的那条路）。统一按内容解码。
    let dynamic = carre_core::imaging::load(path)?;
    let mut rgba = dynamic.to_rgba8();
    let (w, h) = rgba.dimensions();
    let pixels = w as u64 * h as u64;
    if pixels > PIXEL_BUDGET {
        let factor = ((pixels as f64 / PIXEL_BUDGET as f64).sqrt().ceil()) as u32;
        let factor = factor.max(2);
        let nw = (w / factor).max(1);
        let nh = (h / factor).max(1);
        rgba = imageops::resize(&rgba, nw, nh, imageops::FilterType::Triangle);
    }
    Ok(match degrees % 360 {
        90 => imageops::rotate90(&rgba),
        180 => imageops::rotate180(&rgba),
        270 => imageops::rotate270(&rgba),
        _ => rgba,
    })
}

// ---------------------------------------------------------------------------
// 解码缓存
// ---------------------------------------------------------------------------
//
// 手册扫描件普遍 2~2.7MB，解一次 100~200ms。而「真借用」之后整组读的是同一张图，
// 来回切 10 个编号就是把这同一张图解 10 次 —— 卡得莫名其妙。
//
// 缓存键带上（文件长度, 修改时间）：重裁同名文件会原地换内容，键自然就变了，
// 不会出现「裁完了还显示旧图」。按总字节数做 LRU（一张最多 64MB）。

/// 缓存最多占多少内存。
const RASTER_CACHE_BYTES: usize = 160 * 1024 * 1024;

type RasterKey = (PathBuf, u32, u64, i64);

#[derive(Default)]
struct RasterCache {
    /// 末尾是最近用过的
    entries: Vec<(RasterKey, Arc<RgbaImage>)>,
    bytes: usize,
}

fn raster_key(path: &Path, degrees: u32) -> Option<RasterKey> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|since| since.as_nanos() as i64)
        .unwrap_or(0);
    Some((path.to_path_buf(), degrees % 360, meta.len(), mtime))
}

thread_local! {
    /// 缩略图（回收站 / 历史列表用）：文件本身只有 96px，缓存很便宜。
    ///
    /// 里面装的是 `RenderImage`（非 Send），只能在主线程碰，所以留 thread_local。
    static THUMB_CACHE: RefCell<HashMap<(PathBuf, u64, i64), Option<Thumb>>> =
        RefCell::new(HashMap::new());
}

/// 解码缓存改成进程级（不再是 thread_local）。
///
/// 大图解码挪到后台线程之后，后台也得能查/写这份缓存，否则「看大图」每开一次
/// 就要把同一张 12MP 的图重解一遍。`Arc<RgbaImage>` 是 Send+Sync，加把锁就够。
static RASTER_CACHE: std::sync::OnceLock<std::sync::Mutex<RasterCache>> =
    std::sync::OnceLock::new();

fn raster_cache() -> &'static std::sync::Mutex<RasterCache> {
    RASTER_CACHE.get_or_init(|| std::sync::Mutex::new(RasterCache::default()))
}

/// 拿锁；中毒了也接着用 —— 这里面只有缓存，没有必须回滚的状态。
fn lock_cache() -> std::sync::MutexGuard<'static, RasterCache> {
    raster_cache().lock().unwrap_or_else(|err| err.into_inner())
}

/// 一张缩略图：纹理 + 原始像素尺寸（界面据此等比放进方框，不拉伸）。
#[derive(Clone)]
pub struct Thumb {
    pub image: Arc<RenderImage>,
    pub w: u32,
    pub h: u32,
}

mod pan;
mod raster;
mod texture;
mod zoom;

impl RasterCache {}

/// 与 `load_raster` 一样，但带缓存：同一张图（同一角度、文件没变）只解一次。
pub fn load_raster_cached(path: &Path, degrees: u32) -> Result<Arc<RgbaImage>, String> {
    let Some(key) = raster_key(path, degrees) else {
        // 读不到元数据（文件不在等）：让 load_raster 去给出具体错误
        return load_raster(path, degrees).map(Arc::new);
    };
    if let Some(hit) = lock_cache().get(&key) {
        return Ok(hit);
    }
    let image = Arc::new(load_raster(path, degrees)?);
    lock_cache().insert(key, image.clone());
    Ok(image)
}

/// 看大图用的纹理最长边：2400 够看清 5 号字，内存也就 20MB 上下。
pub const PREVIEW_TEX_MAX: u32 = 2400;

/// 解出「看大图」要的位图：返回 `(原宽, 原高, 降采样后的位图)`。
///
/// **纯 CPU**（只有缓存的锁），可以在后台线程跑 —— 12MP 的照片解一次几百毫秒，
/// 放在绘制回调里就是肉眼可见的顿。
pub fn decode_preview(path: &Path, rotate: u32) -> Result<(u32, u32, RgbaImage), String> {
    let rgba = load_raster_cached(path, rotate)?;
    let (w, h) = rgba.dimensions();
    let biggest = w.max(h).max(1);
    if biggest <= PREVIEW_TEX_MAX {
        return Ok((w, h, rgba.as_ref().clone()));
    }
    let scale = PREVIEW_TEX_MAX as f32 / biggest as f32;
    let small = imageops::resize(
        rgba.as_ref(),
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
        imageops::FilterType::Triangle,
    );
    Ok((w, h, small))
}

/// 把磁盘上的缩略图文件读成可直接画的纹理（带缓存）。
pub fn thumb_render(path: &Path) -> Option<Thumb> {
    let key = raster_key(path, 0)?;
    let short = (key.0.clone(), key.2, key.3);
    if let Some(hit) = THUMB_CACHE.with(|cache| cache.borrow().get(&short).cloned()) {
        return hit;
    }
    let thumb = carre_core::thumb::load_thumb(path).map(|rgba| Thumb {
        w: rgba.width(),
        h: rgba.height(),
        image: to_render(&rgba),
    });
    THUMB_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 512 {
            cache.clear();
        }
        cache.insert(short, thumb.clone());
    });
    thumb
}

/// 数据页图片块缩略图的三种状态。
///
/// 「还没解完」和「打不开」必须分开：都返回 `None` 的话，第一次进页面会满屏
/// 「读不出来」，等解码完才变 —— 看着像坏了。
pub enum PageThumb {
    Ready(Arc<RenderImage>),
    Pending,
    Failed,
}

/// 缩略图最长边（160 够看清是张什么图，一张 100KB 上下）。
const PAGE_THUMB_MAX: u32 = 160;
type PageThumbKey = (PathBuf, u64, i64);

/// 把任意一张图缩成缩略图位图。**纯 CPU**，可以在后台线程跑。
fn decode_page_thumb(path: &Path) -> Option<RgbaImage> {
    let bytes = std::fs::read(path).ok()?;
    let dynamic = image::load_from_memory(&bytes).ok()?;
    let rgba = dynamic.to_rgba8();
    let (w, h) = rgba.dimensions();
    let biggest = w.max(h).max(1);
    if biggest <= PAGE_THUMB_MAX {
        return Some(rgba);
    }
    let scale = PAGE_THUMB_MAX as f32 / biggest as f32;
    Some(imageops::resize(
        &rgba,
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
        imageops::FilterType::Triangle,
    ))
}

/// 同步版：没有窗口/后台不可用时兜底（会卡一下，但只有一次）。
pub fn page_thumb(path: &Path) -> Option<Arc<RenderImage>> {
    let key = page_thumb_key(path)?;
    if let Some(hit) = PAGE_THUMB_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return hit;
    }
    let texture = decode_page_thumb(path).map(|small| to_render(&small));
    store_page_thumb(key, texture.clone());
    texture
}

/// 界面用：缓存命中立刻返回；没命中就派后台解码，解完 notify 重画。
///
/// 之前这里是同步读文件 + 全尺寸解码：一进有图的页面就卡半秒（手机拍的图
/// 12MP，解一次几百毫秒）。现在只在这一帧返回 `Pending`，图很快就补上。
pub fn page_thumb_async<T: 'static>(path: &Path, cx: &mut gpui::Context<T>) -> PageThumb {
    let Some(key) = page_thumb_key(path) else {
        return PageThumb::Failed;
    };
    if let Some(hit) = PAGE_THUMB_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return hit.map(PageThumb::Ready).unwrap_or(PageThumb::Failed);
    }
    if PAGE_THUMB_PENDING.with(|pending| pending.borrow().contains(&key)) {
        return PageThumb::Pending;
    }
    let Some(window) = crate::tick::window(cx) else {
        return page_thumb(path)
            .map(PageThumb::Ready)
            .unwrap_or(PageThumb::Failed);
    };

    PAGE_THUMB_PENDING.with(|pending| {
        pending.borrow_mut().insert(key.clone());
    });
    let path = path.to_path_buf();
    let weak = cx.entity().downgrade();
    cx.spawn(async move |_this, cx| {
        let decoded = cx
            .background_executor()
            .spawn({
                let path = path.clone();
                async move { decode_page_thumb(&path) }
            })
            .await;
        let _ = crate::tick::run(window, &weak, cx, move |_app, cx| {
            let texture = decoded.as_ref().map(to_render);
            store_page_thumb(key.clone(), texture);
            PAGE_THUMB_PENDING.with(|pending| {
                pending.borrow_mut().remove(&key);
            });
            cx.notify();
        });
    })
    .detach();
    PageThumb::Pending
}

fn page_thumb_key(path: &Path) -> Option<PageThumbKey> {
    let key = raster_key(path, 0)?;
    Some((key.0, key.2, key.3))
}

/// 写缓存（含「解不出来」这个结果：不然每帧都会重试，磁盘被读穿）。
fn store_page_thumb(key: PageThumbKey, texture: Option<Arc<RenderImage>>) {
    PAGE_THUMB_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 96 {
            cache.clear();
        }
        cache.insert(key, texture);
    });
}

thread_local! {
    /// 图片块缩略图：键是 (路径, 修改时间, 大小)，文件换了就自然失效。
    static PAGE_THUMB_CACHE: RefCell<HashMap<PageThumbKey, Option<Arc<RenderImage>>>> =
        RefCell::new(HashMap::new());
    /// 正在后台解的键：同一个键只派一次任务。
    static PAGE_THUMB_PENDING: RefCell<std::collections::HashSet<PageThumbKey>> =
        RefCell::new(std::collections::HashSet::new());
}

/// 丢掉所有解码缓存（给以后做内存回收用）。
///
/// **现在没有调用方**：缓存键里带着图片路径，换数据目录不会串图，所以
/// 「切换目录要清缓存」并不是必须的。留着是因为解码缓存只增不减，
/// 哪天要接「空闲时释放内存」这就是入口。
#[allow(dead_code)]
pub fn clear_raster_cache() {
    {
        let mut cache = lock_cache();
        cache.entries.clear();
        cache.bytes = 0;
    }
    THUMB_CACHE.with(|cache| cache.borrow_mut().clear());
}

pub struct ImagePane {
    pub path: Option<PathBuf>,
    /// 交给 GPU 的纹理：按当前显示尺寸降采样过，不等于原图分辨率
    pub image: Option<Arc<RenderImage>>,
    /// 原图（仅受 `PIXEL_BUDGET` 约束）：坐标换算、放大镜取样都看它
    pub rgba: Option<Arc<RgbaImage>>,
    pub note: String,
    pub rotation: u32,
    pub zoom: f32,
    pub manual_zoom: bool,
    /// 当前显示位置，`pan_goal` 是滚轮想去的位置（中间由缓动追上）
    pub pan: Point<f32>,
    pub pan_goal: Point<f32>,
    pub cursor: Option<(f32, f32)>,
    pub pinned: Option<(f32, f32)>,
    pub guides: (Option<f32>, Option<f32>),
    /// 这个画布允许滚轮缩放（按住 Ctrl）；单独滚轮留给「平移」
    pub wheel_zoom: bool,
    /// 滚轮优先「上下平移」，要缩放得按 Ctrl
    pub wheel_pan: bool,
    pub bounds: Rc<Cell<Bounds<Pixels>>>,
    /// 按住左键拖动平移：起点（窗口坐标）＋起始 pan ＋「动过没有」
    pub pan_drag: Option<PanDrag>,
    /// 裁剪模式下拉框：图像坐标里的起点与终点
    pub crop_drag: Option<((f32, f32), (f32, f32))>,
    /// 当前纹理宽度（原图像素）；0 表示还没建
    display_w: u32,
}

/// 一次拖动平移的起点快照。
#[derive(Debug, Clone, Copy)]
pub struct PanDrag {
    pub start: (f32, f32),
    pub pan: Point<f32>,
    /// 位移超过阈值才算拖动（否则松手时按「点一下」处理：钉住十字）
    pub moved: bool,
}

impl ImagePane {
    // ------------------------------------------------------------------
    // 按住左键拖动图片（「图片无法用鼠标移动」的正面修法）
    // ------------------------------------------------------------------
    /// 位移超过这个像素数才算「拖动」，否则松手时按「点一下」处理。
    const DRAG_SLOP: f32 = 3.0;

    fn paint_snapshot(pane: &PaneSnapshot, bounds: Bounds<Pixels>, window: &mut Window) {
        let (w, h) = pane.natural;
        let (origin, scale) = (pane.origin, pane.scale);
        let image_bounds = Bounds::new(
            gpui::point(px(origin.x), px(origin.y)),
            gpui::size(px(w * scale), px(h * scale)),
        );
        if let Some((x, y)) = pane.cursor {
            let sx = origin.x + x * scale;
            let sy = origin.y + y * scale;
            let band = gpui::rgba((theme::CARD_FOCUS_BORDER << 8) | BAND_ALPHA);
            window.paint_quad(gpui::fill(
                Bounds::new(
                    gpui::point(bounds.origin.x, px(sy - 9.0)),
                    gpui::size(bounds.size.width, px(18.0)),
                ),
                band,
            ));
            window.paint_quad(gpui::fill(
                Bounds::new(
                    gpui::point(px(sx - 9.0), bounds.origin.y),
                    gpui::size(px(18.0), bounds.size.height),
                ),
                band,
            ));
            let color = if pane.pinned {
                theme::c(theme::SPEC_ATTENTION)
            } else {
                theme::c(theme::CARD_FOCUS_BORDER)
            };
            window.paint_quad(outline(
                Bounds::new(
                    gpui::point(px(sx - LOCATOR), px(sy - LOCATOR)),
                    gpui::size(px(LOCATOR * 2.0), px(LOCATOR * 2.0)),
                ),
                color,
                BorderStyle::Solid,
            ));
            if pane.pinned {
                for (dx, dy, ww, hh) in [
                    (-LOCATOR - 8.0, -1.0, 8.0, 2.0),
                    (LOCATOR, -1.0, 8.0, 2.0),
                    (-1.0, -LOCATOR - 8.0, 2.0, 8.0),
                    (-1.0, LOCATOR, 2.0, 8.0),
                ] {
                    window.paint_quad(gpui::fill(
                        Bounds::new(
                            gpui::point(px(sx + dx), px(sy + dy)),
                            gpui::size(px(ww), px(hh)),
                        ),
                        color,
                    ));
                }
            }
        }
        if let Some(gy) = pane.guides.0 {
            let sy = origin.y + gy * scale;
            window.paint_quad(gpui::fill(
                Bounds::new(
                    gpui::point(image_bounds.origin.x, px(sy)),
                    gpui::size(image_bounds.size.width, px(1.0)),
                ),
                theme::c(theme::GUIDE),
            ));
        }
        if let Some(gx) = pane.guides.1 {
            let sx = origin.x + gx * scale;
            window.paint_quad(gpui::fill(
                Bounds::new(
                    gpui::point(px(sx), image_bounds.origin.y),
                    gpui::size(px(1.0), image_bounds.size.height),
                ),
                theme::c(theme::GUIDE),
            ));
        }
        // 裁剪框画在最上层：它们是「要生成哪几块图」的唯一视觉依据，
        // 被十字带盖住就没法判断边界了。
        for mark in &pane.crops {
            let rect = Bounds::new(
                gpui::point(px(origin.x + mark.x * scale), px(origin.y + mark.y * scale)),
                gpui::size(px(mark.w * scale), px(mark.h * scale)),
            );
            // 半透明填充（低 8 位是 alpha）：色相跟着组号走
            window.paint_quad(gpui::fill(rect, gpui::rgba((mark.color << 8) | 0x22)));
            paint_frame(window, rect, gpui::rgb(mark.color).into(), 2.0);
        }
    }
}

pub struct PaneSnapshot {
    image: Option<Arc<RenderImage>>,
    scale: f32,
    natural: (f32, f32),
    origin: Point<f32>,
    cursor: Option<(f32, f32)>,
    pinned: bool,
    guides: (Option<f32>, Option<f32>),
    crops: Vec<CropMark>,
}

/// 裁剪框（图像坐标）。颜色由上层按组号给。
#[derive(Debug, Clone, Copy)]
pub struct CropMark {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: u32,
}

/// 画一个 2px 的矩形描边（gpui 的 `outline` 只有 1px，裁剪框太细看不清）。
fn paint_frame(window: &mut Window, bounds: Bounds<Pixels>, color: gpui::Hsla, thickness: f32) {
    let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    for (dx, dy, ww, hh) in [
        (0.0, 0.0, w, thickness),
        (0.0, h - thickness, w, thickness),
        (0.0, 0.0, thickness, h),
        (w - thickness, 0.0, thickness, h),
    ] {
        window.paint_quad(gpui::fill(
            Bounds::new(
                gpui::point(px(x + dx), px(y + dy)),
                gpui::size(px(ww.max(0.5)), px(hh.max(0.5))),
            ),
            color,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 造一个「1000×3000 的图放在 400×600 的画布上」的面板（缩放 = 0.4）。
    fn pane() -> ImagePane {
        let mut pane = ImagePane::new();
        pane.rgba = Some(Arc::new(RgbaImage::new(1000, 3000)));
        pane.bounds.set(Bounds::new(
            gpui::point(px(0.0), px(0.0)),
            gpui::size(px(400.0), px(600.0)),
        ));
        pane
    }

    fn notch(pane: &mut ImagePane, lines: f32) -> bool {
        pane.wheel(
            gpui::ScrollDelta::Lines(gpui::point(0.0, lines)),
            gpui::Modifiers::default(),
        )
    }

    #[test]
    fn wheel_sets_goal_then_eases_over_frames() {
        let mut pane = pane();
        assert!((pane.scale() - 0.4).abs() < 1e-6);
        // 一格滚轮 = 3 行 × 40px = 120px
        assert!(notch(&mut pane, 3.0));
        assert!((pane.pan_goal.y - 120.0).abs() < 0.01);
        assert_eq!(pane.pan.y, 0.0, "滚轮只改目标，当帧不跳位");

        let mut ticks = 0;
        while pane.tick_pan(0.010) {
            ticks += 1;
            assert!(ticks < 200, "缓动没有收敛");
        }
        assert!((pane.pan.y - 120.0).abs() < 0.5, "缓动应停在目标上");
        assert!(ticks > 3, "应当是分多帧追上（实际 {} 帧）", ticks);
    }

    #[test]
    fn wheel_stops_at_image_edge() {
        let mut pane = pane();
        // 显示高 1200 / 画布 600 → 只能上下各走 300
        for _ in 0..8 {
            notch(&mut pane, 3.0);
        }
        assert!((pane.pan_goal.y - 300.0).abs() < 0.01);
        for _ in 0..20 {
            notch(&mut pane, -3.0);
        }
        assert!((pane.pan_goal.y + 300.0).abs() < 0.01);
    }

    #[test]
    fn zoom_clamps_the_pan_back_into_range() {
        let mut pane = pane();
        for _ in 0..8 {
            notch(&mut pane, 3.0);
        }
        assert!((pane.pan_goal.y - 300.0).abs() < 0.01);
        // 缩小一档：可移动范围变小，目标要跟着收回来
        pane.zoom_by(-1);
        assert!(
            pane.pan_goal.y < 300.0 && pane.pan_goal.y > 200.0,
            "缩小后应把目标夹到新的范围里（实际 {}）",
            pane.pan_goal.y
        );
    }

    /// 「图片无法用鼠标进行移动」的正面用例：按适应宽度显示后，图片宽度
    /// 正好等于窗格宽度，老算法给出 ±0 的可移动范围，按住拖完全没反应。
    #[test]
    fn drag_moves_image_even_when_it_already_fits() {
        let mut pane = ImagePane::new();
        pane.rgba = Some(Arc::new(RgbaImage::new(192, 230)));
        pane.bounds.set(Bounds::new(
            gpui::point(px(0.0), px(0.0)),
            gpui::size(px(192.0), px(193.0)),
        ));
        assert!(pane.begin_pan(gpui::point(px(100.0), px(100.0))));
        // 位移小于阈值不算拖动（留给「点一下钉十字」）
        assert!(!pane.drag_pan(gpui::point(px(101.0), px(101.0))));
        assert!(pane.drag_pan(gpui::point(px(140.0), px(160.0))));
        assert!(
            (pane.pan.x - 40.0).abs() < 0.01 && (pane.pan.y - 60.0).abs() < 0.01,
            "拖动应逐像素跟手（实际 {:?}）",
            pane.pan
        );
        assert!(!pane.end_pan(), "拖过了就不算点一下");

        // 拖到天边也留得住：夹在最小可移动幅度里，图不会被拖丢
        let mut pane = pane;
        let (lx, ly) = pane.pan_limit();
        assert!(lx >= 36.0 && ly >= 36.0, "装得下的图也要能拖开一点");
        pane.begin_pan(gpui::point(px(0.0), px(0.0)));
        pane.drag_pan(gpui::point(px(5000.0), px(5000.0)));
        assert!((pane.pan.x - lx).abs() < 0.01 && (pane.pan.y - ly).abs() < 0.01);
    }

    #[test]
    fn box_reduce_averages_each_block() {
        let mut img = RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 0, 255]));
        img.put_pixel(0, 0, image::Rgba([200, 100, 50, 255]));
        let out = box_reduce(&img, 2);
        assert_eq!(out.dimensions(), (2, 2));
        let p = out.get_pixel(0, 0);
        assert_eq!(
            (p[0], p[1], p[2]),
            (50, 25, 12),
            "左上块是 1 个亮像素 + 3 个黑"
        );
        assert_eq!(out.get_pixel(1, 0)[0], 0, "其余块全黑");
    }

    /// 一次性成本：把 2550×4398 的真实页按 3 倍盒式缩小要多久。
    /// 用 `cargo test --release -p carre-app bench_box_reduce -- --ignored --nocapture` 跑。
    #[test]
    #[ignore]
    fn bench_box_reduce() {
        let img = RgbaImage::from_fn(2550, 4398, |x, y| {
            image::Rgba([(x % 251) as u8, (y % 253) as u8, 128, 255])
        });
        for factor in [2u32, 3, 4] {
            let start = std::time::Instant::now();
            let out = box_reduce(&img, factor);
            println!(
                "box_reduce 2550×4398 → {}×{}（÷{}）：{:.1} ms",
                out.width(),
                out.height(),
                factor,
                start.elapsed().as_secs_f64() * 1000.0
            );
        }
    }

    /// 小图（占位图 / 缩略图）不能把 `clamp` 的最小值写成 64 以上：
    /// 最小值一旦大于最大值，`f32::clamp` 会 panic，界面直接闪退。
    #[test]
    fn tiny_image_does_not_panic() {
        for (w, h) in [(40u32, 40u32), (12, 900), (1, 1), (63, 63)] {
            let mut pane = ImagePane::new();
            pane.rgba = Some(Arc::new(RgbaImage::new(w, h)));
            pane.ensure_display_texture(400.0, 2.0);
            assert!(pane.image.is_some(), "{}×{} 应能建出纹理", w, h);
            assert!(pane.display_w >= 1 && pane.display_w <= w);
            // 再来一次（命中缓存分支）也不能炸
            pane.ensure_display_texture(400.0, 2.0);
        }
    }

    #[test]
    fn display_texture_follows_zoom_without_rebuilding_every_frame() {
        let mut pane = pane();
        pane.ensure_display_texture(400.0, 1.0);
        let first = pane.image.as_ref().map(Arc::as_ptr);
        assert!(first.is_some());
        // 同一档位再算一次：不该重新生成纹理
        pane.ensure_display_texture(400.0, 1.0);
        assert_eq!(first, pane.image.as_ref().map(Arc::as_ptr));
        // 放大到明显超过当前纹理才重建
        for _ in 0..6 {
            pane.zoom_by(1);
        }
        pane.ensure_display_texture(400.0, 1.0);
        assert_ne!(first, pane.image.as_ref().map(Arc::as_ptr));
    }
}
