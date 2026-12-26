//! 系统剪贴板的图片读写（Win32）。
//!
//! 为什么还留着 Win32：迁移文档 §2.3 的「保留项」—— 把图片写进剪贴板供
//! 粘贴到微信 / Word，前端 `navigator.clipboard.write` 在 WebView2 里对
//! 「非用户手势触发」的调用不生效，所以留一个等价 command 兜底。
//!
//! 逻辑从旧版 `platform::clipboard_write_image` / `clipboard_image_to_png`
//! 原样移植：剪贴板要的是**裸 DIB**（`BITMAPINFOHEADER` + 像素，没有 14 字节
//! 的 `BITMAPFILEHEADER`），换一套写法只会多出「贴出来是黑块」这类问题。

use std::path::Path;

#[cfg(windows)]
use crate::error::context;
use crate::error::CmdResult;

#[cfg(windows)]
mod imp {
    use super::*;
    use image::RgbaImage;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::System::DataExchange::*;
    use windows_sys::Win32::System::Memory::*;

    const CF_DIB: u32 = 8;

    pub fn write_image_file(path: &Path) -> CmdResult<()> {
        let img = carre_core::imaging::load(path)
            .map_err(|e| context(&format!("读取图片 {} 失败", path.display()), e))?;
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w == 0 || h == 0 {
            return Err("图片尺寸是 0，没什么可复制的".to_string());
        }
        let dib = rgba_to_dib(&rgba, w, h);
        let ok = unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                false
            } else {
                let result = push_dib(&dib);
                CloseClipboard();
                result
            }
        };
        if ok {
            Ok(())
        } else {
            Err("写剪贴板失败（可能被别的程序占着，稍后再试）".to_string())
        }
    }

    fn push_dib(dib: &[u8]) -> bool {
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, dib.len());
            if handle.is_null() {
                return false;
            }
            let ptr = GlobalLock(handle);
            if ptr.is_null() {
                GlobalFree(handle);
                return false;
            }
            std::ptr::copy_nonoverlapping(dib.as_ptr(), ptr as *mut u8, dib.len());
            GlobalUnlock(handle);
            EmptyClipboard();
            // 系统接管这块内存：成功后不能 GlobalFree；失败才自己清
            let ok = SetClipboardData(CF_DIB, handle);
            if ok.is_null() {
                GlobalFree(handle);
            }
            !ok.is_null()
        }
    }

    /// RGBA 图 → 32 位自底向上的 DIB 字节（`BITMAPINFOHEADER` + 像素）。
    fn rgba_to_dib(rgba: &RgbaImage, w: u32, h: u32) -> Vec<u8> {
        let stride = (w as usize * 4 + 3) & !3; // 扫描行 4 字节对齐
        let header_size = 40usize;
        let mut out = Vec::with_capacity(header_size + stride * h as usize);

        // BITMAPINFOHEADER
        out.extend_from_slice(&(header_size as u32).to_le_bytes()); // biSize
        out.extend_from_slice(&(w as i32).to_le_bytes()); // biWidth
        out.extend_from_slice(&(h as i32).to_le_bytes()); // biHeight（正 = 自底向上）
        out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
        out.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
        out.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
        let image_size = (stride * h as usize) as u32;
        out.extend_from_slice(&image_size.to_le_bytes()); // biSizeImage
        out.extend_from_slice(&[0u8; 16]); // 分辨率 + 调色板，BI_RGB 下全 0

        // 像素：自底向上（BMP 的行序是最后一行在前），每行 BGRA
        for y in (0..h).rev() {
            let mut row = Vec::with_capacity(stride);
            for x in 0..w {
                let p = rgba.get_pixel(x, y);
                row.push(p[2]); // B
                row.push(p[1]); // G
                row.push(p[0]); // R
                row.push(p[3]); // A
            }
            while row.len() < stride {
                row.push(0);
            }
            out.extend_from_slice(&row);
        }
        out
    }

    /// 把剪贴板里的位图存成 PNG 文件（粘贴挂图用）。
    pub fn image_to_png(out: &Path) -> CmdResult<()> {
        let Some(bytes) = read_dib() else {
            return Err("剪贴板里没有图片".to_string());
        };
        let Some(bmp) = dib_to_bmp(&bytes) else {
            return Err("剪贴板里的位图读不出来".to_string());
        };
        let img = carre_core::imaging::decode(&bmp, None)?;
        img.save_with_format(out, image::ImageFormat::Png)
            .map_err(|e| context("保存 PNG 失败", e))
    }

    fn read_dib() -> Option<Vec<u8>> {
        unsafe {
            if IsClipboardFormatAvailable(CF_DIB) == 0 {
                return None;
            }
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return None;
            }
            let bytes = {
                let handle = GetClipboardData(CF_DIB);
                if handle.is_null() {
                    None
                } else {
                    let ptr = GlobalLock(handle);
                    if ptr.is_null() {
                        None
                    } else {
                        let len = GlobalSize(handle);
                        let out = if len >= 40 {
                            Some(std::slice::from_raw_parts(ptr as *const u8, len).to_vec())
                        } else {
                            None
                        };
                        GlobalUnlock(handle);
                        out
                    }
                }
            };
            CloseClipboard();
            bytes
        }
    }

    /// 给裸 DIB 补上 `BITMAPFILEHEADER`，得到可解码的 .bmp 字节流。
    fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
        if dib.len() < 40 {
            return None;
        }
        let u16_at = |o: usize| u16::from_le_bytes([dib[o], dib[o + 1]]) as usize;
        let u32_at =
            |o: usize| u32::from_le_bytes([dib[o], dib[o + 1], dib[o + 2], dib[o + 3]]) as usize;
        let header_size = u32_at(0);
        let bit_count = u16_at(14);
        let clr_used = u32_at(32);
        // 调色板：显式指定优先，否则 8 位及以下按位深推算，其余无调色板。
        let colors = if clr_used > 0 {
            clr_used
        } else if bit_count <= 8 {
            1usize << bit_count
        } else {
            0
        };
        let offset = 14 + header_size + colors * 4;
        let file_size = 14 + dib.len();
        if offset > file_size {
            return None;
        }
        let mut out = Vec::with_capacity(file_size);
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&(file_size as u32).to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0]); // bfReserved1/2
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        out.extend_from_slice(dib);
        Some(out)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn dib_of_a_2x2_image_has_the_expected_header() {
            let rgba = RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]));
            let dib = rgba_to_dib(&rgba, 2, 2);
            assert_eq!(u32::from_le_bytes(dib[0..4].try_into().unwrap()), 40);
            assert_eq!(i32::from_le_bytes(dib[4..8].try_into().unwrap()), 2);
            assert_eq!(i32::from_le_bytes(dib[8..12].try_into().unwrap()), 2);
            assert_eq!(u16::from_le_bytes(dib[14..16].try_into().unwrap()), 32);
            // 40 字节头 + 2 行 × 8 字节（2 像素 × 4 字节，已 4 字节对齐）
            assert_eq!(dib.len(), 40 + 2 * 8);
            // 第一行是图的最后一行，像素顺序 BGRA
            assert_eq!(&dib[40..44], &[3, 2, 1, 255]);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn write_image_file(_path: &Path) -> CmdResult<()> {
        Err("这个平台还没实现写剪贴板图片".to_string())
    }

    pub fn image_to_png(_out: &Path) -> CmdResult<()> {
        Err("这个平台还没实现读剪贴板图片".to_string())
    }
}

pub use imp::{image_to_png, write_image_file};
