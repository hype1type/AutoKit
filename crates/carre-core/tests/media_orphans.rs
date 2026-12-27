//! 「没人用的图片」扫描：只报真没人引用的，删是挪进 .trash 不是真删。
//!
//! 单独一个进程：`CARRE_HOME` + `paths::base_dir()` 的 `OnceLock` 是进程级的。

use std::path::PathBuf;

use carre_core::media;

fn temp_home(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("carre").join("data").join("json").join("pages")).unwrap();
    dir
}

fn png_bytes() -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend_from_slice(&[0u8; 16]);
    bytes
}

#[test]
fn scan_reports_only_unreferenced_files() {
    let home = temp_home("media-orphan");
    std::env::set_var("CARRE_HOME", &home);

    let pages = home.join("carre").join("data").join("json").join("pages");
    let dir = media::media_dir("甲页");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("在用.png"), png_bytes()).unwrap();
    std::fs::write(dir.join("没人要.png"), png_bytes()).unwrap();
    // 回收目录里的不算孤儿（已经是「删掉的」了）
    let trash = pages.join("media").join(".trash");
    std::fs::create_dir_all(&trash).unwrap();
    std::fs::write(trash.join("回收站里的.png"), png_bytes()).unwrap();
    // 不是图片的文件不参与清理
    std::fs::write(dir.join("说明.txt"), b"hi").unwrap();

    std::fs::write(
        pages.join("甲页.json"),
        r#"{"名称":"甲页","模板":"甲","条目":[{"id":"1","标题":"x","块":{"照片":["media/甲页/在用.png"]}}]}"#,
    )
    .unwrap();

    let orphans = media::scan_orphans();
    let names: Vec<&str> = orphans.iter().map(|o| o.rel.as_str()).collect();
    assert_eq!(names, vec!["media/甲页/没人要.png"], "{names:?}");

    // 删 = 进回收目录，不真删
    let moved = media::trash_file(&orphans[0].path).unwrap();
    assert!(moved.is_file());
    assert!(!orphans[0].path.exists());
    assert!(media::scan_orphans().is_empty());

    let _ = std::fs::remove_dir_all(&home);
}
