//! 局域网同步二维码：编码共享端地址（Windows 界面显示成 SVG 二维码）。
//!
//! 编码放在 core（纯函数、可单测）；安卓端「扫码添加」是相机实时取景识别，
//! 由 Kotlin 侧 CameraX + ZXing 逐帧解码后把文本回传给 Rust，不在 core 里处理照片。

/// 把文本编码成二维码模块矩阵（`true` 为黑块，不含静区；静区由界面自己留）。
pub fn encode_matrix(text: &str) -> Result<Vec<Vec<bool>>, String> {
    if text.trim().is_empty() {
        return Err("二维码内容不能为空".into());
    }
    let code = qrcode::QrCode::new(text.as_bytes()).map_err(|e| format!("生成二维码失败：{e}"))?;
    let width = code.width();
    let colors = code.to_colors();
    Ok((0..width)
        .map(|y| {
            (0..width)
                .map(|x| colors[y * width + x] == qrcode::Color::Dark)
                .collect()
        })
        .collect())
}

#[cfg(test)]
#[path = "qr_tests.rs"]
mod tests;