//! 图片预处理：**不缩宽度、按总像素切片**。
//!
//! 实测图源宽约 1200（缩了就认不出小字）、高 1300 起且可以很长，所以「一张图送不出去」
//! 是常态。规则与取舍见 `docs/ai-checks.md` §5.4，这里只实现：
//! 超宽的先缩到 `MAX_WIDTH`，再按总像素切成带重叠的几片，片数超上限就整图缩小。

use std::path::Path;

use image::DynamicImage;

/// 宽度超过这个就先等比缩下来（超宽图同样吃 token）。
const MAX_WIDTH: u32 = 1600;
/// 最多切几片；超过就整图缩小（牺牲小字，但至少还能送出去）。
const MAX_TILES: u32 = 6;
/// 每片至少这么高，否则切片没意义。
const MIN_TILE_H: u32 = 200;
/// JPEG 质量：再高只增体积，小字清晰度没有肉眼可见的改善。
const JPEG_QUALITY: u8 = 88;

// ===================================================================
// 图片：按总像素切片
// ===================================================================

/// 准备好要发送的图片（JPEG 字节），以及给人看的提示。
#[derive(Debug, Default)]
pub struct Prepared {
    pub images: Vec<Vec<u8>>,
    pub warnings: Vec<String>,
    /// 原图（旋转后）的尺寸，界面上显示「1200×1300 · 2 片」用。
    pub width: u32,
    pub height: u32,
}

/// 读盘 → 解码（**按文件头**，扩展名不可信）→ 旋转 → 切片 → JPEG。
pub fn prepare_path(
    path: &Path,
    rotation: u32,
    max_px: u32,
    overlap: u32,
) -> Result<Prepared, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读不到图片 {}：{e}", path.display()))?;
    let image = carre_core::imaging::decode(&bytes, Some(path))?;
    prepare(image, rotation, max_px, overlap)
}

/// 纯图片处理（不含 IO），测试直接喂 `DynamicImage`。
pub fn prepare(
    image: DynamicImage,
    rotation: u32,
    max_px: u32,
    overlap: u32,
) -> Result<Prepared, String> {
    let image = rotate(image, rotation);
    let mut warnings = Vec::new();
    let mut image = shrink_wide(image, &mut warnings);
    let (mut tile_h, mut step, mut count) = tile_plan(image.width(), image.height(), max_px, overlap);
    if count > MAX_TILES {
        image = shrink_to_fit(image, max_px, overlap, &mut warnings);
        (tile_h, step, count) = tile_plan(image.width(), image.height(), max_px, overlap);
        // 尺寸取了整，极小概率还多一片；多这一片也得送，不能悄悄丢内容
        if count > MAX_TILES {
            return Err(format!(
                "图太大（{}×{}），切成 {count} 片仍超过上限，请先手工裁成两张挂图",
                image.width(),
                image.height()
            ));
        }
    }
    if count > 1 {
        warnings.push(format!(
            "这张表被切成 {count} 片（相邻重叠 {overlap}px），跨切口的行由模型合并"
        ));
    }
    let mut images = Vec::with_capacity(count as usize);
    for index in 0..count {
        let top = index * step;
        if top >= image.height() {
            break;
        }
        let height = tile_h.min(image.height() - top);
        let tile = image.crop_imm(0, top, image.width(), height);
        images.push(encode_jpeg(&tile)?);
    }
    Ok(Prepared {
        images,
        warnings,
        width: image.width(),
        height: image.height(),
    })
}

/// 切片计划：`(每片高, 步进, 片数)`。
///
/// 步进 = 片高 - 重叠，保证切口处的行至少在一张里是完整的。
pub fn tile_plan(width: u32, height: u32, max_px: u32, overlap: u32) -> (u32, u32, u32) {
    let width = width.max(1);
    let height = height.max(1);
    // 每片能有多高：总像素上限 ÷ 宽度
    let tile_h = (max_px.max(MIN_TILE_H * 64) / width).clamp(MIN_TILE_H, height);
    if tile_h >= height {
        return (height, height, 1);
    }
    let overlap = overlap.min(tile_h / 2);
    let step = (tile_h - overlap).max(1);
    let count = 1 + (height - tile_h).div_ceil(step);
    (tile_h, step, count)
}

fn rotate(image: DynamicImage, rotation: u32) -> DynamicImage {
    match rotation % 360 {
        90 => image.rotate90(),
        180 => image.rotate180(),
        270 => image.rotate270(),
        _ => image,
    }
}

fn shrink_wide(image: DynamicImage, warnings: &mut Vec<String>) -> DynamicImage {
    if image.width() <= MAX_WIDTH {
        return image;
    }
    let ratio = MAX_WIDTH as f64 / image.width() as f64;
    let height = ((image.height() as f64 * ratio).round() as u32).max(1);
    warnings.push(format!(
        "图宽 {}px 超过 {MAX_WIDTH}px，已等比缩小再送",
        image.width()
    ));
    // 用 resize_exact：高度是按比例算出来的，两边都取整才保证宽度**正好**是上限
    // （`resize` 是「装进这个框」，会为了保比例退成 1599）
    image.resize_exact(MAX_WIDTH, height, image::imageops::FilterType::Lanczos3)
}

