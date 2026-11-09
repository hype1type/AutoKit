use super::*;
use crate::block::{BlockDef, BlockKind};
use crate::template::Starter;
use serde_json::json;

fn template() -> Template {
    Template::from_starter("零件数据", Starter::Part)
}

/// id 空或撞车时重新分配 —— 绝不能悄悄覆盖已有条目。
#[test]
fn add_never_overwrites() {
    let mut page = Page::new("页", "模板");
    let mut first = Entry::new("甲");
    first.id = "dup".to_string();
    page.add(first);

    let mut second = Entry::new("乙");
    second.id = "dup".to_string();
    let index = page.add(second);
    assert_ne!(page.entries[index].id, "dup");
    assert_eq!(page.entries.len(), 2);
    assert_eq!(page.entries[0].title, "甲");
}

/// upsert 按 id 更新、刷新时间；不存在则新增。
#[test]
fn upsert_updates_in_place() {
    let mut page = Page::new("页", "模板");
    let entry = Entry::new("甲");
    let id = entry.id.clone();
    page.add(entry);
    page.entries[0].updated.clear();

    let mut edit = page.entries[0].clone();
    edit.title = "甲2".to_string();
    let index = page.upsert(edit);
    assert_eq!(index, 0);
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].id, id);
    assert_eq!(page.entries[0].title, "甲2");
    assert!(!page.entries[0].updated.is_empty());

    let mut fresh = Entry::new("丙");
    fresh.id = "brand-new".to_string();
    assert_eq!(page.upsert(fresh), 1);
}

/// 设成空值等于删键：文件里不留一堆 `""`。
#[test]
fn setting_empty_removes_key() {
    let mut entry = Entry::new("甲");
    entry.set("名称", json!("螺栓"));
    assert_eq!(entry.value("名称"), Some(&json!("螺栓")));
    entry.set("名称", json!("   "));
    assert!(entry.value("名称").is_none());
    entry.set("数量", json!(0));
    assert_eq!(entry.value("数量"), Some(&json!(0)));
}

/// 模板删掉的块，值还在，孤儿检查要报出来 —— 这是「删块不删数据」的凭据。
#[test]
fn orphans_report_values_without_block() {
    let mut t = template();
    let mut page = Page::new("页", "零件数据");
    let mut entry = Entry::new("M12");
    entry.set("名称", json!("六角头螺栓"));
    entry.set("旧字段", json!("还留着"));
    entry.set("空字段", json!(""));
    page.add(entry);

    let orphans = page.orphans(&t);
    assert_eq!(orphans.len(), 1);
    assert_eq!(orphans[0].key, "旧字段");
    assert_eq!(orphans[0].title, "M12");

    // 建回同名块，孤儿就归位了
    let mut block = crate::block::BlockDef::new("旧字段", BlockKind::Text);
    block.label = "旧字段".to_string();
    t.blocks.push(block);
    assert!(page.orphans(&t).is_empty());
}

/// 必填但空着的要能点出来（按条目 + 键）。
#[test]
fn missing_required_points_at_entries() {
    let t = template();
    let mut page = Page::new("页", "零件数据");
    page.add(Entry::new("没填名称的"));
    let missing = page.missing_required(&t);
    assert!(missing.iter().any(|(_, key)| key == "名称"));
}

/// 保存前查必填：返回的是**显示名**（弹窗里认得出是哪一项）。
#[test]
fn missing_required_of_names_the_field() {
    let mut t = template();
    for block in t.blocks.iter_mut() {
        if block.key == "名称" {
            block.label = "零件名称".to_string();
        }
    }
    let mut page = Page::new("页", "零件数据");
    let entry = Entry::new("没填名称的");
    page.add(entry.clone());
    assert_eq!(page.missing_required_of(&entry, &t), vec!["零件名称"]);

    let mut filled = entry.clone();
    filled.set("名称", json!("挡圈"));
    assert!(page.missing_required_of(&filled, &t).is_empty());
}

/// 新建的空壳不查：`add_entry` 是先存空条目再进编辑态的，
/// 这里查了就没法新建条目。
#[test]
fn missing_required_of_skips_entries_not_in_page() {
    let t = template();
    let page = Page::new("页", "零件数据");
    let fresh = Entry::new("新条目");
    assert!(page.missing_required_of(&fresh, &t).is_empty());
}

/// 动作块勾了必填也不算缺：值来自运行结果 / 别的块，永远不会有内容。
#[test]
fn missing_required_ignores_action_and_layout_blocks() {
    let mut t = template();
    for kind in [BlockKind::Script, BlockKind::CatiaMacro, BlockKind::Heading] {
        let name = kind.as_str().to_string();
        let mut block = BlockDef::new(&name, kind);
        block.required = true;
        t.blocks.push(block);
    }
    let mut page = Page::new("页", "零件数据");
    let mut entry = Entry::new("只填了名称的");
    entry.set("名称", json!("挡圈"));
    page.add(entry.clone());
    assert!(page.missing_required_of(&entry, &t).is_empty());
}

