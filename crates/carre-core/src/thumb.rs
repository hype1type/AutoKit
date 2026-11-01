//! 缩略图：历史记录与回收站里要一眼看出「这是哪张图」。
//!
//! 原图动辄 2.7MB（4000×3000 的扫描件），列表里现解码一张要一百多毫秒 ——
//! 100 条记录就是十几秒。所以在**产生备份 / 移入回收站的那一刻**顺手存一张
//! 最长边 96px 的小图；之后列表直接读小图，几毫秒就出来了。
//!
//! 小图跟着主文件走（`<名字>.thumb.png`），删主文件时一起删。
//! 缩略图只是锦上添花：生成失败不影响任何主流程，界面显示占位图标即可。

use std::path::{Path, PathBuf};

use image::{imageops, RgbaImage};

/// 缩略图最长边（像素）。
pub const THUMB_MAX: u32 = 96;

/// 缩略图路径：`<原文件>.thumb.png`（和原文件同目录，跟着一起删）。
pub fn thumb_path_for(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "image".to_string());
    name.push_str(".thumb.png");
    path.with_file_name(name)
}

/// 给磁盘上的一张图生成缩略图（已有就跳过）。返回缩略图路径；失败返回 `None`。
pub fn ensure_thumb(source: &Path) -> Option<PathBuf> {
    let target = thumb_path_for(source);
    if target.is_file() {
        return Some(target);
    }
    let bytes = std::fs::read(source).ok()?;
    make_thumb(&bytes, &target).then_some(target)
}

/// 从**已经在内存里**的图片字节生成缩略图。
///
/// 备份图片时本来就要把文件读进来算内容哈希（去重用），这里直接复用那份字节，
/// 不再多读一次盘。
pub fn make_thumb(bytes: &[u8], target: &Path) -> bool {
    let Ok(dynamic) = image::load_from_memory(bytes) else {
        return false;
    };
    let small = fit_within(&dynamic.to_rgba8(), THUMB_MAX);
    if let Some(dir) = target.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    small.save(target).is_ok()
}

/// 等比缩到最长边不超过 `max`（小图原样返回，不放大）。
fn fit_within(src: &RgbaImage, max: u32) -> RgbaImage {
    let (w, h) = src.dimensions();
    if w <= max && h <= max {
        return src.clone();
    }
    let scale = max as f32 / w.max(h) as f32;
    let nw = ((w as f32 * scale) as u32).max(1);
    let nh = ((h as f32 * scale) as u32).max(1);
    imageops::resize(src, nw, nh, imageops::FilterType::Triangle)
}

/// 读缩略图文件。
pub fn load_thumb(path: &Path) -> Option<RgbaImage> {
    // 按内容读：历史和回收站里的图也可能是「扩展名骗人」的那种
    crate::imaging::load(path)
        .ok()
        .map(|dynamic| dynamic.to_rgba8())
}

/// 删掉主文件对应的缩略图（删备份 / 还原回收站时一起调）。
pub fn remove_thumb(source: &Path) {
    let _ = std::fs::remove_file(thumb_path_for(source));
}
