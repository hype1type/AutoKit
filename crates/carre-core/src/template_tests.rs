use super::*;

fn sample() -> Template {
    Template::from_starter("六角头螺栓 · 基本尺寸", Starter::Part)
}

/// 重键是最容易毁数据的一种错（后写的块会盖掉先写的值），必须挡住。
#[test]
fn duplicate_keys_are_errors() {
    let mut t = sample();
    t.add_block(BlockKind::Text);
    t.blocks.last_mut().unwrap().key = "名称".to_string();
    let problems = t.validate();
    assert!(problems
        .iter()
        .any(|p| p.is_error() && p.text.contains("重复")));
    assert!(t.first_error().is_some());
}

/// 没写显示名只是提醒，不挡保存（模板可以边用边完善）。
#[test]
fn blank_label_is_only_a_warning() {
    let mut t = sample();
    t.blocks[0].label.clear();
    let problems = t.validate();
    assert!(problems.iter().all(|p| !p.is_error()));
    assert!(problems.iter().any(|p| p.text.contains("显示名")));
}

/// 行键列不在列里 → 规格行永远匹配不上，属于会毁数据，挡保存。
#[test]
fn key_column_must_exist() {
    let mut t = sample();
    t.table.as_mut().unwrap().key_column = "不存在的列".to_string();
    assert!(t.first_error().is_some());
}

/// 行键列可以留空：那是「不固定的表」，建条目时再挑一列 —— 只提醒，不挡保存。
#[test]
fn key_column_may_stay_open() {
    let mut t = sample();
    t.table.as_mut().unwrap().key_column.clear();
    assert!(!t.validate().iter().any(Problem::is_error));
    assert!(t.validate().iter().any(|p| p.text.contains("行键列")));
    // 实际对行时：条目挑的优先，没挑退回第一列
    let table = t.table.as_mut().unwrap();
    assert_eq!(table.effective_key_column("公差"), "公差");
    assert_eq!(table.effective_key_column(""), "规格代号");
    // 模板定死了就不许条目改
    table.key_column = "规格代号".to_string();
    assert_eq!(table.effective_key_column("公差"), "规格代号");
}

/// 列不固定：模板一列都不写也合法（列留给条目自己定），行键一律不算定死。
#[test]
fn open_columns_needs_no_column_list() {
    let mut t = sample();
    {
        let table = t.table.as_mut().unwrap();
        table.open_columns = true;
        table.key_column.clear();
        table.columns.clear();
    }
    // 没有列、没有行键，但保存不该被挡
    assert!(!t.validate().iter().any(Problem::is_error));
    assert!(!t.table.as_ref().unwrap().key_fixed());

    // 模板里残留一个行键也只是提醒：列都在条目里，那个名字未必存在
    t.table.as_mut().unwrap().key_column = "规格代号".to_string();
    assert!(!t.table.as_ref().unwrap().key_fixed());
    assert!(t
        .validate()
        .iter()
        .any(|p| p.text.contains("行键在每条数据里挑")));
}

/// 「列不固定」只在开着的时候写进文件，老模板的格式一个字节都不变。
#[test]
fn open_columns_serializes_only_when_on() {
    let t = sample();
    let text = serde_json::to_string(&t.table.unwrap()).unwrap();
    assert!(!text.contains("列不固定"));

    let mut t = sample();
    t.table.as_mut().unwrap().open_columns = true;
    let text = serde_json::to_string(&t.table.unwrap()).unwrap();
    assert!(text.contains("\"列不固定\":true"));
}

/// 自动起的键要绕开已有的：连加三个「正文」应得到 正文 / 正文2 / 正文3。
#[test]
fn unique_keys_count_up() {
    let mut t = Template::blank("t");
    t.add_block(BlockKind::LongText);
    t.add_block(BlockKind::LongText);
    t.add_block(BlockKind::LongText);
    let keys: Vec<_> = t.blocks.iter().map(|b| b.key.as_str()).collect();
    assert_eq!(keys, ["正文", "正文2", "正文3"]);
}

/// 移动块：越界要夹住，原地不动返回 false。
#[test]
fn move_block_clamps() {
    let mut t = Template::blank("t");
    t.add_block(BlockKind::Text);
    t.add_block(BlockKind::Text);
    t.add_block(BlockKind::Text);
    let first = t.blocks[0].key.clone();
    assert!(t.move_block(0, 99));
    assert_eq!(t.blocks.last().unwrap().key, first);
    assert!(!t.move_block(1, 1));
    assert!(!t.move_block(9, 0));
}

