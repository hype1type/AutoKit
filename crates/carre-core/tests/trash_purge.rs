//! 回收站的「清空」要真的把东西删掉（页面 json + 它的图片目录、模板 json），
//! 而且不能顺手删掉不相干的文件。
//!
//! 整份文件只留一个用例：`CARRE_HOME` + `paths::base_dir()` 的 `OnceLock`
//! 是**进程级**的，多个用例并行跑会互相抢同一个数据目录。

use std::path::PathBuf;

fn temp_home(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("carre/data/json/pages")).unwrap();
    std::fs::create_dir_all(dir.join("carre/data/json/templates")).unwrap();
    dir
}

fn page_json(name: &str) -> String {
    serde_json::json!({
        "格式版本": 1,
        "名称": name,
        "模板": "",
        "条目": [],
    })
    .to_string()
}

#[test]
fn purging_the_trash_actually_deletes() {
    let home = temp_home("trash-purge");
    std::env::set_var("CARRE_HOME", &home);
    let media_trash = home.join("carre/data/json/pages/media/.trash");
    let tpl_trash = home.join("carre/data/json/templates/.trash");

    // ---- 1. 删页 → 页面 + 图片目录一起进回收站，名字是**同一个** ----
    std::fs::write(home.join("carre/data/json/pages/甲页.json"), page_json("甲页")).unwrap();
    let media = home.join("carre/data/json/pages/media/甲页");
    std::fs::create_dir_all(&media).unwrap();
    std::fs::write(media.join("a.png"), b"x").unwrap();

    let note = carre_core::page::delete_tool_page("甲页").unwrap();
    assert!(note.contains("图片目录"), "{note}");
    let items = carre_core::page::trash_list();
    assert_eq!(items.len(), 1);
    let stem = items[0]
        .path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap()
        .to_string();
    assert!(
        media_trash.join(&stem).is_dir(),
        "图片目录要跟页面 json 同名，还原时才配得上"
    );

    // ---- 2. 单条永久删：页面 json 和那一份图片目录都不在了 ----
    carre_core::page::purge_from_trash(&items[0]).unwrap();
    assert!(carre_core::page::trash_list().is_empty());
    assert!(!media_trash.join(&stem).exists(), "图片目录该跟着删掉");
    std::fs::write(media_trash.join("说明.txt"), b"keep").unwrap();

    // ---- 3. 清空整栏：剩下的全删，不相干的文件不碰 ----
    for name in ["乙页", "丙页"] {
        std::fs::write(
            home.join(format!("carre/data/json/pages/{name}.json")),
            page_json(name),
        )
        .unwrap();
        carre_core::page::delete_tool_page(name).unwrap();
    }
    assert_eq!(carre_core::page::trash_list().len(), 2);
    let (count, _) = carre_core::page::purge_all().unwrap();
    assert_eq!(count, 2);
    assert!(carre_core::page::trash_list().is_empty());

    // ---- 4. 模板那一栏 ----
    std::fs::create_dir_all(&tpl_trash).unwrap();
    std::fs::write(tpl_trash.join("甲-20261031-120000.000.json"), "{}").unwrap();
    std::fs::write(tpl_trash.join("乙-20261031-120001.000.json"), "{}").unwrap();
    std::fs::write(tpl_trash.join("别删我.txt"), "keep").unwrap();
    assert_eq!(carre_core::template::trash_list().len(), 2);
    assert_eq!(carre_core::template::purge_all().unwrap().0, 2);
    assert!(carre_core::template::trash_list().is_empty());
    assert!(
        tpl_trash.join("别删我.txt").is_file(),
        "不相干的文件不该被删"
    );
}
