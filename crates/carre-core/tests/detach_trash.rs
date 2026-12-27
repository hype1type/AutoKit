//! 「移除」的语义：**挪进回收站**，不是永久删除。
//!
//! 单独一个测试文件 = 单独一个进程：`CARRE_HOME` 是进程级环境变量，
//! `paths::base_dir()` 还带 `OnceLock` 缓存，多个场景挤在同一个进程里会互相污染。

use std::path::{Path, PathBuf};

use carre_core::specs::{attach_image, detach_image, shard_path};

fn temp_home(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("carre").join("data").join("library").join("specs").join("parts")).unwrap();
    dir
}

fn write_png(path: &Path) {
    std::fs::write(path, b"\x89PNG\r\n\x1a\nfake").unwrap();
}

#[test]
fn detach_moves_the_file_into_trash() {
    let home = temp_home("trash");
    std::env::set_var("CARRE_HOME", &home);
    let source = home.join("scan.png");
    write_png(&source);
    let attached = attach_image("Q110", "规格", &source, None, None, None, None).unwrap();
    assert!(attached.path.is_file());

    let trashed = detach_image("Q110", "规格")
        .unwrap()
        .expect("应当返回回收站路径");
    assert!(!attached.path.exists(), "原位置的文件应当已经不在了");
    assert!(trashed.is_file(), "回收站里应当有这份文件");
    assert_eq!(
        trashed.parent().unwrap(),
        home.join("carre").join("data").join("library").join("specs").join(".trash")
    );
    let name = trashed.file_name().unwrap().to_string_lossy().to_string();
    assert!(name.contains("Q110"), "回收站文件名要能认出编号：{name}");

    // 数据里的声明也要摘掉
    let text = std::fs::read_to_string(shard_path("Q110")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(value["部件"]["Q110"]["图"].get("规格").is_none());

    // 本来就没挂图：返回 None，不报错
    assert!(detach_image("Q110", "规格").unwrap().is_none());
    let _ = std::fs::remove_dir_all(&home);
}