/// 文件名里的非法字符要换掉，且不能靠 `.` 开头或结尾溜出目录。
#[test]
fn safe_names() {
    assert_eq!(safe_name("a/b:c").unwrap(), "a_b_c");
    assert_eq!(safe_name("  名称...  ").unwrap(), "名称");
    assert!(safe_name("../etc/passwd").is_err()); // 开头两个点
    assert!(safe_name("   ").is_err());
    assert_eq!(safe_name("CON").unwrap(), "CON_");
}

/// 模板存进去再读出来要一模一样（中文键名、表列都不许变形）。
#[test]
fn round_trips_through_file() {
    let dir = std::env::temp_dir().join("carre-test-template-roundtrip");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.json");
    let mut t = sample();
    t.blocks[1].options = vec!["8.8".into(), "10.9".into()];
    t.blocks[1].kind = BlockKind::Select;
    save_template_to(&t, &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"行键列\": \"规格代号\""));
    assert!(text.contains("\"占宽\": \"整栏\""));

    let back = load_template_from(&path).unwrap();
    assert_eq!(back.name, t.name);
    assert_eq!(back.blocks.len(), t.blocks.len());
    assert_eq!(back.blocks[1].kind, BlockKind::Select);
    assert_eq!(back.blocks[1].options, ["8.8", "10.9"]);
    assert_eq!(back.table.unwrap().columns.len(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 老模板（宽度只出现 `半栏` / `整栏`）读进来再存回去，**文本一字不差**。
///
/// 12 栏栅格上线后存量模板不需要任何迁移脚本：宽度字段读写都兼容老词，
/// 用户没拖过的模板重存一遍也和原来一样（git 里不会冒出满屏 diff）。
#[test]
fn old_widths_survive_a_rewrite_untouched() {
    let dir = std::env::temp_dir().join("carre-test-template-old-width");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("老模板.json");

    // 手写一份「升级前」的模板：宽度全是老词
    let mut value = serde_json::to_value(sample()).unwrap();
    value["块"][0]["占宽"] = json!("半栏");
    value["块"][1]["占宽"] = json!("整栏");
    let before = serde_json::to_string_pretty(&value).unwrap();
    std::fs::write(&path, &before).unwrap();

    let back = load_template_from(&path).unwrap();
    assert_eq!(back.blocks[0].width.cols(), 6);
    assert_eq!(back.blocks[1].width.cols(), 12);

    save_template_to(&back, &path).unwrap();
    let after = std::fs::read_to_string(&path).unwrap();
    // 文件末尾会补一个换行（写文件的惯例），其余必须一字不差
    assert_eq!(
        after.trim_end(),
        before.trim_end(),
        "老模板重存后内容应该完全没变"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 更新版写的模板：读不进来，而且要说清原因。
///
/// 这条守的是数据安全：读不进来 = 不会被保存时降级写回（serde 会默默丢掉
/// 不认识的字段，那才是真正的丢数据）。
#[test]
fn newer_format_is_refused_not_silently_downgraded() {
    let dir = std::env::temp_dir().join("carre-test-template-newer-version");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("未来模板.json");
    let mut value = serde_json::to_value(sample()).unwrap();
    value["格式版本"] = json!(FORMAT_VERSION + 7);
    value["未来字段"] = json!("别把我弄丢");
    std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap()).unwrap();

    let err = load_template_from(&path).expect_err("更新版的模板不许读进来");
    assert!(err.contains("更新版"), "{err}");
    // 报错点名用文件里的 `名称`（有就用它，没有才退回文件名）
    assert!(err.contains(&sample().name), "报错要说清是哪个模板：{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 现有零件规格的 `表` 结构要能直接当模板的列定义 —— 迁移存量数据靠它。
#[test]
fn table_def_reads_existing_spec_shape() {
    let value = json!({
        "键": "尺寸",
        "行键列": "规格代号",
        "列": [
            {"键": "规格代号", "表头": ["规格"]},
            {"键": "s", "表头": ["对边", "s max"], "单位": "mm", "宽度": 80}
        ],
        "行": [{"规格代号": "M12"}]
    });
    let table = TableDef::from_json(&value).unwrap();
    assert_eq!(table.key_column, "规格代号");
    assert_eq!(table.columns.len(), 2);
    assert_eq!(table.columns[1].header_text(), "对边 s max");
    // 转回去仍能被 specs 读：列键与表头都在
    let back = table.to_json();
    assert_eq!(back["行键列"], "规格代号");
    assert_eq!(back["列"][1]["宽度"], 80.0);
}

/// 空模板不该过一个有用模板的校验，但也不该报错。
#[test]
fn blank_template_is_legal() {
    let t = Template::blank("空白");
    assert!(t.first_error().is_none());
    assert!(t.validate().is_empty());
}

/// 锁定的模板：内容没变可以原样重写，改了就必须拒。
#[test]
fn locked_template_refuses_content_change() {
    let dir = std::env::temp_dir().join("carre-test-template-locked");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("页.json");

    let mut t = Template::from_starter("工具页模板", Starter::Part);
    t.locked = true;
    save_template_to(&t, &path).unwrap();

    // 原样再写一次：允许（load→比较→写）
    let existing = load_template_from(&path).unwrap();
    assert!(existing.locked);
    assert!(existing.same_content(&t));

    // 改了块：内容变了
    let mut changed = t.clone();
    changed.add_block(BlockKind::Text);
    assert!(!existing.same_content(&changed));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 排版块有键（会自动起名），但不进录入、也不该占数据键。
#[test]
fn layout_blocks_get_defaults() {
    let mut t = Template::blank("t");
    let index = t.add_block(BlockKind::Heading);
    assert_eq!(t.blocks[index].kind, BlockKind::Heading);
    assert!(t.blocks[index].bold);
    assert!(t.blocks[index].key.contains("小标题"));
    assert!(!t.blocks[index].is_input());
}

/// 加一个「组合块」：键和显示名都用统一类型名，旧预设自带子块时仍原样保留。
#[test]
fn group_block_comes_with_preset_subs() {
    use crate::block::GroupPreset;
    let mut t = Template::blank("t");
    let index = t.add_block(BlockKind::Group(GroupPreset::Select));
    assert_eq!(t.blocks[index].key, "组合块");
    assert_eq!(t.blocks[index].label, "组合块");
    assert!(!t.blocks[index].sub.is_empty());
    assert!(t.blocks[index].sub.iter().any(|b| b.key == "件号"));
    assert!(t.blocks[index].width == BlockWidth::FULL);
    assert!(
        t.validate().iter().all(|p| !p.is_error()),
        "出厂预设不该有挡保存的问题：{:?}",
        t.validate()
    );
}

/// 新模板里直接加「组合块」是空的，子字段由模板自己往里配。
#[test]
fn plain_group_has_no_preset_subs() {
    use crate::block::GroupPreset;
    let mut t = Template::blank("t");
    let index = t.add_block(BlockKind::Group(GroupPreset::Plain));
    assert_eq!(t.blocks[index].key, "组合块");
    assert!(t.blocks[index].sub.is_empty());
}

/// 组里两个同名字段 → 挡保存（后写的会盖掉先写的）。
#[test]
fn duplicate_sub_keys_are_errors() {
    use crate::block::GroupPreset;
    let mut t = Template::blank("t");
    let index = t.add_block(BlockKind::Group(GroupPreset::Plain));
    t.blocks[index]
        .sub
        .push(BlockDef::new("件号", BlockKind::Text));
    t.blocks[index]
        .sub
        .push(BlockDef::new("件号", BlockKind::Text));
    let problems = t.validate();
    assert!(
        problems
            .iter()
            .any(|p| p.is_error() && p.text.contains("两个字段")),
        "{problems:?}"
    );
}

/// 组里塞表格 / 再套组 → 挡保存（渲染与打印都靠「组里只有录入型」这个前提）。
#[test]
fn nested_group_or_table_is_an_error() {
    use crate::block::GroupPreset;
    let mut t = Template::blank("t");
    let index = t.add_block(BlockKind::Group(GroupPreset::Plain));
    t.blocks[index]
        .sub
        .push(BlockDef::new("内表", BlockKind::Table));
    let problems = t.validate();
    assert!(
        problems
            .iter()
            .any(|p| p.is_error() && p.text.contains("只放录入型")),
        "{problems:?}"
    );
}
