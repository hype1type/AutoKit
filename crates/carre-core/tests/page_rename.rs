//! 工具页改名：页面文件、图片目录、块里的图片路径要一起跟着走。
//!
//! 单独一个进程：`CARRE_HOME` + `paths::base_dir()` 的 `OnceLock` 是进程级的，
//! 几个场景挤在一个文件里会互相污染。

use std::path::PathBuf;

use carre_core::media;
use carre_core::page;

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
fn renaming_a_page_carries_its_images() {
    let home = temp_home("page-rename");
    std::env::set_var("CARRE_HOME", &home);

    // 造一页 + 一张挂在这一页上的图
    let source = home.join("a.png");
    std::fs::write(&source, png_bytes()).unwrap();
    let stored = media::import("旧名", &source).unwrap();
    assert!(stored.starts_with("media/旧名/"), "{stored}");

    let mut p = page::Page::new("旧名", "");
    let mut entry = carre_core::Entry::new("第一条");
    entry.set("照片", serde_json::json!([stored.clone()]));
    p.add(entry);
    page::save_page(&p).unwrap();

    // 改名
    let (name, path) = page::rename_page("旧名", "新名").expect("改名");
    assert_eq!(name, "新名");
    assert!(path.is_file());
    assert!(!page::page_path("旧名").unwrap().exists(), "旧文件要挪走");

    // 图片目录跟着改名，文件也还在
    assert!(media::media_dir("新名").is_dir());
    assert!(!media::media_dir("旧名").exists());
    let file = std::path::Path::new(&stored)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();
    let moved = media::media_dir("新名").join(&file);
    assert!(moved.is_file(), "{}", moved.display());

    // 块里的路径重写成新页名，并且能解析回那个文件
    let reloaded = page::load_page("新名").unwrap();
    let text = carre_core::block::as_texts(reloaded.entries[0].value("照片")).join("\n");
    assert_eq!(text, format!("media/新名/{file}"), "{text}");
    assert!(media::resolve(&text).is_file());

    // 改成已经存在的名字要拒绝（不能悄悄覆盖别一页）
    let clash = page::Page::new("占位", "");
    page::save_page(&clash).unwrap();
    assert!(page::rename_page("新名", "占位").is_err());

    // 名字没变：不报错、不动文件
    assert!(page::rename_page("新名", "新名").is_ok());
    assert!(page::page_path("新名").unwrap().is_file());

    let _ = std::fs::remove_dir_all(&home);
}