/// 整图等比缩小，直到「按当前 max_px 切不超过 `MAX_TILES` 片」。
///
/// 为什么不一次算完：片数还跟 `overlap`、取整有关，公式解出来常差半片。
/// 直接按「片数比例」缩、再看一遍，几轮就收敛（片数≈高度，按比例缩是线性收敛）。
fn shrink_to_fit(
    mut image: DynamicImage,
    max_px: u32,
    overlap: u32,
    warnings: &mut Vec<String>,
) -> DynamicImage {
    let original = (image.width(), image.height());
    let mut count = tile_plan(image.width(), image.height(), max_px, overlap).2;
    let mut rounds = 0;
    while count > MAX_TILES && rounds < 6 {
        // 留 3% 余量：刚好缩到边界时，取整经常又多出一片
        let factor = ((MAX_TILES as f64) / (count as f64) * 0.97).clamp(0.2, 0.99);
        let width = ((image.width() as f64 * factor).round() as u32).max(1);
        let height = ((image.height() as f64 * factor).round() as u32).max(1);
        image = image.resize(width, height, image::imageops::FilterType::Lanczos3);
        count = tile_plan(image.width(), image.height(), max_px, overlap).2;
        rounds += 1;
    }
    warnings.push(format!(
        "图太长（{}×{}），已整图缩小到 {}×{} 再切，小字可能失真 —— 建议手工拆成两张挂图",
        original.0,
        original.1,
        image.width(),
        image.height()
    ));
    image
}

fn encode_jpeg(image: &DynamicImage) -> Result<Vec<u8>, String> {
    let mut buffer = Vec::new();
    let rgb = image.to_rgb8();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buffer, JPEG_QUALITY);
    encoder
        .encode_image(&rgb)
        .map_err(|e| format!("图片转 JPEG 失败：{e}"))?;
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(width: u32, height: u32) -> DynamicImage {
        let mut image = image::RgbImage::new(width, height);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = image::Rgb([(x % 256) as u8, (y % 256) as u8, 128]);
        }
        DynamicImage::ImageRgb8(image)
    }

    #[test]
    fn tile_plan_keeps_common_pages_whole() {
        // 常见 1200×1300：160 万像素内，单张
        let (height, _, count) = tile_plan(1200, 1300, 1_600_000, 120);
        assert_eq!(count, 1);
        assert_eq!(height, 1300);
        // 1200×3000 的长图：切成 2~3 片，且步进小于片高（有重叠）
        let (height, step, count) = tile_plan(1200, 3000, 1_600_000, 120);
        assert!((2..=3).contains(&count), "count = {count}");
        assert!(step < height, "step = {step}, height = {height}");
        // 极窄极长的图不会算成 0 片
        let (_, _, count) = tile_plan(200, 9000, 1_600_000, 120);
        assert!(count >= 1);
    }

    #[test]
    fn prepare_splits_long_pages_into_overlapping_jpegs() {
        let prepared = prepare(gradient(1200, 2600), 0, 1_600_000, 120).unwrap();
        assert_eq!(prepared.width, 1200);
        assert_eq!(prepared.height, 2600);
        assert!(prepared.images.len() >= 2, "{}", prepared.images.len());
        for jpeg in &prepared.images {
            // JPEG 文件头 FF D8 FF，且能被解回来
            assert_eq!(&jpeg[..3], &[0xFF, 0xD8, 0xFF]);
            let decoded = image::load_from_memory(jpeg).unwrap();
            assert_eq!(decoded.width(), 1200);
        }
        assert!(prepared.warnings.iter().any(|w| w.contains("切成")));
    }

    #[test]
    fn prepare_rotates_before_slicing() {
        let prepared = prepare(gradient(900, 1200), 90, 1_600_000, 120).unwrap();
        assert_eq!((prepared.width, prepared.height), (1200, 900));
        assert_eq!(prepared.images.len(), 1);
    }

    #[test]
    fn too_many_tiles_shrinks_instead_of_failing() {
        // 1:40 的极端长图（600×24000 要切 9 片）：缩完仍然要能送出去，且带「已缩小」的提示
        let prepared = prepare(gradient(600, 24000), 0, 1_600_000, 120).unwrap();
        assert!(prepared.images.len() <= MAX_TILES as usize, "{}", prepared.images.len());
        assert!(prepared.height < 24000, "{}", prepared.height);
        assert!(prepared.warnings.iter().any(|w| w.contains("缩小")));
    }

    #[test]
    fn a_five_tile_page_is_not_shrunk() {
        // 600×12000 刚好 5 片：还在上限内，不该动尺寸（缩了白丢清晰度）
        let prepared = prepare(gradient(600, 12000), 0, 1_600_000, 120).unwrap();
        assert_eq!(prepared.height, 12000);
        assert!(!prepared.warnings.iter().any(|w| w.contains("缩小")));
    }

    #[test]
    fn wide_pages_are_scaled_to_the_width_limit() {
        let prepared = prepare(gradient(2400, 800), 0, 1_600_000, 120).unwrap();
        assert_eq!(prepared.width, MAX_WIDTH);
        assert!(prepared.warnings.iter().any(|w| w.contains("超过")));
    }
}
