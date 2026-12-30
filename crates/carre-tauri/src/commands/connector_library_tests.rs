//! 命令层只测两件事：**参数校验**和**落盘往返**。
//!
//! 适配判据（系列匹配、覆盖优先、最窄区间）在 `carre_core::connector_library` 里测过了，
//! 这里再测一遍没有意义 —— 那种「同一套规则两个实现」正是 AGENTS §1.1 划的线。
//!
//! 用例共用 `test_support::state()` 的临时数据根，所以每条用例用**自己的件号**，
//! 不要碰别人的数据（同进程内顺序不定）。

use super::*;

/// 接插件库是**一份文件**：每个用例都是「clone 整库 → 改 → 整份写盘」，
/// 并行跑时后写的会把前一个用例刚加的条目冲掉（`fill_all` 这类遍历全库的尤其明显）。
/// 所以这一组用例串行执行 —— 与 `harness_tests.rs` 的 `root()` 同一套办法。
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|err| err.into_inner())
}

fn sheath_row(code: &str) -> PartRow {
    PartRow {
        code: code.to_string(),
        name: "六孔护套".into(),
        group: "DG".into(),
        kind: "护套".into(),
        series: "6.3".into(),
        cavities: Some(6),
        gender: "母".into(),
        wire_lo: None,
        wire_hi: None,
        current_ma: None,
        sealing: "IP67".into(),
        fits: Vec::new(),
        remark: String::new(),
    }
}

fn terminal_row(code: &str) -> PartRow {
    let mut row = sheath_row(code);
    row.kind = "端子".into();
    row.gender = "插座".into();
    row.cavities = None;
    row.wire_lo = Some(75);
    row.wire_hi = Some(150);
    row.sealing = String::new();
    row
}

fn seal_row(code: &str) -> PartRow {
    let mut row = sheath_row(code);
    row.kind = "防水栓".into();
    row.gender = String::new();
    row.cavities = None;
    row.wire_lo = Some(75);
    row.wire_hi = Some(150);
    row.sealing = String::new();
    row
}

#[test]
fn save_refuses_a_sheath_without_cavity_count() {
    let _lock = lock();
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
    let _lock = lock();
    let state = crate::test_support::state();
    let mut row = sheath_row("   ");
    row.code = "   ".into();
    assert!(save(&state, row).unwrap_err().contains("件号"));
}

#[test]
fn save_refuses_a_part_without_a_group() {
    let _lock = lock();
    let state = crate::test_support::state();
    let mut row = sheath_row("T-NOGROUP");
    row.group = "   ".into();
    let err = save(&state, row).unwrap_err();
    assert!(err.contains("分组"), "错误要指名缺的分组：{err}");
}

#[test]
fn save_refuses_a_reversed_wire_range() {
    let _lock = lock();
    let state = crate::test_support::state();
    let mut row = terminal_row("T-REVERSED");
    row.wire_lo = Some(150);
    row.wire_hi = Some(75);
    assert!(save(&state, row).unwrap_err().contains("下限"));
}

#[test]
fn save_then_list_reads_back_from_disk() {
    let _lock = lock();
    let state = crate::test_support::state();
    let saved = save(&state, sheath_row("T-ROUNDTRIP")).unwrap();
    assert_eq!(saved.cavities, Some(6));

    // 重新读盘（save 内部已经 reload，这里再确认列表能查到）
    let rows = list(&state, Some("T-ROUNDTRIP"), None).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].kind, "护套");
    assert_eq!(rows[0].group, "DG");
    assert_eq!(rows[0].sealing, "IP67");
    assert_eq!(rows[0].cavities, Some(6));
}

#[test]
fn groups_are_deduped_and_used_for_matching() {
    let _lock = lock();
    let state = crate::test_support::state();
    save(&state, sheath_row("T-GRP-HOST")).unwrap();
    let mut amp = terminal_row("T-GRP-AMP");
    amp.group = "安普".into();
    save(&state, amp).unwrap();

    let found = mates(&state, "T-GRP-HOST", "端子").unwrap();
    assert!(
        !found.iter().any(|row| row.code == "T-GRP-AMP"),
        "分组不同的端子不该配到 DG 护套上：{found:?}"
    );
    let groups = groups(&state).unwrap();
    assert!(groups.contains(&"DG".to_string()));
    assert!(groups.contains(&"安普".to_string()));
}

#[test]
fn list_filters_by_kind_and_treats_blank_as_all() {
    let _lock = lock();
    let state = crate::test_support::state();
    save(&state, sheath_row("T-KIND-A")).unwrap();
    let term = terminal_row("T-KIND-B");
    save(&state, term).unwrap();

    let sheaths = list(&state, Some("T-KIND-"), Some("护套")).unwrap();
    assert_eq!(sheaths.len(), 1);
    assert_eq!(sheaths[0].code, "T-KIND-A");

    // 空串 = 不限类别（默认值），不是「找其它」
    let all = list(&state, Some("T-KIND-"), Some("")).unwrap();
    assert_eq!(all.len(), 2);
}

