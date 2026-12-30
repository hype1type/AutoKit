use super::*;

/// 护套：`DJ 7 02 1 - 6.3 - 21` = 2 孔、6.3 mm、插座护套。
#[test]
fn guesses_a_housing_from_its_code() {
    let guess = guess_part("DJ7021-6.3-21");

    assert_eq!(guess.kind, Some(PartKind::Sheath));
    assert_eq!(guess.cavities, Some(2));
    assert_eq!(guess.series, "6.3");
    assert_eq!(guess.gender, "插座");
    assert_eq!(guess.name, "2 孔 6.3 扁平护套（插座）");
    assert_eq!(guess.rule, "dj");
    assert!(guess.is_known());
    // 护套件号里没有线径，不许凭空给一个
    assert_eq!((guess.wire_lo, guess.wire_hi), (None, None));
}

/// 带用途代号的护套：`DJD704-1.8-11` = 灯用、4 孔、1.8 mm、插头。
#[test]
fn housing_with_application_code_still_fills_everything() {
    let guess = guess_part("DJD704-1.8-11");

    assert_eq!(guess.kind, Some(PartKind::Sheath));
    assert_eq!(guess.cavities, Some(4));
    assert_eq!(guess.series, "1.8");
    assert_eq!(guess.gender, "插头");
}

/// 端子：`DJ621-E6.3B` = 片形插座、6.3、适应 16 号（1.0~1.5 mm²）。
#[test]
fn guesses_a_terminal_with_its_wire_span() {
    let guess = guess_part("DJ621-E6.3B");

    assert_eq!(guess.kind, Some(PartKind::Terminal));
    assert_eq!(guess.series, "6.3");
    assert_eq!(guess.gender, "插座");
    assert_eq!(guess.wire_lo, Some(100));
    assert_eq!(guess.wire_hi, Some(150));
    // 端子没有孔数：护套的字段不许被顺手填上
    assert_eq!(guess.cavities, None);
    assert_eq!(guess.name, "6.3 片形插座端子");
}

/// 全写形体：`DJ621—E6.3B/BS2—H`（全角破折号也认）。
#[test]
fn guesses_the_full_terminal_form() {
    let guess = guess_part("DJ621—E6.3B/BS2—H");

    assert_eq!(guess.kind, Some(PartKind::Terminal));
    assert_eq!(guess.series, "6.3");
    assert_eq!(guess.wire_lo, Some(100));
}

/// 最大线径那一档是开口区间：`F` = 8 mm² 以上。
#[test]
fn open_ended_wire_span_keeps_upper_bound_empty() {
    let guess = guess_part("DJ621-E10F");

    assert_eq!(guess.wire_lo, Some(800));
    assert_eq!(guess.wire_hi, None);
}

/// 没写适应导线代号：线径留空，而不是 0。
#[test]
fn terminal_without_wire_code_leaves_wire_empty() {
    let guess = guess_part("DJ621-E6.3");

    assert_eq!(guess.kind, Some(PartKind::Terminal));
    assert_eq!((guess.wire_lo, guess.wire_hi), (None, None));
}

/// 不是插接件（扎带 / 熔断器盒 …）：一个字段都不填，但把理由留下。
#[test]
fn non_connector_codes_are_left_alone() {
    for code in ["ZD123", "BX12", "Q910", ""] {
        let guess = guess_part(code);
        assert!(!guess.is_known(), "{code} 不该被认成插接件");
        assert_eq!(guess.kind, None);
        assert!(guess.name.is_empty());
        assert!(guess.series.is_empty());
        assert!(!guess.notes.is_empty(), "{code} 要说明为什么没解析");
    }
}

/// 分类号不在表里：整条认不出（不硬凑一个护套）。
#[test]
fn unknown_category_is_not_guessed() {
    let guess = guess_part("DJ9999-6.3-21");

    assert_eq!(guess.kind, None);
    assert!(guess.notes.iter().any(|note| note.contains('9')));
}

/// 空格 / 小写都不影响（件号大小写不敏感）。
#[test]
fn normalizes_before_guessing() {
    let guess = guess_part("  dj7021-6.3-21 ");

    assert_eq!(guess.kind, Some(PartKind::Sheath));
    assert_eq!(guess.cavities, Some(2));
    // 回显的是用户原样（去掉首尾空白），不是归一化后的全大写
    assert_eq!(guess.code, "dj7021-6.3-21");
}

