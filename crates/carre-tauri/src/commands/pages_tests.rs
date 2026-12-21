use std::collections::HashSet;

/// 清单要能直接喂给模板编辑器：不重复、每一项 core 都认。
#[test]
fn kinds_are_unique_and_parseable() {
    let kinds = super::block_kinds();
    let unique: HashSet<&String> = kinds.iter().collect();
    assert_eq!(unique.len(), kinds.len(), "块类型有重复：{kinds:?}");
    for kind in &kinds {
        assert!(
            carre_core::block::BlockKind::parse(kind).is_known(),
            "「{kind}」core 不认识"
        );
    }
}

/// 界面上加得出来的类型，必须包含所有需要专用录入控件的块。
#[test]
fn kinds_include_action_and_parts_blocks() {
    let kinds = super::block_kinds();
    for wanted in ["标准件", "知识工程", "脚本", "CATIA宏", "复制", "判断"] {
        assert!(
            kinds.iter().any(|kind| kind == wanted),
            "缺少「{wanted}」：{kinds:?}"
        );
    }
}

use super::*;

#[test]
fn payload_carries_columns_for_every_entry() {
    // 只看**能读出来**的页面：这条用例跑在真实数据目录上（别的用例会并发建 / 删页），
    // 固定取 `pages[0]` 会偶发「文件刚被删掉」而红 —— 那不是被测逻辑的问题。
    // 一条都读不出来才算失败（说明连正常页面都打不开）。
    let pages = page::list_pages();
    if pages.is_empty() {
        return; // 没有数据时跳过（换台机器可能没有 data/pages）
    }
    let mut readable = 0;
    for meta in &pages {
        let Ok(payload) = load_payload(&meta.name) else {
            continue;
        };
        readable += 1;
        for entry in &payload.page.entries {
            assert!(
                payload.columns.contains_key(&entry.id),
                "条目 {} 没有生效列",
                entry.id
            );
        }
    }
    assert!(readable > 0, "所有页面都读不出来，数据目录可能坏了");
}

#[test]
fn unknown_page_is_an_error_not_a_panic() {
    assert!(load_payload("不存在的页面名").is_err());
}

/// 模板的序列化往返。
///
/// **不读磁盘**：这个用例要验的是「字段能不能原样存回去」，不是「能不能从目录里
/// 找到文件」。以前它读 `list_templates()[0]`，于是顺带依赖了数据根 —— 并行跑时
/// 只要有别的用例在它 `list` 和 `load` 之间把数据根切到临时目录，就会报
/// 「模板读不出来：系统找不到指定的文件」，而且只在某些机器上复现。
#[test]
fn template_round_trips_through_serialization() {
    let tpl = Template::from_starter("往返测试", Starter::Clause);
    let text = serde_json::to_string(&tpl).expect("序列化模板失败");
    let back: Template = serde_json::from_str(&text).expect("反序列化模板失败");
    assert_eq!(tpl.name, back.name);
    assert_eq!(tpl.blocks.len(), back.blocks.len());
    assert!(
        !tpl.blocks.is_empty(),
        "Clause 起点应该有块，否则这个用例什么也没验"
    );
}

#[test]
fn entry_round_trips_through_serialization() {
    let mut entry = Entry::new("测试条目");
    entry.id = "abc".to_string();
    entry.set("名称", serde_json::json!("值"));
    let text = serde_json::to_string(&entry).unwrap();
    let back: Entry = serde_json::from_str(&text).unwrap();
    assert_eq!(back.title, "测试条目");
    assert_eq!(back.value("名称").and_then(|v| v.as_str()), Some("值"));
}

fn unique(prefix: &str) -> String {
    format!("{prefix}-{}", std::process::id())
}

/// 建一份模板 + 一个引用它的页面（走 ID 绑定），返回（页名, 模板名）。
fn setup(tag: &str, with_id: bool) -> (String, String) {
    let tpl_name = unique(&format!("{tag}-模板"));
    let mut tpl = template::Template::blank(&tpl_name);
    tpl.blocks = vec![carre_core::block::BlockDef::new(
        "名称",
        carre_core::block::BlockKind::Text,
    )];
    tpl.locked = false;
    template::save_template(&tpl).unwrap();

    let page_name = unique(&format!("{tag}-页"));
    let mut page = page::Page::new(&page_name, &tpl_name);
    if with_id {
        page.template_id = tpl.id.clone();
    }
    page.add(Entry::new("一条"));
    page::save_page(&page).unwrap();
    (page_name, tpl_name)
}

/// 模板改名后，页面靠 **ID** 仍然找得到它（旧实现按名字，改完就成孤儿数据）。
#[test]
fn page_follows_template_after_rename() {
    let _ = crate::test_support::home();
    let (page_name, tpl_name) = setup("tid", true);
    let new_name = format!("{tpl_name}-改名");
    template::rename_template(&tpl_name, &new_name).unwrap();

    let payload = load_payload(&page_name).unwrap();
    let tpl = payload.template.expect("改名后仍应找得到模板");
    assert_eq!(tpl.name, new_name);
    // 顺手把页面里那份过期的模板名刷成新的（导出 / 按名字兜底时要用）
    assert_eq!(payload.page.template, new_name);
    assert_eq!(payload.blocks.len(), 1, "块声明要跟着模板回来");
}

/// 老页面只有模板名、没有 ID：第一次打开时补上，之后改名就不影响了。
#[test]
fn legacy_page_gets_an_id_on_first_open() {
    let _ = crate::test_support::home();
    let (page_name, _) = setup("legacy", false);

    let first = load_payload(&page_name).unwrap();
    assert!(first.template.is_some());
    let id = first.page.template_id.clone();
    assert!(!id.is_empty(), "打开一次就该把 ID 补进页面");

    // 再打开一次：读到的还是同一个 ID（补一次就够，不会每次换）
    let again = load_payload(&page_name).unwrap();
    assert_eq!(again.page.template_id, id);
}

/// 保存一次 = 把**旧的那一份**留档；同一内容重复保存不刷两条。
#[test]
fn save_keeps_the_previous_version() {
    let _ = crate::test_support::home();
    let page_name = format!("hist-页-{}", std::process::id());
    let mut page = page::Page::new(&page_name, "");
    let mut entry = Entry::new("历史测试");
    entry.set("名称", serde_json::json!("第一版"));
    let entry_id = entry.id.clone();
    page.add(entry);
    page::save_page(&page).unwrap();

    // 第一次保存：旧版本（第一版）进历史
    let mut next = page.entries[0].clone();
    next.set("名称", serde_json::json!("第二版"));
    save_entry(page_name.clone(), next.clone()).unwrap();

    let items = entry_history::list(&page_name, &entry_id);
    assert_eq!(items.len(), 1, "保存一次应该留一份旧版");

    // 同样的内容再存一次：不该多一条
    save_entry(page_name.clone(), next).unwrap();
    assert_eq!(entry_history::list(&page_name, &entry_id).len(), 1);

    // 留档里确实是旧值，能读出来也能还原回去
    let old = entry_history::read(&page_name, &entry_id, &items[0].file).unwrap();
    assert_eq!(old.value("名称").and_then(|v| v.as_str()), Some("第一版"));

    let payload =
        entry_history_restore(page_name.clone(), entry_id.clone(), items[0].file.clone()).unwrap();
    let restored = payload
        .page
        .entries
        .iter()
        .find(|e| e.id == entry_id)
        .expect("还原后条目还在");
    assert_eq!(
        restored.value("名称").and_then(|v| v.as_str()),
        Some("第一版")
    );
}
