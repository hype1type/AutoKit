//! 线束代号书的存储与校验（测试从 `harness_code.rs` 里挂进来）。

use super::*;

fn store(tag: &str) -> Store {
    let base =
        std::env::temp_dir().join(format!("carre-harness-code-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("建临时目录");
    Store::new(base.join("harness-codes"), base.join("harness-code.json"))
}

fn entry(code: &str, name: &str) -> CodeEntry {
    CodeEntry {
        code: code.to_string(),
        name: name.to_string(),
        note: String::new(),
    }
}

fn book(id: &str, entries: Vec<CodeEntry>) -> CodeBook {
    CodeBook {
        version: BOOK_VERSION,
        id: id.to_string(),
        name: id.to_string(),
        source: "自定义".to_string(),
        note: String::new(),
        entries,
    }
}

#[test]
fn seeds_geely_book_with_the_seven_codes() {
    let store = store("seed");
    let books = store.list().expect("列册");
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].id, "geely");
    assert_eq!(books[0].name, "吉利");
    assert!(books[0].current, "首启只有一册时它就是当前册");

    let geely = store.load("geely").expect("读吉利册");
    let codes: Vec<&str> = geely.entries.iter().map(|e| e.code.as_str()).collect();
    assert_eq!(codes, vec!["CA", "EN", "EO", "IP", "SO", "DR", "RF"]);
    assert_eq!(geely.entries[0].name, "发动机舱线束");
    assert_eq!(geely.entries[1].name, "发动机线束");
    let eo = geely.entries.iter().find(|e| e.code == "EO").unwrap();
    assert_eq!(eo.name, "发动机线束");
    assert!(eo.note.contains("4G15-D"), "{}", eo.note);
    let so = geely.entries.iter().find(|e| e.code == "SO").unwrap();
    assert!(
        so.name.contains("底板线束") && so.name.contains("背门线束"),
        "{}",
        so.name
    );
    let dr = geely.entries.iter().find(|e| e.code == "DR").unwrap();
    assert_eq!(dr.name, "门线束");
    assert!(dr.note.contains("四个车门"), "{}", dr.note);
}

#[test]
fn seeding_keeps_user_edits() {
    let store = store("keep");
    store.ensure_seeded().expect("首启");
    let mut geely = store.load("geely").expect("读");
    geely.name = "吉利（改过）".to_string();
    geely.entries.truncate(2);
    store.save(&geely).expect("存");

    store.ensure_seeded().expect("再 seed");
    let again = store.load("geely").expect("再读");
    assert_eq!(again.name, "吉利（改过）");
    assert_eq!(again.entries.len(), 2);
}

#[test]
fn save_generates_id_and_deduplicates_codes() {
    let store = store("save");
    let (id, warnings) = store
        .save(&book(
            "",
            vec![
                entry("en", "发动机"),
                entry("EN", "重复的"),
                entry("CA", "机舱"),
            ],
        ))
        .expect("存");
    assert!(!id.is_empty());
    assert!(warnings.iter().any(|w| w.contains("重复")), "{warnings:?}");
    let saved = store.load(&id).expect("读回");
    assert_eq!(saved.entries.len(), 2);
    assert_eq!(saved.entries[0].code, "en");
    assert_eq!(saved.entries[1].code, "CA");
}

#[test]
fn empty_book_is_rejected() {
    let store = store("empty");
    let err = store.save(&book("empty", vec![])).expect_err("空册不落盘");
    assert!(err.contains("一条"), "{err}");
}

#[test]
fn import_accepts_chinese_json_and_avoids_id_collision() {
    let store = store("import");
    store.ensure_seeded().expect("首启");
    let text = r#"{
      "id": "geely",
      "名称": "吉利（外部）",
      "条目": [{"代号": "EN", "名称": "发动机线束", "备注": "导入"}]
    }"#;
    let made = store.import_text(text).expect("导入");
    assert_eq!(made.id, "geely-2", "撞 id 自动加序号，不覆盖内置册");
    assert_eq!(made.source, "导入");
    assert_eq!(made.entries[0].code, "EN");
}

#[test]
fn cannot_delete_current_and_delete_moves_to_trash() {
    let store = store("delete");
    let current = store.current_id();
    assert_eq!(current, "geely");
    let err = store.delete(&current).expect_err("当前册不许删");
    assert!(err.contains("正在用"), "{err}");

    store
        .save(&book("other", vec![entry("EN", "发动机")]))
        .expect("存");
    let moved = store.delete("other").expect("删");
    assert!(moved.is_file());
    assert!(moved.starts_with(store.trash_dir()));
}

#[test]
fn switch_current_round_trips() {
    let store = store("switch");
    store
        .save(&book("other", vec![entry("EN", "发动机")]))
        .expect("存");
    assert_eq!(store.set_current("other").expect("切换"), "other");
    assert_eq!(store.current_id(), "other");
    let ids: Vec<String> = store
        .list()
        .unwrap()
        .into_iter()
        .filter(|b| b.current)
        .map(|b| b.id)
        .collect();
    assert_eq!(ids, vec!["other"]);
}
