//! 按**内容**读图：扩展名只说「大概」，真正的格式看文件头。
//!
//! 为什么非要这么干：`image::open` 是**按扩展名**挑解码器的。用户的图库里
//! 一堆 `IMG2026…_thumbnail.png` 其实是 WebP（生成它们的那个 App 把扩展名
//! 写错了），于是同一个文件出现两种结论：
//!
//! - 缩略图能看 —— 走 `image::load_from_memory`，看的是文件头；
//! - 点开大图报 `Format error decoding Png: Invalid PNG signature` ——
//!   走 `image::open`，看的是扩展名。
//!
//! 所以：解码一律以文件头为准，扩展名只用来把错误说清楚、以及把文件
//! **存成它真正的格式**（不然换了看图软件、浏览器、导出给别人，又是一堆怪事）。

use std::io::Read;
use std::path::Path;

use image::{DynamicImage, ImageFormat};

/// 看文件头认格式（不看扩展名）。
pub fn sniff(bytes: &[u8]) -> Option<ImageFormat> {
    image::guess_format(bytes).ok()
}

/// 格式给人看的名字（只用于错误提示）。
pub fn format_label(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "PNG",
        ImageFormat::Jpeg => "JPEG",
        ImageFormat::Gif => "GIF",
        ImageFormat::WebP => "WebP",
        ImageFormat::Bmp => "BMP",
        ImageFormat::Tiff => "TIFF",
        ImageFormat::Ico => "ICO",
        ImageFormat::Pnm => "PNM",
        ImageFormat::Tga => "TGA",
        ImageFormat::Dds => "DDS",
        ImageFormat::Hdr => "HDR",
        ImageFormat::OpenExr => "EXR",
        ImageFormat::Farbfeld => "Farbfeld",
        ImageFormat::Avif => "AVIF",
        ImageFormat::Qoi => "QOI",
        _ => "未知格式",
    }
}

/// 这个文件的**真实**格式该用什么扩展名（`jpg` / `webp` / `png`…）。
///
/// 认不出返回 `None` —— 调用方自己决定兜底，别硬编一个假的。
pub fn extension_of(bytes: &[u8]) -> Option<&'static str> {
    sniff(bytes)?.extensions_str().first().copied()
}

/// 扩展名跟文件头对不对得上。认不出格式时按「对得上」处理（不折腾文件名）。
pub fn extension_matches(extension: &str, bytes: &[u8]) -> bool {
    match sniff(bytes) {
        Some(format) => {
            let ext = extension.trim_start_matches('.').to_ascii_lowercase();
            format.extensions_str().iter().any(|known| *known == ext)
        }
        None => true,
    }
}

/// 磁盘上一个文件的真实扩展名：读 64 字节文件头即可（不把整张图读进来）。
pub fn actual_extension(path: &Path) -> Option<&'static str> {
    let mut head = [0u8; 64];
    let mut file = std::fs::File::open(path).ok()?;
    let read = file.read(&mut head).ok()?;
    extension_of(&head[..read])
}

/// 读一张图（**以文件头为准**，扩展名只用来解释失败原因）。
pub fn load(path: &Path) -> Result<DynamicImage, String> {
    let meta = std::fs::metadata(path).map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => format!("找不到这个文件：{}", path.display()),
        _ => format!("读不了这个文件：{err}"),
    })?;
    if meta.is_dir() {
        return Err(format!("这是一个文件夹，不是图片：{}", path.display()));
    }
    if meta.len() == 0 {
        return Err("这个文件是空的（0 字节），不是图片".to_string());
    }
    let bytes = std::fs::read(path).map_err(|err| format!("读不了这个文件：{err}"))?;
    decode(&bytes, Some(path))
}

/// 从内存里的字节读一张图。`origin` 只用于把错误说得具体（是「扩展名骗人」还是「文件坏了」）。
pub fn decode(bytes: &[u8], origin: Option<&Path>) -> Result<DynamicImage, String> {
    if bytes.is_empty() {
        return Err("这个文件是空的（0 字节），不是图片".to_string());
    }
    match image::load_from_memory(bytes) {
        Ok(image) => Ok(image),
        Err(err) => Err(explain(bytes, origin, &err.to_string())),
    }
}

fn explain(bytes: &[u8], origin: Option<&Path>, raw: &str) -> String {
    let actual = sniff(bytes).map(format_label);
    let claimed = origin
        .and_then(|path| path.extension())
        .and_then(|ext| ext.to_str())
        .and_then(ImageFormat::from_extension)
        .map(format_label);
    match (actual, claimed) {
        (Some(actual), Some(claimed)) if actual != claimed => {
            format!("这不是 {claimed} 文件（文件头是 {actual}），按 {actual} 也解不开：{raw}")
        }
        (Some(actual), _) => format!("文件头是 {actual}，但数据坏了，解不开：{raw}"),
        (None, Some(claimed)) => format!("这不是一张 {claimed} 图：文件头认不出来（{raw}）"),
        (None, None) => format!("这不是一张图片：文件头认不出来（{raw}）"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一个最小的 WebP 文件头（`RIFF....WEBPVP8 `）—— 只要够 `guess_format` 认出来。
    fn webp_head() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&32u32.to_le_bytes());
        bytes.extend_from_slice(b"WEBPVP8 ");
        bytes.extend_from_slice(&[0u8; 24]);
        bytes
    }

    #[test]
    fn sniffs_by_content_not_by_name() {
        let bytes = webp_head();
        assert_eq!(sniff(&bytes), Some(ImageFormat::WebP));
        assert_eq!(extension_of(&bytes), Some("webp"));
        // 这是图库里那些 `*_thumbnail.png` 的真面目
        assert!(!extension_matches("png", &bytes));
        assert!(extension_matches("webp", &bytes));
        // `.jpeg` 与 `jpg` 算同一家
        assert!(extension_matches(
            "jpeg",
            b"\xff\xd8\xff\xe0\x00\x10JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00"
        ));
    }

    #[test]
    fn unknown_bytes_are_not_renamed() {
        assert_eq!(sniff(b"not an image at all"), None);
        assert_eq!(extension_of(b"not an image at all"), None);
        // 认不出就别乱改扩展名
        assert!(extension_matches("png", b"not an image at all"));
    }

    #[test]
    fn wrong_extension_failure_says_what_it_really_is() {
        // 文件头是 WebP、名字却是 .png、数据也不完整 → 说清楚「这不是 PNG」
        let err = decode(&webp_head(), Some(Path::new("C:/x/a.png"))).unwrap_err();
        assert!(err.contains("不是 PNG"), "{err}");
        assert!(err.contains("WebP"), "{err}");
    }

    #[test]
    fn corrupt_png_is_reported_as_broken_not_as_wrong_format() {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(b"GARBAGE");
        let err = decode(&bytes, Some(Path::new("C:/x/a.png"))).unwrap_err();
        assert!(err.contains("PNG"), "{err}");
        assert!(err.contains("坏了"), "{err}");
    }

    #[test]
    fn empty_and_missing_are_explained_in_plain_words() {
        let dir = std::env::temp_dir().join("carre-imaging-test");
        std::fs::create_dir_all(&dir).unwrap();
        let empty = dir.join("empty.png");
        std::fs::write(&empty, b"").unwrap();
        assert!(load(&empty).unwrap_err().contains("0 字节"));

        let missing = dir.join("nope.png");
        let _ = std::fs::remove_file(&missing);
        assert!(load(&missing).unwrap_err().contains("找不到"));
        let _ = std::fs::remove_file(&empty);
    }
}