/// 列表标题：有标题用标题，没标题退到第一个有值的块。
#[test]
fn display_title_falls_back_to_first_block() {
    let t = template();
    let mut entry = Entry::new("");
    entry.set("名称", json!("六角头螺栓 M12×40"));
    assert_eq!(entry.display_title(Some(&t)), "六角头螺栓 M12×40");

    entry.title = "常青五金".to_string();
    assert_eq!(entry.display_title(Some(&t)), "常青五金");

    assert_eq!(Entry::new("").display_title(Some(&t)), "（空白条目）");
}

/// 行键：模板留空的表，按条目自己挑的那一列对行；模板定死了以模板为准。
#[test]
fn entry_key_column_follows_open_template() {
    let mut t = template();
    t.table.as_mut().unwrap().key_column.clear();
    let mut entry = Entry::new("M12");
    entry.key_column = "公差".to_string();
    assert_eq!(entry.table_key_column(Some(&t)), "公差");
    assert_eq!(
        entry.row_key(&json!({"公差": "±0.1", "规格代号": "M12"}), Some(&t)),
        "±0.1"
    );
    // 没挑 → 第一列
    entry.key_column.clear();
    assert_eq!(entry.table_key_column(Some(&t)), "规格代号");
    // 模板定死 → 条目挑的不管用
    t.table.as_mut().unwrap().key_column = "规格代号".to_string();
    entry.key_column = "公差".to_string();
    assert_eq!(entry.table_key_column(Some(&t)), "规格代号");
}

/// 存的字段名要稳定（页文件是给人也能读的）：`行键列`，没挑就不写。
#[test]
fn key_column_serializes_only_when_chosen() {
    let mut entry = Entry::new("M12");
    let text = serde_json::to_string(&entry).unwrap();
    assert!(!text.contains("行键列"));
    entry.key_column = "公差".to_string();
    let text = serde_json::to_string(&entry).unwrap();
    assert!(text.contains("\"行键列\":\"公差\""));
}

/// 列不固定：同一条模板下，两条数据可以各有各的列，互不影响。
#[test]
fn open_table_columns_live_per_entry() {
    let mut t = template();
    let def = t.table.as_mut().unwrap();
    def.open_columns = true;
    def.key_column.clear();
    // 模板这三列留着，但只是「新建条目时预填什么」

    // 这一条把列换成了供应商 / 单价
    let mut cheap = Entry::new("甲");
    cheap.table_columns = vec![ColumnDef::new("供应商"), ColumnDef::new("单价")];
    cheap.key_column = "供应商".to_string();

    // 那一条还留着初始列
    let plain = Entry::new("乙");

    let cheap_cols: Vec<_> = cheap
        .effective_columns(Some(&t))
        .into_iter()
        .map(|c| c.key)
        .collect();
    assert_eq!(cheap_cols, ["供应商", "单价"]);
    let plain_cols: Vec<_> = plain
        .effective_columns(Some(&t))
        .into_iter()
        .map(|c| c.key)
        .collect();
    assert_eq!(plain_cols, ["规格代号", "基本尺寸", "公差"]);

    // 行键跟着各自的列走
    assert_eq!(cheap.table_key_column(Some(&t)), "供应商");
    assert_eq!(plain.table_key_column(Some(&t)), "规格代号");

    // 模板把开关关回去 → 一律以模板的列为准，条目自己那份暂时用不上
    t.table.as_mut().unwrap().open_columns = false;
    t.table.as_mut().unwrap().key_column = "规格代号".to_string();
    let back: Vec<_> = cheap
        .effective_columns(Some(&t))
        .into_iter()
        .map(|c| c.key)
        .collect();
    assert_eq!(back, ["规格代号", "基本尺寸", "公差"]);
    assert_eq!(cheap.table_key_column(Some(&t)), "规格代号");
    // 但那两条数据本身没被改坏，开关打开又回来了
    assert_eq!(cheap.table_columns.len(), 2);
    assert!(plain.table_columns.is_empty());
}

/// 「表列」只在列不固定时才写进文件，老条目的格式不变。
#[test]
fn entry_columns_serialize_only_when_set() {
    let entry = Entry::new("M12");
    let text = serde_json::to_string(&entry).unwrap();
    assert!(!text.contains("表列"));

    let mut entry = Entry::new("M12");
    entry.table_columns = vec![ColumnDef::new("供应商")];
    let text = serde_json::to_string(&entry).unwrap();
    assert!(text.contains("\"表列\":["));
    assert!(text.contains("供应商"));
}

