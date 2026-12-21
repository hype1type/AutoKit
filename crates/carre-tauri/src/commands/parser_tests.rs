use super::*;

/// 标记要写 `marks.json`。所有用例共用一个临时数据根（`test_support::home`），
/// 两个用例同时写同一个文件在 Windows 上会「拒绝访问」，所以写标记的用例串行跑。
static MARKS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
        &[
            "品种名称".into(),
            " 备注 ".into(),
            "品种名称".into(),
            "".into(),
        ],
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
fn input_lines_split_code_from_remark() {
    let lines = read_input_lines("q32012t13f61 备注一\n\n  \nQ32006\t备注二 带空格\n");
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
    let _guard = MARKS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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

/// 标记要留在这一批记录上：切页（视图卸载）回来是把 `parser_batch` 的结果画回去的，
/// 记录上的 `batch_marked` 不跟着更新，用户看到的就是「标记没记录，切页就没了」。
#[test]
fn marks_survive_a_page_switch() {
    let _guard = MARKS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let state = state();
    parse_batch(&state, "Q32012T13F61\n不是编号\n").unwrap();

    state
        .apply_marks(&["Q32012T13F61".to_string()], true, "测试标记")
        .unwrap();
    let batch = parser_batch_body(&state);
    let marked: Vec<&RecordRow> = batch.records.iter().filter(|r| r.batch_marked).collect();
    assert_eq!(marked.len(), 1, "标记之后这批记录上要看得见");
    assert_eq!(marked[0].mark_text, "本批已录入");
    // 筛选也得按当下的标记算
    assert_eq!(filtered(&state, "marked", "").len(), 1);
    assert_eq!(
        filtered(&state, "unmarked", "").len(),
        0,
        "错误记录不算未录入"
    );

    // 撤销之后同样要反映回来
    state.undo_marks().expect("应该能撤销");
    assert!(parser_batch_body(&state)
        .records
        .iter()
        .all(|r| !r.batch_marked));
}

/// 直接调快照的实现（`parser_batch` 是命令，要 `State` 包一层）。
fn parser_batch_body(state: &AppState) -> ParseBatch {
    snapshot(state)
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

/// 徽标数字必须等于「点进去看到多少行」—— 两边用同一份判定，只在此处对账。
#[test]
fn counts_match_the_rows_of_each_filter() {
    let _guard = MARKS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let state = state();
    parse_batch(&state, "Q32012T13F61\nQ32012T13F61\nQ150B0650\n不是编号\n").unwrap();

    let counts = counts_of(&state, "");
    assert_eq!(counts.all, 4);
    assert_eq!(counts.error, 1, "「不是编号」应算错误");
    // 不写死 dup 的数字：历史库是共用的，前面用例解析过的编号在这里也算「重复」
    assert!(counts.dup >= 1, "同批第二次出现的应算重复");
    // 每条记录只可能落在 normal / dup / warn / error 之一，这里没数 normal，
    // 所以「三类异常加起来不超过全部」就是能查的最强不变量。
    assert!(counts.dup + counts.warn + counts.error <= counts.all);
    for (filter, expected) in [
        ("all", counts.all),
        ("dup", counts.dup),
        ("warn", counts.warn),
        ("error", counts.error),
        ("unmarked", counts.unmarked),
        ("marked", counts.marked),
    ] {
        assert_eq!(
            filtered(&state, filter, "").len(),
            expected,
            "「{filter}」的徽标和行数不一致"
        );
    }
}

/// 计数跟着搜索词走：搜窄了以后，徽标显示的是这批结果里的分布。
#[test]
fn counts_follow_the_search_keyword() {
    let state = state();
    parse_batch(&state, "Q32012T13F61\nQ150B0650\n不是编号\n").unwrap();

    let all = counts_of(&state, "");
    let narrowed = counts_of(&state, "Q320");
    assert_eq!(all.all, 3);
    assert_eq!(narrowed.all, 1);
    assert_eq!(narrowed.error, 0, "搜「Q320」之后错误行不在结果里");
    assert_eq!(narrowed.all, filtered(&state, "all", "Q320").len());
}

/// 标记之后，未录入 / 已录入的徽标要跟着翻，别只翻数字不翻行。
#[test]
fn counts_reflect_marks() {
    let _guard = MARKS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let state = state();
    parse_batch(&state, "Q32012T13F61\n").unwrap();
    let before = counts_of(&state, "");
    // 先记下标记前后的差值，不写死数字（别的用例可能已经往历史里写过标记）
    state
        .apply_marks(&["Q32012T13F61".to_string()], true, "计数测试")
        .unwrap();
    let after = counts_of(&state, "");
    assert_eq!(after.marked, before.marked + 1);
    assert_eq!(after.unmarked, before.unmarked.saturating_sub(1));
    // 标记写的是共用的 marks.json，不撤销就会把后面的用例带脏
    state.undo_marks();
}