/// 多行文本：一行一条，空行跳过，Excel 粘过来的「件号<Tab>名称」只取件号。
#[test]
fn guess_lines_takes_one_part_per_line() {
    let text = "DJ7021-6.3-21\n\n  DJ621-E6.3B  \nZD123\t扎带\n";
    let rows = guess_lines(text);

    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].kind, Some(PartKind::Sheath));
    assert_eq!(rows[1].kind, Some(PartKind::Terminal));
    assert_eq!(rows[1].code, "DJ621-E6.3B");
    // 第二列（名称）不该混进件号里
    assert_eq!(rows[2].code, "ZD123");
    assert!(!rows[2].is_known());
}

fn part(code: &str) -> ConnectorPart {
    ConnectorPart::new(code, PartKind::Sheath)
}

/// 覆盖已有值：直读字段跟着件号重算。
#[test]
fn apply_guess_overwrites_the_fields_the_code_owns() {
    let mut item = part("DJ7021-6.3-21");
    item.name = "随手写的".into();
    item.series = "4.8".into();
    item.spec = PartSpec::Sheath(SheathSpec {
        cavities: Some(6),
        gender: "插头".into(),
        sealing: "IP67".into(),
    });

    let changed = apply_guess(&mut item, &guess_part("DJ7021-6.3-21"));

    assert_eq!(item.kind(), PartKind::Sheath);
    assert_eq!(item.name, "2 孔 6.3 扁平护套（插座）");
    assert_eq!(item.series, "6.3");
    assert_eq!(item.cavities(), Some(2));
    assert_eq!(item.gender(), "插座");
    assert_eq!(item.sealing(), "IP67", "防护等级是人的判断，不碰");
    assert_eq!(changed, vec!["名称", "系列", "孔数", "公母"]);
}

/// 猜成端子：孔数 / 防护等级被清空（端子上不能留护套字段），线径填上。
#[test]
fn apply_guess_clears_cavities_when_the_code_is_a_terminal() {
    let mut item = part("DJ621-E6.3B");
    item.spec = PartSpec::Sheath(SheathSpec {
        cavities: Some(3),
        gender: "插座".into(),
        sealing: "IP67".into(),
    });

    let changed = apply_guess(&mut item, &guess_part("DJ621-E6.3B"));

    assert_eq!(item.kind(), PartKind::Terminal);
    assert_eq!(item.cavities(), None);
    assert_eq!(item.sealing(), "");
    assert_eq!(item.wire_lo(), Some(100));
    assert_eq!(item.wire_hi(), Some(150));
    assert!(changed.contains(&"类别".to_string()));
    assert!(!changed.contains(&"孔数".to_string()));
}

/// 人的判断（防护 / 适配覆盖 / 备注）一个字符都不碰。
#[test]
fn apply_guess_leaves_human_decisions_alone() {
    let mut housing = part("DJ7021-6.3-21");
    housing.spec = PartSpec::Sheath(SheathSpec {
        cavities: Some(1),
        gender: String::new(),
        sealing: "IP67".into(),
    });
    housing.remark = "手写备注".into();

    apply_guess(&mut housing, &guess_part("DJ7021-6.3-21"));

    assert_eq!(housing.sealing(), "IP67");
    assert_eq!(housing.remark, "手写备注");

    let mut terminal = ConnectorPart::new("DJ621-E6.3B", PartKind::Terminal);
    terminal.spec = PartSpec::Terminal(TerminalSpec {
        gender: String::new(),
        wire_lo: Some(35),
        wire_hi: Some(50),
        rated_current_ma: Some(10_000),
        fits: vec!["X-1".into()],
    });
    apply_guess(&mut terminal, &guess_part("DJ621-E6.3B"));
    assert_eq!(terminal.fits(), &["X-1".to_string()][..]);
    assert_eq!(terminal.rated_current_ma(), Some(10_000), "额定电流不在件号里，不能被解析冲掉");
    assert_eq!(terminal.wire_lo(), Some(100), "线径跟着件号重算");
}

/// 认不出就不动：连「清空」都不做。
#[test]
fn apply_guess_does_nothing_for_unknown_codes() {
    let mut item = part("ZD123");
    item.series = "6.3".into();
    item.name = "老名字".into();
    item.spec = PartSpec::Sheath(SheathSpec {
        cavities: Some(6),
        gender: "插座".into(),
        sealing: "IP67".into(),
    });

    let changed = apply_guess(&mut item, &guess_part("ZD123"));

    assert!(changed.is_empty());
    assert_eq!(item.kind(), PartKind::Sheath);
    assert_eq!(item.series, "6.3");
    assert_eq!(item.name, "老名字");
    assert_eq!(item.sealing(), "IP67");
}
