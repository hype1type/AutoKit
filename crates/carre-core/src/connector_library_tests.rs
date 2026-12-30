use super::*;

/// 造一个护套（6.3 系列，6 孔，插座）。
fn sheath(code: &str) -> ConnectorPart {
    let mut part = ConnectorPart::new(code, PartKind::Sheath);
    part.series = "6.3".into();
    part.spec = PartSpec::Sheath(SheathSpec {
        cavities: Some(6),
        gender: "插座".into(),
        sealing: String::new(),
    });
    part
}

/// 造一个端子（6.3 系列，0.75~1.5 mm²）。
fn terminal(code: &str) -> ConnectorPart {
    let mut part = ConnectorPart::new(code, PartKind::Terminal);
    part.series = "6.3".into();
    part.spec = PartSpec::Terminal(TerminalSpec {
        gender: String::new(),
        wire_lo: Some(75),
        wire_hi: Some(150),
        rated_current_ma: None,
        fits: Vec::new(),
    });
    part
}

/// 造一个防水栓（6.3 系列，指定线径区间）。
fn seal(code: &str, lo: u32, hi: u32) -> ConnectorPart {
    let mut part = ConnectorPart::new(code, PartKind::Seal);
    part.series = "6.3".into();
    part.spec = PartSpec::Seal(SealSpec {
        wire_lo: Some(lo),
        wire_hi: Some(hi),
        fits: Vec::new(),
    });
    part
}

fn library(parts: Vec<ConnectorPart>) -> ConnectorLibrary {
    let mut connector_library = ConnectorLibrary::empty();
    for part in parts {
        connector_library.upsert(part);
    }
    connector_library
}

#[test]
fn kind_accepts_the_aliases_plants_actually_use() {
    assert_eq!(PartKind::parse("护套"), PartKind::Sheath);
    assert_eq!(PartKind::parse("胶壳"), PartKind::Sheath);
    assert_eq!(PartKind::parse("插针"), PartKind::Terminal);
    assert_eq!(PartKind::parse("密封圈"), PartKind::Seal);
    assert_eq!(PartKind::parse("堵头"), PartKind::Plug);
    // 认不出不许报错，也不许被当成护套 —— 否则会被选型器拿去配端子
    assert_eq!(PartKind::parse("胶带"), PartKind::Other);
    assert_eq!(PartKind::parse(""), PartKind::Other);
}

#[test]
fn load_of_a_missing_file_is_an_empty_library() {
    let connector_library = ConnectorLibrary::load("D:/__not_here__/connector_library.json");
    assert!(connector_library.is_empty());
    assert_eq!(connector_library.len(), 0);
}

