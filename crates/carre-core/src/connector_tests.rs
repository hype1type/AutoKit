use super::*;

fn dj(model: &str) -> Parsed {
    parse(model, Rule::Dj)
}

/// 某一段（字段名）的 (原文, 含义)；没有这段就是两个空串。
fn seg(parsed: &Parsed, field: &str) -> (String, String) {
    parsed
        .segments
        .iter()
        .find(|segment| segment.field == field)
        .map(|segment| (segment.text.clone(), segment.meaning.clone()))
        .unwrap_or_default()
}

/// 文档里的完整例子：DJ621—E6.3B/BS2—H。
#[test]
fn parses_full_terminal_number() {
    let parsed = dj("DJ621—E6.3B/BS2—H");

    assert_eq!(parsed.kind, "term");
    assert_eq!(parsed.rule, "dj");
    assert_eq!(parsed.confidence, 90);
    assert_eq!(
        seg(&parsed, "产品代号"),
        ("DJ".into(), "插接件（护套 / 端子）".into())
    );
    assert_eq!(seg(&parsed, "分类号"), ("6".into(), "片形".into()));
    assert_eq!(seg(&parsed, "分组号"), ("2".into(), "插座".into()));
    assert_eq!(seg(&parsed, "设计序号"), ("1".into(), "".into()));
    assert_eq!(seg(&parsed, "型式代号").1, "E 型");
    // 规格段不给解释文字：单位随分类变，硬写一句会把色块撑开，也容易说过头
    assert_eq!(seg(&parsed, "规格代号"), ("6.3".into(), "".into()));
    assert_eq!(seg(&parsed, "适应导线").1, "16 号 · 1.0/1.31/1.5 mm²");
    assert_eq!(seg(&parsed, "材质").1, "黄铜");
    assert_eq!(seg(&parsed, "包装").1, "链式");
    assert_eq!(seg(&parsed, "表面处理").1, "镀锡");
    assert_eq!(seg(&parsed, "特殊标记").1, "横排");
    assert!(parsed.notes.is_empty(), "{:?}", parsed.notes);
    assert_eq!(parsed.title, "片形插座 · E 型 · 6.3 · 黄铜");
}

/// 注 1：黄铜 / 单粒 / 酸洗 时「/」后面可以不写 —— 不写就是原型件，不是缺字段。
#[test]
fn omitted_material_block_means_prototype() {
    let parsed = dj("DJ621-E6.3B");

    assert_eq!(parsed.kind, "term");
    assert_eq!(parsed.confidence, 80, "省略材质段只该小扣，不该判成认不出");
    assert_eq!(seg(&parsed, "材质").0, "");
    assert!(
        parsed.notes.iter().any(|note| note.contains("原型件")),
        "{:?}",
        parsed.notes
    );
}

/// 只写到设计序号：认得系列，但没有规格。
#[test]
fn head_only_still_gives_series() {
    let parsed = dj("DJ621");
    assert_eq!(parsed.kind, "term");
    assert_eq!(parsed.confidence, 80);
    assert_eq!(parsed.spec_key, "", "没有规格就不许给去重键");
    assert_eq!(parsed.title, "片形插座");
}

/// 分类号两边都不是（端子 2/4/6/8、护套 3/7）→ 认不出，且要把两套都列出来。
#[test]
fn unknown_category_lists_both_grammars() {
    let parsed = dj("DJ521-1.5-11");

    assert_eq!(parsed.kind, "unknown");
    assert_eq!(parsed.confidence, 20);
    assert!(parsed.spec_key.is_empty());
    let note = parsed.notes.join(" ");
    assert!(note.contains("7 扁平"), "{note}");
    assert!(note.contains("3 圆柱形"), "{note}");
    // 错的那一段要标红，界面才画得出位置
    assert!(parsed
        .segments
        .iter()
        .any(|segment| segment.text == "5" && !segment.ok));
}

// ─────────────────────────── 护套 ───────────────────────────

/// 护套：`DJ7011-6.3-21` = 1 孔、6.3 mm、插座护套（母端）。
#[test]
fn parses_housing_flat_socket() {
    let parsed = dj("DJ7011-6.3-21");

    assert_eq!(parsed.kind, "housing");
    assert_eq!(parsed.confidence, 90);
    assert_eq!(seg(&parsed, "分类号"), ("7".into(), "扁平护套".into()));
    assert_eq!(seg(&parsed, "孔数"), ("01".into(), "1 孔".into()));
    assert_eq!(seg(&parsed, "设计序号").0, "1");
    assert_eq!(seg(&parsed, "规格").0, "6.3");
    assert_eq!(seg(&parsed, "配用代号①"), ("2".into(), "插座".into()));
    assert_eq!(seg(&parsed, "配用代号②"), ("1".into(), "护套".into()));
    assert_eq!(parsed.title, "扁平护套 · 1 孔 · 6.3 mm · 插座护套（母端）");
    assert!(parsed.notes.is_empty(), "{:?}", parsed.notes);
}

