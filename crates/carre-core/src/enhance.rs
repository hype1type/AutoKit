//! 扫描件的修整：**自动裁白边** + **对比度拉伸**。
//!
//! 挂进目录的图几乎都来自纸质手册扫描或截图，两个毛病反复出现：
//!
//! 1. **四周一圈大白边** —— 一张 A4 扫下来，真正的表只占中间三分之一，
//!    挂上去看图时「适应宽度」把整张纸缩进窗口，字小到看不清；
//! 2. **整体发灰** —— 扫描仪把纯白扫成 235、把黑线扫成 60，对比度只有
//!    中间一小段，看着像蒙了层雾。
//!
//! 这两个都能纯计算解决，不需要人手一张张裁：
//!
//! - [`trim_border`]：从四边找「第一个不是背景的像素」，把外面的白边切掉；
//! - [`level`]：按亮度直方图找实际的黑白两端，把中间那段拉伸到 0–255。
//!
//! ## 为什么用直方图分位而不是固定阈值
//!
//! 手册扫描件的曝光差异很大：有的整页偏灰（背景 220），有的复印得发黑
//! （背景 190）。写死「大于 240 算白」在第二种上会把整页都当成内容，一点
//! 也裁不掉。所以按**分位数**取端点：不管绝对亮度是多少，总能找到自己那张
//! 图的黑白两端。
//!
//! 这两个函数都是纯计算，不改磁盘、不动 `[RgbaImage]` 的所有权，方便单测。

use image::RgbaImage;

/// 裁白边的默认容差：和纯白差多少以内算「背景」。
///
/// 32 是试出来的：扫描件的纸面很少纯 255（常见 236–252），而表格里最浅的
/// 灰线一般也在 200 以下。容差太小裁不掉边，太大会把浅灰的表线也当背景吃掉。
pub const DEFAULT_TOLERANCE: u8 = 32;

/// 裁完之后四周留的空隙（像素）：一点都不留会让表线贴着边框，看着很闷。
pub const DEFAULT_PADDING: u32 = 6;

/// 裁白边的结果。
#[derive(Debug, Clone)]
pub struct TrimResult {
    pub image: RgbaImage,
    /// 切掉的上/左边界（像素），给状态栏报「裁掉了多少」用。
    pub top: u32,
    pub left: u32,
    /// 是否真的裁了（全都贴边就不算）。
    pub cropped: bool,
}

impl TrimResult {
    /// 「1632×2280 → 1104×1596」这种给人看的一行。
    pub fn describe(&self, before: (u32, u32)) -> String {
        let (w, h) = self.image.dimensions();
        if self.cropped {
            format!("{}×{} → {}×{}", before.0, before.1, w, h)
        } else {
            format!("{}×{}（四周没有可裁的白边）", before.0, before.1)
        }
    }
}

/// 自动裁掉四周的白边，四周留 [`DEFAULT_PADDING`]。
pub fn auto_trim(src: &RgbaImage) -> TrimResult {
    trim_border(src, DEFAULT_TOLERANCE, DEFAULT_PADDING)
}

