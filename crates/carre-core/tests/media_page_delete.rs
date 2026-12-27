//! 删工具页要把它的图片目录一起带走（不然图会攒成没人管的孤儿）。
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
fn deleting_a_page_takes_its_images_along() {
    let home = temp_home("media-page-del");
    std::env::set_var("CARRE_HOME", &home);

    let source = home.join("a.png");
    std::fs::write(&source, png_bytes()).unwrap();
    let stored = media::import("甲页", &source).unwrap();
    let page = serde_json::json!({
        "格式版本": 1,
        "名称": "甲页",
        "模板": "",
        "条目": [{ "id": "1", "标题": "x", "块": { "照片": [stored] } }],
    });
    std::fs::write(
        home.join("carre/data/json/pages/甲页.json"),
        serde_json::to_string_pretty(&page).unwrap(),
    )
    .unwrap();
    let dir = media::media_dir("甲页");
    assert!(dir.is_dir());

    // 删页 = 页面进回收目录 + 图片目录也进回收目录（一条命令干完，界面只调这个）
    let note = carre_core::page::delete_tool_page("甲页").unwrap();
    assert!(note.contains("图片目录"), "{note}");
    assert!(!dir.exists(), "原图片目录不该还在");
    assert!(
        !home.join("carre/data/json/pages/甲页.json").exists(),
        "页面文件该挪走了"
    );
    let trash = home.join("carre/data/json/pages/media/.trash");
    let moved: Vec<_> = std::fs::read_dir(&trash)
        .map(|entries| entries.flatten().collect())
        .unwrap_or_default();
    assert!(!moved.is_empty(), "回收目录里应有一份图片");
    let files: usize = moved
        .iter()
        .map(|entry| {
            std::fs::read_dir(entry.path())
                .map(|i| i.count())
                .unwrap_or(0)
        })
        .sum();
    assert!(files > 0, "图片应该跟着走");

    // 空目录不留壳，也不报错
    let empty_page = media::media_dir("乙页");
    std::fs::create_dir_all(&empty_page).unwrap();
    assert!(media::trash_page_dir("乙页", None).unwrap().is_none());
    assert!(!empty_page.exists());

    // 空目录不留壳，也不报错
    let empty_page = media::media_dir("乙页");
    std::fs::create_dir_all(&empty_page).unwrap();
    assert!(media::trash_page_dir("乙页", None).unwrap().is_none());
    assert!(!empty_page.exists());

    let _ = std::fs::remove_dir_all(&home);
}
