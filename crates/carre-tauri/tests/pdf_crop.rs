//! PDF 取图的端到端测试：打开 → 渲染 → 按页面比例裁剪 → 落到某个槽位。
//!
//! 阶段 6 的验收标准是「能从 PDF 框选区域存成规格图」。PDF 渲染是 core 的
//! hayro，这里用**真实 PDF**（本机手册或桌面上任取一份小 PDF）验证整条链路。
//! 找不到任何 PDF 时跳过（CI 上可能没有），但不会假装通过。

use std::path::{Path, PathBuf};

use tauri::ipc::{InvokeResponseBody, IpcResponse};

use carre_tauri_lib::commands::pdf;
use carre_tauri_lib::state::AppState;

/// 命令是 `async`（渲染 / 打开 PDF 要走后台线程，否则卡窗口），
/// 测试里没有事件循环，直接把 future 跑完。
fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tauri::async_runtime::block_on(future)
}

fn any_pdf() -> Option<PathBuf> {
    let candidates = [
        // 用户手册（迁移时真实在用的那份）
        r"C:\Users\wld\Documents\pythonenv\CarR\汽车标准件手册-2012版.pdf",
        // 小文件：渲染快，先拿它跑通链路
        r"C:\Users\wld\Desktop\12870 王玲德.pdf",
        r"C:\Users\wld\Documents\Documents\xwechat_files\wxid_92q8rc1zpcdy21_0ddf\msg\file\2026-08\12870 王玲德.pdf",
    ];
    for path in candidates {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

fn temp_home(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("carre-pdf-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let data = base.join("carre").join("data");
    std::fs::create_dir_all(data.join("db")).unwrap();
    std::fs::create_dir_all(data.join("json").join("pages")).unwrap();
    std::fs::create_dir_all(data.join("library").join("specs").join("parts")).unwrap();
    std::fs::create_dir_all(base.join("carre").join("config")).unwrap();
    std::fs::write(
        data.join("library").join("standard_parts.json"),
        r#"{"条目":[{"代号":"Q676","采用标准":"QC/T 619","产品名称":"测试环箍","备注":"","页次":503}]}"#,
    )
    .unwrap();
    base
}

fn raw(response: tauri::ipc::Response) -> Vec<u8> {
    match response.body().expect("响应体") {
        InvokeResponseBody::Raw(bytes) => bytes,
        InvokeResponseBody::Json(text) => panic!("期望二进制响应，拿到 JSON：{text}"),
    }
}

#[test]
fn pdf_render_and_crop_to_slot() {
    let Some(source) = any_pdf() else {
        eprintln!("跳过：本机没有可用的 PDF");
        return;
    };
    let base = temp_home("crop");
    std::env::set_var("CARRE_HOME", &base);
    let state = AppState::new();

    // 1) 打开：页数 > 0
    let info = block_on(pdf::pdf_open(source.display().to_string())).expect("打开 PDF 失败");
    assert!(info.pages > 0, "页数应该大于 0");

    // 2) 渲染第 1 页：拿到 PNG 字节
    let png = raw(block_on(pdf::pdf_render(info.path.clone(), 0, 1.2)).expect("渲染失败"));
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G']), "应该是 PNG");
    let image = image::load_from_memory(&png).expect("解不开渲染结果");
    assert!(image.width() > 100 && image.height() > 100);
    let (render_w, render_h) = (image.width(), image.height());

    // 3) 按页面比例裁一块（左上四分之一），挂到 Q676 的「标准件」槽位
    let name = pdf::crop_to_slot_impl(
        &state,
        "Q676",
        "标准件",
        &info.path,
        0,
        &pdf::PageRect {
            x: 0.05,
            y: 0.05,
            w: 0.4,
            h: 0.3,
        },
        Some("测试裁剪"),
    )
    .expect("裁剪失败");
    assert!(name.contains("裁剪"), "文件名应该带「-裁剪」：{name}");

    // 4) 裁剪结果确实是一张图，且尺寸比整页小
    let images = base
        .join("carre")
        .join("data")
        .join("library")
        .join("specs")
        .join("images")
        .join("Q676");
    let cropped = std::fs::read_dir(&images)
        .expect("图片目录应该建出来了")
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().contains("裁剪"))
                .unwrap_or(false)
        })
        .expect("裁剪结果文件应该存在");
    let cropped_img = image::open(&cropped).expect("裁剪结果解不开");
    assert!(
        cropped_img.width() < render_w * 2 && cropped_img.height() < render_h * 2,
        "裁剪结果不该比整页还大"
    );
    assert!(
        cropped_img.width() > 40 && cropped_img.height() > 40,
        "裁剪结果太小了"
    );

    // 5) 页码偏移能存能读
    pdf::pdf_set_offset(info.path.clone(), -3).expect("写页码偏移失败");
    let reopened = block_on(pdf::pdf_open(info.path.clone())).expect("重开失败");
    assert_eq!(reopened.offset, -3);

    // 6) 坏路径要报错而不是 panic
    let missing = base.join("没有这个文件.pdf");
    assert!(block_on(pdf::pdf_open(missing.display().to_string())).is_err());
    assert!(block_on(pdf::pdf_render(missing.display().to_string(), 0, 1.0)).is_err());

    // 7) 多框挂图：同一个槽位的两块拼成一张（跨页也行），另一个槽位一块
    let other_page = if info.pages > 1 { 1 } else { 0 };
    let batches = vec![
        pdf::PdfSlotBatch {
            slot: "技术条件".to_string(),
            rects: vec![
                pdf::PdfPageRect {
                    page: 0,
                    x: 0.05,
                    y: 0.05,
                    w: 0.5,
                    h: 0.2,
                },
                pdf::PdfPageRect {
                    page: other_page,
                    x: 0.05,
                    y: 0.35,
                    w: 0.5,
                    h: 0.2,
                },
            ],
        },
        pdf::PdfSlotBatch {
            slot: "规格".to_string(),
            rects: vec![pdf::PdfPageRect {
                page: 0,
                x: 0.5,
                y: 0.6,
                w: 0.3,
                h: 0.2,
            }],
        },
    ];
    let rows =
        pdf::attach_rects(&state, "Q676", &info.path, Some(503), &batches).expect("多框挂图失败");
    assert_eq!(rows.len(), 2, "两个槽位各出一行结果");
    assert_eq!(rows[0].slot, "技术条件");
    assert_eq!(rows[0].count, 2);
    assert_eq!(rows[1].count, 1);
    assert!(
        rows[0].height > rows[1].height,
        "两块拼起来应该比一块高：{} vs {}",
        rows[0].height,
        rows[1].height
    );
    assert!(rows[0].name.contains("技术条件") && rows[0].name.contains("裁剪"));
    // 挂完两个槽位都应该有图
    let after = carre_tauri_lib::commands::image::slots(&state, "Q676");
    assert!(after.slots[1].path.is_some(), "技术条件应该挂上了");
    assert!(after.slots[2].path.is_some(), "规格应该挂上了");

    let _ = std::fs::remove_dir_all(&base);
    let _ = Path::new(&source);
}
