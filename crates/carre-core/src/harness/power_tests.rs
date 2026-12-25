//! 电源分配 / 接地的单测。
//!
//! 这里钉住三件事：
//!
//! 1. **供电链路顺着「上游」走**，走不到电源（断了 / 成环）必须报出来；
//! 2. **汇总按孔的实际引用算**（跨线束），负载是各孔额定电流的和；
//! 3. **引用悬空要挡**：指到不存在的保险丝比没填坏得多，看着像填好了。

use super::*;

/// 临时目录（孔位要落盘才读得出来）。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let stamp = format!(
            "{}-{}",
            tag,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let path = std::env::temp_dir().join(format!("carre-power-{stamp}"));
        std::fs::create_dir_all(&path).expect("建临时目录");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fuse(id: &str, code: &str, rating_ma: Option<u32>, upstream: &str) -> Fuse {
    Fuse {
        id: id.to_string(),
        code: code.to_string(),
        rating_ma,
        upstream: upstream.to_string(),
        ..Fuse::default()
    }
}

fn ground(id: &str, code: &str) -> GroundPoint {
    GroundPoint {
        id: id.to_string(),
        code: code.to_string(),
        ..GroundPoint::default()
    }
}

/// 一个孔：类型 + 电流 + 引用。
fn pin(no: &str, kind: &str, current_ma: Option<u32>, fuse: &str, ground: &str) -> Pin {
    Pin {
        no: no.to_string(),
        state: PinState::Used.as_str().to_string(),
        signal: "SIG".to_string(),
        kind: kind.to_string(),
        current_ma,
        fuse: fuse.to_string(),
        ground: ground.to_string(),
        ..Pin::default()
    }
}

/// 一条线束：一个接插件，孔位表落盘后返回（汇总从盘上读）。
///
/// 每条线束落到 `dir/<id>/` 下 —— 同一个目录里两条线束的 `pins/c-0001.json`
/// 会互相覆盖（接插件 id 只在一条线束里唯一，§2.3）。
fn harness(dir: &std::path::Path, id: &str, code: &str, pins: Vec<Pin>) -> Harness {
    let mut item = Harness::new(id, code);
    item.path = Some(dir.join(id));
    item.connectors = vec![Connector {
        id: "c-0001".to_string(),
        code: format!("{code}.C01"),
        model: "DJ7021-1.5-11".to_string(),
        cavities: pins.len() as u32,
        ..Connector::default()
    }];
    let mut set = PinSet {
        connector: "c-0001".to_string(),
        configs: std::collections::BTreeMap::new(),
    };
    set.configs.insert(PinSet::DEFAULT_CONFIG.to_string(), pins);
    item.save_pins(&set).expect("写孔位");
    item
}

// ───────────────────────────── 编号 ─────────────────────────────

#[test]
fn next_code_counts_max_not_rows() {
    let fuses = vec![
        fuse("f-0001", "F01", None, ""),
        // 删掉 F02 之后新建，不该又生出 F02（盒子上已经印着这个号了）
        fuse("f-0003", "F05", None, ""),
    ];
    assert_eq!(next_fuse_code(&fuses), "F06");
    // 补零：盒子的丝印就是 F01 起
    assert_eq!(next_fuse_code(&[]), "F01");
    // 认不出的编号不参与取最大值（人改成 MAIN 了）
    assert_eq!(next_fuse_code(&[fuse("f-0002", "MAIN", None, "")]), "F01");
}

#[test]
fn ground_codes_do_not_pad() {
    assert_eq!(next_ground_code(&[]), "G1");
    assert_eq!(
        next_ground_code(&[ground("gp-0001", "G1"), ground("gp-0002", "G7")]),
        "G8"
    );
}

// ───────────────────────────── 查找与链路 ─────────────────────────────

