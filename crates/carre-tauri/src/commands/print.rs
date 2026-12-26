//! 条目页 → PDF：让 WebView2 把当前页面打成 PDF，直接写到用户选的路径。
//!
//! 为什么不用「后端排版一份 PDF」：条目页的内容（块顺序、长文本、表格列宽、BOM 树）
//! 前端已经有一整套渲染，后端再抄一遍必然和界面漂移。这里走的是**所见即所得**：
//! 前端先切到打印视图（只有纸面内容，没有工具栏 / 侧栏），再叫这里出图。
//!
//! 用的接口是 `ICoreWebView2_7::PrintToPdf`（无对话框、按 print media 渲染，
//! 所以 `@media print` 的样式会生效）。它是异步的，回调走 COM；`webview2-com` 的
//! `wait_for_async_operation` 已经帮我们做了「消息泵 + 等结果」，**必须在 UI 线程调**
//! —— `with_webview` 的闭包正好在 UI 线程执行，所以整段逻辑放在闭包里同步跑完，
//! 只把结果通过 channel 交回命令层。
//!
//! 两个坑：
//! * `PrintToPdf` 的页面尺寸 / 边距单位是**英寸**，A4 = 8.27 × 11.69；
//! * 必须关掉 `ShouldPrintHeaderAndFooter`，否则每页顶上会多一行 URL 和日期。

use std::time::Duration;

use tauri::{Runtime, WebviewWindow};

use crate::error::{context, invalid, CmdResult};

/// 等 WebView2 打完的上限。大表格 + 多条目也就几秒，120 秒还没回来说明卡死了。
const PRINT_TIMEOUT: Duration = Duration::from_secs(120);

/// A4 的英寸尺寸（WebView2 的打印设置只认英寸）。
#[cfg(windows)]
const A4_WIDTH_IN: f64 = 8.27;
#[cfg(windows)]
const A4_HEIGHT_IN: f64 = 11.69;

/// 把当前 WebView 的内容导出成 PDF，写到 `path`。
///
/// **必须是 `async`**：里面要等 WebView2 打完（几百毫秒到几秒）。同步命令跑在主线程上，
/// 这期间窗口不响应；而且 `with_webview` 自己也要把任务投递回主线程，容易死锁。
#[tauri::command]
pub async fn page_print_pdf<R: Runtime>(window: WebviewWindow<R>, path: String) -> CmdResult<()> {
    let path = path.trim().to_string();
    if path.is_empty() {
        return Err(invalid("保存路径不能为空"));
    }

    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let target = path.clone();
    window
        .with_webview(move |webview| {
            #[cfg(windows)]
            {
                let result = unsafe { print_to_pdf(&webview, &target) };
                let _ = tx.send(result);
            }
            #[cfg(not(windows))]
            {
                let _ = &webview;
                let _ = &target;
                let _ = tx.send(Err("只有 Windows 版支持直接导出 PDF".to_string()));
            }
        })
        .map_err(|err| context("拿不到窗口的 WebView", err))?;

    tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(PRINT_TIMEOUT))
        .await
        .map_err(|err| format!("导出 PDF 线程异常：{err}"))?
        .map_err(|_| "导出 PDF 超时（120 秒没打完），文件可能没写出来".to_string())??;

    if !std::path::Path::new(&path).is_file() {
        return Err("WebView2 说打完了，但文件没生成（检查保存位置有没有写权限）".to_string());
    }
    crate::log_info!("导出 PDF：{path}");
    Ok(())
}

/// 真正的打印。**只能在 UI 线程调**（`wait_for_async_operation` 要泵消息）。
#[cfg(windows)]
unsafe fn print_to_pdf(
    webview: &tauri::webview::PlatformWebview,
    path: &str,
) -> Result<(), String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment6, ICoreWebView2_7,
    };
    use webview2_com::PrintToPdfCompletedHandler;
    use windows::core::{Error, Interface, HRESULT, HSTRING};

    let controller = webview.controller();
    let core = controller
        .CoreWebView2()
        .map_err(|err| format!("读不到 WebView2：{err}"))?;
    let printable: ICoreWebView2_7 = core.cast().map_err(|_| {
        "这台机器的 WebView2 太旧，不支持直接导出 PDF（更新 Edge WebView2 运行时）".to_string()
    })?;
    let environment: ICoreWebView2Environment6 = webview
        .environment()
        .cast()
        .map_err(|_| "这台机器的 WebView2 太旧，拿不到打印设置".to_string())?;

    let settings = environment
        .CreatePrintSettings()
        .map_err(|err| format!("建打印设置失败：{err}"))?;
    let fail = |what: &str, err: Error| format!("设置{what}失败：{err}");
    settings
        .SetPageWidth(A4_WIDTH_IN)
        .map_err(|err| fail("纸宽", err))?;
    settings
        .SetPageHeight(A4_HEIGHT_IN)
        .map_err(|err| fail("纸高", err))?;
    // 边距交给 CSS（打印视图自己留 15mm 白边）：这里给 0，免得两份边距叠起来
    for setter in [
        settings.SetMarginTop(0.0),
        settings.SetMarginBottom(0.0),
        settings.SetMarginLeft(0.0),
        settings.SetMarginRight(0.0),
    ] {
        setter.map_err(|err| fail("页边距", err))?;
    }
    settings
        .SetShouldPrintBackgrounds(true)
        .map_err(|err| fail("背景打印", err))?;
    // 不关的话每页顶上会多一行 URL + 日期，纸面上很脏
    settings
        .SetShouldPrintHeaderAndFooter(false)
        .map_err(|err| fail("页眉页脚", err))?;
    settings
        .SetScaleFactor(1.0)
        .map_err(|err| fail("缩放", err))?;

    let file = HSTRING::from(path);
    PrintToPdfCompletedHandler::wait_for_async_operation(
        // 启动打印：返回 webview2_com 的 Result，`?` 会把 windows 的错误转成它自己的
        Box::new(move |handler| Ok(printable.PrintToPdf(&file, &settings, &handler)?)),
        // 打完：第一个参数已经是 HRESULT 转好的 Result（webview2-com 的宏做的）
        Box::new(
            |result: windows::core::Result<()>, ok: bool| -> windows::core::Result<()> {
                result?;
                if ok {
                    Ok(())
                } else {
                    // HRESULT 是 S_OK 但布尔是 false：WebView2 自己没写出来（磁盘满 / 路径被占）
                    Err(Error::new(
                        HRESULT(0x8000_4005u32 as i32),
                        "WebView2 没能写出 PDF（磁盘满或路径没有写权限）",
                    ))
                }
            },
        ),
    )
    .map_err(|err| format!("导出 PDF 失败：{err}"))
}