/// 裁掉四周的白边。
///
/// `tolerance` 见 [`DEFAULT_TOLERANCE`]；`padding` 是裁完往里留的空隙。
///
/// 整张都是背景（全白 / 全透明）时**原样返回**：那种图上要么是空扫描页，
/// 要么是还没画内容的画布，裁成 1×1 只会让人以为图坏了。
pub fn trim_border(src: &RgbaImage, tolerance: u8, padding: u32) -> TrimResult {
    let (w, h) = src.dimensions();
    if w == 0 || h == 0 {
        return TrimResult {
            image: src.clone(),
            top: 0,
            left: 0,
            cropped: false,
        };
    }

    let cutoff = 255u8.saturating_sub(tolerance);
    let raw = src.as_raw();
    let stride = (w as usize) * 4;

    // 「背景」＝接近纯白，或者基本透明（透明区域贴到白底上也是白）
    let is_bg = |x: u32, y: u32| -> bool {
        let i = (y as usize) * stride + (x as usize) * 4;
        let (r, g, b, a) = (raw[i], raw[i + 1], raw[i + 2], raw[i + 3]);
        if a < 8 {
            return true;
        }
        r >= cutoff && g >= cutoff && b >= cutoff
    };

    // 一次扫全图，同时记下内容的四条边界。
    // 绝大多数像素是背景，`continue` 走的是最好预测的分支。
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;
    for y in 0..h {
        for x in 0..w {
            if is_bg(x, y) {
                continue;
            }
            found = true;
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }

    if !found {
        return TrimResult {
            image: src.clone(),
            top: 0,
            left: 0,
            cropped: false,
        };
    }

    // 留一点边，并夹回图内
    let left = min_x.saturating_sub(padding);
    let top = min_y.saturating_sub(padding);
    let right = (max_x + padding).min(w - 1);
    let bottom = (max_y + padding).min(h - 1);
    let (nw, nh) = (right - left + 1, bottom - top + 1);

    let cropped = left != 0 || top != 0 || nw != w || nh != h;
    if !cropped {
        return TrimResult {
            image: src.clone(),
            top: 0,
            left: 0,
            cropped: false,
        };
    }

    let image = image::imageops::crop_imm(src, left, top, nw, nh).to_image();
    TrimResult {
        image,
        top,
        left,
        cropped: true,
    }
}

/// 对比度拉伸的默认剪切比例（百分比）。
///
/// 两端各切掉 1% 的像素：扫描件常有几粒噪点或装订孔的纯黑，按绝对极值拉
/// 会被那几颗像素带偏，整张图反而还是灰的。
pub const DEFAULT_CLIP: f32 = 1.0;

/// 把偏灰的扫描件拉伸到满量程。
///
/// - 按亮度直方图取 `clip` 分位作为黑端与白端；
/// - 中间线性映射到 0–255，两端夹住（不会溢出）；
/// - 本来就是纯黑白的图（动态范围已占满）**原样返回**，免得反复处理越拉越脏。
///
/// 三个通道套同一个查找表：灰度扫描件是精确的，彩色图会略微加深饱和度 ——
/// 对「看手册」这件事来说方向是对的，不值得为它做 HSL 分解。
pub fn level(src: &RgbaImage) -> RgbaImage {
    level_with_clip(src, DEFAULT_CLIP)
}

pub fn level_with_clip(src: &RgbaImage, clip_percent: f32) -> RgbaImage {
    let (w, h) = src.dimensions();
    if w == 0 || h == 0 {
        return src.clone();
    }

    let raw = src.as_raw();
    let mut hist = [0u32; 256];
    let mut alpha_pixels = 0u32;
    for i in (0..raw.len()).step_by(4) {
        if raw[i + 3] < 8 {
            continue; // 透明像素不参与统计
        }
        // 亮度用整数近似（Rec.601），够用且不慢
        let luma = (raw[i] as u32 * 299 + raw[i + 1] as u32 * 587 + raw[i + 2] as u32 * 114) / 1000;
        hist[luma.min(255) as usize] += 1;
        alpha_pixels += 1;
    }
    if alpha_pixels == 0 {
        return src.clone();
    }

    let clip = (alpha_pixels as f32 * clip_percent / 100.0) as u32;
    let mut acc = 0u32;
    let mut lo = 0usize;
    for (value, count) in hist.iter().enumerate() {
        acc += count;
        if acc > clip {
            lo = value;
            break;
        }
    }
    let mut acc = 0u32;
    let mut hi = 255usize;
    for value in (0..256).rev() {
        acc += hist[value];
        if acc > clip {
            hi = value;
            break;
        }
    }

    // 动态范围已经很宽：没什么可拉的，别把好好的图弄脏
    if hi <= lo + 16 {
        return src.clone();
    }

    let span = (hi - lo) as f32;
    let mut lut = [0u8; 256];
    for (value, slot) in lut.iter_mut().enumerate() {
        let t = (value as f32 - lo as f32) / span;
        *slot = (t.clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    let mut out = src.clone();
    let buf = out.as_mut();
    for i in (0..buf.len()).step_by(4) {
        if buf[i + 3] < 8 {
            continue;
        }
        buf[i] = lut[buf[i] as usize];
        buf[i + 1] = lut[buf[i + 1] as usize];
        buf[i + 2] = lut[buf[i + 2] as usize];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn canvas(w: u32, h: u32, bg: u8) -> RgbaImage {
        RgbaImage::from_pixel(w, h, Rgba([bg, bg, bg, 255]))
    }

    fn paint(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, value: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                img.put_pixel(xx, yy, Rgba([value, value, value, 255]));
            }
        }
    }

    #[test]
    fn trims_white_border_and_keeps_content() {
        let mut img = canvas(200, 300, 250);
        paint(&mut img, 50, 80, 100, 140, 30); // 中间一块黑

        let out = trim_border(&img, DEFAULT_TOLERANCE, 0);
        assert!(out.cropped);
        assert_eq!(out.image.dimensions(), (100, 140));
        assert_eq!(out.top, 80);
        assert_eq!(out.left, 50);
        // 裁完的四条边上必须已经是内容（左上角就是黑块）
        assert_eq!(out.image.get_pixel(0, 0)[0], 30);
    }

    #[test]
    fn padding_is_kept_inside_the_image() {
        // 内容顶到右上角：padding 不能把坐标算到图外去
        let mut img = canvas(120, 90, 255);
        paint(&mut img, 0, 0, 120, 40, 20);

        let out = trim_border(&img, DEFAULT_TOLERANCE, 10);
        assert!(out.cropped);
        assert_eq!(out.image.width(), 120, "横向已经贴边，不该多裁也不该越界");
        assert_eq!(out.image.height(), 50, "40 + 底部留 10");
    }

    #[test]
    fn all_white_image_is_returned_untouched() {
        // 空扫描页：裁成 1×1 会让人以为图坏了
        let img = canvas(80, 60, 255);
        let out = trim_border(&img, DEFAULT_TOLERANCE, 4);
        assert!(!out.cropped);
        assert_eq!(out.image.dimensions(), (80, 60));
    }

    #[test]
    fn already_tight_image_is_not_cropped() {
        let mut img = canvas(40, 40, 255);
        paint(&mut img, 0, 0, 40, 40, 0);
        let out = trim_border(&img, DEFAULT_TOLERANCE, 0);
        assert!(!out.cropped, "四边都是内容，没什么可裁的");
        assert_eq!(out.image.dimensions(), (40, 40));
    }

    #[test]
    fn level_stretches_a_narrow_band_to_full_range() {
        // 模拟「扫得发灰」：只有 200–230 这一小段
        let mut img = canvas(100, 100, 200);
        paint(&mut img, 10, 10, 20, 20, 230);

        let out = level(&img);
        let dark = out.get_pixel(0, 0)[0];
        let light = out.get_pixel(15, 15)[0];
        assert!(dark < 24, "原本 200 的底应被压到接近黑，实际 {dark}");
        assert!(light > 231, "原本 230 的内容应被拉到接近白，实际 {light}");
    }

    #[test]
    fn level_leaves_a_full_range_image_alone() {
        // 本来就有纯黑纯白：再拉一次只会把中间调吃掉
        let mut img = canvas(60, 60, 0);
        paint(&mut img, 20, 20, 10, 10, 255);
        let out = level(&img);
        assert_eq!(out.get_pixel(0, 0)[0], 0);
        assert_eq!(out.get_pixel(25, 25)[0], 255);
    }

    #[test]
    fn transparent_border_counts_as_background() {
        // 截图带透明边：等同白边处理
        let mut img = RgbaImage::from_pixel(100, 100, Rgba([0, 0, 0, 0]));
        for y in 30..70 {
            for x in 30..70 {
                img.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
        let out = trim_border(&img, DEFAULT_TOLERANCE, 0);
        assert!(out.cropped);
        assert_eq!(out.image.dimensions(), (40, 40));
    }
}
