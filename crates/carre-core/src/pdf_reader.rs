//! PDF 读图（只读工作台）：从 PDF 批注里取出 AutoCAD SHX 文字及其位置，
//! 自动裁掉页面空白，并按指定区域渲染成位图。
//!
//! ## 为什么读批注而不是解析矢量路径
//!
//! AutoCAD 导出 PDF 时，SHX 字体绘制的文字是矢量笔画，PDF 里没有普通文本对象；
//! 但 HATCH / TEXT 会被写成 `/Annots` 里的 `/Square` 或 `/FreeText` 批注，
//! `/Subj`、`/T`、`/NM`、`/DA` 里带 `SHX` 或 `AUTOCAD`，`/Contents` 就是文字，
//! `/Rect` 就是外框。直接读批注既准确又不用去认笔画。
//!
//! ## 坐标系
//!
//! 对外所有坐标都是「页面显示坐标」：左上原点、单位 pt、已应用页面旋转
//! （即 `page.initial_transform(true)` 之后的空间）。前端只需要减去裁边
//! 视口原点再乘缩放，框和底图必然对齐。
//!
//! 这个模块是只读的：不改原 PDF，不写数据目录。

use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::object::{Array, Dict, Object, String as PdfString};
use hayro::hayro_syntax::page::Page;
use hayro::hayro_syntax::Pdf;
use hayro::kurbo::Affine;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::peniko::ImageAlphaType;
use hayro::vello_cpu::{Pixmap, RenderContext, Resources, RasterizerSettings, TargetInit};
use hayro::{render_into, RenderCache, RenderSettings};
use image::RgbaImage;

use crate::pdf::PdfDoc;

/// 裁边留白：4 mm（与 `trim_pdf.py` 默认一致）。
pub const DEFAULT_MARGIN_MM: f64 = 4.0;
/// 裁边时低分辨率渲染的长边（只用来找墨迹范围，不给人看）。
const TRIM_SCAN_SIDE: f32 = 600.0;
/// 读图渲染长边上限（像素）。
const READER_MAX_SIDE: f64 = 4200.0;

/// 页面显示坐标下的矩形（左上原点，单位 pt）。
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct ReaderRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl ReaderRect {
    pub fn from_box(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self {
            x: x0.min(x1),
            y: y0.min(y1),
            w: (x1 - x0).abs(),
            h: (y1 - y0).abs(),
        }
    }
    pub fn x1(&self) -> f64 {
        self.x + self.w
    }
    pub fn y1(&self) -> f64 {
        self.y + self.h
    }
    pub fn union(&self, other: &Self) -> Self {
        let x0 = self.x.min(other.x);
        let y0 = self.y.min(other.y);
        let x1 = self.x1().max(other.x1());
        let y1 = self.y1().max(other.y1());
        Self::from_box(x0, y0, x1, y1)
    }
    pub fn clamp_to(&self, width: f64, height: f64) -> Self {
        let x0 = self.x.clamp(0.0, width);
        let y0 = self.y.clamp(0.0, height);
        let x1 = self.x1().clamp(0.0, width);
        let y1 = self.y1().clamp(0.0, height);
        Self::from_box(x0, y0, x1, y1)
    }
}

/// 一条从 PDF 批注里读到的文字。
#[derive(Clone, Debug, serde::Serialize)]
pub struct ReaderText {
    /// 页面内序号（用于稳定定位同一文字）。
    pub id: usize,
    /// 批注里的原文（`/Contents`）。
    pub text: String,
    /// 在页面显示坐标中的外框。
    pub rect: ReaderRect,
    /// 批注自己的旋转角（度）。
    pub rotation: i32,
    /// 批注子类型（`Square` / `FreeText`）。
    pub subtype: String,
}

/// 批注子类型统计（异常提示用：告诉用户这一页到底是什么批注）。
#[derive(Clone, Debug, serde::Serialize)]
pub struct ReaderAnnotSubtype {
    pub subtype: String,
    pub count: usize,
}