#[test]
fn finds_by_id_then_code() {
    let fuses = vec![fuse("f-0001", "F01", None, "")];
    assert_eq!(
        find_fuse(&fuses, "f-0001").map(fuse_label),
        Some("F01".to_string())
    );
    // 孔位表里人照着盒子手填过 F01，不能因为改成 id 引用就全变成「不存在」
    assert_eq!(
        find_fuse(&fuses, "f01").map(fuse_label),
        Some("F01".to_string())
    );
    // 常量不是保险丝
    assert!(find_fuse(&fuses, "BAT").is_none());
    assert!(find_fuse(&fuses, "").is_none());

    let grounds = vec![ground("gp-0001", "G1")];
    assert_eq!(
        find_ground(&grounds, "g1").map(ground_label),
        Some("G1".to_string())
    );
    assert!(find_ground(&grounds, "G9").is_none());
}

#[test]
fn source_text_speaks_chinese() {
    let fuses = vec![fuse("f-0001", "F01", None, "BAT")];
    assert_eq!(source_text("BAT", &fuses), "常电 BAT");
    assert_eq!(source_text("ig", &fuses), "点火 IG");
    assert_eq!(source_text("acc", &fuses), "附件 ACC");
    assert_eq!(source_text("F01", &fuses), "上游 F01");
    assert_eq!(source_text("", &fuses), "未填");
    // 指到不存在的保险丝：原样显示（报错另走 power_problems），不能吞掉它写了什么
    assert_eq!(source_text("F99", &fuses), "F99");
}

#[test]
fn chain_walks_upstream_to_a_constant() {
    let fuses = vec![
        fuse("f-0001", "F01", None, "BAT"),
        fuse("f-0002", "F02", None, "f-0001"),
        fuse("f-0003", "F03", None, "F02"),
    ];
    assert_eq!(
        fuse_chain(&fuses[2], &fuses),
        vec!["F03", "F02", "F01", "常电 BAT"]
    );
}

#[test]
fn chain_stops_on_cycle_instead_of_spinning() {
    let fuses = vec![
        fuse("f-0001", "F01", None, "F02"),
        fuse("f-0002", "F02", None, "F01"),
    ];
    let chain = fuse_chain(&fuses[0], &fuses);
    assert_eq!(chain.first().map(String::as_str), Some("F01"));
    // 必须点明成环，而且不能无限往下走
    assert!(chain.iter().any(|item| item.contains("成环")), "{chain:?}");
    assert!(chain.len() <= 4);
}

#[test]
fn chain_keeps_dangling_upstream_visible() {
    let fuses = vec![fuse("f-0001", "F01", None, "F99")];
    assert_eq!(fuse_chain(&fuses[0], &fuses), vec!["F01", "F99"]);
}

// ───────────────────────────── 硬门 ─────────────────────────────

#[test]
fn problems_on_duplicate_and_missing_codes() {
    let fuses = vec![
        fuse("f-0001", "F01", None, "BAT"),
        // 大小写不同也算重复：盒子上分不清 f01 和 F01
        fuse("f-0002", "f01", None, "BAT"),
        fuse("f-0003", "", None, ""),
    ];
    let problems = power_problems(&fuses, &[]);
    // 报错写人填的那个写法（`F01`），但要认出 `f01` 是同一个号
    assert!(
        problems
            .iter()
            .any(|item| item.contains("F01") && item.contains("2 次")),
        "{problems:?}"
    );
    assert!(
        problems.iter().any(|item| item.contains("没填编号")),
        "{problems:?}"
    );
}

#[test]
fn problems_on_dangling_upstream() {
    let fuses = vec![fuse("f-0001", "F01", None, "F99")];
    let problems = power_problems(&fuses, &[]);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("F99"), "{problems:?}");
}

#[test]
fn problems_on_cycle() {
    let fuses = vec![
        fuse("f-0001", "F01", None, "F02"),
        fuse("f-0002", "F02", None, "F01"),
    ];
    let problems = power_problems(&fuses, &[]);
    assert!(
        problems.iter().any(|item| item.contains("成环")),
        "{problems:?}"
    );
}

#[test]
fn empty_upstream_is_a_note_not_a_problem() {
    // 主保险直连蓄电池，上游本来就可能是空的 —— 挡起来就没法先存再补
    let fuses = vec![fuse("f-0001", "F01", Some(60000), "")];
    assert!(power_problems(&fuses, &[]).is_empty());
}

// ───────────────────────────── 汇总 ─────────────────────────────

