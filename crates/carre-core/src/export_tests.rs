use super::*;
use crate::block::BlockDef;
use crate::template::{ColumnDef, TableDef};
use serde_json::json;

fn template() -> Template {
    let mut template = Template::blank("标准条文");
    template.blocks = vec![
        BlockDef::new("名称", BlockKind::Text),
        BlockDef::new("备注", BlockKind::LongText),
        BlockDef::new("示意图", BlockKind::Image),
        BlockDef::new("参考", BlockKind::Link),
    ];
    template
}

fn page_with(entry: Entry) -> Page {
    let mut page = Page::new("测试页", "标准条文");
    page.entries.push(entry);
    page
}

#[test]
fn exports_blocks_in_template_order() {
    let mut entry = Entry::new("");
    entry.set("名称", json!("挡圈"));
    entry.set("备注", json!("第一行\n第二行"));
    entry.set("参考", json!(["https://example.com/a"]));
    let text = export_markdown(&page_with(entry), Some(&template()), Path::new("C:/out"));
    assert!(text.contains("# 测试页"));
    assert!(text.contains("## 1. 挡圈"), "{text}");
    let name_at = text.find("**名称**：挡圈").expect("名称");
    let note_at = text.find("**备注**").expect("备注");
    assert!(name_at < note_at, "按模板顺序输出");
    assert!(text.contains("第一行\n第二行"), "{text}");
    assert!(text.contains("<https://example.com/a>"), "{text}");
}

#[test]
fn image_array_becomes_one_link_per_item() {
    // 真实数据里图片块是数组（可能一行一个，也可能数组元素本身多行）
    let mut entry = Entry::new("");
    entry.set("名称", json!("x"));
    entry.set(
        "示意图",
        json!(["C:/nope/a.png", "C:/nope/b.jpg\nC:/nope/c.png"]),
    );
    let text = export_markdown(&page_with(entry), Some(&template()), Path::new("C:/out"));
    assert_eq!(text.matches("文件不在").count(), 3, "{text}");
    assert!(!text.contains("、"), "不该把多张图拼成一行：{text}");
}

#[test]
fn missing_image_is_reported_not_faked() {
    let mut entry = Entry::new("");
    entry.set("名称", json!("x"));
    entry.set("示意图", json!(["C:/nope/not-there.png"]));
    let text = export_markdown(&page_with(entry), Some(&template()), Path::new("C:/out"));
    assert!(text.contains("文件不在"), "{text}");
}

/// 动作块在条目里存的是**配置**（`{复制:[…]}` / `{脚本:"x.py"}`），
/// 不是正文：导出里出现 JSON 就等于把内部结构印到 Word 上。
#[test]
fn action_block_overrides_never_leak_json() {
    let mut template = template();
    let mut copy = BlockDef::new("拷贝", BlockKind::Copy);
    copy.options = vec!["名称".to_string()];
    template.blocks.push(copy);
    let mut script = BlockDef::new("出图", BlockKind::Script);
    script.options = vec!["出图.py".to_string()];
    template.blocks.push(script);

    let mut entry = Entry::new("挡圈");
    entry.set("名称", json!("挡圈"));
    entry.set("拷贝", json!({"复制": ["名称"]}));
    entry.set("出图", json!({"脚本": "出图.py"}));

    let text = export_markdown(&page_with(entry), Some(&template), Path::new("C:/out"));
    assert!(!text.contains('{'), "导出里不该出现 JSON：{text}");
    assert!(!text.contains("复制"), "配置键不该进正文：{text}");
    assert!(text.contains("**名称**：挡圈"), "{text}");
}

/// 认不出的类型值是个对象时也照同一条规矩：宁可整块不写，也不印 JSON。
#[test]
fn unknown_kind_with_object_value_is_skipped() {
    let mut template = template();
    template
        .blocks
        .push(BlockDef::new("富文本", BlockKind::Unknown("富文本".into())));
    let mut entry = Entry::new("挡圈");
    entry.set("名称", json!("挡圈"));
    entry.set("富文本", json!({"段落": ["a", "b"]}));

    let text = export_markdown(&page_with(entry), Some(&template), Path::new("C:/out"));
    assert!(!text.contains('{'), "{text}");
    assert!(text.contains("**名称**：挡圈"), "{text}");
}

/// 知识工程是唯一「值本身是结构化数据」的块：导出成参数清单，不是 JSON。
#[test]
fn knowledge_block_becomes_parameter_list() {
    let mut template = template();
    template.blocks.push(BlockDef::new("参数", BlockKind::Kb));
    let mut entry = Entry::new("挡圈");
    entry.set("名称", json!("挡圈"));
    entry.set(
        "参数",
        json!({
            "读取时间": "2026-11-07 21:00",
            "零件": [{
                "文件名": "Q320.CATPart",
                "路径": "C:/nope",
                "参数": { "D": "32mm", "B": "3" }
            }]
        }),
    );

    let text = export_markdown(&page_with(entry), Some(&template), Path::new("C:/out"));
    assert!(text.contains("**Q320.CATPart**"), "{text}");
    assert!(text.contains("- D：32mm"), "{text}");
    assert!(text.contains("- B：3"), "{text}");
    assert!(!text.contains('{'), "不该出现 JSON：{text}");
    assert!(!text.contains("读取时间"), "读取时间不是内容：{text}");
}

