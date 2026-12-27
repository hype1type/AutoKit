//! 工具页图片的值必须是**相对路径**（`media/<页名>/x.png`）。
//!
//! 单独一个测试文件 = 单独一个进程：`CARRE_HOME` 是进程级环境变量，
//! `paths::base_dir()` 还带 `OnceLock` 缓存，多个场景挤在一起会互相污染。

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
fn imported_value_is_relative_to_pages() {
    let home = temp_home("media-rel");
    std::env::set_var("CARRE_HOME", &home);

    let source = home.join("IMG_0001.png");
    std::fs::write(&source, png_bytes()).unwrap();

    let stored = media::import("测试页", &source).expect("导入");
    assert!(stored.starts_with("media/测试页/"), "{stored}");
    assert!(!stored.contains(':'), "不能有盘符：{stored}");
    assert!(!stored.contains("carre/data"), "不能带项目前缀：{stored}");
    // 写进块里的值一定能解析回那个文件
    assert!(media::resolve(&stored).is_file(), "{stored}");

    // 老数据里的绝对路径：normalize 改写成相对写法
    let absolute = media::resolve(&stored).to_string_lossy().to_string();
    assert_eq!(media::normalize(&absolute), stored);
    // 老的 `carre/data/...` 写法也认，并归一到新写法
    let legacy = format!("carre/data/pages/{}", stored);
    assert_eq!(media::normalize(&legacy), stored);
    // 文件不在：原样返回，别「修」成一个看着对、其实也不存在的路径
    assert_eq!(
        media::normalize("C:/nope/missing.png"),
        "C:/nope/missing.png"
    );

    let _ = std::fs::remove_dir_all(&home);
}