#[test]
fn builds_load_across_harnesses() {
    let dir = TempDir::new("load");
    let fuses = vec![fuse("f-0001", "F01", Some(15000), "BAT")];
    let one = harness(
        &dir.0,
        "h-0001",
        "HX-0101",
        vec![pin("1", "电源", Some(8000), "f-0001", "")],
    );
    // 另一条线束也挂在这条保险丝上：跨线束合计才是这条保险丝的真实负载
    let two = harness(
        &dir.0,
        "h-0002",
        "HX-0102",
        vec![
            pin("2", "电源", Some(5000), "F01", ""),
            // 接地孔不计入保险丝负载
            pin("3", "接地", Some(2000), "", "gp-0001"),
        ],
    );
    let doc = build_power(&[one, two], &fuses, &[ground("gp-0001", "G1")]);
    assert_eq!(doc.fuses.len(), 1);
    assert_eq!(doc.fuses[0].members.len(), 2);
    assert_eq!(doc.fuses[0].load_ma, 13000);
    assert_eq!(doc.fuses[0].chain, vec!["F01", "常电 BAT"]);
    assert_eq!(doc.grounds[0].members.len(), 1);
    // 保险丝还够用（13 A < 15 A）
    assert!(!doc.fuses[0].overload());
}

#[test]
fn overload_is_a_note() {
    let dir = TempDir::new("over");
    // 8 A + 5 A 挂在 10 A 保险丝上：超了
    let one = harness(
        &dir.0,
        "h-0001",
        "HX-0101",
        vec![
            pin("1", "电源", Some(8000), "f-0001", ""),
            pin("2", "电源", Some(5000), "f-0001", ""),
        ],
    );
    let fuses = vec![fuse("f-0001", "F01", Some(10000), "BAT")];
    let doc = build_power(&[one], &fuses, &[]);
    assert_eq!(doc.fuses[0].load_ma, 13000);
    assert!(doc.fuses[0].overload());
    // 只提示、不挡保存（过载可能是该换保险丝，也可能是孔上的额定值抄错了）
    assert!(doc.problems.is_empty(), "{:?}", doc.problems);
    assert!(
        doc.notes.iter().any(|note| note.contains("超过")),
        "{:?}",
        doc.notes
    );
}

#[test]
fn no_rating_means_no_overload() {
    let dir = TempDir::new("norating");
    let one = harness(
        &dir.0,
        "h-0001",
        "HX-0101",
        vec![pin("1", "电源", Some(30000), "f-0001", "")],
    );
    let fuses = vec![fuse("f-0001", "F01", None, "BAT")];
    let doc = build_power(&[one], &fuses, &[]);
    // 没填额定值就「算不出来」，不能当成 0 A 报过载
    assert!(!doc.fuses[0].overload());
    assert!(
        doc.notes.iter().any(|note| note.contains("没填额定电流")),
        "{:?}",
        doc.notes
    );
}

#[test]
fn bare_pins_are_listed_separately() {
    let dir = TempDir::new("bare");
    let one = harness(
        &dir.0,
        "h-0001",
        "HX-0101",
        vec![
            pin("1", "电源", Some(8000), "", ""),
            pin("2", "接地", Some(2000), "", ""),
            // 信号孔不该进这两张单子
            pin("3", "信号", Some(10), "", ""),
        ],
    );
    let doc = build_power(&[one], &[], &[]);
    assert_eq!(doc.bare_power.len(), 1);
    assert_eq!(doc.bare_ground.len(), 1);
    assert!(doc.notes.iter().any(|note| note.contains("电源孔")));
}

#[test]
fn empty_fuse_is_a_note_not_a_problem() {
    // 先建保险丝、后挂孔是正常顺序：空着不能挡保存（§20 第 6 条的教训）
    let dir = TempDir::new("empty");
    let fuses = vec![fuse("f-0001", "F01", Some(15000), "BAT")];
    let doc = build_power(&[harness(&dir.0, "h-0001", "HX-0101", vec![])], &fuses, &[]);
    assert!(doc.problems.is_empty(), "{:?}", doc.problems);
    assert!(doc.notes.iter().any(|note| note.contains("还没挂孔")));
}