/// 实际在用的那种：`DJ7021-1.5-11` = 2 孔、1.5 mm（060 系列）、插头护套。
#[test]
fn parses_housing_two_pin_plug() {
    let parsed = dj("DJ7021-1.5-11");

    assert_eq!(parsed.kind, "housing");
    assert_eq!(seg(&parsed, "孔数").1, "2 孔");
    assert_eq!(seg(&parsed, "规格"), ("1.5".into(), "060 系列".into()));
    assert_eq!(seg(&parsed, "配用代号①").1, "插头");
    assert_eq!(parsed.spec_key, "DJH-702-1-1.5-11");
    assert!(parsed.notes.is_empty(), "{:?}", parsed.notes);
}

/// 用途代号只在特定位置才写：`DJD704-1.8-11` = 灯用、4 孔、1.8 mm（070）、插头。
#[test]
fn housing_application_and_series() {
    let parsed = dj("DJD704-1.8-11");

    assert_eq!(parsed.kind, "housing");
    assert_eq!(seg(&parsed, "用途"), ("D".into(), "灯".into()));
    assert_eq!(seg(&parsed, "孔数").1, "4 孔");
    assert_eq!(seg(&parsed, "规格").1, "070 系列");
    assert!(
        parsed.title.starts_with("灯用 · 扁平护套"),
        "{}",
        parsed.title
    );
}

/// 分类 3 = 圆柱形护套。
#[test]
fn housing_round_sheath() {
    let parsed = dj("DJ3011-1.5-21");
    assert_eq!(parsed.kind, "housing");
    assert_eq!(seg(&parsed, "分类号").1, "圆柱形护套");
}

/// 配用第二位不是「护套」时，这条是附件，不是护套本体。
#[test]
fn housing_accessory_is_flagged() {
    let parsed = dj("DJ7021-1.5-23");
    assert_eq!(seg(&parsed, "配用代号②").1, "密封圈");
    assert!(parsed.notes.join(" ").contains("附件"));
}

/// 两份资料对不上的位（2 / 4 / 5）：两种说法都报，不替用户选。
#[test]
fn housing_alloc_conflict_is_reported() {
    let parsed = dj("DJ7021-1.5-22");
    assert_eq!(seg(&parsed, "配用代号②").1, "端子锁");
    let note = parsed.notes.join(" ");
    assert!(note.contains("密封塞"), "{note}");
    assert!(note.contains("核对"), "{note}");
}

/// 变形代号：按位置读，并且明说这是位置推断、要拿实物核。
#[test]
fn housing_deform_code_is_positional() {
    let parsed = dj("DJ7011A-6.3-11");
    assert_eq!(seg(&parsed, "变形代号").0, "A");
    assert!(parsed.notes.join(" ").contains("实物核对"));
}

/// 护套缺插片宽 → 给空键，别拿它去合并。
#[test]
fn housing_without_spec_has_no_key() {
    let parsed = dj("DJ7021");
    assert_eq!(parsed.kind, "housing");
    assert_eq!(parsed.spec_key, "");
    assert!(parsed.notes.join(" ").contains("插片宽度"));
}

/// 护套 / 附件是另一套编号，文档里表是空的 —— 不硬解。
#[test]
fn other_product_prefix_is_not_forced() {
    let parsed = dj("DWJ-1");
    assert_eq!(parsed.kind, "unknown");
    assert_eq!(seg(&parsed, "产品代号"), ("DWJ".into(), "定位夹".into()));
    assert!(parsed.notes.join(" ").contains("另一类件"));
}

/// 全角、小写、空格、各种破折号都该收成同一个写法。
#[test]
fn normalizes_width_case_and_dashes() {
    let a = dj("dj621－E6.3b／BS2－h");
    let b = dj("DJ621-E6.3B/BS2-H");
    assert_eq!(a.normalized, b.normalized);
    assert_eq!(a.spec_key, b.spec_key);
    assert_eq!(a.segments.len(), b.segments.len());
    // 原文回显不跟着改：用户看到的是他自己打的那串
    assert_eq!(a.input, "dj621－E6.3b／BS2－h");
}

/// 特殊标记 Z = 直排。
#[test]
fn mark_z_is_straight_row() {
    let parsed = dj("DJ621-E6.3B/BS2-Z");
    assert_eq!(seg(&parsed, "特殊标记"), ("Z".into(), "直排".into()));
    assert_eq!(parsed.kind, "term");
}

/// 表里没有的特殊标记：标红 + 说明，但其余段照常解析。
#[test]
fn unknown_mark_keeps_the_rest() {
    let parsed = dj("DJ621-E6.3B/BS2-X");
    assert_eq!(seg(&parsed, "特殊标记").0, "X");
    assert!(
        !parsed
            .segments
            .iter()
            .find(|s| s.field == "特殊标记")
            .unwrap()
            .ok
    );
    assert_eq!(parsed.kind, "unknown", "有一段没对上，整条就别算能用了");
    assert_eq!(seg(&parsed, "材质").1, "黄铜", "别的段不该被连坐");
}