#[test]
fn load_of_broken_json_is_an_empty_library_not_a_panic() {
    let dir = temp_dir("broken");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("connector_library.json");
    std::fs::write(&path, "{ 这不是 JSON").unwrap();
    assert!(ConnectorLibrary::load(&path).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn load_drops_entries_without_a_code_but_keeps_the_rest() {
    let dir = temp_dir("nokey");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("connector_library.json");
    std::fs::write(
        &path,
        r#"{"条目":[{"名称":"没有件号"},{"件号":"DJ7021","类别":"护套"}]}"#,
    )
    .unwrap();
    let connector_library = ConnectorLibrary::load(&path);
    assert_eq!(connector_library.len(), 1);
    assert!(connector_library.get("dj7021").is_some(), "件号大小写不该影响查找");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mates_match_by_series() {
    let host = sheath("DJ7021");
    let connector_library = library(vec![
        host.clone(),
        terminal("DJ621"),
        terminal("DJ621-B"),
        seal("S-1", 75, 150),
    ]);

    let terminals = connector_library.mates(&host, PartKind::Terminal);
    assert_eq!(terminals.len(), 2, "同系列的两个端子都要列出来");
    let seals = connector_library.mates(&host, PartKind::Seal);
    assert_eq!(seals.len(), 1);
    // 不同类别不该串门
    assert!(connector_library.mates(&host, PartKind::Plug).is_empty());
}

#[test]
fn an_explicit_fit_wins_over_a_different_series() {
    let host = sheath("DJ7021");
    let mut borrowed = ConnectorPart::new("DJ621-X", PartKind::Terminal);
    borrowed.series = "2.8".into();
    if let PartSpec::Terminal(spec) = &mut borrowed.spec {
        spec.fits = vec!["dj7021".into()]; // 用户手写的小写件号也要认
    }
    let connector_library = library(vec![host.clone(), borrowed]);

    let mates = connector_library.mates(&host, PartKind::Terminal);
    assert_eq!(mates.len(), 1);
    assert_eq!(mates[0].code, "DJ621-X");
}

#[test]
fn different_groups_do_not_match_even_with_the_same_series() {
    let host = sheath("DG-HOST");
    let mut amp = terminal("AMP-TERM");
    amp.group = "安普".into();
    let connector_library = library(vec![host.clone(), amp, terminal("DG-TERM")]);

    let terminals = connector_library.mates(&host, PartKind::Terminal);
    assert_eq!(
        terminals.len(),
        1,
        "DG 护套只配 DG 端子，安普同系列不许掺进来"
    );
    assert_eq!(terminals[0].code, "DG-TERM");
}

#[test]
fn an_explicit_fit_wins_over_a_different_group() {
    let host = sheath("DG-HOST");
    let mut borrowed = terminal("AMP-TERM");
    borrowed.group = "安普".into();
    if let PartSpec::Terminal(spec) = &mut borrowed.spec {
        spec.fits = vec!["DG-HOST".into()];
    }
    let connector_library = library(vec![host.clone(), borrowed]);

    let mates = connector_library.mates(&host, PartKind::Terminal);
    assert_eq!(mates.len(), 1);
    assert_eq!(mates[0].code, "AMP-TERM");
}

#[test]
fn hosts_of_also_respects_the_group() {
    let host = sheath("DG-HOST");
    let amp_host = {
        let mut h = sheath("AMP-HOST");
        h.group = "安普".into();
        h
    };
    let term = terminal("DG-TERM");
    let connector_library = library(vec![host, amp_host, term.clone()]);

    let hosts = connector_library.hosts_of(&term);
    assert_eq!(hosts.len(), 1);
    assert_eq!(hosts[0].code, "DG-HOST");
}

#[test]
fn two_empty_series_do_not_match_each_other() {
    // 否则老数据里没填系列的件会把整个库都配上，看起来"什么都能用"，最危险
    let host = ConnectorPart::new("H1", PartKind::Sheath);
    let loose = ConnectorPart::new("T1", PartKind::Terminal);
    let connector_library = library(vec![host.clone(), loose]);
    assert!(connector_library.mates(&host, PartKind::Terminal).is_empty());
}

#[test]
fn pick_takes_the_narrowest_range_that_covers_the_wire() {
    let host = sheath("DJ7021");
    let connector_library = library(vec![
        host.clone(),
        seal("S-WIDE", 50, 250),
        seal("S-NARROW", 75, 100),
        seal("S-MID", 75, 150),
    ]);

    // 1.0 mm² = 100：三条都覆盖，取最窄的 S-NARROW
    assert_eq!(
        connector_library
            .pick(&host, PartKind::Seal, Some(100))
            .unwrap()
            .code,
        "S-NARROW"
    );
    // 1.5 mm² = 150：S-NARROW 不覆盖了，取 S-MID
    assert_eq!(
        connector_library
            .pick(&host, PartKind::Seal, Some(150))
            .unwrap()
            .code,
        "S-MID"
    );
    // 2.5 mm² = 250：只剩 S-WIDE
    assert_eq!(
        connector_library
            .pick(&host, PartKind::Seal, Some(250))
            .unwrap()
            .code,
        "S-WIDE"
    );
}

#[test]
fn pick_returns_nothing_when_no_range_covers_the_wire() {
    let host = sheath("DJ7021");
    let connector_library = library(vec![host.clone(), seal("S-NARROW", 75, 100)]);
    // 6.0 mm² 超出了唯一候选的范围 —— 宁可没有结论，也不能随便给一个
    assert!(connector_library.pick(&host, PartKind::Seal, Some(600)).is_none());
}

#[test]
fn covers_wire_is_unbounded_when_the_range_is_missing() {
    let plain = ConnectorPart::new("P", PartKind::Other);
    assert!(plain.covers_wire(Some(1)));
    assert!(plain.covers_wire(Some(6000)));
    assert!(plain.covers_wire(None));
    // 护套和盲堵不按线径分型
    assert!(sheath("H").covers_wire(Some(1)));
    assert!(ConnectorPart::new("PLUG", PartKind::Plug).covers_wire(Some(6000)));
}

#[test]
fn hosts_of_walks_back_from_a_terminal_to_its_sheaths() {
    let connector_library = library(vec![
        sheath("DJ7021"),
        sheath("DJ7021-2"),
        terminal("DJ621"),
        {
            let mut other = sheath("DJ9012");
            other.series = "2.8".into();
            other
        },
    ]);
    let term = connector_library.get("DJ621").unwrap().clone();
    let hosts = connector_library.hosts_of(&term);
    assert_eq!(hosts.len(), 2, "只回同系列的护套，2.8 系列不该掺进来");
    assert!(hosts.iter().all(|host| host.series == "6.3"));
}

#[test]
fn search_requires_every_term_like_the_standard_parts_page() {
    let mut a = sheath("DJ7021-6.3-21");
    a.name = "六孔护套".into();
    let mut b = sheath("DJ7021-2.8-11");
    b.name = "十一孔护套".into();
    let connector_library = library(vec![a, b]);

    assert_eq!(connector_library.search("6.3 六孔").len(), 1);
    assert_eq!(connector_library.search("护套").len(), 2);
    assert!(
        connector_library.search("六孔 2.8").is_empty(),
        "两个词分属两条记录，不算命中"
    );
    assert_eq!(connector_library.search("   ").len(), 2, "空关键字等于不过滤");
}

#[test]
fn group_list_is_deduped_and_skips_blanks() {
    let connector_library = library(vec![
        sheath("A"),
        {
            let mut b = sheath("B");
            b.group = " 安普 ".into();
            b
        },
        {
            let mut c = sheath("C");
            c.group = " 安普 ".into();
            c
        },
        {
            let mut d = sheath("D");
            d.group = "  ".into();
            d
        },
    ]);
    assert_eq!(
        connector_library.group_list(),
        vec!["DG".to_string(), "安普".to_string()]
    );
}

#[test]
fn legacy_entries_without_a_group_load_as_dg() {
    let dir = temp_dir("legacygroup");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("connector_library.json");
    std::fs::write(&path, r#"{"条目":[{"件号":"OLD-1","类别":"护套"}]}"#).unwrap();
    let connector_library = ConnectorLibrary::load(&path);
    assert_eq!(connector_library.get("OLD-1").unwrap().group, LEGACY_GROUP);
    assert_eq!(connector_library.group_list(), vec!["DG".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn search_finds_the_group_name() {
    let mut amp = sheath("AMP-1");
    amp.group = "安普".into();
    let connector_library = library(vec![sheath("DG-1"), amp]);
    assert_eq!(connector_library.search("安普").len(), 1);
}

#[test]
fn series_list_is_deduped_and_skips_blanks() {
    let connector_library = library(vec![
        sheath("A"),
        {
            let mut b = sheath("B");
            b.series = " 6.3 ".into(); // 首尾空格不该产生第二个系列
            b
        },
        {
            let mut c = sheath("C");
            c.series = String::new();
            c
        },
    ]);
    assert_eq!(connector_library.series_list(), vec!["6.3".to_string()]);
}

#[test]
fn save_writes_chinese_keys_and_keeps_the_meta_note() {
    let dir = temp_dir("save");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("connector_library.json");
    std::fs::write(&path, r#"{"_meta":{"说明":"手写的说明不许丢"},"条目":[]}"#).unwrap();

    let mut connector_library = ConnectorLibrary::load(&path);
    let mut part = sheath("dj7021");
    part.name = "六孔护套".into();
    if let PartSpec::Sheath(spec) = &mut part.spec {
        spec.sealing = "IP67".into();
    }
    connector_library.upsert(part);
    // 端子只写端子字段，不写孔数 / 防护等级
    connector_library.upsert(terminal("dj621"));
    connector_library.save().unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("手写的说明不许丢"), "meta 要原样带回");
    assert!(text.contains("\"分组\": \"DG\""), "分组要写回中文键");
    assert!(text.contains("\"类别\": \"护套\""));
    assert!(text.contains("\"防水等级\": \"IP67\""));
    assert!(text.contains("\"线径下限\": 75"));
    // 保存后护套没有线径字段，端子没有孔数 / 防水字段
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    let items = doc["条目"].as_array().unwrap();
    let housing = items
        .iter()
        .find(|item| item["件号"].as_str().unwrap().eq_ignore_ascii_case("DJ7021"))
        .unwrap();
    assert!(housing.get("孔数").is_some());
    assert!(housing.get("线径下限").is_none());
    let terminal = items
        .iter()
        .find(|item| item["件号"].as_str().unwrap().eq_ignore_ascii_case("DJ621"))
        .unwrap();
    assert!(terminal.get("线径下限").is_some());
    assert!(terminal.get("孔数").is_none(), "端子不写孔数");
    assert!(terminal.get("防水等级").is_none(), "端子不写防护等级");

    // 读回来还是同一条（件号统一存成大写）
    let again = ConnectorLibrary::load(&path);
    assert_eq!(again.len(), 2);
    let part = again.get("DJ7021").unwrap();
    assert_eq!(part.kind(), PartKind::Sheath);
    assert_eq!(part.cavities(), Some(6));
    assert_eq!(part.sealing(), "IP67");
    assert_eq!(again.get("DJ621").unwrap().wire_lo(), Some(75));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_of_a_library_that_was_never_loadable_creates_the_file() {
    let dir = temp_dir("fresh");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sub").join("connector_library.json");

    let mut connector_library = ConnectorLibrary::empty();
    connector_library.path = path.clone();
    connector_library.upsert(terminal("DJ621"));
    connector_library.save().unwrap();

    assert!(
        path.exists(),
        "目录不存在也要能建出来（write_atomic 负责建父目录）"
    );
    assert_eq!(ConnectorLibrary::load(&path).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn remove_is_idempotent() {
    let mut connector_library = library(vec![terminal("DJ621")]);
    assert!(connector_library.remove("dj621"));
    assert!(!connector_library.remove("DJ621"));
    assert!(connector_library.is_empty());
}

#[test]
fn from_fields_drops_fields_that_do_not_belong_to_the_kind() {
    // 端子混入孔数 / 防护等级：构造时丢掉
    let part = ConnectorPart::from_fields(PartFields {
        code: "T1".into(),
        name: String::new(),
        kind: PartKind::Terminal,
        group: "DG".into(),
        series: "6.3".into(),
        cavities: Some(4),
        gender: "插座".into(),
        wire_lo: Some(35),
        wire_hi: Some(75),
        rated_current_ma: Some(10_000),
        sealing: "IP67".into(),
        fits: vec!["H1".into()],
        remark: String::new(),
    });
    assert_eq!(part.cavities(), None);
    assert_eq!(part.sealing(), "");
    assert_eq!(part.wire_lo(), Some(35));
    assert_eq!(part.rated_current_ma(), Some(10_000));
    assert_eq!(part.fits(), &["H1".to_string()][..]);

    // 护套混入线径 / 额定电流 / 适配覆盖：也丢掉
    let housing = ConnectorPart::from_fields(PartFields {
        code: "H1".into(),
        name: String::new(),
        kind: PartKind::Sheath,
        group: "DG".into(),
        series: "6.3".into(),
        cavities: Some(2),
        gender: "插座".into(),
        wire_lo: Some(35),
        wire_hi: Some(75),
        rated_current_ma: Some(10_000),
        sealing: "IP67".into(),
        fits: vec!["T1".into()],
        remark: String::new(),
    });
    assert_eq!(housing.wire_lo(), None);
    assert_eq!(housing.rated_current_ma(), None);
    assert!(housing.fits().is_empty());
    assert_eq!(housing.cavities(), Some(2));
    assert_eq!(housing.sealing(), "IP67");

    // 盲堵只保留 fits
    let plug = ConnectorPart::from_fields(PartFields {
        code: "P1".into(),
        name: String::new(),
        kind: PartKind::Plug,
        group: "DG".into(),
        series: "6.3".into(),
        cavities: Some(9),
        gender: "插座".into(),
        wire_lo: Some(35),
        wire_hi: Some(75),
        rated_current_ma: Some(100),
        sealing: "IP67".into(),
        fits: vec!["H1".into()],
        remark: String::new(),
    });
    assert_eq!(plug.cavities(), None);
    assert_eq!(plug.gender(), "");
    assert_eq!(plug.wire_lo(), None);
    assert_eq!(plug.fits(), &["H1".to_string()][..]);
}

#[test]
fn validate_part_checks_fields_by_kind() {
    // 护套：系列 + 孔数
    let mut housing = sheath("H1");
    assert!(validate_part(&housing).is_ok());
    housing.series.clear();
    assert!(validate_part(&housing).unwrap_err().contains("系列"));
    housing.series = "6.3".into();
    if let PartSpec::Sheath(spec) = &mut housing.spec {
        spec.cavities = None;
    }
    assert!(validate_part(&housing).unwrap_err().contains("孔数"));

    // 端子：系列 + 线径下限；上限不能小于下限
    let term = terminal("T1");
    assert!(validate_part(&term).is_ok());
    let mut no_wire = term.clone();
    if let PartSpec::Terminal(spec) = &mut no_wire.spec {
        spec.wire_lo = None;
    }
    assert!(validate_part(&no_wire).unwrap_err().contains("线径下限"));
    let mut reversed = term.clone();
    if let PartSpec::Terminal(spec) = &mut reversed.spec {
        spec.wire_lo = Some(150);
        spec.wire_hi = Some(75);
    }
    assert!(validate_part(&reversed).unwrap_err().contains("下限"));

    // 防水栓：也要线径下限
    let mut seal_part = seal("S1", 75, 150);
    assert!(validate_part(&seal_part).is_ok());
    seal_part.spec = PartSpec::Seal(SealSpec {
        wire_lo: None,
        wire_hi: None,
        fits: Vec::new(),
    });
    assert!(validate_part(&seal_part).unwrap_err().contains("线径下限"));

    // 盲堵：公共字段齐就行
    let mut plug = ConnectorPart::new("P1", PartKind::Plug);
    plug.series = "6.3".into();
    assert!(validate_part(&plug).is_ok());
    plug.series.clear();
    assert!(validate_part(&plug).unwrap_err().contains("系列"));

    // 其它：不要求系列
    let mut other = ConnectorPart::new("O1", PartKind::Other);
    other.group = "DG".into();
    assert!(validate_part(&other).is_ok());
}

#[test]
fn legacy_json_cross_kind_fields_are_ignored() {
    let dir = temp_dir("dirty-legacy");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("connector_library.json");
    std::fs::write(
        &path,
        r#"{"条目":[{"件号":"T1","类别":"端子","系列":"6.3","孔数":4,"防护等级":"IP67","线径下限":35,"线径上限":75}]}"#,
    )
    .unwrap();
    let connector_library = ConnectorLibrary::load(&path);
    let part = connector_library.get("T1").unwrap();
    assert_eq!(part.kind(), PartKind::Terminal);
    assert_eq!(part.cavities(), None, "端子不读旧数据混进来的孔数");
    assert_eq!(part.sealing(), "", "端子不读旧数据混进来的防护等级");
    assert_eq!(part.wire_lo(), Some(35));
    assert_eq!(part.wire_hi(), Some(75));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn serde_stays_flat_and_roundtrips_old_snapshots() {
    let part = terminal("T1");
    let value = serde_json::to_value(&part).unwrap();
    assert_eq!(value["kind"], "端子");
    assert_eq!(value["wireLo"], 75);
    assert!(value.get("cavities").is_some(), "删掉的字段仍输出 null，保持快照结构");
    assert_eq!(value["cavities"], serde_json::Value::Null);
    let back: ConnectorPart = serde_json::from_value(value).unwrap();
    assert_eq!(back.kind(), PartKind::Terminal);
    assert_eq!(back.wire_lo(), Some(75));
    assert_eq!(back.wire_hi(), Some(150));
}

/// 每个用例一个独立目录，互不干扰（并行跑测试时同名的会打架）。
fn temp_dir(tag: &str) -> std::path::PathBuf {
    static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "carre-connector_library-{}-{}-{}",
        std::process::id(),
        tag,
        n
    ))
}
