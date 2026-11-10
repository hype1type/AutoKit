//! `commands/attach.rs` 的单测。
//!
//! 复制模式真的会写盘，所以每条用例先 `test_support::home()` 把数据根指到
//! 临时 fixture（见那个模块的说明），不碰真实数据。
//!
//! 带 `AppHandle` 的「打开 / 在文件夹显示」没法在单测里调（要有真窗口），
//! 它们的路径解析逻辑与这里同一个 `attach::resolve`，由 core 的用例覆盖。

use std::path::{Path, PathBuf};

use super::*;

fn temp_file(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "carre-cmd-attach-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn copy_mode_lands_in_the_page_media_dir() {
    let _ = crate::test_support::home();
    let source = temp_file("零件图纸.step", "step-bytes");

    let values = attach_add(
        "附件用例页".to_string(),
        "复制".to_string(),
        vec![source.to_string_lossy().to_string()],
    )
    .unwrap();

    assert_eq!(values.len(), 1);
    // 块里存的是相对 pages 目录的写法：跟着数据目录走
    assert_eq!(values[0], "media/附件用例页/零件图纸.step");
    let real = attach::resolve(&values[0]);
    assert!(real.is_file(), "文件应该真的拷进去了：{}", real.display());
    assert_eq!(std::fs::read_to_string(&real).unwrap(), "step-bytes");
    assert_eq!(attach_check(values.clone()), vec![true]);
}

#[test]
fn link_mode_records_the_original_absolute_path() {
    let source = temp_file("链接的图.pdf", "pdf");

    let values = attach_add(
        "附件用例页".to_string(),
        "链接".to_string(),
        vec![source.to_string_lossy().to_string()],
    )
    .unwrap();

    assert_eq!(values.len(), 1);
    assert!(Path::new(&values[0]).is_absolute(), "{}", values[0]);
    assert!(!values[0].contains('\\'));
    assert_eq!(attach_check(values), vec![true]);
}

#[test]
fn unknown_mode_falls_back_to_link() {
    let source = temp_file("兜底.pdf", "x");
    let values = attach_add(
        "附件用例页".to_string(),
        "乱写的模式".to_string(),
        vec![source.to_string_lossy().to_string()],
    )
    .unwrap();
    // 宁可不复制，也不要悄悄往数据目录塞一份大文件
    assert!(Path::new(&values[0]).is_absolute());
}

#[test]
fn check_flags_a_file_that_is_gone() {
    let _ = crate::test_support::home();
    let flags = attach_check(vec![
        "C:/早就不在了/没有.pdf".to_string(),
        String::new(),
    ]);
    assert_eq!(flags, vec![false, false]);
}
