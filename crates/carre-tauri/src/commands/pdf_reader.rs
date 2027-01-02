//! PDF 读图工作台命令（只读：读批注、算裁边视口、按区域渲染）。
//!
//! 重活（读盘、解析 PDF、光栅化）全部 `async` + `spawn_blocking`，规则在
//! `carre_core::pdf_reader`，这里只做参数/返回值转换。

use serde::Serialize;
use tauri::ipc::Response;

use carre_core::pdf_reader::{self, ReaderPage, ReaderRect};
use crate::error::{context, CmdResult};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfReaderOpen {
    pub path: String,
    pub pages: usize,
}

/// 打开一份读图 PDF，只返回页数。
#[tauri::command]
pub async fn pdf_reader_open(path: String) -> CmdResult<PdfReaderOpen> {
    tauri::async_runtime::spawn_blocking(move || {
        let pages = pdf_reader::reader_open(&path)?;
        Ok(PdfReaderOpen { path, pages })
    })
    .await
    .map_err(|e| format!("打开 PDF 线程异常：{e}"))?
}

/// 读某一页的 SHX 批注 + 自动裁边视口。
#[tauri::command]
pub async fn pdf_reader_page(
    path: String,
    index: usize,
    margin_mm: Option<f64>,
) -> CmdResult<ReaderPage> {
    tauri::async_runtime::spawn_blocking(move || pdf_reader::reader_page(&path, index, margin_mm))
        .await
        .map_err(|e| format!("读取 PDF 页线程异常：{e}"))?
}

/// 把页面指定区域渲染成 PNG 字节。
#[tauri::command]
pub async fn pdf_reader_render(
    path: String,
    index: usize,
    view: ReaderRect,
    target_width: u32,
) -> CmdResult<Response> {
    tauri::async_runtime::spawn_blocking(move || {
        pdf_reader::reader_render(&path, index, view, target_width)
            .map(Response::new)
            .map_err(|e| context("渲染 PDF 读图区域失败", e))
    })
    .await
    .map_err(|e| format!("渲染 PDF 读图线程异常：{e}"))?
}
