//! 回收站：挪进去能列出来，能一键挂回去。
//!
//! 单独一个测试文件 = 单独一个进程：`CARRE_HOME` 是进程级环境变量。

use carre_core::specs::{self, part_image_name, trash_items};

fn temp_home(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-trash-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let specs = dir.join("carre").join("data").join("library").join("specs");
    std::fs::create_dir_all(specs.join("images").join("Q126")).unwrap();
    std::fs::create_dir_all(specs.join("parts")).unwrap();
    dir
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

fn shard(home: &std::path::Path) -> std::path::PathBuf {
    home.join("carre")
        .join("data")
        .join("library")
        .join("specs")
        .join("parts")
        .join("Q126.json")
}

fn setup(home: &std::path::Path) {
    std::fs::write(image(home, "Q126-规格.png"), b"ONLY").unwrap();
    std::fs::write(
        shard(home),
        r#"{
  "_meta": { "格式版本": 1 },
  "部件": {
    "Q126": {
      "编号": "Q126",
      "产品名称": "双头螺柱 ba=1.5d",
      "表": [],
      "图": { "规格": { "文件": "Q126-规格.png", "页次": 38 } }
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
fn trash_lists_and_hangs_the_image_back() {
    let home = temp_home("roundtrip");
    std::env::set_var("CARRE_HOME", &home);
    setup(&home);

    // 1) 移除：文件进回收站，声明摘掉
    let moved = specs::detach_image("Q126", "规格")
        .unwrap()
        .expect("移除应把文件挪进回收站");
    assert!(moved.is_file());
    assert_eq!(slot_file(&home), None);

    // 2) 回收站能列出来，并且知道它原来是「Q126 · 规格 · Q126-规格.png」
    let items = trash_items();
    assert_eq!(items.len(), 1, "应当列出 1 条：{items:?}");
    let item = &items[0];
    assert_eq!(item.code, "Q126");
    assert_eq!(item.slot, "规格");
    assert_eq!(item.original, "Q126-规格.png");
    assert!(item.can_restore(), "知道编号和槽位就应该能一键挂回");

    // 3) 挂回去：文件回到 images/Q126/，声明也写回去了
    let summary = specs::restore_from_trash(item).expect("应当能挂回去");
    assert!(summary.contains("Q126"), "{summary}");
    assert!(image(&home, "Q126-规格.png").is_file());
    assert_eq!(slot_file(&home).as_deref(), Some("Q126-规格.png"));
    assert!(trash_items().is_empty(), "挂回去之后回收站里不该还有它");

    // 4) 索引丢了也能从文件名反推（早期版本挪进去的那些）
    let legacy = specs::trash_dir().join("20260101-010101-Q126-规格-2-Q126-规格.png");
    std::fs::write(&legacy, b"ONLY").unwrap();
    let items = trash_items();
    assert_eq!(items.len(), 1, "只在磁盘上的旧文件也要列出来：{items:?}");
    assert_eq!(items[0].code, "Q126");
    assert_eq!(items[0].slot, "规格");
    assert_eq!(items[0].original, "Q126-规格.png");
    assert_eq!(items[0].time, "2026-01-01 01:01:01");

    let _ = std::fs::remove_dir_all(&home);
}
