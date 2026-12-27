//! 图片编辑历史：挂图 / 裁剪（含同名重裁覆盖）/ 移除都能回滚。
//!
//! 单独一个测试文件 = 单独一个进程：`CARRE_HOME` 是进程级环境变量，
//! `paths::base_dir()` 带 `OnceLock` 缓存，多场景挤在一起会互相污染。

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

/// 模拟一次「挂图/裁剪」：把 bytes 写进 images/Q126/<name> 并改声明。
fn attach(name: &str, bytes: &[u8]) {
    let src = std::env::temp_dir().join(format!("carre-hist-src-{name}"));
    std::fs::write(&src, bytes).unwrap();
    specs::attach_image("Q126", "规格", &src, Some(name), None, Some("测试"), None).unwrap();
}

fn slot_file(home: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(shard(home)).unwrap();
    let root: serde_json::Value = serde_json::from_str(&text).unwrap();
    part_image_name(&root["部件"]["Q126"], "规格")
}

#[test]
fn history_records_and_rolls_back() {
    let home = temp_home("basic");
    std::env::set_var("CARRE_HOME", &home);
    setup(&home, b"FIRST");

    // ---- 1) 裁剪出新图：记一条，先前/之后 都留得住 ----
    let pending = history::begin("Q126", "规格");
    assert!(pending.backup.is_some(), "改动前应把旧图备份下来");
    attach("Q126-规格-裁剪1.png", b"CROP");
    let record = history::end("Q126", "规格", "裁剪", "1 块", pending).expect("应有记录");
    assert_eq!(record.file_before(), Some("Q126-规格.png"));
    assert_eq!(record.file_after(), Some("Q126-规格-裁剪1.png"));
    assert_eq!(record.file_before(), Some("Q126-规格.png"));
    assert!(record.delta_text().contains("→"));
    assert_eq!(history::load().len(), 1);

    // ---- 2) 同名重裁：原地覆盖，旧内容只在备份里 ----
    let pending = history::begin("Q126", "规格");
    attach("Q126-规格-裁剪1.png", b"CROP-2");
    let record = history::end("Q126", "规格", "裁剪", "重裁", pending).expect("应有记录");
    assert_eq!(record.file_before(), record.file_after(), "文件名没变");
    assert_eq!(record.delta_text(), "同名文件内容被换掉");
    assert_eq!(history::load().len(), 2);

    // 回滚上一条：内容要回到 CROP（文件名一样，靠备份写回去）
    history::rollback(0).expect("回滚应成功");
    assert_eq!(
        std::fs::read(image(&home, "Q126-规格-裁剪1.png")).unwrap(),
        b"CROP"
    );
    assert_eq!(slot_file(&home).as_deref(), Some("Q126-规格-裁剪1.png"));
    // 回滚本身也记一条，否则「回滚错了」就没法退回去
    let list = history::load();
    assert_eq!(list.len(), 3);
    assert_eq!(list[0].action, "回滚");
    history::rollback(0).expect("回滚回滚也应成功");
    assert_eq!(
        std::fs::read(image(&home, "Q126-规格-裁剪1.png")).unwrap(),
        b"CROP-2",
        "再回滚一次应该回到 CROP-2"
    );

    // ---- 3) 回滚到最开始：声明回到 Q126-规格.png ----
    let oldest = history::load()
        .iter()
        .position(|e| e.action == "裁剪" && e.file_before() == Some("Q126-规格.png"))
        .expect("应有最初那条裁剪记录");
    history::rollback(oldest).expect("回滚到最初应成功");
    assert_eq!(slot_file(&home).as_deref(), Some("Q126-规格.png"));
    assert_eq!(
        std::fs::read(image(&home, "Q126-规格.png")).unwrap(),
        b"FIRST"
    );

    let _ = std::fs::remove_dir_all(&home);
}
