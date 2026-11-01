//! 「解析 1000 条到出结果」耗时基准（与 `bench/bench_py.py` 完全同口径）。
//!
//! 镜像 `tools/parser.rs` 的 `parse_all` 主循环，去掉界面渲染与历史库入库：
//!
//! ```text
//! parse_code → attach_to(规格) → 批次内计数 → 历史库查重 → build_record
//!            → 标记同步 → 统计成功/失败/重复/新增 → build_summary
//! ```
//!
//! 计时口径：1 轮 = 1000 条；先预热 1 轮，再跑 N 轮取**最快一轮**，同时给出中位数。
//!
//! 用法（在 `rust/` 下）：
//!
//! ```text
//! cargo run --release -p carre-core --example bench_parse -- ../bench/codes.txt 7
//! ```
//!
//! 首个参数是编号文件路径（默认 `../bench/codes.txt`），第二个是计时轮数（默认 7）。

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::time::Instant;

use carre_core::constants::{all_fields, DEFAULT_FIELDS};
use carre_core::parser::{normalize_code, parse_code};
use carre_core::report::{build_record, build_summary, DupSource, DuplicateInfo, Kind, Record};
use carre_core::specs::{attach_to, get_specs, SpecBook};
use carre_core::storage::{HistoryManager, MarkManager};

fn read_lines(path: &PathBuf) -> Vec<String> {
    let text = std::fs::read_to_string(path).expect("读取编号文件失败");
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(normalize_code)
        .collect()
}

struct Ctx<'a> {
    specs: &'a SpecBook,
    history: &'a HistoryManager,
    marks: &'a MarkManager,
    fields: Vec<&'static str>,
    dup_enabled: bool,
}

/// 跑一轮完整解析，返回 (记录数, 汇总行)。
fn one_round(codes: &[String], ctx: &Ctx<'_>) -> (usize, String) {
    let mut success = 0usize;
    let mut fail = 0usize;
    let mut dup_count = 0usize;
    let mut new_codes: Vec<String> = Vec::new();
    let mut new_seen: BTreeSet<String> = BTreeSet::new();
    let mut batch_seen: HashMap<String, usize> = HashMap::new();
    let mut records: Vec<Record> = Vec::with_capacity(codes.len());

    for (idx, code) in codes.iter().enumerate() {
        let mut parsed = parse_code(code, None);
        attach_to(&mut parsed, ctx.specs);

        let occurrences = *batch_seen.get(code).unwrap_or(&0);
        batch_seen.insert(code.clone(), occurrences + 1);

        let dup = if parsed.is_error() || !ctx.dup_enabled {
            DuplicateInfo::default()
        } else {
            let (in_history, count, first_time) = ctx.history.query(code);
            if in_history {
                DuplicateInfo::new(DupSource::History, count, first_time)
            } else if occurrences > 0 {
                DuplicateInfo::new(DupSource::Batch, (occurrences + 1) as i64, "")
            } else {
                DuplicateInfo::default()
            }
        };

        let mut record = build_record(
            idx + 1,
            code,
            "",
            &parsed,
            &dup,
            &ctx.fields,
            ctx.dup_enabled,
        );
        record.history_marked = ctx.marks.is_marked(code);

        if record.kind == Kind::Error {
            fail += 1;
        } else {
            success += 1;
        }
        if dup.is_dup() {
            dup_count += 1;
        } else if record.kind != Kind::Error && !new_seen.contains(code) {
            new_seen.insert(code.clone());
            new_codes.push(code.clone());
        }
        records.push(record);
    }

    let summary = build_summary(codes.len(), success, fail, dup_count, new_codes.len());
    (records.len(), summary)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = PathBuf::from(
        args.first()
            .map(String::as_str)
            .unwrap_or("../bench/codes.txt"),
    );
    let runs: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(7);

    let codes = read_lines(&path);
    let specs = get_specs();
    let history = HistoryManager::default();
    let marks = MarkManager::default();
    let fields: Vec<&'static str> = all_fields()
        .into_iter()
        .filter(|f| DEFAULT_FIELDS.contains(f))
        .collect();

    let ctx = Ctx {
        specs,
        history: &history,
        marks: &marks,
        fields,
        dup_enabled: true,
    };

    // 预热一轮：加载目录 / 规格缓存，warm up 分配器。
    let t0 = Instant::now();
    let (_, summary) = one_round(&codes, &ctx);
    let warm = t0.elapsed().as_secs_f64() * 1000.0;

    let mut times = Vec::with_capacity(runs);
    for _ in 0..runs {
        let t0 = Instant::now();
        let _ = one_round(&codes, &ctx);
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
    }

    let best = times.iter().cloned().fold(f64::MAX, f64::min);
    let mut sorted = times.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = sorted[sorted.len() / 2];

    println!("输入           : {} 条（{}）", codes.len(), path.display());
    println!("预热首轮       : {warm:.1} ms");
    println!(
        "最佳一轮       : {best:.1} ms  →  {:.1} µs/条",
        best / codes.len() as f64 * 1000.0
    );
    println!("中位数         : {median:.1} ms");
    let joined: Vec<String> = times.iter().map(|t| format!("{t:.1}")).collect();
    println!("各轮           : {} ms", joined.join(", "));
    println!("汇总行         : {summary}");

    // 顺手打一条首条标题，便于确认两边结果一致（不是计时的一部分）。
    let parsed = {
        let mut p = parse_code(&codes[0], None);
        attach_to(&mut p, specs);
        p
    };
    let rec = build_record(
        1,
        &codes[0],
        "",
        &parsed,
        &DuplicateInfo::default(),
        &ctx.fields,
        true,
    );
    println!("首条标题       : {}", rec.title);
}
