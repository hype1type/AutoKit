//! PDF 取图（旧版 pdf_window/）。
//!
//! 迁移文档 §5.5 把「PDF 窗口」列为最高风险项，给了两条路：前端 pdf.js，或
//! 降级成「用系统阅读器打开」。这里走的是**第三条、也是最省事的一条**：
//! core 自己就有纯 Rust 的 PDF 渲染（`carre_core::pdf`，hayro），页面渲染成
//! 位图交给 canvas，框选后回传**页面比例矩形**，由 Rust 侧重新按高倍率渲染再裁
//! —— 既没有前端 PDF 依赖，裁出来的图也比屏幕上看到的更清晰。

use std::io::Cursor;

use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager, Runtime, State, WebviewUrl, WebviewWindowBuilder};

use carre_core::pdf::{PdfDoc, PdfPrefs};
use carre_core::specs;

use crate::error::{context, invalid, CmdResult};
use crate::state::AppState;

/// 裁剪时重新渲染用的倍率：屏幕上按 1.2 倍看，裁的时候按 2.6 倍出图。
const CROP_SCALE: f32 = 2.6;

/// PDF 取图窗口的 label（单例：再点一次只是把它叫到前面）。
const PDF_WINDOW: &str = "pdf";

/// PDF 窗口占屏幕的比例（旧版同样是 74% × 88%，不是铺满）。
const PDF_WIDTH_RATIO: f64 = 0.74;
const PDF_HEIGHT_RATIO: f64 = 0.88;

/// 「目录页换了编号」这个广播的载荷。
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PdfCodeEvent {
    code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    slot: Option<String>,
}

/// PDF 取图窗口的初始上下文（编号 + 名称 + 页次 + 槽位）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfWindowContext {
    pub code: String,
    pub name: String,
    /// 手册上的页次（0 = 没录）。
    pub page_no: i64,
    pub slot: String,
}

/// 新窗口的尺寸：按主显示器 74% × 88%（旧版 pdf_window 就是这么大）。
fn pdf_window_size<R: Runtime>(app: &AppHandle<R>) -> (f64, f64) {
    let fallback = (1100.0, 900.0);
    app.primary_monitor()
        .ok()
        .flatten()
        .map(|monitor| {
            let logical = monitor.size().to_logical::<f64>(monitor.scale_factor());
            (
                (logical.width * PDF_WIDTH_RATIO).max(760.0),
                (logical.height * PDF_HEIGHT_RATIO).max(560.0),
            )
        })
        .unwrap_or(fallback)
}

/// PDF 取图窗口挂哪个编号 / 哪个槽位（窗口刚建好时前端来问一次）。
#[tauri::command]
pub fn pdf_window_context(state: State<'_, AppState>) -> PdfWindowContext {
    let (code, slot) = state.pdf_context();
    let entry = state.catalog().get(&code).cloned();
    PdfWindowContext {
        name: entry.as_ref().map(|e| e.name.clone()).unwrap_or_default(),
        page_no: entry.as_ref().map(|e| e.page).unwrap_or(0),
        code,
        slot,
    }
}