#[test]
fn counts_are_over_the_whole_library_not_the_current_filter() {
    let _lock = lock();
    let state = crate::test_support::state();
    save(&state, sheath_row("T-CNT-A")).unwrap();
    let term = terminal_row("T-CNT-B");
    save(&state, term).unwrap();

    let all = counts(&state, Some("T-CNT-")).unwrap();
    let of = |kind: &str| all.iter().find(|row| row.kind == kind).unwrap().count;

    // 只数关键字命中的那些：两条，一条护套一条端子
    assert_eq!(of("护套"), 1);
    assert_eq!(of("端子"), 1);

    // 没命中的类别要给 0，而不是从返回里消失 —— 徽标上「盲堵 0」本身是信息
    assert_eq!(of("盲堵"), 0);
    assert_eq!(all.len(), 5, "固定全集：{all:?}");

    // 关键字收窄之后，各档加起来必须正好等于 list 返回的条数（同源）
    let narrow = counts(&state, Some("T-CNT-A")).unwrap();
    let sum: usize = narrow.iter().map(|row| row.count).sum();
    assert_eq!(sum, list(&state, Some("T-CNT-A"), None).unwrap().len());
}

#[test]
fn mates_through_the_command_layer_finds_the_same_series() {
    let _lock = lock();
    let state = crate::test_support::state();
    save(&state, sheath_row("T-MATE-HOST")).unwrap();
    let term = terminal_row("T-MATE-TERM");
    save(&state, term).unwrap();

    let found = mates(&state, "T-MATE-HOST", "端子").unwrap();
    assert!(
        found.iter().any(|row| row.code == "T-MATE-TERM"),
        "同系列端子应该被列出来：{found:?}"
    );
}

#[test]
fn mates_of_an_unknown_code_says_which_code() {
    let _lock = lock();
    let state = crate::test_support::state();
    let err = mates(&state, "T-NOT-IN-LIBRARY", "端子").unwrap_err();
    assert!(err.contains("T-NOT-IN-LIBRARY"));
}

#[test]
fn remove_reports_whether_it_was_there() {
    let _lock = lock();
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
    use carre_core::connector_library::PartKind;

    let housing = guess_fill(sheath_row("DJ7021-6.3-21"), "DJ7021-6.3-21");
    assert_eq!(housing.guess.kind, Some(PartKind::Sheath));
    assert_eq!(housing.part.cavities, Some(2));
    assert_eq!(housing.part.series, "6.3");

    // 库里没有这条件也不影响解析：新增时正是「库里还没有」的时候最需要它
    let terminal = guess_fill(sheath_row("DJ621-E6.3B"), "DJ621-E6.3B");
    assert_eq!(terminal.guess.kind, Some(PartKind::Terminal));
    assert_eq!(terminal.part.wire_lo, Some(100));
    // 猜成端子就把孔数清掉
    assert_eq!(terminal.part.cavities, None);

    let other = guess_fill(sheath_row("ZD123"), "ZD123");
    assert!(other.guess.kind.is_none(), "扎带不是插接件，不许猜");
    assert!(other.filled.is_empty(), "认不出就一个字段都不改");
    assert_eq!(other.part.kind, "护套");
    assert!(!other.guess.notes.is_empty());
}

/// 批量导入：一行一个件号，认不出的只报不写，库里已有的按开关决定跳过还是覆盖。
#[test]
fn import_writes_new_codes_and_reports_the_rest() {
    let _lock = lock();
    let state = crate::test_support::state();
    let text = "DJ7029-6.3-21\nZD991\nDJ7029-6.3-21\n";

    let first = import(&state, text, false, false, "DG").unwrap();
    assert_eq!((first.added, first.updated, first.skipped), (1, 0, 2));
    assert_eq!(first.rows[0].status, "新增");
    assert_eq!(first.rows[1].status, "未识别");
    assert_eq!(first.rows[2].status, "重复", "同一批里两次只写第一条");

    let saved = list(&state, Some("DJ7029-6.3-21"), None).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].cavities, Some(2));
    assert_eq!(saved[0].series, "6.3");
    assert_eq!(saved[0].group, "DG");

    // 再导一次：不勾覆盖就是「已存在」，不许动库里的值
    let again = import(&state, "DJ7029-6.3-21", false, false, "DG").unwrap();
    assert_eq!(again.rows[0].status, "已存在");
    assert_eq!(again.added, 0);
}

/// 勾了「覆盖」：已有条目按件号重算，人填的防护等级留着。
#[test]
fn import_can_overwrite_an_existing_entry() {
    let _lock = lock();
    let state = crate::test_support::state();
    save(&state, sheath_row("DJ7028-6.3-21")).unwrap();

    let result = import(&state, "DJ7028-6.3-21", true, false, "DG").unwrap();
    assert_eq!((result.added, result.updated), (0, 1));
    assert_eq!(result.rows[0].status, "覆盖");

    let saved = list(&state, Some("DJ7028-6.3-21"), None).unwrap().remove(0);
    assert_eq!(saved.cavities, Some(2), "02 = 2 孔，替掉原来手填的 6");
    assert_eq!(saved.gender, "插座");
    assert_eq!(saved.sealing, "IP67", "防护等级是人的判断，不许被冲掉");
    assert_eq!(saved.group, "DG", "覆盖已有条目时保留原分组");
}