/// 更新版写的页面：读不进来，且报错要说清是哪一页、为什么。
#[test]
fn newer_format_is_refused() {
    let dir = std::env::temp_dir().join("carre-test-page-newer-version");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("未来页.json");
    let mut value = serde_json::to_value(Page::new("未来页", "零件数据")).unwrap();
    value["格式版本"] = json!(FORMAT_VERSION + 3);
    std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap()).unwrap();

    let err = load_page_from(&path).expect_err("更新版的页面不许读进来");
    assert!(err.contains("更新版"), "{err}");
    assert!(err.contains("未来页"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 存盘再读回：中文键名、块值、表数据都要原样。
#[test]
fn round_trips_through_file() {
    let dir = std::env::temp_dir().join("carre-test-page-roundtrip");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.json");

    let mut page = Page::new("供应商价目 2026", "零件数据");
    let mut entry = Entry::new("M12 · 常青");
    entry.set("名称", json!("六角头螺栓"));
    entry.set("示意图", json!(["a.png", "b.png"]));
    entry.table = Some(json!({"行": [{"规格代号": "M12"}]}));
    page.add(entry);
    save_page_to(&page, &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"模板\": \"零件数据\""));
    assert!(text.contains("\"更新时间\""));

    let back = load_page_from(&path).unwrap();
    assert_eq!(back.entries.len(), 1);
    assert_eq!(back.entries[0].title, "M12 · 常青");
    assert_eq!(back.entries[0].blocks.len(), 2);
    assert_eq!(
        crate::block::as_texts(back.entries[0].value("示意图")).len(),
        2
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 页面重名会互相覆盖文件，必须挡。
#[test]
fn duplicate_entry_ids_are_errors() {
    let mut page = Page::new("页", "模板");
    let mut a = Entry::new("甲");
    a.id = "same".to_string();
    let mut b = Entry::new("乙");
    b.id = "same".to_string();
    page.entries.push(a);
    page.entries.push(b);
    assert!(page.first_error().is_some());
}

/// 表的展示偏好（整栏 / 列宽 / 行高）记在条目上：没定就退回模板默认，
/// 定过就压过模板。这样同一张模板下每条数据能各摆各的。
#[test]
fn entry_table_display_overrides_template() {
    let t = template();
    let def = t.table.clone().unwrap();
    assert!(!def.full_width);

    // 没定过的条目：退回模板默认（非整栏、列宽/行高都是模板的 0）
    let plain = Entry::new("甲");
    assert!(!plain.table_full_width(&def));
    assert_eq!(plain.table_col_width(&def), def.default_col_width);
    assert_eq!(plain.table_row_height(&def), def.row_height);

    // 定过的条目：压过模板
    let mut big = Entry::new("乙");
    big.table_full_width = Some(true);
    big.table_col_width = 160.0;
    big.table_row_height = 36.0;
    assert!(big.table_full_width(&def));
    assert_eq!(big.table_col_width(&def), 160.0);
    assert_eq!(big.table_row_height(&def), 36.0);

    // 显式非整栏也能覆盖「模板整栏」
    let mut wide_def = def.clone();
    wide_def.full_width = true;
    let mut narrow = Entry::new("丙");
    narrow.table_full_width = Some(false);
    assert!(!narrow.table_full_width(&wide_def));
}

/// 「表整栏 / 表列宽 / 表行高」只在条目真的定过时才写进文件，老条目格式不变。
#[test]
fn entry_table_display_serializes_only_when_set() {
    let entry = Entry::new("M12");
    let text = serde_json::to_string(&entry).unwrap();
    assert!(!text.contains("表整栏"));
    assert!(!text.contains("表列宽"));
    assert!(!text.contains("表行高"));
    assert!(!text.contains("表对齐"));
    assert!(!text.contains("表自适应列宽"));

    let mut entry = Entry::new("M12");
    entry.table_full_width = Some(true);
    entry.table_col_width = 150.0;
    entry.table_row_height = 30.0;
    entry.table_align = Some(crate::template::TableAlign::Center);
    entry.table_auto_width = true;
    let text = serde_json::to_string(&entry).unwrap();
    assert!(text.contains("\"表整栏\":true"));
    assert!(text.contains("\"表列宽\":150.0"));
    assert!(text.contains("\"表行高\":30.0"));
    assert!(text.contains("\"表对齐\":\"居中\""));
    assert!(text.contains("\"表自适应列宽\":true"));
}

/// 内容对齐也是「条目定过压过模板」：没定跟模板，定了就跟条目。
#[test]
fn entry_table_align_overrides_template() {
    use crate::template::TableAlign;
    let t = template();
    let def = t.table.clone().unwrap();
    assert_eq!(def.align, TableAlign::Left);

    let plain = Entry::new("甲");
    assert_eq!(plain.table_align(&def), TableAlign::Left);

    let mut centered = Entry::new("乙");
    centered.table_align = Some(TableAlign::Center);
    assert_eq!(centered.table_align(&def), TableAlign::Center);

    // 模板改成居右，条目没定就跟着变
    let mut right_def = def.clone();
    right_def.align = TableAlign::Right;
    assert_eq!(plain.table_align(&right_def), TableAlign::Right);
    // 条目定过居中的，仍然居中
    assert_eq!(centered.table_align(&right_def), TableAlign::Center);
}
