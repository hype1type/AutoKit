//! 标准手册 PDF 取图：把某一页渲染成位图，交给界面裁剪。
//!
//! ## 为什么是 hayro（纯 Rust）
//!
//! 挂图 / 技术条件 / 规格这三张图，来源就是纸质手册扫描成的 PDF。以前只能
//! 「先用别的工具把页导出成 PNG，再进目录挂图」，中间那一步全靠人。
//! 这里直接在程序里渲染，不依赖 MuPDF / Poppler / Ghostscript 这类外部
//! 组件 —— 只有一个 exe，拷到别的机器上也不用装东西。
//!
//! ## 谁在渲染
//!
//! `PdfDoc` 只持有**整份文件的字节**，每次 `render` 都现开一个 `Pdf`。
//! 这样做有两个好处：
//! - `PdfDoc` 是 `Send` 的（里面只有 `Arc<Vec<u8>>`），可以在后台线程里渲染，
//!   主线程一帧都不卡；
//! - hayro 的 `Pdf` / `RenderCache` 内部有 `Rc`，本来就不该跨线程传递，
//!   现开现用最省心。
//!
//! ## 页与「页次」
//!
//! 手册上印的页码（`standard_parts.json` 里的「页次」）跟 PDF 的页序号
//! 一般**不相等**：前面有封面、目录、前言。所以映射写成
//! `pdf 下标 = 页次 - 1 + 偏移`，偏移按文件记在 `pdf_prefs.json` 里，
//! 用户在界面上校准一次，以后自动对。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::peniko::ImageAlphaType;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
use image::RgbaImage;
use serde_json::{json, Value};

use crate::paths;

/// 长边封顶（像素）。
///
/// 一张 A4 按 2.6 倍是 1538×2175，够看清小字也够裁；但手册里偶尔夹着
/// A0 折叠图，按同样倍率会渲出 2 亿像素 —— 直接 OOM。这里按长边封顶，
/// 真正用的倍率会跟着降下来，返回给调用方。
const MAX_SIDE: f32 = 4200.0;

/// 一份打开的 PDF。
#[derive(Clone)]
pub struct PdfDoc {
    path: PathBuf,
    bytes: Arc<Vec<u8>>,
    pages: usize,
}

/// 渲染结果：位图 + **实际用上的**倍率（可能被 [`MAX_SIDE`] 压过）。
pub struct Rendered {
    pub image: RgbaImage,
    pub scale: f32,
}

