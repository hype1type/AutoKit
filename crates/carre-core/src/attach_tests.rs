//! `attach.rs` 的单测：命名、去重、失效判断。
//!
//! 全部落在临时目录里，不碰 `paths::base_dir()` —— 所以可以在 `cargo test --lib`
//! 的并行环境里随便跑。（复制到「真实数据目录」的那条路走 `media::media_dir`，
//! 由 command 层的用例用 `test_support::home()` 覆盖。）

use std::path::{Path, PathBuf};

use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "carre-attach-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
}

#[test]
fn link_is_absolute_and_forward_slashed() {
    let dir = temp_dir("link");
    let file = dir.join("Q320 图纸.pdf");
    write(&file, "pdf");

    let value = link(&file);
    assert!(value.ends_with("Q320 图纸.pdf"), "{value}");
    assert!(!value.contains('\\'), "链接要写正斜杠：{value}");
    assert!(Path::new(&value).is_absolute(), "{value}");
    // 已经是绝对路径时不该被改坏
    assert_eq!(link(Path::new(&value)), value);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn copy_keeps_the_original_name_and_reuses_identical_content() {
    let src = temp_dir("copy-src");
    let dst = temp_dir("copy-dst");
    let file = src.join("检验报告.xlsx");
    write(&file, "cells");

    let first = copy_into(&dst, &file).unwrap();
    assert_eq!(first.file_name().unwrap(), "检验报告.xlsx");
    assert_eq!(std::fs::read_to_string(&first).unwrap(), "cells");

    // 同一个文件再挂一次：复用，不产生第二份
    let again = copy_into(&dst, &file).unwrap();
    assert_eq!(again, first);
    assert_eq!(std::fs::read_dir(&dst).unwrap().count(), 1);

    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&dst);
}

#[test]
fn same_name_different_content_gets_a_suffix() {
    let a = temp_dir("name-a");
    let b = temp_dir("name-b");
    let dst = temp_dir("name-dst");
    write(&a.join("图纸.pdf"), "第一版");
    write(&b.join("图纸.pdf"), "第二版");

    let first = copy_into(&dst, &a.join("图纸.pdf")).unwrap();
    let second = copy_into(&dst, &b.join("图纸.pdf")).unwrap();
    assert_eq!(first.file_name().unwrap(), "图纸.pdf");
    assert_eq!(
        second.file_name().unwrap(),
        "图纸-2.pdf",
        "同名不同内容要错开"
    );

    for dir in [a, b, dst] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn copy_keeps_the_stem_but_lowercases_the_extension() {
    let src = temp_dir("ext-src");
    let dst = temp_dir("ext-dst");
    let file = src.join("DRAWING.PDF");
    write(&file, "pdf");

    let target = copy_into(&dst, &file).unwrap();
    assert_eq!(target.file_name().unwrap(), "DRAWING.pdf");

    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&dst);
}

#[test]
fn add_in_link_mode_only_records_paths() {
    let dir = temp_dir("add-link");
    let file = dir.join("a.step");
    write(&file, "step");
    let sources = vec![file.to_string_lossy().to_string(), "   ".to_string()];

    let values = add("任意页", AttachMode::Link, &sources).unwrap();
    assert_eq!(values.len(), 1, "空字符串要被跳过");
    assert!(!values[0].contains('\\'));

    // 同一个文件给两次，只留一条
    let dup = vec![
        file.to_string_lossy().to_string(),
        file.to_string_lossy().to_string(),
    ];
    assert_eq!(add("任意页", AttachMode::Link, &dup).unwrap().len(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn add_rejects_a_missing_file_instead_of_attaching_nothing() {
    let err = add(
        "任意页",
        AttachMode::Link,
        &["C:/根本没有这个文件.pdf".to_string()],
    )
    .unwrap_err();
    assert!(err.contains("找不到这个文件"), "{err}");
    assert!(add("任意页", AttachMode::Link, &[]).is_err());
}

#[test]
fn missing_flags_only_the_files_that_are_gone() {
    let dir = temp_dir("missing");
    let here = dir.join("在.pdf");
    write(&here, "x");

    let paths = vec![
        link(&here),
        "C:/早就不在了/没有.pdf".to_string(),
        String::new(),
    ];
    assert_eq!(missing(&paths), vec![false, true, true]);
    assert!(exists(&paths[0]));
    assert!(!exists(&paths[1]));

    let _ = std::fs::remove_dir_all(&dir);
}