/// 预览（dry_run）一个字都不写：批量写入不该是「点了才知道」。
#[test]
fn import_preview_writes_nothing() {
    let _lock = lock();
    let state = crate::test_support::state();

    let preview = import(&state, "DJ7027-6.3-21", false, true, "安普").unwrap();
    assert_eq!(preview.added, 1);
    assert!(list(&state, Some("DJ7027-6.3-21"), None)
        .unwrap()
        .is_empty());

    let real = import(&state, "DJ7027-6.3-21", false, false, "安普").unwrap();
    assert_eq!(real.rows[0].status, "新增");
    let saved = list(&state, Some("DJ7027-6.3-21"), None).unwrap().remove(0);
    assert_eq!(saved.group, "安普", "新导入条目用本次填的分组");

    let missing = import(&state, "DJ7027-6.3-22", false, true, "  ").unwrap_err();
    assert!(missing.contains("分组"), "批量导入也要先填分组：{missing}");
}

/// 批量补齐：全库重算，认不出的原样留着并报出来。
#[test]
fn fill_all_recomputes_every_entry_and_lists_the_ones_it_cannot_read() {
    let _lock = lock();
    let state = crate::test_support::state();
    save(&state, sheath_row("DJ7026-6.3-21")).unwrap();
    save(&state, sheath_row("T909")).unwrap();

    let result = fill_all(&state, false).unwrap();
    assert!(result.updated >= 1);

    let saved = list(&state, Some("DJ7026-6.3-21"), None).unwrap().remove(0);
    assert_eq!(saved.cavities, Some(2));
    assert_eq!(saved.series, "6.3");
    assert_eq!(saved.sealing, "IP67");

    let zd = result.rows.iter().find(|row| row.code == "T909").unwrap();
    assert_eq!(zd.status, "未识别");
    assert!(!zd.note.is_empty(), "认不出要说明理由");
}

#[test]
fn save_checks_fields_per_kind() {
    let _lock = lock();
    let state = crate::test_support::state();

    // 护套必须有系列
    let mut no_series = sheath_row("T-NOSERIES");
    no_series.series = "  ".into();
    assert!(save(&state, no_series).unwrap_err().contains("系列"));

    // 端子必须有线径下限
    let mut no_wire = terminal_row("T-NOWIRE");
    no_wire.wire_lo = None;
    assert!(save(&state, no_wire).unwrap_err().contains("线径下限"));

    // 防水栓也必须有线径下限
    let mut no_seal_wire = seal_row("T-SEAL-NOWIRE");
    no_seal_wire.wire_lo = None;
    assert!(save(&state, no_seal_wire).unwrap_err().contains("线径下限"));

    // 盲堵必须有系列
    let mut plug = sheath_row("T-PLUG-NOSERIES");
    plug.kind = "盲堵".into();
    plug.cavities = None;
    plug.series = String::new();
    assert!(save(&state, plug).unwrap_err().contains("系列"));
}

#[test]
fn save_drops_fields_that_do_not_belong_to_the_kind() {
    let _lock = lock();
    let state = crate::test_support::state();
    let mut row = terminal_row("T-CLEAN");
    row.cavities = Some(4);
    row.sealing = "IP67".into();
    let saved = save(&state, row).unwrap();
    assert_eq!(saved.cavities, None, "端子不保存孔数");
    assert_eq!(saved.sealing, "", "端子不保存防护等级");
    assert_eq!(saved.wire_lo, Some(75));

    let stored = list(&state, Some("T-CLEAN"), None).unwrap().remove(0);
    assert_eq!(stored.cavities, None);
    assert_eq!(stored.sealing, "");
}

#[test]
fn current_ma_uses_frontend_field_name_and_roundtrips() {
    let _lock = lock();
    let state = crate::test_support::state();
    let mut row = terminal_row("T-CURRENT");
    row.current_ma = Some(10_000);
    let saved = save(&state, row).unwrap();
    assert_eq!(saved.current_ma, Some(10_000));
    let json = serde_json::to_value(&saved).unwrap();
    assert_eq!(json["currentMa"], 10_000);
    assert!(json.get("ratedCurrentMa").is_none());
    let stored = list(&state, Some("T-CURRENT"), None).unwrap().remove(0);
    assert_eq!(stored.current_ma, Some(10_000));
}

#[test]
fn import_skips_rows_that_fail_kind_validation() {
    let _lock = lock();
    let state = crate::test_support::state();
    // DJ621-E6.3 是端子但件号没带适应导线代号 → 线径下限读不出，不入库
    let result = import(&state, "DJ621-E6.3", false, false, "DG").unwrap();
    assert_eq!(result.added, 0);
    assert_eq!(result.skipped, 1);
    assert_eq!(result.rows[0].status, "无效");
    assert!(result.rows[0].note.contains("线径下限"));
    assert!(list(&state, Some("DJ621-E6.3"), None).unwrap().is_empty());
}