/// 打开 PDF 取图**独立窗口**（旧版 pdf_window 也是一个单独窗口，不是工具页）。
///
/// 窗口已经开着时不再开第二个：把它叫到前面，并把编号换成本次传的这个
/// （通过 `carre:pdf-code` 广播，窗口里的面板监听着）。
///
/// 返回值：`true` = 这次新建了窗口，`false` = 复用了已经开着的那个。
///
/// **必须是 `async`**：同步 command 跑在主线程上，而 `WebviewWindowBuilder::build()`
/// 要把建窗任务投递到主线程再等它回来 —— 在同一个线程上等自己，就死锁了。
/// 症状很迷惑：窗口出来了、标题也对，但里面是 `about:blank`，而且前端 invoke 永远不返回。
#[tauri::command]
pub async fn open_pdf_window<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    code: String,
    slot: Option<String>,
) -> CmdResult<bool> {
    let code = code.trim().to_uppercase();
    if code.is_empty() {
        return Err(invalid("编号不能为空"));
    }
    // 窗口里的前端用 `pdf_window_context` 取这份上下文（URL 上不放参数，见 state.rs）
    state.set_pdf_context(&code, slot.as_deref());

    if let Some(window) = app.get_webview_window(PDF_WINDOW) {
        #[cfg(not(target_os = "android"))]
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.emit(
            "carre:pdf-code",
            PdfCodeEvent {
                code: code.clone(),
                slot: slot.clone(),
            },
        );
        return Ok(false);
    }

    // 直接复用主窗口当前地址：同一份产物、同一个 origin（`tauri.localhost`）。
    // 自己拼 `index.html` 有过先例：资源协议只认根路径，拼出来的地址加载不出来。
    let url = app
        .get_webview_window("main")
        .and_then(|window| window.url().ok())
        .map(WebviewUrl::External)
        .unwrap_or_default();

    let (width, height) = pdf_window_size(&app);
    let builder = WebviewWindowBuilder::new(&app, PDF_WINDOW, url)
        .title(format!("PDF 取图 · {code}"))
        .inner_size(width, height)
        .min_inner_size(760.0, 560.0);
    #[cfg(not(target_os = "android"))]
    let builder = builder.center();
    builder
        .build()
        .map_err(|e| context("创建 PDF 取图窗口失败", e))?;
    crate::log_info!("打开 PDF 取图窗口：{code}");
    Ok(true)
}

/// 目录里换了编号：**已经开着的** PDF 取图窗口跟着换（编号 / 名称 / 页次 / 页面）。
///
/// 为什么要有这条：以前只有再点一次「PDF 取图…」才会通知窗口，用户在左边一条条翻
/// 编号时，右边窗口还停在上一个编号的页上，得手动点回去。返回 `false` 表示窗口没开
/// （那就什么都不做，别为了同步去开窗口）。
#[tauri::command]
pub fn pdf_sync_window<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    code: String,
    slot: Option<String>,
) -> bool {
    let code = code.trim().to_uppercase();
    if code.is_empty() {
        return false;
    }
    let Some(window) = app.get_webview_window(PDF_WINDOW) else {
        return false;
    };
    // 窗口里的前端收到事件后会重新问一次 `pdf_window_context`（拿名称和页次）
    state.set_pdf_context(&code, slot.as_deref());
    let _ = window.set_title(&format!("PDF 取图 · {code}"));
    let _ = window.emit(
        "carre:pdf-code",
        PdfCodeEvent {
            code: code.clone(),
            slot,
        },
    );
    true
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfInfo {
    pub path: String,
    /// 总页数。
    pub pages: usize,
    /// 上次看到第几页（core 的 `pdf_prefs`）。
    pub last_page: usize,
    /// 这份文件记的页码偏移（印刷页次 = PDF 页序号 + 偏移）。
    pub offset: i64,
}

/// 打开一份 PDF（只读页数，不渲染）。
#[tauri::command]
pub async fn pdf_open(path: String) -> CmdResult<PdfInfo> {
    tauri::async_runtime::spawn_blocking(move || open_pdf(&path))
        .await
        .map_err(|e| format!("打开 PDF 线程异常：{e}"))?
}

/// 打开一份 PDF 并记进"最近看过"。
///
/// 建这份文件的对象树是重活（几百页的图纸目录能到上百毫秒），所以走后台线程。
fn open_pdf(path: &str) -> CmdResult<PdfInfo> {
    let doc = PdfDoc::open(path)?;
    let pages = doc.pages();
    let mut prefs = PdfPrefs::load();
    let offset = prefs.offset_for(std::path::Path::new(path));
    // 记住这份文件（下次「打开 PDF」直接落在它上面）
    prefs.remember(std::path::Path::new(path));
    let _ = prefs.save();
    // core 的 `pdf_prefs` 只记「看过哪份文件 + 页码偏移」，不记「看到第几页」，
    // 所以这里从第 1 页起（与旧版一致：打开就是第 1 页）。
    let last_page = 0usize;
    crate::log_info!("打开 PDF：{path}（{pages} 页，偏移 {offset}）");
    Ok(PdfInfo {
        path: path.to_string(),
        pages,
        last_page,
        offset,
    })
}

/// 上次打开过的那份 PDF（启动时尝试恢复）。
#[tauri::command]
pub fn pdf_last() -> Option<String> {
    PdfPrefs::load()
        .last_existing()
        .map(|path| path.display().to_string())
}

/// 渲染某一页成 PNG 字节（0-based 下标）。
///
/// **必须是 `async`**：打开 PDF + 光栅化一页是几十到几百毫秒的重活
/// （大图纸、高 scale 更久）。同步 command 跑在主线程上，这段时间整个窗口
/// 不响应 —— 用户看到的是"滚一下卡一下"。
#[tauri::command]
pub async fn pdf_render(path: String, index: usize, scale: f32) -> CmdResult<Response> {
    tauri::async_runtime::spawn_blocking(move || render_page(&path, index, scale))
        .await
        .map_err(|e| format!("PDF 渲染线程异常：{e}"))?
}

fn render_page(path: &str, index: usize, scale: f32) -> CmdResult<Response> {
    let doc = PdfDoc::open(path)?;
    let scale = if scale.is_finite() && scale > 0.1 {
        scale.clamp(0.2, 4.0)
    } else {
        1.2
    };
    let rendered = doc.render(index, scale)?;
    let mut out = Cursor::new(Vec::new());
    rendered
        .image
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| context("PDF 页面转 PNG 失败", e))?;
    Ok(Response::new(out.into_inner()))
}