/// 一页的读图数据。
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPage {
    pub index: usize,
    /// 页面显示尺寸（pt）。
    pub width: f64,
    pub height: f64,
    /// 页面旋转角（度）。
    pub rotation: i32,
    /// 自动裁边后的视口（页面显示坐标）。
    pub view: ReaderRect,
    /// 墨迹 / 批注组合出的内容范围（未加留白、未夹取）。
    pub content: ReaderRect,
    /// 是否真的裁掉了空白（视口小于整页）。
    pub trimmed: bool,
    /// 这一页读到的 SHX 批注文字。
    pub texts: Vec<ReaderText>,
    /// 这一页 `/Annots` 里的批注总数（含不认识的类型）。
    pub annotation_total: usize,
    /// 按 `/Subtype` 统计的批注数量。
    pub annotation_subtypes: Vec<ReaderAnnotSubtype>,
}

/// 打开一份读图 PDF，只返回页数（重活留给下一步按页读）。
pub fn reader_open(path: &str) -> Result<usize, String> {
    Ok(PdfDoc::open(path)?.pages())
}

/// 读第 `index` 页（0 起）：批注 + 自动裁边视口。
pub fn reader_page(path: &str, index: usize, margin_mm: Option<f64>) -> Result<ReaderPage, String> {
    let doc = PdfDoc::open(path)?;
    let bytes = std::fs::read(path).map_err(|err| format!("读不了 PDF：{err}"))?;
    let pdf = Pdf::new(Arc::new(bytes)).map_err(|err| describe_error(&err))?;
    let pages = pdf.pages();
    let Some(page) = pages.get(index) else {
        return Err(format!(
            "第 {} 页不存在（这份 PDF 共 {} 页）",
            index + 1,
            doc.pages()
        ));
    };
    let (width, height) = page.render_dimensions();
    let (width, height) = (f64::from(width), f64::from(height));
    if width <= 0.0 || height <= 0.0 {
        return Err(format!("第 {} 页尺寸不对", index + 1));
    }
    let page_rect = ReaderRect::from_box(0.0, 0.0, width, height);
    let rotation = rotation_degrees(&page);

    let cov = page_covariant(&page);
    let (mut texts, annot) = read_shx_texts(&page, cov);
    texts.sort_by(|a, b| {
        a.rect
            .y
            .partial_cmp(&b.rect.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                a.rect
                    .x
                    .partial_cmp(&b.rect.x)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    for (i, item) in texts.iter_mut().enumerate() {
        item.id = i;
    }

    // 用低分辨率渲染找墨迹范围；渲染不包含批注，所以再并上批注框。
    let mut content: Option<ReaderRect> = None;
    if let Ok(rendered) = doc.render(index, (TRIM_SCAN_SIDE / width.max(height) as f32).max(0.05)) {
        if let Some(ink) = ink_bounds(&rendered.image, f64::from(rendered.scale)) {
            content = Some(ink.clamp_to(width, height));
        }
    }
    for item in &texts {
        let r = item.rect.clamp_to(width, height);
        if r.w > 0.5 && r.h > 0.5 {
            content = Some(match content {
                Some(cur) => cur.union(&r),
                None => r,
            });
        }
    }
    let content = content.filter(|r| r.w > 1.0 && r.h > 1.0).unwrap_or(page_rect);
    let margin = margin_mm
        .filter(|m| m.is_finite() && *m >= 0.0 && *m <= 50.0)
        .unwrap_or(DEFAULT_MARGIN_MM);
    let pad = margin * 72.0 / 25.4;
    let view = ReaderRect::from_box(
        content.x - pad,
        content.y - pad,
        content.x1() + pad,
        content.y1() + pad,
    )
    .clamp_to(width, height);
    let trimmed = view.w + 1.0 < width || view.h + 1.0 < height;

    Ok(ReaderPage {
        index,
        width,
        height,
        rotation,
        view,
        content,
        trimmed,
        texts,
        annotation_total: annot.total,
        annotation_subtypes: annot.subtypes,
    })
}

/// 把页面的一个区域（页面显示坐标，pt）渲染成 PNG 字节。
///
/// `target_width` 是希望输出的像素宽，长边会被限制在 [`READER_MAX_SIDE`] 内。
pub fn reader_render(
    path: &str,
    index: usize,
    view: ReaderRect,
    target_width: u32,
) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("读不了 PDF：{err}"))?;
    let pdf = Pdf::new(Arc::new(bytes)).map_err(|err| describe_error(&err))?;
    let pages = pdf.pages();
    let Some(page) = pages.get(index) else {
        return Err(format!("第 {} 页不存在", index + 1));
    };
    let (page_w, page_h) = page.render_dimensions();
    let (page_w, page_h) = (f64::from(page_w), f64::from(page_h));
    let view = view.clamp_to(page_w, page_h);
    if view.w < 0.5 || view.h < 0.5 {
        return Err("渲染区域太小".to_string());
    }
    let want_w = f64::from(target_width.clamp(64, 4200));
    let mut scale = want_w / view.w;
    let longest = view.w.max(view.h) * scale;
    if longest > READER_MAX_SIDE {
        scale *= READER_MAX_SIDE / longest;
    }
    let out_w = ((view.w * scale).round() as u32).clamp(1, u16::MAX as u32);
    let out_h = ((view.h * scale).round() as u32).clamp(1, u16::MAX as u32);
    if out_w == 0 || out_h == 0 {
        return Err("渲染区域算出来是空的".to_string());
    }

    let coeffs = page.initial_transform(true).as_coeffs();
    let base = Affine::new(coeffs);
    let transform =
        Affine::scale_non_uniform(scale, scale) * Affine::translate((-view.x, -view.y)) * base;
    let mut ctx = RenderContext::new(out_w as u16, out_h as u16);
    render_into(
        &page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &mut ctx,
        transform,
    );
    ctx.flush();
    let mut pixmap = Pixmap::new(out_w as u16, out_h as u16);
    ctx.render_with(
        &mut pixmap,
        &mut Resources::default(),
        RasterizerSettings {
            target_init: TargetInit::Clear(WHITE),
            ..Default::default()
        },
    );
    let rgba = pixmap.take_rgba8(ImageAlphaType::Alpha);
    let img = RgbaImage::from_raw(out_w, out_h, rgba)
        .ok_or_else(|| "渲染结果像素数与宽高对不上".to_string())?;
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|err| format!("PDF 页面转 PNG 失败：{err}"))?;
    Ok(out.into_inner())
}

