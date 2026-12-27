//! 图片编辑历史：挂图 / 裁剪（含同名重裁覆盖）/ 移除都能回滚。
//!
//! 单独一个测试文件 = 单独一个进程：`CARRE_HOME` 是进程级环境变量，
//! `paths::base_dir()` 带 `OnceLock` 缓存，多场景挤在一起会互相污染。

// 三个场景共用同一套脚手架，单个文件里只用得到一部分。
#![allow(dead_code)]

use carre_core::history;
use carre_core::specs::{self, part_image_name};

fn temp_home(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-hist-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let specs = dir.join("carre").join("data").join("library").join("specs");
    std::fs::create_dir_all(specs.join("images").join("Q126")).unwrap();
    std::fs::create_dir_all(specs.join("parts")).unwrap();
    dir
}

fn shard(home: &std::path::Path) -> std::path::PathBuf {
    home.join("carre")
        .join("data")
        .join("library")
        .join("specs")
        .join("parts")
        .join("Q126.json")
}

fn image(home: &std::path::Path, name: &str) -> std::path::PathBuf {
    home.join("carre")
        .join("data")
        .join("library")
        .join("specs")
        .join("images")
        .join("Q126")
        .join(name)
}

/// 建 Q126 的分片：规格槽位先挂 Q126-规格.png（内容 `first`）。
fn setup(home: &std::path::Path, first: &[u8]) {
    std::fs::write(image(home, "Q126-规格.png"), first).unwrap();
    std::fs::write(
        shard(home),
        r#"{
  "_meta": { "格式版本": 1 },
  "部件": {
    "Q126": {
      "编号": "Q126",
      "产品名称": "双头螺柱 ba=1.5d",
      "单位": "mm",
      "表": [],
      "图": {
        "规格": { "文件": "Q126-规格.png", "页次": 38 }
      }
    }
  }
}
"#,
    )
    .unwrap();
}

fn slot_file(home: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(shard(home)).unwrap();
    let root: serde_json::Value = serde_json::from_str(&text).unwrap();
    part_image_name(&root["部件"]["Q126"], "规格")
}

#[test]
fn removing_an_image_can_be_undone() {
    let home = temp_home("remove");
    std::env::set_var("CARRE_HOME", &home);
    setup(&home, b"ONLY");

    let pending = history::begin("Q126", "规格");
    let moved = specs::detach_image("Q126", "规格").unwrap();
    assert!(moved.is_some(), "移除应把文件挪进回收站");
    assert!(!image(&home, "Q126-规格.png").is_file());
    let record = history::end("Q126", "规格", "移除", "", pending).expect("应有记录");
    assert_eq!(record.file_after(), None);
    assert_eq!(record.delta_text(), "Q126-规格.png →（移除）");

    // 移除后文件已经不在原处：回滚要能从备份把它复原
    history::rollback(0).expect("回滚应成功");
    assert_eq!(slot_file(&home).as_deref(), Some("Q126-规格.png"));
    assert_eq!(
        std::fs::read(image(&home, "Q126-规格.png")).unwrap(),
        b"ONLY"
    );

    let _ = std::fs::remove_dir_all(&home);
}
