//! 端子代号书的存储与校验（测试从 `terminal.rs` 里 `#[path]` 挂进来）。
//!
//! 一律自己造一个 `Store`（临时目录 + 临时 current 文件），**不碰进程级数据根**：
//! `paths::init_with` 一辈子只认第一个调用者，而 `harness` 那组用例已经占了它。

use super::*;

/// 每个用例一个独立目录：册子都是真的读写，串了就是互相踩。
fn store(tag: &str) -> Store {
    let base = std::env::temp_dir().join(format!("carre-terminal-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("建临时目录");
    Store::new(base.join("terminal-codes"), base.join("terminal.json"))
}

fn entry(code: &str, name: &str, aliases: &[&str]) -> CodeEntry {
    CodeEntry {
        code: code.to_string(),
        name: name.to_string(),
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
        group: "测试".to_string(),
        kind: String::new(),
        dir: String::new(),
        wire: None,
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
fn seeds_two_builtin_books_once() {
    let store = store("seed");
    let books = store.list().expect("列册失败");
    let ids: Vec<&str> = books.iter().map(|b| b.id.as_str()).collect();
    assert!(ids.contains(&"din"), "缺内置 DIN：{ids:?}");
    assert!(ids.contains(&"yx"), "缺内置 YX：{ids:?}");

    // 两册都得真有内容：YX 是用户那份线号表（一百多条），DIN 至少几十条
    let din = store.load("din").expect("读 din");
    let yx = store.load("yx").expect("读 yx");
    assert!(
        din.entries.len() > 40,
        "DIN 条目太少：{}",
        din.entries.len()
    );
    assert!(yx.entries.len() > 100, "YX 条目太少：{}", yx.entries.len());
    assert!(yx.entries.iter().any(|e| e.code == "30"));
    assert!(
        yx.entries.iter().any(|e| e.name.contains("搭铁")),
        "YX 里应当有搭铁那类条目"
    );
}

#[test]
fn seeding_is_idempotent_and_keeps_user_edits() {
    let store = store("keep");
    store.ensure_seeded().expect("首启");
    let mut yx = store.load("yx").expect("读 yx");
    yx.name = "YX（我改过的）".to_string();
    yx.entries.truncate(3);
    store.save(&yx).expect("存");

    store.ensure_seeded().expect("再 seed 一次");
    let again = store.load("yx").expect("再读");
    assert_eq!(again.name, "YX（我改过的）", "内置种子不能盖掉用户的改动");
    assert_eq!(again.entries.len(), 3);
}

#[test]
fn save_generates_id_and_returns_the_actual_id() {
    let store = store("new-id");
    let (id, warnings) = store
        .save(&book("", vec![entry("30", "常电", &[])]))
        .expect("空 id 的册子应当能存");
    assert!(!id.is_empty(), "应生成实际 id");
    assert!(warnings.is_empty(), "没有冲突不该有警告：{warnings:?}");
    let saved = store.load(&id).expect("按返回的 id 应当能读回");
    assert_eq!(saved.entries.len(), 1);
    assert_eq!(saved.entries[0].code, "30");
}

#[test]
fn import_accepts_the_documented_chinese_json_format() {
    let store = store("import-format");
    store.ensure_seeded().expect("首启");
    let text = r#"{
      "格式版本": 1,
      "id": "external-01",
      "名称": "外部端子表",
      "备注": "脚本生成",
      "条目": [
        {
          "代号": "K1",
          "名称": "外部代号",
          "别名": ["EXT1", " "],
          "分组": "外部",
          "类型": "信号",
          "方向": "出",
          "线径": 0.75,
          "备注": "示例"
        }
      ]
    }"#;
    let made = store.import_text(text).expect("导入");
    assert_eq!(made.id, "external-01");
    assert_eq!(made.name, "外部端子表");
    assert_eq!(made.source, "导入");
    assert_eq!(made.entries.len(), 1);
    assert_eq!(made.entries[0].code, "K1");
    assert_eq!(made.entries[0].aliases, vec!["EXT1".to_string()]);
    assert_eq!(made.entries[0].wire, Some(0.75));
}

#[test]
fn duplicate_codes_are_dropped_with_warning() {
    let mut b = book(
        "dup",
        vec![
            entry("30", "常电", &[]),
            entry("30", "又一个常电", &[]),
            entry("31", "搭铁", &[]),
        ],
    );
    let warnings = normalize(&mut b);
    assert_eq!(b.entries.len(), 2, "同代号只留第一条");
    assert_eq!(b.entries[0].name, "常电");
    assert!(warnings.iter().any(|w| w.contains("重复")), "{warnings:?}");
}

#[test]
fn alias_collision_warns_but_does_not_block() {
    let mut b = book(
        "alias",
        vec![
            entry("30", "常电", &["B+"]),
            entry("15", "点火", &["B+", "KL15"]),
        ],
    );
    let warnings = normalize(&mut b);
    assert_eq!(b.entries.len(), 2, "冲突不挡保存");
    assert_eq!(b.entries[1].aliases.len(), 2, "别名本身留着");
    assert!(
        warnings.iter().any(|w| w.contains("B+")),
        "冲突要说出来：{warnings:?}"
    );
}

#[test]
fn blank_entries_rejected_but_blank_alias_trimmed() {
    let store = store("blank");
    assert!(
        store.save(&book("empty", vec![])).is_err(),
        "一条都没有不该存盘"
    );

    store
        .save(&book(
            "one",
            vec![entry("7", "无触点分电器", &["  ", "D-7"])],
        ))
        .expect("存");
    let back = store.load("one").expect("读");
    assert_eq!(back.entries[0].aliases, vec!["D-7".to_string()]);
}

#[test]
fn cannot_delete_book_in_use() {
    let store = store("inuse");
    let current = store.current_id();
    assert_eq!(current, "din", "首启的当前册应当是 din（名字排第一）");
    let err = store.delete(&current).expect_err("正在用的册子不许删");
    assert!(err.contains("正在用"), "{err}");
}

#[test]
fn delete_moves_to_trash_instead_of_removing() {
    let store = store("trash");
    store.ensure_seeded().expect("首启");
    store.set_current("din").expect("先把当前册定住");
    store
        .save(&book("del", vec![entry("30", "常电", &[])]))
        .expect("存");
    let moved = store.delete("del").expect("删");
    assert!(moved.is_file(), "文件应当进了回收目录");
    assert!(moved.starts_with(store.trash_dir()), "得在 .trash 里");
    assert!(store.load("del").is_err());
}

#[test]
fn current_falls_back_when_pointing_at_missing_book() {
    let store = store("fallback");
    store.ensure_seeded().expect("首启");
    std::fs::create_dir_all(store.current_file.parent().unwrap()).unwrap();
    std::fs::write(&store.current_file, r#"{"current":"nope-not-here"}"#).unwrap();
    let current = store.current_id();
    assert_ne!(current, "nope-not-here");
    assert!(!current.is_empty(), "应当退回第一册");
}

#[test]
fn switching_current_sticks() {
    let store = store("switch");
    store.ensure_seeded().expect("首启");
    assert_eq!(
        store.set_current("YX").expect("切到 yx"),
        "yx",
        "id 要转小写"
    );
    assert_eq!(store.current_id(), "yx");
    let books = store.list().expect("列册");
    let yx = books.iter().find(|b| b.id == "yx").expect("有 yx");
    assert!(yx.current, "列表要标出当前册");
    assert!(store.set_current("不存在").is_err(), "指向没这册要拒");
    assert_eq!(store.current_id(), "yx", "拒了就不该改");
}

#[test]
fn import_never_overwrites_existing_book() {
    let store = store("import");
    store.ensure_seeded().expect("首启");
    let text = serde_json::to_string(&book("din", vec![entry("99", "测试", &[])])).unwrap();
    let imported = store.import_text(&text).expect("导入");
    assert_eq!(imported.id, "din-2", "撞名要另起一个 id");
    assert_eq!(imported.source, "导入");
    // 原册内容不能被顶掉
    assert!(store.load("din").expect("读 din").entries.len() > 40);
}

#[test]
fn newer_format_version_is_refused() {
    let store = store("future");
    store.ensure_seeded().expect("首启");
    let mut b = book("future", vec![entry("30", "常电", &[])]);
    b.version = BOOK_VERSION + 1;
    std::fs::write(
        store.dir.join("future.json"),
        serde_json::to_string(&b).unwrap(),
    )
    .unwrap();
    let err = store.load("future").expect_err("读不许读新的");
    assert!(err.contains("更新版本"), "{err}");
    // 导入同理
    let err = store
        .import_text(&serde_json::to_string(&b).unwrap())
        .expect_err("导入也不许");
    assert!(err.contains("更新版本"), "{err}");
}

#[test]
fn sanitize_id_keeps_ascii_only() {
    assert_eq!(sanitize_id(" YX "), "yx");
    assert_eq!(sanitize_id("Bosch 2024"), "bosch-2024");
    assert_eq!(sanitize_id("中文"), "");
}

#[test]
fn deleted_book_restores_from_trash_and_never_overwrites_an_existing_id() {
    // 用独立目录：和 `delete_moves_to_trash_instead_of_removing` 共用同一个 tag 时
    // 两条用例会并行读写同一个目录，谁先删掉当前册就把另一条带崩。
    let store = store("trash-restore");
    let (id, _) = store
        .save(&book("custom-a", vec![entry("A1", "测试端", &[])]))
        .expect("保存代号册");
    store
        .save(&book("other-b", vec![entry("B1", "另一册", &[])]))
        .expect("保存另一册");
    store.set_current("other-b").expect("切到另一册");
    store.delete(&id).expect("删除代号册");
    let items = store.trash_list();
    assert_eq!(items.len(), 1, "删除后回收目录应有一份快照");
    assert!(items[0].note.contains("1 条"), "回收站说明要带条目数：{}", items[0].note);

    let item = items[0].clone();
    store.restore_trash(&item).expect("还原代号册");
    assert_eq!(store.load(&id).expect("还原后能读到").entries.len(), 1);
    assert!(store.trash_list().is_empty(), "还原成功后快照应当清掉");

    // 同 id 已被占用时拒绝覆盖，并保留快照。
    store.delete(&id).expect("再次删除");
    let item = store.trash_list().remove(0);
    store
        .save(&book(&id, vec![entry("B2", "占位", &[])]))
        .expect("同 id 重新建一册");
    assert!(store.restore_trash(&item).is_err(), "同 id 已存在时必须拒绝覆盖");
    assert_eq!(store.trash_list().len(), 1, "拒绝还原后快照仍应留在回收站");
}