// ----------------------------------------------------------------------
// 批注读取
// ----------------------------------------------------------------------

struct AnnotScan {
    total: usize,
    subtypes: Vec<ReaderAnnotSubtype>,
}

impl AnnotScan {
    fn record(&mut self, subtype: &str) {
        self.total += 1;
        let name = if subtype.is_empty() { "未知" } else { subtype };
        if let Some(entry) = self.subtypes.iter_mut().find(|it| it.subtype == name) {
            entry.count += 1;
        } else {
            self.subtypes.push(ReaderAnnotSubtype {
                subtype: name.to_string(),
                count: 1,
            });
        }
    }
}

fn read_shx_texts(page: &Page<'_>, cov: [f64; 6]) -> (Vec<ReaderText>, AnnotScan) {
    let mut scan = AnnotScan {
        total: 0,
        subtypes: Vec::new(),
    };
    let raw: &Dict<'_> = page.raw();
    let Some(annots) = raw.get::<Array<'_>>(b"Annots") else {
        return (Vec::new(), scan);
    };
    let mut out: Vec<ReaderText> = Vec::new();
    for obj in annots.iter::<Object<'_>>() {
        let Some(dict) = obj.into_dict() else {
            scan.record("");
            continue;
        };
        let subtype = dict
            .get::<hayro::hayro_syntax::object::Name<'_>>(b"Subtype")
            .map(|n| n.as_str().to_string())
            .unwrap_or_default();
        scan.record(&subtype);
        if subtype != "Square" && subtype != "FreeText" {
            continue;
        }
        let meta = ["T", "Subj", "NM", "DA"]
            .iter()
            .filter_map(|key| dict.get::<PdfString<'_>>(key).map(|s| bytes_text(s.as_bytes())))
            .collect::<Vec<_>>()
            .join(" ");
        let upper = meta.to_uppercase();
        if !upper.contains("SHX") && !upper.contains("AUTOCAD") {
            continue;
        }
        let Some(contents) = dict.get::<PdfString<'_>>(b"Contents") else {
            continue;
        };
        let text = decode_pdf_string(contents.as_bytes()).trim().to_string();
        if text.is_empty() {
            continue;
        }
        let Some(rect) = dict.get::<hayro::hayro_syntax::object::Rect>(b"Rect") else {
            continue;
        };
        let rect = map_rect(cov, rect);
        if rect.w <= 0.2 || rect.h <= 0.2 {
            continue;
        }
        let rotation = dict.get::<i32>(b"Rotation").unwrap_or(0);
        // 同一条批注偶尔会被不同工具重复写，文字和框都一样就并掉。
        if out
            .iter()
            .any(|it| it.text == text && same_box(&it.rect, &rect))
        {
            continue;
        }
        out.push(ReaderText {
            id: 0,
            text,
            rect,
            rotation,
            subtype,
        });
    }
    scan.subtypes.sort_by(|a, b| b.count.cmp(&a.count).then(a.subtype.cmp(&b.subtype)));
    (out, scan)
}

