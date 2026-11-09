use super::*;

fn state() -> AppState {
    crate::test_support::state()
}

/// 导出列：没勾 = 老行为（输出字段 + 录入状态）；勾了 = 就按勾的来，保持顺序、
/// 去掉空白和重复（同一项勾两次不该出现两列）。
#[test]
fn export_headers_follow_the_selection() {
    let fields = vec!["原始编号".to_string(), "品种名称".to_string()];

    let default = export_headers(&fields, &[]);
    assert_eq!(default, vec!["原始编号", "品种名称", MARK_COLUMN]);

    let picked = export_headers(
        &fields,
        &["品种名称".into(), " 备注 ".into(), "品种名称".into(), "".into()],
    );
    assert_eq!(picked, vec!["品种名称", "备注"]);
}

/// 自定义导出项后，TXT 里只该出现勾选的字段；但告警 / 错误行必须留着。
#[test]
fn custom_text_export_keeps_conclusion_lines() {
    let state = state();
    parse_batch(&state, "Q32012T13F61\n不是编号\n").unwrap();
    let text = export_text_columns_of(&state, "all", "", &["原始编号".to_string()]);
    assert!(text.contains("编号：Q32012T13F61"), "标题行要留：{text}");
    assert!(text.contains("✗ 错误"), "错误结论不能被筛掉：{text}");
}

#[test]
fn input_lines_split_code_from_remark() {        let lines = read_input_lines("q32012t13f61 备注一\n\n  \nQ32006\t备注二 带空格\n");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].0, "Q32012T13F61");
    assert_eq!(lines[0].1, "备注一");
    assert_eq!(lines[1].0, "Q32006");
    assert_eq!(lines[1].1, "备注二 带空格");
}

#[test]
fn empty_input_is_an_error() {
    let state = state();
    assert!(parse_batch(&state, "   \n\n").is_err());
}

#[test]
fn parsing_keeps_order_and_counts() {
    let state = state();
    let batch = parse_batch(&state, "Q32012T13F61\nQ32012T13F61\n不是编号\n").unwrap();
    assert_eq!(batch.total, 3);
    assert_eq!(batch.success + batch.fail, 3);
    assert!(batch.fail >= 1, "「不是编号」应该解析失败");
    // 同一批里第二次出现要算重复
    assert!(batch.dup >= 1, "同批重复应该被查出来");
    assert_eq!(
        batch.records.iter().map(|r| r.index).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
}

#[test]
fn filters_split_the_batch_by_kind() {
    let state = state();
    parse_batch(&state, "Q32012T13F61\n不是编号\n").unwrap();
    let errors = filtered(&state, "error", "");
    assert_eq!(errors.len(), 1);
    assert_eq!(filtered(&state, "all", "").len(), 2);
    // 搜索：编号 / 名称 / 字段值都能命中
    let found = filtered(&state, "all", "Q320");
    assert_eq!(found.len(), 1);
}

#[test]
fn marks_round_trip_and_undo() {
    let state = state();
    parse_batch(&state, "Q32012T13F61\n").unwrap();
    state
        .apply_marks(&["Q32012T13F61".to_string()], true, "测试标记")
        .unwrap();
    assert!(state.batch_marks().contains("Q32012T13F61"));
    assert!(state.marks().is_marked("Q32012T13F61"));
    let label = state.undo_marks().expect("应该能撤销");
    assert_eq!(label, "测试标记");
    assert!(!state.batch_marks().contains("Q32012T13F61"));
    assert!(!state.marks().is_marked("Q32012T13F61"));
}

#[test]
fn export_text_contains_summary_and_records() {
    let state = state();
    parse_batch(&state, "Q32012T13F61\n").unwrap();
    let text = export_text_of(&state, "all", "");
    assert!(text.contains("Q32012T13F61"));
    assert!(text.contains("共解析 1 条"));
}

#[test]
fn export_csv_writes_a_file_with_the_mark_column() {
    let state = state();
    parse_batch(&state, "Q32012T13F61\n").unwrap();
    let path = std::env::temp_dir().join(format!("carre-export-{}.csv", std::process::id()));
    let count = export_csv_impl(&state, path.display().to_string().as_str(), "all", "", &[])
        .expect("导出 CSV 失败");
    assert_eq!(count, 1);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains(MARK_COLUMN));
    assert!(text.contains("Q32012T13F61"));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn filter_note_only_shows_when_narrowed() {
    assert!(filter_note("all", "", 3, 3).is_none());
    assert!(filter_note("error", "", 1, 3).unwrap().contains("错误"));
}
