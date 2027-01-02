//! 工具页回收站：删页把它锁定的模板一起挪走；还原页面时模板也要跟着回来；
//! 彻底删除 / 清空时模板快照也要一起清掉。

use std::path::PathBuf;

fn temp_home(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("carre/data/json/pages")).unwrap();
    std::fs::create_dir_all(dir.join("carre/data/json/templates")).unwrap();
    dir
}

#[test]
fn tool_page_restore_brings_its_locked_template_back() {
    let home = temp_home("tool-page-restore");
    std::env::set_var("CARRE_HOME", &home);

    carre_core::page::create_tool_page("甲页", "", vec![], None).unwrap();
    let template = carre_core::template::template_path("甲页").unwrap();
    assert!(template.is_file(), "工具页锁定的模板应当创建在模板目录");

    carre_core::page::delete_tool_page("甲页").unwrap();
    assert!(!template.is_file(), "删页后模板应离开模板目录");
    assert_eq!(carre_core::page::trash_list().len(), 1);
    assert_eq!(carre_core::template::trash_list().len(), 1, "模板快照应在模板回收站");

    let item = carre_core::page::trash_list().remove(0);
    carre_core::page::restore_from_trash(&item).unwrap();
    assert!(carre_core::page::load_page("甲页").is_ok());
    assert!(template.is_file(), "还原页面应把锁定的模板一起还原回原路径");
    assert!(carre_core::template::trash_list().is_empty());

    // 再删一次，这次彻底删除页面：同批次的模板快照也要一起删掉。
    carre_core::page::delete_tool_page("甲页").unwrap();
    assert_eq!(carre_core::template::trash_list().len(), 1);
    let item = carre_core::page::trash_list().remove(0);
    carre_core::page::purge_from_trash(&item).unwrap();
    assert!(carre_core::page::trash_list().is_empty());
    assert!(
        carre_core::template::trash_list().is_empty(),
        "彻底删除工具页时，同批次锁定的模板快照不该留在模板回收站"
    );
    let _ = std::fs::remove_dir_all(&home);
}