impl PdfDoc {
    /// 读进整份文件并确认页数。IO + 解析都在**调用线程**做，界面里请放到后台。
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, String> {
        let path = path.into();
        let bytes = std::fs::read(&path).map_err(|err| format!("读不了 PDF：{err}"))?;
        if bytes.is_empty() {
            return Err("这个文件是空的".to_string());
        }
        let bytes = Arc::new(bytes);
        let pages = {
            let pdf = Pdf::new(Arc::clone(&bytes)).map_err(|err| describe_open_error(&err))?;
            pdf.pages().len()
        };
        if pages == 0 {
            return Err("这个 PDF 里没有页（可能是加密文档，或者只是空壳）".to_string());
        }
        Ok(Self { path, bytes, pages })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn pages(&self) -> usize {
        self.pages
    }

    /// 渲染第 `index` 页（从 0 起）。
    pub fn render(&self, index: usize, scale: f32) -> Result<Rendered, String> {
        if index >= self.pages {
            return Err(format!("这份 PDF 只有 {} 页", self.pages));
        }
        let pdf = Pdf::new(Arc::clone(&self.bytes)).map_err(|err| describe_open_error(&err))?;
        let Some(page) = pdf.pages().get(index) else {
            return Err(format!("第 {} 页读不出来", index + 1));
        };
        let (width, height) = page.render_dimensions();
        let scale = fit_scale(width, height, scale);
        let pixmap = render(
            page,
            &RenderCache::new(),
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        let (w, h) = (u32::from(pixmap.width()), u32::from(pixmap.height()));
        if w == 0 || h == 0 {
            return Err(format!("第 {} 页渲染出来是空的", index + 1));
        }
        let data = pixmap.take_rgba8(ImageAlphaType::Alpha);
        let image = RgbaImage::from_raw(w, h, data)
            .ok_or_else(|| "渲染结果的像素数与宽高对不上".to_string())?;
        Ok(Rendered { image, scale })
    }
}

/// 按长边封顶算真正能用的倍率（页面尺寸单位是 pt，1 倍 ≈ 72 DPI）。
fn fit_scale(width: f32, height: f32, want: f32) -> f32 {
    let longest = width.max(height);
    if !(longest.is_finite()) || longest <= 0.0 {
        return want.clamp(0.1, 8.0);
    }
    let cap = MAX_SIDE / longest;
    want.max(0.1).min(cap.max(0.1))
}

fn describe_open_error(err: &hayro::hayro_syntax::LoadPdfError) -> String {
    match err {
        hayro::hayro_syntax::LoadPdfError::Decryption(_) => {
            "这份 PDF 加密了（要密码），先解密再打开".to_string()
        }
        _ => "不像是有效的 PDF（或者文件被截断了）".to_string(),
    }
}

// ----------------------------------------------------------------------
// 页码偏移：按文件记住「手册页次 → PDF 页序号」的差
// ----------------------------------------------------------------------

/// 手册 PDF 的偏好：最近用的那份 + 每份文件的页码偏移。
///
/// 单独存在 `carre/config/pdf_prefs.json`，不塞进 `config.json`：
/// 这里的键是**文件路径**，会随机器/移动硬盘变；跟界面配置混在一起，
/// 换台机器打开时容易把别人家的路径当成自己的。
#[derive(Debug, Clone, Default)]
pub struct PdfPrefs {
    pub last: String,
    pub offsets: BTreeMap<String, i64>,
}

impl PdfPrefs {
    pub fn load() -> Self {
        Self::load_from(&paths::pdf_prefs_file())
    }

    /// [`load`] 的本体：路径作参数，测试才能指到临时文件（全局 `base_dir`
    /// 带 `OnceLock` 缓存，单元测试多线程跑时会互相污染真实目录）。
    fn load_from(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            return Self::default();
        };
        let last = value
            .get("最近文件")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let mut offsets = BTreeMap::new();
        if let Some(Value::Object(map)) = value.get("页偏移") {
            for (key, item) in map {
                if let Some(offset) = item.as_i64() {
                    offsets.insert(key.clone(), offset);
                }
            }
        }
        Self { last, offsets }
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&paths::pdf_prefs_file())
    }

    /// [`save`] 的本体（见 [`load_from`] 的说明）。
    fn save_to(&self, path: &Path) -> Result<(), String> {
        let mut map = serde_json::Map::new();
        for (key, offset) in &self.offsets {
            map.insert(key.clone(), json!(offset));
        }
        let value = json!({
            "_meta": {"名称": "汽车工具箱（AutoKit）PDF 取图偏好", "说明": "最近打开的手册与每份文件的页码偏移"},
            "最近文件": self.last,
            "页偏移": Value::Object(map),
        });
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = serde_json::to_string_pretty(&value).map_err(|err| err.to_string())?;
        std::fs::write(path, text).map_err(|err| format!("写不进 {}：{err}", path.display()))
    }

    /// 最近打开的那份（文件还在才认；删了/挪了就当没有）。
    pub fn last_existing(&self) -> Option<PathBuf> {
        let path = PathBuf::from(self.last.trim());
        if path.is_file() {
            Some(path)
        } else {
            None
        }
    }

    pub fn offset_for(&self, path: &Path) -> i64 {
        self.offsets.get(&key_of(path)).copied().unwrap_or(0)
    }

    pub fn set_offset(&mut self, path: &Path, offset: i64) {
        self.offsets.insert(key_of(path), offset);
    }

    pub fn remember(&mut self, path: &Path) {
        self.last = path.to_string_lossy().to_string();
    }
}

/// 路径当键：统一斜杠、忽略大小写（Windows 路径本来就不区分）。
fn key_of(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}