/// 页面比例矩形（0~1，左上原点）。用比例而不是像素，前端换什么缩放都不影响裁剪。
#[derive(Deserialize)]
pub struct PageRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// 把 PDF 某一页框选的区域存成标准件某槽位的图。
///
/// **必须是 `async`**：里面同样要打开 PDF、光栅化整页，再裁剪、缩放、写盘。
#[tauri::command]
pub async fn pdf_crop_to_slot<R: Runtime>(
    app: AppHandle<R>,
    code: String,
    slot: String,
    path: String,
    index: usize,
    rect: PageRect,
    note: Option<String>,
) -> CmdResult<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        crop_to_slot_impl(&state, &code, &slot, &path, index, &rect, note.as_deref())
    })
    .await
    .map_err(|e| format!("PDF 裁剪线程异常：{e}"))?
}

#[allow(clippy::too_many_arguments)]
pub fn crop_to_slot_impl(
    state: &AppState,
    code: &str,
    slot: &str,
    path: &str,
    index: usize,
    rect: &PageRect,
    note: Option<&str>,
) -> CmdResult<String> {
    if !specs::IMAGE_SLOTS.contains(&slot) {
        return Err(invalid(&format!("未知的图片槽位：{slot}")));
    }
    let doc = PdfDoc::open(&path)?;
    let rendered = doc.render(index, CROP_SCALE)?;
    let (iw, ih) = (
        rendered.image.width() as f64,
        rendered.image.height() as f64,
    );

    // 比例夹在 0~1：鼠标拖到画面外时不能信前端给的数
    let fx = rect.x.clamp(0.0, 1.0);
    let fy = rect.y.clamp(0.0, 1.0);
    let fw = rect.w.clamp(0.0, 1.0 - fx);
    let fh = rect.h.clamp(0.0, 1.0 - fy);
    let x = (fx * iw).round() as u32;
    let y = (fy * ih).round() as u32;
    let w = (fw * iw).round() as u32;
    let h = (fh * ih).round() as u32;
    if w < 6 || h < 6 {
        return Err(invalid("框选区域太小（至少 6×6 像素）"));
    }
    let cw = w.min(iw as u32 - x);
    let ch = h.min(ih as u32 - y);
    let cropped = image::imageops::crop_imm(&rendered.image, x, y, cw, ch).to_image();

    let source = std::path::PathBuf::from(path);
    let temp = std::env::temp_dir().join(format!(
        "carre-pdf-{}-{}.png",
        std::process::id(),
        chrono::Local::now().format("%H%M%S%3f")
    ));
    cropped
        .save_with_format(&temp, image::ImageFormat::Png)
        .map_err(|e| context("写裁剪结果失败", e))?;

    let name =
        crate::commands::image::crop_file_name(&specs::default_image_name(code, slot, &source));
    let detail = note.map(|n| n.to_string()).unwrap_or_else(|| {
        format!(
            "PDF 裁剪（{cw}×{ch} · {} 第 {} 页）",
            source
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            index + 1
        )
    });
    let result = specs::attach_image(
        code,
        slot,
        &temp,
        Some(&name),
        Some(index as i64 + 1),
        Some(&detail),
        None,
    );
    let _ = std::fs::remove_file(&temp);
    let attached = result?;
    state.reload_specs();
    crate::log_info!("PDF 取图：{code} · {slot} ← 第 {} 页", index + 1);
    Ok(attached.name)
}

