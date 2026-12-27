//! 维护能力的端到端测试：备份 → 改数据 → 还原 → 数据回来；孤儿图片扫描与清理。
//!
//! 用临时 CARRE_HOME（独立进程），不会碰真实的 `carre/`。

use std::path::PathBuf;

use carre_tauri_lib::commands::maintenance;
use carre_tauri_lib::state::AppState;

fn temp_home(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("carre-maint-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let data = base.join("carre").join("data");
    std::fs::create_dir_all(data.join("db")).unwrap();
    std::fs::create_dir_all(data.join("json").join("pages")).unwrap();
    std::fs::create_dir_all(data.join("library")).unwrap();
    std::fs::create_dir_all(base.join("carre").join("config")).unwrap();
    std::fs::write(
        data.join("library").join("standard_parts.json"),
        r#"{"条目":[]}"#,
    )
    .unwrap();
    base
}

#[test]
fn backup_restore_and_orphans() {
    let base = temp_home("round-trip");
    std::env::set_var("CARRE_HOME", &base);
    let state = AppState::new();

    let page = base
        .join("carre")
        .join("data")
        .join("json")
        .join("pages")
        .join("测试页.json");
    std::fs::write(
        &page,
        r#"{"格式版本":1,"名称":"测试页","模板":"","条目":[]}"#,
    )
    .unwrap();

    // 1) 备份（测试走不带进度的同步实现：进度只是命令层的包装，不改变落盘行为）
    let backup = maintenance::make_backup_impl(Some("测试")).expect("备份失败");
    assert!(backup.files > 0);
    assert!(!backup.name.is_empty());
    let listed = maintenance::list_backups();
    assert!(
        listed.iter().any(|row| row.name == backup.name),
        "刚做的备份应该出现在列表里"
    );

    // 2) 改坏数据 → 还原 → 数据回来
    std::fs::write(&page, "{\"坏\":true}").unwrap();
    let restored = maintenance::restore_impl(&state, &backup.name).expect("还原失败");
    assert!(restored.files > 0);
    let text = std::fs::read_to_string(&page).unwrap();
    assert!(
        text.contains("测试页"),
        "还原后应该回到备份里的内容：{text}"
    );

    // 3) 孤儿图片：放一张没有任何页面引用的图，扫出来 → 进回收站
    let media = base
        .join("carre")
        .join("data")
        .join("json")
        .join("pages")
        .join("media")
        .join("测试页");
    std::fs::create_dir_all(&media).unwrap();
    let orphan = media.join("没人用.png");
    let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]));
    img.save_with_format(&orphan, image::ImageFormat::Png)
        .unwrap();

    let found = maintenance::scan_orphans_impl().expect("扫描失败");
    assert!(
        found.iter().any(|row| row.rel.contains("没人用.png")),
        "应该扫到这张没人引用的图：{:?}",
        found.iter().map(|r| r.rel.clone()).collect::<Vec<_>>()
    );

    // 有页面引用之后就不该再算孤儿
    std::fs::write(
        &page,
        r#"{"格式版本":1,"名称":"测试页","模板":"","条目":[{"id":"a","标题":"t","块":{"示意图":["media/测试页/没人用.png"]}}]}"#,
    )
    .unwrap();
    let after_reference = maintenance::scan_orphans_impl().expect("扫描失败");
    assert!(
        !after_reference
            .iter()
            .any(|row| row.rel.contains("没人用.png")),
        "被引用之后不该再算孤儿"
    );

    // 4) 移进回收站：原文件消失
    let moved = maintenance::trash_orphan(orphan.display().to_string()).expect("移入回收站失败");
    assert!(!orphan.exists(), "移走之后原位置不该还有文件");
    assert!(std::path::Path::new(&moved).exists(), "回收站里应该有它");

    // 5) 日志与路径信息
    assert!(maintenance::recent_logs(Some(5)).lines().count() <= 5);
    let paths = maintenance::paths_view();
    assert!(paths.base_dir.contains("carre-maint-round-trip"));

    let _ = std::fs::remove_dir_all(&base);
}
