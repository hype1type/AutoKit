//! 图片流水线的端到端测试：读字节 → 旋转持久化 → 裁剪挂图 → 摘图 → 回收站挂回。
//!
//! 为什么要有这一组：阶段 2 的验收标准（缩放/旋转/裁剪、旋转角重启后保持、
//! 三栏挂图）里有一半只靠「点界面」验证，CI 上做不到。这里用一个**临时的
//! CARRE_HOME** 把 core 的路径整体指到 temp 目录，于是挂图、裁剪、旋转角
//! 记录全都落在临时目录里，绝不会碰真实的 `carre/`。
//!
//! 注意：`paths::base_dir()` 是 `OnceLock`，所以这套用例必须在**独立进程**里
//! 跑（`cargo test --test image_pipeline`），别和 lib 的单元测试混在一起。

use std::path::{Path, PathBuf};

use tauri::ipc::{InvokeResponseBody, IpcResponse};

use carre_tauri_lib::commands::image as api;
use carre_tauri_lib::state::AppState;

/// 建一个最小的临时数据目录：一条目录条目 + 一个规格部件。
fn temp_home(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("carre-e2e-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let data = base.join("carre").join("data");
    std::fs::create_dir_all(data.join("db")).unwrap();
    std::fs::create_dir_all(data.join("json").join("pages")).unwrap();
    std::fs::create_dir_all(data.join("library").join("specs").join("parts")).unwrap();
    std::fs::create_dir_all(data.join("library").join("specs").join("images")).unwrap();
    std::fs::create_dir_all(base.join("carre").join("config")).unwrap();

    // 目录对照表（core 只认 _meta / 条目 这两个键）
    std::fs::write(
        data.join("library").join("standard_parts.json"),
        r#"{"_meta":{"名称":"测试目录"},"条目":[{"代号":"Q676","采用标准":"QC/T 619","产品名称":"测试环箍","备注":"","页次":503}]}"#,
    )
    .unwrap();
    // 规格分片：声明两张图，第三个槽位故意留空（验证「缺图」）
    std::fs::write(
        data.join("library").join("specs").join("parts").join("Q676.json"),
        r#"{"_meta":{"格式版本":1},"部件":{"Q676":{"编号":"Q676","产品名称":"测试环箍","采用标准":"QC/T 619","来源页次":503,"单位":"mm","表":[],"图":{"标准件":{"文件":"Q676.png","页次":503},"技术条件":{"文件":"Q676-技术条件-裁剪.png","页次":503,"说明":"PDF 裁剪（1 块）"}}}}}"#,
    )
    .unwrap();
    base
}

/// 生成一张 40×30 的测试 PNG。
fn make_png(path: &Path) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let img = image::RgbaImage::from_fn(40, 30, |x, y| {
        image::Rgba([(x * 6) as u8, (y * 8) as u8, 128, 255])
    });
    img.save_with_format(path, image::ImageFormat::Png).unwrap();
}

/// 取二进制响应里的字节。
fn raw(response: tauri::ipc::Response) -> Vec<u8> {
    match response.body().expect("响应体") {
        InvokeResponseBody::Raw(bytes) => bytes,
        InvokeResponseBody::Json(text) => panic!("期望二进制响应，拿到 JSON：{text}"),
    }
}

fn png_size(bytes: &[u8]) -> (u32, u32) {
    let img = image::load_from_memory(bytes).expect("解不开 PNG");
    (img.width(), img.height())
}