// ───────────────────────────── 引用校验 ─────────────────────────────

#[test]
fn dangling_refs_are_blocked() {
    let fuses = vec![fuse("f-0001", "F01", None, "BAT")];
    let grounds = vec![ground("gp-0001", "G1")];

    assert!(pin_ref_problems(&pin("1", "电源", None, "f-0001", ""), &fuses, &grounds).is_empty());
    assert!(pin_ref_problems(&pin("1", "电源", None, "F01", ""), &fuses, &grounds).is_empty());
    // 指到一条不存在的保险丝
    let problems = pin_ref_problems(&pin("1", "电源", None, "F07", ""), &fuses, &grounds);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("F07"), "{problems:?}");
    // 接地点同理
    let problems = pin_ref_problems(&pin("2", "接地", None, "", "G9"), &fuses, &grounds);
    assert!(problems[0].contains("G9"), "{problems:?}");
}

#[test]
fn fuse_in_pin_is_not_counted_as_downstream_load() {
    let dir = TempDir::new("fuse-in");
    let fuses = vec![fuse("f-0001", "F01", Some(15000), "BAT")];
    let mut feed = pin("1", "电源", Some(10000), "f-0001", "");
    feed.fuse_terminal = "IN".to_string();
    let mut load = pin("2", "电源", Some(5000), "f-0001", "");
    load.fuse_terminal = "OUT".to_string();
    let doc = build_power(
        &[harness(&dir.0, "h-0001", "HX-0101", vec![feed, load])],
        &fuses,
        &[],
    );
    let item = &doc.fuses[0];
    assert_eq!(item.members.len(), 1, "{:?}", item.members);
    assert_eq!(item.members[0].pin, "2");
    assert_eq!(item.load_ma, 5000);
}

#[test]
fn bad_fuse_terminal_is_reported() {
    let fuses = vec![fuse("f-0001", "F01", None, "BAT")];
    let mut bad = pin("1", "电源", None, "f-0001", "");
    bad.fuse_terminal = "BOTH".to_string();
    let problems = pin_ref_problems(&bad, &fuses, &[]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("BOTH"), "{problems:?}");
    assert_eq!(Pin::normalize_fuse_terminal(" in "), "IN");
    assert_eq!(Pin::normalize_fuse_terminal("输出"), "OUT");
    assert_eq!(Pin::normalize_fuse_terminal("nope"), "");
}

#[test]
fn empty_pins_are_not_checked() {
    let mut blank = pin("1", "电源", None, "F07", "G9");
    blank.state = PinState::Blank.as_str().to_string();
    // 空置孔没有电气含义，指错了也不装端子 —— 报它只会让人以为自己填错了
    assert!(pin_ref_problems(&blank, &[], &[]).is_empty());
}

// ───────────────────────────── 存档 ─────────────────────────────

#[test]
fn power_set_round_trips() {
    let dir = TempDir::new("store");
    let path = dir.0.join("power.json");
    let mut power = PowerSet {
        fuses: vec![fuse("f-0001", "F01", Some(15000), "BAT")],
        grounds: vec![ground("gp-0001", "G1")],
        ..Default::default()
    };
    std::fs::create_dir_all(&dir.0).expect("建目录");
    // save_power 写的是 harness_root()，这里直接走 write_atomic 验序列化
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "保险丝": power.fuses.iter().map(Fuse::to_json).collect::<Vec<_>>(),
        "接地点": power.grounds.iter().map(GroundPoint::to_json).collect::<Vec<_>>(),
    }))
    .expect("序列化");
    crate::catalog::write_atomic(&path, text.as_bytes()).expect("写文件");
    let back: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("读回")).expect("解析");
    let fuses: Vec<Fuse> = list_at(&back, "保险丝")
        .iter()
        .filter_map(Fuse::from_json)
        .collect();
    let grounds: Vec<GroundPoint> = list_at(&back, "接地点")
        .iter()
        .filter_map(GroundPoint::from_json)
        .collect();
    assert_eq!(fuses, power.fuses);
    assert_eq!(grounds, power.grounds);
    power.fuses.clear();
    assert!(power.fuses.is_empty());
}
