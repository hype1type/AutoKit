//! 技术条件 / 规格 标反了：对调两个槽位的声明（图片文件本身不动）。
//!
//! 单独一个进程（`CARRE_HOME` 是进程级变量 + `OnceLock` 缓存）。

use std::path::{Path, PathBuf};

use carre_core::specs::{attach_image, shard_path, swap_slots};

fn temp_home(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("carre").join("data").join("library").join("specs").join("parts")).unwrap();
    dir
}

fn write_png(path: &Path) {
    std::fs::write(path, b"\x89PNG\r\n\x1a\nfake").unwrap();
}

fn images() -> serde_json::Value {
    let text = std::fs::read_to_string(shard_path("Q110")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    value["部件"]["Q110"]["图"].clone()
}

#[test]
fn swap_slots_exchanges_the_two_declarations() {
    let home = temp_home("swap");
    std::env::set_var("CARRE_HOME", &home);
    let source = home.join("scan.png");
    write_png(&source);
    attach_image(
        "Q110",
        "技术条件",
        &source,
        Some("t.png"),
        Some(30),
        Some("技术条件原文"),
        None,
    )
    .unwrap();
    attach_image(
        "Q110",
        "规格",
        &source,
        Some("s.png"),
        Some(31),
        Some("规格表"),
        None,
    )
    .unwrap();

    assert!(swap_slots("Q110", "技术条件", "规格").unwrap());
    let map = images();
    assert_eq!(map["技术条件"]["文件"], "s.png");
    assert_eq!(map["技术条件"]["说明"], "规格表");
    assert_eq!(map["规格"]["文件"], "t.png");
    assert_eq!(map["规格"]["页次"], 30, "页次跟着声明一起走");

    // 再对调一次应当回到原样
    assert!(swap_slots("Q110", "技术条件", "规格").unwrap());
    assert_eq!(images()["技术条件"]["文件"], "t.png");

    // 参数校验：同一槽位 / 非法槽位
    assert!(swap_slots("Q110", "标准件", "标准件").is_err());
    assert!(swap_slots("Q110", "外观图", "规格").is_err());
    // 一边空着也能对调（等于把那边的图搬过去）
    assert!(swap_slots("Q110", "标准件", "规格").unwrap());
    let map = images();
    assert!(map.get("规格").is_none(), "原本空的标准件槽位换走了规格图");
    assert_eq!(map["标准件"]["文件"], "s.png");
    let _ = std::fs::remove_dir_all(&home);
}