fn same_box(a: &ReaderRect, b: &ReaderRect) -> bool {
    (a.x - b.x).abs() < 0.5
        && (a.y - b.y).abs() < 0.5
        && (a.w - b.w).abs() < 0.5
        && (a.h - b.h).abs() < 0.5
}

fn page_covariant(page: &Page<'_>) -> [f64; 6] {
    page.initial_transform(true).as_coeffs()
}

fn map_rect(cov: [f64; 6], rect: hayro::hayro_syntax::object::Rect) -> ReaderRect {
    let corners = [
        (rect.x0, rect.y0),
        (rect.x1, rect.y0),
        (rect.x0, rect.y1),
        (rect.x1, rect.y1),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (x, y) in corners {
        let px = cov[0] * x + cov[2] * y + cov[4];
        let py = cov[1] * x + cov[3] * y + cov[5];
        min_x = min_x.min(px);
        min_y = min_y.min(py);
        max_x = max_x.max(px);
        max_y = max_y.max(py);
    }
    ReaderRect::from_box(min_x, min_y, max_x, max_y)
}

fn rotation_degrees(page: &Page<'_>) -> i32 {
    use hayro::hayro_syntax::page::Rotation;
    match page.rotation() {
        Rotation::None => 0,
        Rotation::Horizontal => 90,
        Rotation::Flipped => 180,
        Rotation::FlippedHorizontal => 270,
    }
}

/// 找渲染图里的非白墨迹范围，返回页面显示坐标（pt）。
fn ink_bounds(image: &RgbaImage, scale: f64) -> Option<ReaderRect> {
    if scale <= 0.0 {
        return None;
    }
    let (w, h) = image.dimensions();
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;
    for (x, y, px) in image.enumerate_pixels() {
        // 接近白的抗锯齿边不算内容；纯白背景 r=g=b=255。
        if px[0] < 246 || px[1] < 246 || px[2] < 246 {
            found = true;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    if !found {
        return None;
    }
    Some(ReaderRect::from_box(
        f64::from(min_x) / scale,
        f64::from(min_y) / scale,
        f64::from(max_x + 1) / scale,
        f64::from(max_y + 1) / scale,
    ))
}

// ----------------------------------------------------------------------
// PDF 字符串解码
// ----------------------------------------------------------------------

/// PDF 字符串可能是 UTF-16BE（带 FE FF）、UTF-8（带 EF BB BF）或 PDFDocEncoding。
pub fn decode_pdf_string(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|chunk| u16::from_be_bytes([chunk[0], chunk[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.len() >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    // PDFDocEncoding 的低半区与 Latin-1 基本一致；先这样兜底，避免乱码丢字。
    bytes_text(bytes)
}

fn bytes_text(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

fn describe_error(err: &hayro::hayro_syntax::LoadPdfError) -> String {
    match err {
        hayro::hayro_syntax::LoadPdfError::Decryption(_) => {
            "这份 PDF 加密了（要密码），先解密再打开".to_string()
        }
        _ => "不像是有效的 PDF（或者文件被截断了）".to_string(),
    }
}

#[cfg(test)]
#[path = "pdf_reader_tests.rs"]
mod tests;
