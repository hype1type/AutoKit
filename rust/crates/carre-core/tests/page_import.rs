//! 「导出的 JSON 能再导入回来」这条链路的落盘验证。
//!
//! 单独一个测试文件 = 单独一个进程：`CARRE_HOME` 是进程级环境变量，
//! `paths::base_dir()` 还带 `OnceLock` 缓存，跟别的场景挤在一起会互相污染。

use std::path::PathBuf;

use carre_core::block::{BlockDef, BlockKind};
use carre_core::export::{export_json, read_import, save_import, DATA_FORMAT};
use carre_core::page::{load_page, Entry, Page};
use carre_core::template::{list_templates, load_template, save_template, Template};
use serde_json::json;

fn temp_home(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for sub in ["templates", "pages"] {
        std::fs::create_dir_all(dir.join("carre").join("data").join(sub)).unwrap();
    }
    dir
}

#[test]
fn exported_json_imports_as_a_new_page() {
    let home = temp_home("import");
    std::env::set_var("CARRE_HOME", &home);

    // 造一份「源机器」的数据：一页 + 一个模板
    let mut template = Template::blank("检验记录");
    template.blocks = vec![
        BlockDef::new("日期", BlockKind::Date),
        BlockDef::new("标准件", BlockKind::Parts),
        BlockDef::new("照片", BlockKind::Image),
    ];
    save_template(&template).unwrap();

    let mut page = Page::new("检验记录 2026", "检验记录");
    let mut entry = Entry::new("第一批");
    entry.set("日期", json!("2026-10-28"));
    entry.set("标准件", json!(["Q320", "Q324"]));
    entry.set("照片", json!(["pages/media/x/a.png"]));
    page.add(entry);

    let text = export_json(&page, Some(&template)).unwrap();
    assert!(text.contains(DATA_FORMAT));

    // 目标机器：模板没了也得能导进来（快照会补上）
    std::fs::remove_file(carre_core::template::template_path("检验记录").unwrap()).unwrap();
    assert!(list_templates().is_empty());

    let (imported, notes) = save_import(read_import(&text).unwrap()).unwrap();
    assert_eq!(imported.name, "检验记录 2026");
    let on_disk = load_page("检验记录 2026").unwrap();
    assert_eq!(on_disk.entries.len(), 1);
    assert_eq!(on_disk.entries[0].title, "第一批");
    assert_eq!(
        carre_core::block::as_texts(on_disk.entries[0].value("标准件")),
        vec!["Q320".to_string(), "Q324".to_string()]
    );
    // 模板快照落回来了，而且没被锁死（导进来的字段往往还得调）
    let restored = load_template("检验记录").unwrap();
    assert_eq!(restored.blocks.len(), 3);
    assert!(!restored.locked);
    assert!(notes.iter().any(|note| note.contains("模板")), "{notes:?}");

    // 再导一次同一份：不许覆盖，另存成「（导入）」
    let (second, notes) = save_import(read_import(&text).unwrap()).unwrap();
    assert_eq!(second.name, "检验记录 2026（导入）");
    assert!(notes[0].contains("同名页"), "{notes:?}");
    assert_eq!(load_page("检验记录 2026").unwrap().entries.len(), 1);
    assert_eq!(load_page("检验记录 2026（导入）").unwrap().entries.len(), 1);

    // 条目 id 是**页内主键**：每页各自唯一就行（跨页重复无所谓，查找按页走）
    let a = load_page("检验记录 2026").unwrap();
    let b = load_page("检验记录 2026（导入）").unwrap();
    assert!(!a.entries[0].id.is_empty() && !b.entries[0].id.is_empty());
    assert!(a.first_error().is_none() && b.first_error().is_none());

    let _ = std::fs::remove_dir_all(&home);
}
