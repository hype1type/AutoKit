use super::*;

/// 造一个护套（6.3 系列，6 孔，母）。
fn sheath(code: &str) -> ConnectorPart {
    let mut part = ConnectorPart::new(code, PartKind::Sheath);
    part.series = "6.3".into();
    part.cavities = Some(6);
    part.gender = "母".into();
    part
}

/// 造一个端子（6.3 系列，0.75~1.5 mm²）。
fn terminal(code: &str) -> ConnectorPart {
    let mut part = ConnectorPart::new(code, PartKind::Terminal);
    part.series = "6.3".into();
    part.wire_lo = Some(75);
    part.wire_hi = Some(150);
    part
}

/// 造一个防水栓（6.3 系列，指定线径区间）。
fn seal(code: &str, lo: u32, hi: u32) -> ConnectorPart {
    let mut part = ConnectorPart::new(code, PartKind::Seal);
    part.series = "6.3".into();
    part.wire_lo = Some(lo);
    part.wire_hi = Some(hi);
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
    borrowed.fits = vec!["dj7021".into()]; // 用户手写的小写件号也要认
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
    borrowed.fits = vec!["DG-HOST".into()];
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
    part.wire_lo = Some(75);
    connector_library.upsert(part);
    connector_library.save().unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("手写的说明不许丢"), "meta 要原样带回");
    assert!(text.contains("\"分组\": \"DG\""), "分组要写回中文键");
    assert!(text.contains("\"类别\": \"护套\""));
    assert!(text.contains("\"线径下限\": 75"));

    // 读回来还是同一条（件号统一存成大写）
    let again = ConnectorLibrary::load(&path);
    assert_eq!(again.len(), 1);
    let part = again.get("DJ7021").unwrap();
    assert_eq!(part.kind, PartKind::Sheath);
    assert_eq!(part.cavities, Some(6));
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