/// 手册页次 → PDF 页下标（0 起）。`page_no <= 0` 时返回 None（这编号没有页次）。
pub fn index_of_page(page_no: i64, offset: i64, pages: usize) -> Option<usize> {
    if page_no <= 0 {
        return None;
    }
    let index = page_no - 1 + offset;
    if index < 0 || (pages > 0 && index as usize >= pages) {
        return None;
    }
    Some(index as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一页 200×100 pt 的 PDF，页面左下角有一个 50×50 的黑方块。
    ///
    /// 手工拼一份带正确 xref 的最小 PDF：测试不该依赖仓库里的大文件，
    /// 也不该要求机器上装着别的东西。
    fn sample_pdf() -> Vec<u8> {
        let content = b"0 0 0 rg 0 0 50 50 re f\n";
        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(b"%PDF-1.4\n");
        let mut offsets: Vec<usize> = Vec::new();
        let objects: [Vec<u8>; 4] = [
            b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
            b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>\nendobj\n"
                .to_vec(),
            {
                let mut obj = format!("4 0 obj\n<< /Length {} >>\nstream\n", content.len())
                    .into_bytes();
                obj.extend_from_slice(content);
                obj.extend_from_slice(b"endstream\nendobj\n");
                obj
            },
        ];
        for obj in &objects {
            offsets.push(out.len());
            out.extend_from_slice(obj);
        }
        let xref_at = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for offset in &offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }

    #[test]
    fn renders_a_page_into_pixels() {
        let dir = std::env::temp_dir().join(format!("carre-pdf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sample.pdf");
        std::fs::write(&path, sample_pdf()).unwrap();

        let doc = PdfDoc::open(&path).expect("这份 PDF 应该能打开");
        assert_eq!(doc.pages(), 1);
        let out = doc.render(0, 2.0).expect("渲染第一页");
        // 200×100 pt 按 2 倍 → 400×200 像素
        assert_eq!(out.image.width(), 400);
        assert_eq!(out.image.height(), 200);
        // 左下角那块是黑的（PDF 原点在左下，位图原点在左上）
        let dark = out.image.get_pixel(20, 180);
        assert!(dark[0] < 60, "应该有一块黑：{dark:?}");
        // 右上角是白的
        let white = out.image.get_pixel(380, 20);
        assert!(white[0] > 200, "其余部分是白的：{white:?}");

        // 越界页要说人话，不能 panic
        let err = doc.render(9, 1.0).err().expect("第 10 页不存在");
        assert!(err.contains("只有 1 页"), "{err}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn huge_pages_are_capped() {
        // A0（841×1189pt）按 8 倍本该 9500 px，封顶后长边不超过 MAX_SIDE
        let scale = fit_scale(841.0, 1189.0, 8.0);
        assert!((1189.0 * scale - MAX_SIDE).abs() < 1.0, "{scale}");
        // 小图不受影响
        assert_eq!(fit_scale(200.0, 100.0, 2.0), 2.0);
    }

    #[test]
    fn page_index_follows_the_offset() {
        // 没有偏移：页次 24 → 下标 23
        assert_eq!(index_of_page(24, 0, 100), Some(23));
        // 手册前面有 2 页封面 + 目录：页次 24 实际在第 26 张
        assert_eq!(index_of_page(24, 2, 100), Some(25));
        // 页码超出文件范围、或者这编号本来就没有页次：不给页
        assert_eq!(index_of_page(24, 0, 20), None);
        assert_eq!(index_of_page(0, 0, 100), None);
        assert_eq!(index_of_page(1, -5, 100), None);
    }

    #[test]
    fn prefs_round_trip() {
        let dir = std::env::temp_dir().join(format!("carre-pdfpref-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pdf_prefs.json");

        let mut prefs = PdfPrefs::default();
        prefs.remember(Path::new("D:/手册/汽车标准件.pdf"));
        prefs.set_offset(Path::new("D:/手册/汽车标准件.pdf"), 3);
        prefs.save_to(&path).unwrap();

        let back = PdfPrefs::load_from(&path);
        assert_eq!(back.offset_for(Path::new("d:/手册/汽车标准件.pdf")), 3);
        assert_eq!(back.offset_for(Path::new("D:/别的.pdf")), 0);
        // 最近文件指向一个不存在的地方：不认
        assert!(back.last_existing().is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
