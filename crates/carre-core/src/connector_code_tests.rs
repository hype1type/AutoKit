//! 接插件代号书的存储与校验（测试从 `connector_code.rs` 里挂进来）。

use super::*;

fn store(tag: &str) -> Store {
    let base = std::env::temp_dir().join(format!(
        "carre-connector-code-{}-{}",
        std::process::id(),
        tag
    ));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("建临时目录");
    Store::new(
        base.join("connector-codes"),
        base.join("connector-code.json"),
    )
}

fn entry(code: &str, name: &str) -> CodeEntry {
    CodeEntry {
        code: code.to_string(),
        group: String::new(),
        name: name.to_string(),
        note: String::new(),
    }
}

fn grouped_entry(code: &str, group: &str, name: &str) -> CodeEntry {
    CodeEntry {
        code: code.to_string(),
        group: group.to_string(),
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

fn prefix_count(book: &CodeBook, prefix: &str) -> usize {
    book.entries
        .iter()
        .filter(|e| {
            e.code.starts_with(prefix)
                && e.code
                    .chars()
                    .skip(prefix.len())
                    .all(|c| c.is_ascii_digit())
        })
        .count()
}

#[test]
fn seeds_geely_book_with_all_connector_codes() {
    let store = store("seed");
    let books = store.list().expect("列册");
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].id, "geely");
    assert_eq!(books[0].name, "吉利");
    assert_eq!(books[0].count, 238);
    assert!(books[0].current);

    let geely = store.load("geely").expect("读吉利册");
    assert_eq!(geely.entries.len(), 238);
    assert_eq!(prefix_count(&geely, "CA"), 27);
    assert_eq!(prefix_count(&geely, "EN"), 33);
    assert_eq!(prefix_count(&geely, "EO"), 32);
    assert_eq!(prefix_count(&geely, "IP"), 50);
    assert_eq!(prefix_count(&geely, "RF"), 8);
    assert_eq!(prefix_count(&geely, "SO"), 60);
    assert_eq!(prefix_count(&geely, "DR"), 28);

    let find = |code: &str| geely.entries.iter().find(|e| e.code == code).expect(code);
    assert_eq!(find("CA01").name, "接仪表线束 1 线束连接器");
    assert_eq!(find("CA25").note, "两厢");
    assert_eq!(find("EN30").name, "启动机吸铁");
    assert_eq!(find("EO35").name, "ECM(C) 线束连接器");
    assert_eq!(find("IP50").name, "接油门踏板位置传感器（4G15-D）");
    assert_eq!(find("RF07").note, "带天窗");
    assert_eq!(find("SO64").note, "两厢");
    assert_eq!(find("DR38").name, "右后玻璃升降开关线束连接器");
}

#[test]
fn seeding_keeps_user_edits() {
    let store = store("keep");
    store.ensure_seeded().expect("首启");
    let mut geely = store.load("geely").expect("读");
    geely.name = "吉利（改过）".to_string();
    geely.entries.truncate(3);
    store.save(&geely).expect("存");

    store.ensure_seeded().expect("再 seed");
    let again = store.load("geely").expect("再读");
    assert_eq!(again.name, "吉利（改过）");
    assert_eq!(again.entries.len(), 3);
}

#[test]
fn save_generates_id_and_deduplicates_codes() {
    let store = store("save");
    let (id, warnings) = store
        .save(&book(
            "",
            vec![
                entry("ca01", "甲"),
                entry("CA01", "重复"),
                entry("CA02", "乙"),
            ],
        ))
        .expect("存");
    assert!(!id.is_empty());
    assert!(warnings.iter().any(|w| w.contains("重复")), "{warnings:?}");
    let saved = store.load(&id).expect("读回");
    assert_eq!(saved.entries.len(), 2);
    assert_eq!(saved.entries[0].code, "ca01");
    assert_eq!(saved.entries[1].code, "CA02");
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
      "条目": [{"代号": "EN03", "名称": "后氧传感器线束连接器", "备注": ""}]
    }"#;
    let made = store.import_text(text).expect("导入");
    assert_eq!(made.id, "geely-2");
    assert_eq!(made.source, "导入");
    assert_eq!(made.entries[0].code, "EN03");
    assert!(
        made.entries[0].group.is_empty(),
        "旧册没有「分组」时应留空，由前端按前缀识别"
    );
}

#[test]
fn grouped_codes_with_separator_round_trip() {
    let store = store("group");
    let entries = vec![
        grouped_entry(" CA-01 ", " CA ", "接仪表线束连接器"),
        grouped_entry("en-03", " EN ", "后氧传感器线束连接器"),
        entry("EN04", "未写分组时留空"),
    ];
    let (id, _) = store.save(&book("company", entries)).expect("存");
    let saved = store.load(&id).expect("读回");
    assert_eq!(saved.entries[0].code, "CA-01");
    assert_eq!(saved.entries[0].group, "CA");
    assert_eq!(saved.entries[1].code, "en-03");
    assert_eq!(saved.entries[1].group, "EN");
    assert!(saved.entries[2].group.is_empty());

    let raw = std::fs::read_to_string(store.book_path(&id)).expect("读磁盘 JSON");
    assert!(raw.contains("\"分组\": \"CA\""), "{raw}");
    assert!(raw.contains("\"代号\": \"CA-01\""), "{raw}");
}

#[test]
fn cannot_delete_current_and_delete_moves_to_trash() {
    let store = store("delete");
    let current = store.current_id();
    assert_eq!(current, "geely");
    let err = store.delete(&current).expect_err("当前册不许删");
    assert!(err.contains("正在用"), "{err}");

    store
        .save(&book("other", vec![entry("CA01", "甲")]))
        .expect("存");
    let moved = store.delete("other").expect("删");
    assert!(moved.is_file());
    assert!(moved.starts_with(store.trash_dir()));
}

#[test]
fn switch_current_round_trips() {
    let store = store("switch");
    store
        .save(&book("other", vec![entry("CA01", "甲")]))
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
