//! 裁剪出来的几块 → 拼成一张图（旧版 `carre-app/src/crop.rs` 的移植）。
//!
//! 目录页的「框选裁剪」和 PDF 取图窗口都要用这套规则，所以只写一份：拼接算法一旦
//! 分叉，同一个编号从两个入口裁出来的图会长得不一样。
//!
//! 坐标都在**源位图的像素**上，裁剪框由调用方负责夹到图内。

use ::image::RgbaImage;

/// 一块最多拼多高（像素）。
///
/// 一张「技术条件」常被分成六七段框，段段都是扫描件的高清条带；不设上限的话拼出来
/// 能到三万像素高，挂上去连看图都打不开。
pub const MAX_STITCH_H: u32 = 15_000;

/// 块与块之间的白缝（像素）：一眼能看出这张图是几段拼的。
pub const STITCH_GAP: u32 = 6;

/// 从 `src` 上抠一块（`x/y/w/h` 都是像素，越界自动收进图内）。
pub fn piece(src: &RgbaImage, x: f32, y: f32, w: f32, h: f32) -> RgbaImage {
    let (sw, sh) = src.dimensions();
    let x = x.max(0.0).round() as u32;
    let y = y.max(0.0).round() as u32;
    let w = (w.round() as u32).min(sw.saturating_sub(x)).max(1);
    let h = (h.round() as u32).min(sh.saturating_sub(y)).max(1);
    ::image::imageops::crop_imm(src, x, y, w, h).to_image()
}

/// 把几块**上下拼成一张图**。
///
/// - 宽度统一取最宽的那块，窄的**居中等比缩放**（不拉伸，字不会变形）；
/// - 块之间留一道白缝，一眼能看出是几段拼的；
/// - 总高超过 [`MAX_STITCH_H`] 时整体缩小（宁可小一点，也不能挂不上去）。
pub fn stitch(pieces: Vec<RgbaImage>) -> RgbaImage {
    if pieces.is_empty() {
        return RgbaImage::new(1, 1);
    }
    let widest = pieces.iter().map(|p| p.width()).max().unwrap_or(1).max(1);
    let gaps = STITCH_GAP * (pieces.len() as u32 - 1);
    let raw_h: u32 = pieces.iter().map(|p| p.height()).sum::<u32>() + gaps;

    // 缩放系数：只缩不放
    let scale = if raw_h > MAX_STITCH_H {
        MAX_STITCH_H as f32 / raw_h as f32
    } else {
        1.0
    };
    let out_w = ((widest as f32 * scale).round() as u32).max(1);
    let out_h = ((raw_h as f32 * scale).round() as u32).max(1);
    let mut out = RgbaImage::from_pixel(out_w, out_h, ::image::Rgba([255, 255, 255, 255]));

    let mut y = 0u32;
    for piece in pieces {
        let pw = ((piece.width() as f32 * scale).round() as u32).clamp(1, out_w);
        let ph = ((piece.height() as f32 * scale).round() as u32).max(1);
        let (pw, ph) = (pw, ph.min(out_h.saturating_sub(y)).max(1));
        let scaled = if pw == piece.width() && ph == piece.height() {
            piece
        } else {
            ::image::imageops::resize(&piece, pw, ph, ::image::imageops::FilterType::CatmullRom)
        };
        let x = (out_w.saturating_sub(pw)) / 2;
        ::image::imageops::overlay(&mut out, &scaled, x as i64, y as i64);
        y += ph + ((STITCH_GAP as f32 * scale).round() as u32);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(w: u32, h: u32, color: [u8; 4]) -> RgbaImage {
        RgbaImage::from_pixel(w, h, ::image::Rgba(color))
    }

    #[test]
    fn piece_clamps_into_the_source() {
        let src = block(10, 10, [0, 0, 0, 255]);
        // 起点越界、宽高越界都要收进来，不能 panic
        let cut = piece(&src, 8.0, 8.0, 100.0, 100.0);
        assert_eq!((cut.width(), cut.height()), (2, 2));
        let cut = piece(&src, -5.0, -5.0, 4.0, 4.0);
        assert_eq!((cut.width(), cut.height()), (4, 4));
    }

    #[test]
    fn stitch_keeps_the_order_of_the_pieces() {
        let top = block(4, 2, [255, 0, 0, 255]);
        let bottom = block(4, 3, [0, 0, 255, 255]);
        let out = stitch(vec![top, bottom]);
        assert_eq!(out.width(), 4);
        assert_eq!(out.height(), 2 + STITCH_GAP + 3);
        assert_eq!(out.get_pixel(0, 0)[0], 255, "上面那块是红的");
        assert_eq!(out.get_pixel(0, out.height() - 1)[2], 255, "下面那块是蓝的");
    }

    #[test]
    fn stitch_centers_narrow_pieces() {
        // 一块 4×2、一块 8×2：输出按最宽的 8 走，窄的居中留白
        let out = stitch(vec![
            block(4, 2, [0, 0, 0, 255]),
            block(8, 2, [0, 0, 0, 255]),
        ]);
        assert_eq!(out.width(), 8);
        assert_eq!(out.get_pixel(0, 0)[0], 255, "左上角是留白");
        assert_eq!(out.get_pixel(2, 0)[0], 0, "中间那几列是黑块");
    }

    #[test]
    fn stitch_shrinks_when_too_tall() {
        let tall = block(100, 10_000, [0, 0, 0, 255]);
        let out = stitch(vec![tall.clone(), tall]);
        assert!(out.height() <= MAX_STITCH_H, "{}", out.height());
        // 高的太多了就**整体等比**缩：宽度跟着变窄。只压高度会把字拉扁，
        // 扫描件上的尺寸标注一变形就认不出来了。
        assert!(out.width() < 100, "宽度跟着等比缩小：{}", out.width());
        assert!(out.width() > 60, "别缩得过头：{}", out.width());
    }
}