/// 表面处理不是 0~7 的末位数字：不猜它是镀层。
#[test]
fn non_plating_tail_is_not_guessed() {
    let parsed = dj("DJ621-E6.3B/BS9");
    assert_eq!(seg(&parsed, "表面处理").0, "");
    assert!(parsed.notes.join(" ").contains("表面处理"));
}

/// 规格不是数字 → 标红，别硬塞。
#[test]
fn non_numeric_spec_is_flagged() {
    let parsed = dj("DJ621-EB/BS2");
    let spec = parsed
        .segments
        .iter()
        .find(|s| s.field == "规格代号")
        .unwrap();
    assert!(!spec.ok);
    assert!(parsed.notes.join(" ").contains("规格"));
}

/// 设计序号可以多位（`DJ6211` = 分类 6 / 分组 2 / 设计序号 11）。
#[test]
fn serial_can_have_more_digits() {
    let parsed = dj("DJ6211-E6.3B/BS2-H");
    assert_eq!(seg(&parsed, "设计序号"), ("11".into(), "".into()));
    assert_eq!(seg(&parsed, "分类号").1, "片形");
}

/// 分组号非法：继续解，但整条降级为「待确认」。
#[test]
fn invalid_group_is_flagged_but_continues() {
    let parsed = dj("DJ691-E6.3B/BS2-H");
    assert_eq!(seg(&parsed, "分组号").0, "9");
    assert_eq!(seg(&parsed, "材质").1, "黄铜");
    assert_eq!(parsed.kind, "unknown");
    assert_eq!(parsed.confidence, 60);
}

/// 去重键：材质 / 包装 / 镀层 / 标记都不参与 —— 那是同一规格的不同变体。
#[test]
fn spec_key_ignores_variants() {
    let tin = dj("DJ621-E6.3B/BS2-H");
    let silver = dj("DJ621-E6.3B/BS3-Z");
    let phosphor = dj("DJ621-E6.3B/PS2-H");
    assert!(!tin.spec_key.is_empty());
    assert_eq!(tin.spec_key, silver.spec_key);
    assert_eq!(tin.spec_key, phosphor.spec_key);
    // 规格变了就是另一条
    assert_ne!(tin.spec_key, dj("DJ621-E3.5B/BS2-H").spec_key);
}

/// 多行文本：空行跳过，Excel 粘过来带名称列也只认型号。
#[test]
fn parse_lines_skips_blanks_and_name_column() {
    let list = parse_lines("DJ621-E6.3B/BS2-H\t6.3 插片插座\n\n  \nDJ621\n", Rule::Auto);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].input, "DJ621-E6.3B/BS2-H");
    assert_eq!(list[0].kind, "term");
    assert_eq!(list[1].input, "DJ621");
}

/// 自动：DJ 能认就用 DJ；认不出时把原因留在 notes 里（不装成解析成功）。
///
/// 但**只留这条型号自己的原因**：「自动只试了 DJ 一套规则」是规则集的说明，
/// 每条认不出的型号都挂一遍就是噪音（界面上同一句话重复 N 次），它属于工具栏。
#[test]
fn auto_falls_back_to_unknown_with_reason() {
    let ok = parse("DJ621-E6.3B/BS2-H", Rule::Auto);
    assert_eq!(ok.rule, "dj");
    assert_eq!(ok.kind, "term");

    let bad = parse("1-172165-2", Rule::Auto);
    assert_eq!(bad.kind, "unknown");
    assert_eq!(bad.confidence, 20);
    assert!(
        bad.notes.join(" ").contains("开头不是已知的产品代号"),
        "{:?}",
        bad.notes
    );
    assert!(
        !bad.notes.join(" ").contains("只试了 DJ"),
        "规则集说明不该挂在每条结果上：{:?}",
        bad.notes
    );
}

/// 还没实现的规则要说「没做」，不能假装解析过。
#[test]
fn unimplemented_rules_say_so() {
    let amp = parse("1-172165-2", Rule::Amp);
    assert_eq!(amp.kind, "unknown");
    assert_eq!(amp.rule, "amp");
    assert!(amp.notes.join(" ").contains("还没做"));

    let other = parse("XYZ-1", Rule::Other);
    assert_eq!(other.rule, "other");
    assert!(other.notes.join(" ").contains("还没做"));
}

/// 空输入不 panic，给一条说得清的理由。
#[test]
fn empty_input_is_harmless() {
    let parsed = dj("");
    assert_eq!(parsed.kind, "unknown");
    assert!(!parsed.notes.is_empty());
    assert_eq!(parse_lines("   \n\n", Rule::Auto).len(), 0);
}