#[test]
fn table_becomes_pipe_table() {
    let mut template = template();
    let mut table = TableDef {
        key: "尺寸".to_string(),
        ..TableDef::default()
    };
    table.columns = vec![
        ColumnDef {
            key: "规格".to_string(),
            header: vec!["规格".to_string()],
            ..ColumnDef::default()
        },
        ColumnDef {
            key: "s".to_string(),
            header: vec!["对边".to_string(), "s max".to_string()],
            unit: "mm".to_string(),
            ..ColumnDef::default()
        },
    ];
    template.table = Some(table);

    let mut entry = Entry::new("");
    entry.set("名称", json!("x"));
    entry.table = Some(json!({"行": [{"规格": "M6", "s": "10"}]}));
    let text = export_markdown(&page_with(entry), Some(&template), Path::new("C:/out"));
    assert!(text.contains("| 规格 | 对边 s max（mm） |"), "{text}");
    assert!(text.contains("| M6 | 10 |"), "{text}");
}

#[test]
fn orphans_are_listed_not_dropped() {
    let mut entry = Entry::new("");
    entry.set("旧字段", json!("留着"));
    let text = export_markdown(&page_with(entry), Some(&template()), Path::new("C:/out"));
    assert!(text.contains("模板里没有的字段"), "{text}");
    assert!(text.contains("旧字段：留着"), "{text}");
}

#[test]
fn empty_page_says_so() {
    let page = Page::new("空页", "");
    let text = export_markdown(&page, None, Path::new("C:/out"));
    assert!(text.contains("还没有条目"), "{text}");
}

/// 导出的 JSON 要能原样读回来：条目、块值、表、模板快照一个都不能少。
#[test]
fn json_export_reads_back() {
    let mut template = template();
    template.unit = "mm".to_string();
    let mut entry = Entry::new("M12 螺栓");
    entry.set("名称", json!("六角头螺栓"));
    entry.set("示意图", json!(["pages/media/p/a.png"]));
    entry.table = Some(json!({"行": [{"规格": "M12", "s": 18}]}));
    let page = page_with(entry);

    let text = export_json(&page, Some(&template)).expect("导出");
    assert!(text.contains("\"格式\": \"carre-page\""), "{text}");
    assert!(text.contains("\"模板\""), "{text}");

    let back = read_import(&text).expect("读回");
    assert_eq!(back.page.title(), "测试页");
    assert_eq!(back.page.entries.len(), 1);
    assert_eq!(back.page.entries[0].title, "M12 螺栓");
    assert_eq!(
        crate::block::as_texts(back.page.entries[0].value("示意图")),
        vec!["pages/media/p/a.png".to_string()]
    );
    assert!(back.page.entries[0].table.is_some());
    // 模板快照带回来了（没有它，导到别的机器上就只剩字段键）
    let snapshot = back.template.expect("模板快照");
    assert_eq!(snapshot.blocks.len(), template.blocks.len());
    assert_eq!(snapshot.unit, "mm");
}

/// 直接喂一个页面文件也能导入（不带外层信封）。
#[test]
fn plain_page_file_is_accepted() {
    let mut page = Page::new("裸页面", "模板甲");
    page.add(Entry::new("甲"));
    let text = serde_json::to_string_pretty(&page).unwrap();
    let back = read_import(&text).expect("裸页面");
    assert_eq!(back.page.title(), "裸页面");
    assert_eq!(back.page.entries.len(), 1);
    assert!(back.template.is_none());
}

/// 单条目导出 → 读回，字段、块值、表都要在。
#[test]
fn single_entry_round_trips() {
    let mut template = template();
    template.unit = "mm".to_string();
    let mut entry = Entry::new("M12 螺栓");
    entry.set("名称", json!("六角头螺栓"));
    entry.table = Some(json!({"行": [{"规格": "M12", "s": 18}]}));

    let text = export_single_entry(&entry, Some(&template)).expect("导出单条");
    assert!(text.contains("\"格式\": \"carre-entry\""), "{text}");

    let (back, snapshot) = read_entry_import(&text).expect("读回单条");
    assert_eq!(back.title, "M12 螺栓");
    assert_eq!(
        crate::block::as_texts(back.value("名称")),
        vec!["六角头螺栓".to_string()]
    );
    assert!(back.table.is_some());
    let snapshot = snapshot.expect("模板快照");
    assert_eq!(snapshot.unit, "mm");
}

/// 裸条目（不带信封）也能读回单条。
#[test]
fn bare_entry_is_accepted() {
    let mut entry = Entry::new("裸条目");
    entry.set("名称", json!("x"));
    let text = serde_json::to_string_pretty(&entry).unwrap();
    let (back, template) = read_entry_import(&text).expect("裸条目");
    assert_eq!(back.title, "裸条目");
    assert!(template.is_none());
}