/// 记住页码偏移（印刷页次和 PDF 页序号对不上时校准一次）。
#[tauri::command]
pub fn pdf_set_offset(path: String, offset: i64) -> CmdResult<i64> {
    let mut prefs = PdfPrefs::load();
    prefs.set_offset(std::path::Path::new(&path), offset);
    prefs.save()?;
    Ok(offset)
}

/// 印刷页次 → 0-based 页下标（对不上就 None）。
#[tauri::command]
pub fn pdf_page_index(page_no: i64, offset: i64, pages: usize) -> Option<usize> {
    carre_core::pdf::index_of_page(page_no, offset, pages)
}

/// PDF 里框出来的一块：坐标是**页面比例**（0~1，左上原点）+ 它属于哪一页。
///
/// 用比例而不是像素：屏幕上按什么缩放看都不影响裁剪结果，后端按 2.6 倍重渲染
/// 再裁，出来的图比屏幕上更清晰（旧版 pdf_window 也一样）。
#[derive(Deserialize)]
pub struct PdfPageRect {
    /// 0-based 页下标。
    pub page: usize,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// 一个槽位要挂的那一批框。
#[derive(Deserialize)]
pub struct PdfSlotBatch {
    pub slot: String,
    pub rects: Vec<PdfPageRect>,
}

/// 一次挂图的结果：一行一句话，给界面显示「哪个槽位 ← 多大（几块）」。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfAttachRow {
    pub slot: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub count: usize,
}

/// 多框挂图：每个槽位把它的几块**上下拼成一张**再挂上去（旧版 pdf_window 的
/// 「生成并挂图」）。同一页只渲染一次，几块共用。
#[tauri::command]
pub fn pdf_attach_rects(
    state: State<'_, AppState>,
    code: String,
    path: String,
    page_no: Option<i64>,
    batches: Vec<PdfSlotBatch>,
) -> CmdResult<Vec<PdfAttachRow>> {
    attach_rects(&state, &code, &path, page_no, &batches)
}

