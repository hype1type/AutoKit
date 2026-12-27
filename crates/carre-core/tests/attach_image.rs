//! 「挂图」入库的端到端测试（独立进程，方便用 `CARRE_HOME` 指到临时目录）。
//!
//! 覆盖 `attach_image` 的三条关键语义：
//! 1. 没有规格数据也能挂（现建分片）；
//! 2. 再挂一次是覆盖，不会多出第二份拷贝；
//! 3. 分片存在但读不出来时**拒绝写入**（不能把原有数据整份盖掉）。

use std::path::{Path, PathBuf};

use carre_core::specs::{attach_image, shard_path};

fn temp_home(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-attach-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("carre").join("data").join("library").join("specs").join("parts")).unwrap();
    dir
}

fn write_png(path: &Path) {
    // 内容不重要（本函数只做文件搬运，不解码），写一点点字节即可。
    std::fs::write(path, b"\x89PNG\r\n\x1a\nfake").unwrap();
}

#[test]
fn attach_image_creates_then_overwrites_and_refuses_broken_shard() {
    let home = temp_home("main");
    std::env::set_var("CARRE_HOME", &home);

    let source = home.join("scan01.png");
    write_png(&source);

    // ---- 1) 没有任何规格数据：现建分片 ----
    let ok = attach_image("q110", "标准件", &source, None, Some(24), None, None)
        .expect("首次挂图应当成功");
    assert_eq!(ok.name, "Q110.png", "标准件槽位的默认名是 <编号>.<后缀>");
    assert!(ok.created_part, "没有分片时应当新建");
    assert!(ok.path.is_file(), "图片应当被拷进 images/<编号>/");
    assert_eq!(
        ok.path.parent().unwrap(),
        home.join("carre")
            .join("data")
            .join("library")
            .join("specs")
            .join("images")
            .join("Q110")
    );

    let shard = shard_path("Q110");
    let text = std::fs::read_to_string(&shard).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    let part = &value["部件"]["Q110"];
    assert_eq!(part["编号"], "Q110");
    assert_eq!(part["产品名称"], "Q110", "没有产品名时用编号兜底");
    assert_eq!(part["图"]["标准件"]["文件"], "Q110.png");
    assert_eq!(part["图"]["标准件"]["页次"], 24);

    // ---- 2) 再挂一次（同一个文件）：不产生第二份，页次可更新 ----
    let again = attach_image("Q110", "标准件", &ok.path, None, Some(26), None, None)
        .expect("重复挂应当成功");
    assert_eq!(again.name, "Q110.png");
    assert!(!again.created_part, "已有分片时不算新建");
    let entries: Vec<_> = std::fs::read_dir(ok.path.parent().unwrap())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(entries.len(), 1, "目录里不该多出副本：{entries:?}");
    let text = std::fs::read_to_string(&shard).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["部件"]["Q110"]["图"]["标准件"]["页次"], 26);

    // ---- 3) 另一个槽位：默认名带槽位后缀 ----
    let tech = attach_image(
        "Q110",
        "技术条件",
        &source,
        None,
        Some(27),
        Some("表 3"),
        None,
    )
    .expect("第二个槽位应当成功");
    assert_eq!(tech.name, "Q110-技术条件.png");
    let text = std::fs::read_to_string(&shard).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["部件"]["Q110"]["图"]["技术条件"]["说明"], "表 3");
    // 前一个槽位不能被覆盖掉
    assert_eq!(value["部件"]["Q110"]["图"]["标准件"]["文件"], "Q110.png");

    // ---- 4) 分片坏掉：拒绝写入，原文件不动 ----
    std::fs::write(&shard, "{ 这不是 JSON").unwrap();
    let err = attach_image("Q110", "标准件", &source, None, None, None, None)
        .expect_err("分片读不出来时必须拒绝");
    assert!(err.contains("修好再挂图"), "错误提示要说明原因：{err}");
    assert_eq!(
        std::fs::read_to_string(&shard).unwrap(),
        "{ 这不是 JSON",
        "拒绝时不能改动原分片"
    );

    // ---- 5) 非法槽位 / 源文件不存在 ----
    assert!(attach_image("Q110", "外观图", &source, None, None, None, None).is_err());
    let missing = home.join("nope.png");
    assert!(attach_image("Q110", "标准件", &missing, None, None, None, None).is_err());

    // ---- 6) 指定名字（且不允许带目录） ----
    let named = attach_image(
        "Q120",
        "标准件",
        &source,
        Some("Q120-外形.png"),
        None,
        None,
        None,
    )
    .expect("指定名字应当成功");
    assert_eq!(named.name, "Q120-外形.png");
    assert!(
        attach_image(
            "Q120",
            "标准件",
            &source,
            Some("../x.png"),
            None,
            None,
            None
        )
        .is_err(),
        "名字里不许带目录"
    );

    let _ = std::fs::remove_dir_all(&home);
}