/// 单条目并进页：新条目加进来、重复的跳过。
#[test]
fn single_entry_merge_dedupes() {
    let mut page = Page::new("页", "模板");
    let mut a = Entry::new("甲");
    a.set("名称", json!("六角"));
    page.add(a.clone());

    let report = merge_entry_into_page(&mut page, &a);
    assert_eq!(report.added, 0, "同一条不能重复加");
    assert_eq!(report.skipped, 1);

    let mut b = Entry::new("乙");
    b.set("名称", json!("垫片"));
    let report = merge_entry_into_page(&mut page, &b);
    assert_eq!(report.added, 1);
    assert_eq!(page.entries.len(), 2);
}

/// 别的格式的文件要明确拒绝，别猜着导进来一半。
#[test]
fn foreign_format_is_rejected() {
    let err = read_import("{\"格式\": \"something-else\"}").expect_err("该拒绝");
    assert!(err.contains("不是 CarRe 页面数据"), "{err}");
    assert!(read_import("不是 json").is_err());
}

/// 相同内容（同指纹）的条目要能被查出来，供「覆盖还是跳过」问话。
#[test]
fn duplicate_positions_finds_same_content() {
    let mut a = Entry::new("挡圈");
    a.set("名称", json!("挡圈"));
    let mut b = Entry::new("挡圈");
    b.set("名称", json!("挡圈")); // 标题和块都一样，id 不同

    let page = page_with(a.clone());
    let positions = duplicate_positions(&page, &b);
    assert_eq!(positions, vec![0], "内容相同就该判成撞车");
}

/// 同 id 也算撞车（哪怕内容改过）。
#[test]
fn duplicate_positions_finds_same_id() {
    let mut a = Entry::new("甲");
    a.id = "same".to_string();
    let mut b = Entry::new("乙");
    b.id = "same".to_string();
    b.set("名称", json!("完全不同"));

    let page = page_with(a);
    let positions = duplicate_positions(&page, &b);
    assert_eq!(positions, vec![0], "同 id 就是同一条");
}

/// 内容不同、id 不同就不算撞车。
#[test]
fn duplicate_positions_empty_when_distinct() {
    let mut a = Entry::new("甲");
    a.set("名称", json!("挡圈"));
    let mut b = Entry::new("乙");
    b.set("名称", json!("垫片"));

    let page = page_with(a);
    assert!(duplicate_positions(&page, &b).is_empty());
}

/// BOM 清单导出成表格，带序号和合计；名称里的竖线要转义，否则整张表错位。
#[test]
fn bom_renders_as_a_table_with_a_total() {
    let value = json!({"产品":"总成.CATProduct","零件":[
        {"零件号":"Q1","名称":"螺栓|长","数量":2},
        {"零件号":"Q2","名称":"垫圈","数量":1}
    ]});
    let text = render_bom(&value).expect("有零件就该导出");
    assert!(text.contains("| 1 | Q1 | 螺栓\\|长 | 2 |"), "{text}");
    assert!(text.contains("合计：2 个品种 · 3 件"), "{text}");
}

/// 空清单不出一个空表头（导出稿里只剩一行「物料清单」很傻）。
#[test]
fn bom_without_parts_writes_nothing() {
    assert!(render_bom(&json!({"零件":[]})).is_none());
    assert!(render_bom(&json!({})).is_none());
}

#[test]
fn harness3d_renders_a_tree_table_with_rolled_up_lengths() {
    let value: Value = serde_json::from_str(
        r#"{"产品":"Harness.CATProduct","结构":[{
        "层级":"几何线束","零件号":"GB-01","名称":"Geometrical Bundle1",
        "直径":"","创造模式":"","弯曲半径":"","长度":"150 mm","灵活度":"",
        "子项":[{
            "层级":"多分支","零件号":"MB-01","名称":"Multi-Branchable1",
            "直径":"","创造模式":"","弯曲半径":"","长度":"150 mm","灵活度":"",
            "子项":[{
                "层级":"分支","零件号":"","名称":"Branchable1",
                "直径":"","创造模式":"","弯曲半径":"","长度":"150 mm","灵活度":"",
                "子项":[{
                    "层级":"束段","零件号":"","名称":"Bundle Segment1.1",
                    "直径":"8 mm","创造模式":"Slack","弯曲半径":"24 mm","长度":"150 mm","灵活度":"3",
                    "子项":[]
                }]
            }]
        }]
    }]}"#,
    )
    .expect("valid json");
    let text = render_harness3d(&value).expect("有结构就该导出");
    assert!(text.contains("### 三维线束"), "{text}");
    assert!(text.contains("| 几何线束 |"), "{text}");
    assert!(text.contains("| 束段 | &nbsp;&nbsp;&nbsp;&nbsp;└  |"), "{text}");
    assert!(text.contains("| 8 mm | Slack | 24 mm | 150 mm | 3 |"), "{text}");
}

#[test]
fn harness3d_without_structure_writes_nothing() {
    assert!(render_harness3d(&json!({"结构":[]})).is_none());
    assert!(render_harness3d(&json!({})).is_none());
}