/// [`pdf_attach_rects`] 的实现（测试直接调这个，不用起 Tauri 应用）。
pub fn attach_rects(
    state: &AppState,
    code: &str,
    path: &str,
    page_no: Option<i64>,
    batches: &[PdfSlotBatch],
) -> CmdResult<Vec<PdfAttachRow>> {
    let code = carre_core::normalize_code(code);
    if code.is_empty() {
        return Err(invalid("编号不能为空"));
    }
    let doc = PdfDoc::open(path)?;
    let page = page_no.filter(|value| *value > 0);

    // 同一页只渲染一次：一页扫描件 2.6 倍下可能是 5000×8800
    let mut rasters: std::collections::BTreeMap<usize, ::image::RgbaImage> =
        std::collections::BTreeMap::new();
    let mut out: Vec<PdfAttachRow> = Vec::new();

    for batch in batches {
        if batch.rects.is_empty() {
            continue;
        }
        if !specs::IMAGE_SLOTS.contains(&batch.slot.as_str()) {
            return Err(invalid(&format!("未知的图片槽位：{}", batch.slot)));
        }
        let mut pieces = Vec::with_capacity(batch.rects.len());
        for rect in &batch.rects {
            if let std::collections::btree_map::Entry::Vacant(entry) = rasters.entry(rect.page) {
                let rendered = doc.render(rect.page, CROP_SCALE)?;
                entry.insert(rendered.image);
            }
            let raster = &rasters[&rect.page];
            let (iw, ih) = (raster.width() as f64, raster.height() as f64);
            // 比例夹在 0~1：鼠标拖到画面外时不能信前端给的数
            let fx = rect.x.clamp(0.0, 1.0);
            let fy = rect.y.clamp(0.0, 1.0);
            let fw = rect.w.clamp(0.0, 1.0 - fx);
            let fh = rect.h.clamp(0.0, 1.0 - fy);
            let x = (fx * iw) as f32;
            let y = (fy * ih) as f32;
            let w = (fw * iw) as f32;
            let h = (fh * ih) as f32;
            if w < 6.0 || h < 6.0 {
                return Err(invalid("框选区域太小（至少 6×6 像素）"));
            }
            pieces.push(crate::stitch::piece(raster, x, y, w, h));
        }
        let merged = crate::stitch::stitch(pieces);
        let (width, height) = merged.dimensions();

        let temp = std::env::temp_dir().join(format!(
            "carre-pdfcrop-{}-{}-{}.png",
            std::process::id(),
            code,
            chrono::Local::now().format("%H%M%S%3f")
        ));
        merged
            .save_with_format(&temp, ::image::ImageFormat::Png)
            .map_err(|e| context("写裁剪结果失败", e))?;

        let mut pages: Vec<usize> = batch.rects.iter().map(|rect| rect.page + 1).collect();
        pages.sort_unstable();
        pages.dedup();
        let note = format!(
            "PDF 裁剪（{} 块 · P{}）",
            batch.rects.len(),
            pages
                .iter()
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
                .join("/")
        );
        // 文件名固定：重裁同一槽位就是覆盖上一张（和目录页的多框裁剪一致）
        let name = format!("{code}-{}-裁剪.png", batch.slot);
        let pending = crate::commands::image_history::begin(&code, &batch.slot);
        let result = specs::attach_image(
            &code,
            &batch.slot,
            &temp,
            Some(&name),
            page,
            Some(&note),
            None,
        );
        let _ = std::fs::remove_file(&temp);
        crate::commands::image_history::end(&code, &batch.slot, "PDF 裁剪", &note, pending);
        let attached = result?;
        crate::log_info!(
            "PDF 多框挂图：{code} · {} ← {}×{}（{} 块）",
            batch.slot,
            width,
            height,
            batch.rects.len()
        );
        // 整组共用这一份：同组兄弟马上读到同一张图
        let mut catalog = (*state.catalog()).clone();
        catalog.set_group_share(&code, &batch.slot);
        if let Err(err) = catalog.save_groups() {
            crate::log_warn!("组共用来源没写进 page_groups.json：{err}");
        }
        out.push(PdfAttachRow {
            slot: batch.slot.clone(),
            name: attached.name,
            width,
            height,
            count: batch.rects.len(),
        });
    }

    state.reload_specs();
    state.reload_catalog();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_pdf_path_is_an_error() {
        assert!(PdfDoc::open(std::env::temp_dir().join("没有这个文件.pdf")).is_err());
    }

    #[test]
    fn page_index_maps_print_numbers() {
        // 印刷页 24、偏移 0、共 500 页 → 下标 23
        assert_eq!(pdf_page_index(24, 0, 500), Some(23));
        // 页码 0 或超范围 → 没有对应页
        assert_eq!(pdf_page_index(0, 0, 500), None);
        assert_eq!(pdf_page_index(501, 0, 500), None);
    }
}
