//! 命令层只测两件事：**参数校验**和**落盘往返**。
//!
//! 适配判据（系列匹配、覆盖优先、最窄区间）在 `carre_core::electric` 里测过了，
//! 这里再测一遍没有意义 —— 那种「同一套规则两个实现」正是 AGENTS §1.1 划的线。
//!
//! 用例共用 `test_support::state()` 的临时数据根，所以每条用例用**自己的件号**，
//! 不要碰别人的数据（同进程内顺序不定）。

use super::*;

fn sheath_row(code: &str) -> PartRow {
    PartRow {
        code: code.to_string(),
        name: "六孔护套".into(),
        kind: "护套".into(),
        series: "6.3".into(),
        cavities: Some(6),
        gender: "母".into(),
        wire_lo: None,
        wire_hi: None,
        sealing: "IP67".into(),
        fits: Vec::new(),
        remark: String::new(),
    }
}

#[test]
fn save_refuses_a_sheath_without_cavity_count() {
    let state = crate::test_support::state();
    let mut row = sheath_row("T-NOCAVITY");
    row.cavities = None;
    let err = save(&state, row).unwrap_err();
    assert!(err.contains("孔数"), "错误要指名缺的是什么：{err}");

    let mut zero = sheath_row("T-ZEROCAVITY");
    zero.cavities = Some(0);
    assert!(save(&state, zero).unwrap_err().contains("孔数"));
}

#[test]
fn save_refuses_an_empty_code() {
    let state = crate::test_support::state();
    let mut row = sheath_row("   ");
    row.code = "   ".into();
    assert!(save(&state, row).unwrap_err().contains("件号"));
}

#[test]
fn save_refuses_a_reversed_wire_range() {
    let state = crate::test_support::state();
    let mut row = sheath_row("T-REVERSED");
    row.kind = "端子".into();
    row.cavities = None;
    row.wire_lo = Some(150);
    row.wire_hi = Some(75);
    assert!(save(&state, row).unwrap_err().contains("下限"));
}

#[test]
fn save_then_list_reads_back_from_disk() {
    let state = crate::test_support::state();
    let saved = save(&state, sheath_row("T-ROUNDTRIP")).unwrap();
    assert_eq!(saved.cavities, Some(6));

    // 重新读盘（save 内部已经 reload，这里再确认列表能查到）
    let rows = list(&state, Some("T-ROUNDTRIP"), None).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].kind, "护套");
    assert_eq!(rows[0].sealing, "IP67");
    assert_eq!(rows[0].cavities, Some(6));
}

#[test]
fn list_filters_by_kind_and_treats_blank_as_all() {
    let state = crate::test_support::state();
    save(&state, sheath_row("T-KIND-A")).unwrap();
    let mut term = sheath_row("T-KIND-B");
    term.kind = "端子".into();
    term.cavities = None;
    save(&state, term).unwrap();

    let sheaths = list(&state, Some("T-KIND-"), Some("护套")).unwrap();
    assert_eq!(sheaths.len(), 1);
    assert_eq!(sheaths[0].code, "T-KIND-A");

    // 空串 = 不限类别（默认值），不是「找其它」
    let all = list(&state, Some("T-KIND-"), Some("")).unwrap();
    assert_eq!(all.len(), 2);
}

#[test]
fn mates_through_the_command_layer_finds_the_same_series() {
    let state = crate::test_support::state();
    save(&state, sheath_row("T-MATE-HOST")).unwrap();
    let mut term = sheath_row("T-MATE-TERM");
    term.kind = "端子".into();
    term.cavities = None;
    term.wire_lo = Some(75);
    term.wire_hi = Some(150);
    save(&state, term).unwrap();

    let found = mates(&state, "T-MATE-HOST", "端子").unwrap();
    assert!(
        found.iter().any(|row| row.code == "T-MATE-TERM"),
        "同系列端子应该被列出来：{found:?}"
    );
}

#[test]
fn mates_of_an_unknown_code_says_which_code() {
    let state = crate::test_support::state();
    let err = mates(&state, "T-NOT-IN-LIBRARY", "端子").unwrap_err();
    assert!(err.contains("T-NOT-IN-LIBRARY"));
}

#[test]
fn remove_reports_whether_it_was_there() {
    let state = crate::test_support::state();
    save(&state, sheath_row("T-REMOVE")).unwrap();
    assert!(remove(&state, "T-REMOVE").unwrap());
    // 第二次就没有了；界面重复点不该报错
    assert!(!remove(&state, "T-REMOVE").unwrap());
    assert!(list(&state, Some("T-REMOVE"), None).unwrap().is_empty());
}

/// 件号解析：命令壳只负责转一手，规则在 core。这里钉住「能填的填、填不了的不填」。
#[test]
fn guess_fills_a_housing_and_leaves_unknown_codes_alone() {
    use carre_core::electric::PartKind;

    let housing = guess("DJ7021-6.3-21");
    assert_eq!(housing.kind, Some(PartKind::Sheath));
    assert_eq!(housing.cavities, Some(2));
    assert_eq!(housing.series, "6.3");

    // 库里没有这条件也不影响解析：新增时正是「库里还没有」的时候最需要它
    let terminal = guess("DJ621-E6.3B");
    assert_eq!(terminal.kind, Some(PartKind::Terminal));
    assert_eq!(terminal.wire_lo, Some(100));

    let other = guess("ZD123");
    assert!(other.kind.is_none(), "扎带不是插接件，不许猜");
    assert!(!other.notes.is_empty());
}