#[test]
fn image_pipeline_round_trip() {
    let base = temp_home("pipeline");
    // 必须在任何 core 路径函数之前设好
    std::env::set_var("CARRE_HOME", &base);

    let images = base
        .join("carre")
        .join("data")
        .join("library")
        .join("specs")
        .join("images");
    let part_img = images.join("Q676").join("Q676.png");
    make_png(&part_img);
    // 技术条件那张也建出来，否则「三栏」只剩一栏有图，测不出借用/缺图的区别
    make_png(&images.join("Q676").join("Q676-技术条件-裁剪.png"));

    let state = AppState::new();

    // 1) 读字节：PNG 原样给前端
    let bytes = raw(api::read_image(part_img.display().to_string()).expect("读图失败"));
    assert!(
        bytes.starts_with(&[0x89, b'P', b'N', b'G']),
        "PNG 应该原样返回"
    );
    assert_eq!(png_size(&bytes), (40, 30));

    // 2) 三个槽位：两个有图，一个缺
    let bundle = api::slots(&state, "Q676");
    assert_eq!(bundle.slots.len(), 3);
    assert!(bundle.slots[0].path.is_some(), "标准件应该有图");
    assert!(bundle.slots[1].path.is_some(), "技术条件应该有图");
    assert!(bundle.slots[2].path.is_none(), "规格这一栏故意留空");
    assert_eq!(bundle.slots[0].rotation, 0);

    // 3) 旋转角写进 image_rotation.json，重启后还能读回来
    let key = bundle.slots[0].path.clone().unwrap();
    api::set_rotation(key.clone(), 90).expect("写旋转角失败");
    let rotation_file = base
        .join("carre")
        .join("config")
        .join("image_rotation.json");
    assert!(
        rotation_file.is_file(),
        "旋转角应该落在 core 的 image_rotation.json"
    );
    assert_eq!(api::get_rotation(key.clone()), 90);
    assert_eq!(api::set_rotation(key.clone(), 270).unwrap(), 270);
    assert_eq!(api::get_rotation(key.clone()), 270);
    // 换成 180 再「重启」（新建一份状态）—— 角度仍然读得回来
    api::set_rotation(key.clone(), 180).unwrap();
    let restarted = AppState::new();
    assert_eq!(api::slots(&restarted, "Q676").slots[0].rotation, 180);
    api::set_rotation(key.clone(), 0).unwrap();

    // 4) 裁剪：把左上角一块挂成「规格」槽位
    let name = api::crop(
        &state,
        "Q676",
        "规格",
        &key,
        &api::CropRect {
            x: 4.0,
            y: 6.0,
            w: 20.0,
            h: 12.0,
        },
        0,
        None,
    )
    .expect("裁剪失败");
    assert!(
        name.contains("裁剪"),
        "裁剪结果的文件名要带「-裁剪」：{name}"
    );
    let after = api::slots(&state, "Q676");
    let cropped_path = after.slots[2].path.clone().expect("裁剪后规格槽位应该有图");
    let cropped = raw(api::read_image(cropped_path).unwrap());
    assert_eq!(
        png_size(&cropped),
        (20, 12),
        "裁出来的尺寸应该正好是框选的大小"
    );

    // 5) 摘图 → 进回收站 → 挂回去
    let moved = api::detach(&state, "Q676", "规格")
        .expect("摘图失败")
        .expect("摘图后应该留下回收站文件");
    assert!(
        Path::new(&moved).is_file(),
        "摘下来的文件应该还在（回收站）"
    );
    assert!(
        api::slots(&state, "Q676").slots[2].path.is_none(),
        "摘图后这个槽位应当是缺图状态"
    );
    let trash = api::image_trash();
    assert_eq!(trash.len(), 1, "回收站里应该有这一条");
    assert!(trash[0].can_restore);
    api::restore_trashed(&state, &trash[0].file).expect("挂回失败");
    assert!(api::slots(&state, "Q676").slots[2].path.is_some());

    // 6) 交换槽位
    assert!(api::swap_slots(&state, "Q676", "标准件", "技术条件").is_ok());

    // 7) 不存在的槽位 / 太小的框 都要报错而不是 panic
    assert!(api::attach_file(&state, "Q676", "图纸", &key, None, None, None).is_err());
    assert!(api::detach(&state, "Q676", "图纸").is_err());
    assert!(api::read_image(base.join("nope.png").display().to_string()).is_err());
    assert!(
        api::crop(
            &state,
            "Q676",
            "规格",
            &key,
            &api::CropRect {
                x: 0.0,
                y: 0.0,
                w: 1.0,
                h: 1.0
            },
            0,
            None,
        )
        .is_err(),
        "1×1 的框太小，应该拒绝"
    );

    // 8) 多框裁剪：同一个槽位的几块上下拼成一张（旧版「生成并挂图」）
    let rects = vec![
        api::SourcedCropRect {
            source: key.clone(),
            rotation: 0,
            x: 0.0,
            y: 0.0,
            w: 20.0,
            h: 10.0,
        },
        api::SourcedCropRect {
            source: key.clone(),
            rotation: 0,
            x: 0.0,
            y: 12.0,
            w: 20.0,
            h: 8.0,
        },
        // 同一槽位的第三块故意窄一点：拼接后宽度按最宽的走，窄的居中
        api::SourcedCropRect {
            source: key.clone(),
            rotation: 0,
            x: 0.0,
            y: 20.0,
            w: 10.0,
            h: 6.0,
        },
    ];
    let stitched = api::crop_rects(&state, "Q676", "技术条件", &rects).expect("多框裁剪失败");
    assert!(
        stitched.contains("技术条件") && stitched.contains("裁剪"),
        "多框裁剪的文件名应该固定成 xxx-技术条件-裁剪.png：{stitched}"
    );
    let stitched_path = api::slots(&state, "Q676").slots[1]
        .path
        .clone()
        .expect("技术条件槽位应该有图");
    let merged = raw(api::read_image(stitched_path).unwrap());
    // 20 宽、10+6+8 高 + 两道 6px 白缝 = 36
    assert_eq!(png_size(&merged), (20, 36), "几块应该上下拼成一张");

    let _ = std::fs::remove_dir_all(&base);
}
