//! 电源分配计算（只读、派生，不落盘）。
//!
//! 目标是把「这条保险丝 / 这路馈电 / 这个搭铁点到底扛不扛得住」算清楚：
//!
//! - 每个电源孔直接挂在一条保险丝上；保险丝再沿上游串成树。
//! - 每条保险丝同时给出**本路直接负载**与**含下游保险丝的累计负载**。
//! - 负载电流缺失时不猜 0：单独记数，状态降为「待补电流」。
//! - 必要额定电流按项目负载率（默认 70%）折算，并给出标准保险丝档位推荐。
//! - 端子额定、导线载流按既有口径（ISO 6722 薄壁单根 30℃ × 成束 0.7）复核。
//! - 所有问题带稳定键与对象 id，供规则中心 / 电源页 / 图纸跳转共用。
//!
//! 这里不读写文件、不依赖 Tauri；命令层负责把全部线束和接插件库传进来。

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::connector_library::{ConnectorLibrary, PartKind};

/// 默认负载率：必要额定电流 = 累计负载 ÷ 70%。
pub const DEFAULT_LOAD_FACTOR_PCT: u32 = 70;

/// 常用保险丝档位（mA），升序。只用于给「必要额定电流」找下一档推荐值。
pub const FUSE_STEPS_MA: [u32; 15] = [
    5_000, 7_500, 10_000, 15_000, 20_000, 25_000, 30_000, 40_000, 50_000, 60_000, 80_000,
    100_000, 125_000, 150_000, 200_000,
];

/// 导线载流量表（`mm²×100` → 单根自由散热 mA）。
/// 口径与 `ui/src/ui/wireAmpacity.ts` 一致：薄壁单根 30℃，再乘成束系数 0.7。
const WIRE_AMPACITY_MA: [(u32, u64); 8] = [
    (35, 8_000),
    (50, 11_000),
    (75, 14_000),
    (100, 16_000),
    (150, 20_000),
    (250, 27_000),
    (400, 35_000),
    (600, 45_000),
];

/// 计算口径（项目级 HMI 配置，默认 70%）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerCalcProfile {
    pub load_factor_pct: u32,
}

impl Default for PowerCalcProfile {
    fn default() -> Self {
        Self {
            load_factor_pct: DEFAULT_LOAD_FACTOR_PCT,
        }
    }
}


impl PowerCalcProfile {
    /// 允许的负载率区间（%）：低于 10% 会让保险丝档位虚高，高于 100% 则失去余量意义。
    pub const MIN_LOAD_FACTOR_PCT: u32 = 10;
    pub const MAX_LOAD_FACTOR_PCT: u32 = 100;

    fn factor(&self) -> u32 {
        if self.load_factor_pct == 0 {
            DEFAULT_LOAD_FACTOR_PCT
        } else {
            self.load_factor_pct
                .clamp(Self::MIN_LOAD_FACTOR_PCT, Self::MAX_LOAD_FACTOR_PCT)
        }
    }
}

/// 保险丝核算状态。序列化交给命令层，用 `as_str()` 输出稳定小写值。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PowerCalcStatus {
    #[default]
    Ok,
    Overload,
    MissingRating,
    Unknown,
    Spare,
}

impl PowerCalcStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Overload => "overload",
            Self::MissingRating => "missingRating",
            Self::Unknown => "unknown",
            Self::Spare => "spare",
        }
    }
}

/// 一条保险丝下面直接挂的电源孔（跨线束）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CalcMember {
    pub harness_id: String,
    pub harness_code: String,
    pub connector_id: String,
    pub connector_code: String,
    pub pin: String,
    pub signal: String,
    pub desc: String,
    pub kind: String,
    pub current_ma: Option<u32>,
    pub terminal: String,
    pub terminal_rating_ma: Option<u32>,
    /// 孔位声明的线径要求（`mm²×100`）。
    pub wire: Option<u32>,
    pub wire_ampacity_ma: Option<u64>,
    /// 按该孔负载电流反推的最小标准线径（`mm²×100`，成束 0.7 口径）；超表返回 `None`。
    pub recommended_wire: Option<u32>,
    pub device_id: String,
    pub device_port: String,
    /// 界面上一行：`HX-0101.C03 的 5 号孔 KL30`。
    pub title: String,
}

impl CalcMember {
    fn stable_ref(&self) -> String {
        format!(
            "{}:{}:{}",
            self.harness_id.trim(),
            self.connector_id.trim(),
            self.pin.trim()
        )
    }
}

/// 一条保险丝的核算结果。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FuseCalc {
    pub fuse: Fuse,
    pub box_id: String,
    pub box_code: String,
    pub box_name: String,
    pub feed_code: String,
    pub feed_upstream: String,
    /// 实际生效的上游（已合并盒内馈电上游）：常量、上游保险丝，或空。
    pub upstream: String,
    pub members: Vec<CalcMember>,
    /// 本路直接负载（已知电流之和，mA）。
    pub load_ma: u64,
    /// 含下游保险丝的累计负载（已知电流之和，mA）。
    pub total_ma: u64,
    /// 下游保险丝 id（直接下级）。
    pub child_fuses: Vec<String>,
    /// 本路 + 下游缺失电流的孔数。
    pub missing_current: usize,
    /// 缺失电流是否让合计不完整。
    pub total_complete: bool,
    /// 按负载率折算的必要额定电流（完整且非零时才有）。
    pub required_ma: Option<u64>,
    /// 下一档标准保险丝（mA）。
    pub recommended_fuse_ma: Option<u32>,
    /// 额定负载利用率（‰，整数；只在有额定值时算）。
    pub utilization_permille: Option<u32>,
    pub status: PowerCalcStatus,
}

/// 一路盒内馈电 / 虚拟母线的汇总。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FeedCalc {
    pub box_id: String,
    pub box_code: String,
    pub box_name: String,
    pub code: String,
    pub upstream: String,
    pub upstream_port: String,
    pub rating_ma: Option<u32>,
    pub fuse_ids: Vec<String>,
    pub load_ma: u64,
    /// 该路下所有保险丝的累计负载之和（已去掉本路内部的父子重复计数）。
    pub total_ma: u64,
    pub missing_current: usize,
    pub required_ma: Option<u64>,
    pub overloaded: bool,
}

/// 一只配电盒的汇总。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BoxCalc {
    pub box_id: String,
    pub code: String,
    pub name: String,
    pub feeds: Vec<FeedCalc>,
    pub fuse_count: usize,
    pub total_ma: u64,
}

/// 一个搭铁点的核算结果。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GroundCalc {
    pub ground: GroundPoint,
    pub members: Vec<PinUse>,
    pub capacity: usize,
    pub count: usize,
    pub crowded: bool,
}

/// 一条结构化核算问题：稳定键 + 对象引用 + 文案。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CalcIssue {
    /// 稳定问题键（由对象 id 组成，不随提示文字变化）。
    pub key: String,
    /// 规则名，如 `fuse-overload` / `feed-overload` / `pin-wire-amp`。
    pub rule: String,
    /// `error` / `warn`。
    pub severity: String,
    pub title: String,
    pub detail: String,
    pub fuse_id: String,
    pub box_id: String,
    pub feed_code: String,
    pub ground_id: String,
    pub harness_id: String,
    pub connector_id: String,
    pub pin: String,
    pub wire_id: String,
}

/// 汇总计数（界面页头 / 卡片用）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CalcSummary {
    pub fuse_count: usize,
    pub loaded_fuse_count: usize,
    pub spare_fuse_count: usize,
    pub overloaded_fuses: usize,
    pub missing_rating_fuses: usize,
    pub unknown_fuses: usize,
    pub feed_count: usize,
    pub overloaded_feeds: usize,
    pub ground_count: usize,
    pub crowded_grounds: usize,
    pub error_count: usize,
    pub warning_count: usize,
}

/// 一次电源分配核算的全部结果。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PowerCalcDoc {
    pub profile: PowerCalcProfile,
    pub fuses: Vec<FuseCalc>,
    pub boxes: Vec<BoxCalc>,
    pub grounds: Vec<GroundCalc>,
    pub issues: Vec<CalcIssue>,
    pub summary: CalcSummary,
    pub unreadable: Vec<String>,
}

/// 查找该端子系列在接插件库里的最高额定电流（mA）。
/// 没填 / 库为空 → `None`（没填不等于扛得住）。
pub fn terminal_rating_for(
    library: &ConnectorLibrary,
    series: &str,
) -> Option<u32> {
    let key = series.trim();
    if key.is_empty() {
        return None;
    }
    library
        .of_kind(PartKind::Terminal)
        .into_iter()
        .filter(|part| part.series.trim().eq_ignore_ascii_case(key))
        .filter_map(|part| match &part.spec {
            crate::connector_library::PartSpec::Terminal(spec) => spec.rated_current_ma,
            _ => None,
        })
        .filter(|ma| *ma > 0)
        .max()
}

/// 某线径在成束 0.7 降额下的载流量（mA）。
pub fn wire_ampacity_ma(wire: Option<u32>) -> Option<u64> {
    let wire = wire?;
    if wire == 0 {
        return None;
    }
    let mut picked = WIRE_AMPACITY_MA[0].1;
    for (size, amp) in WIRE_AMPACITY_MA {
        if wire >= size {
            picked = amp;
        }
    }
    Some(picked * 7 / 10)
}

/// 按负载电流反推最小标准线径（`mm²×100`，与载流量表同一套成束 0.7 口径）。
/// 没填电流或超出现有表的最大档 → `None`（不硬凑一个扛不住的线径）。
pub fn recommended_wire_for(current_ma: Option<u32>) -> Option<u32> {
    let need = u64::from(current_ma?.max(1));
    WIRE_AMPACITY_MA
        .iter()
        .find(|(_, amp)| amp * 7 / 10 >= need)
        .map(|(size, _)| *size)
}

/// 必要额定电流：累计负载 ÷ 负载率，向上取整到 mA。
pub fn required_rating_ma(load_ma: u64, profile: &PowerCalcProfile) -> Option<u64> {
    if load_ma == 0 {
        return None;
    }
    let pct = u64::from(profile.factor());
    Some((load_ma * 100 + pct - 1) / pct)
}

/// 下一档标准保险丝（>= 必要额定电流）；超出最大档返回最大档（由人工确认）。
pub fn recommended_fuse_ma(required_ma: Option<u64>) -> Option<u32> {
    let need = required_ma?;
    FUSE_STEPS_MA
        .iter()
        .copied()
        .find(|step| u64::from(*step) >= need)
        .or_else(|| FUSE_STEPS_MA.last().copied())
}

fn fuse_label_of(fuse: &Fuse) -> String {
    let code = fuse.code.trim();
    if code.is_empty() {
        fuse.id.clone()
    } else {
        code.to_string()
    }
}

fn push_issue(issues: &mut Vec<CalcIssue>, issue: CalcIssue) {
    issues.push(issue);
}

fn issue_base(rule: &str, severity: &str, key: String, title: String, detail: String) -> CalcIssue {
    CalcIssue {
        key,
        rule: rule.to_string(),
        severity: severity.to_string(),
        title,
        detail,
        ..CalcIssue::default()
    }
}

/// 汇集全部线束的已用孔（含所有类型，用于按连接器定位与端子 / 导线复核）。
struct PinCollector;

impl PinCollector {
    fn collect(harnesses: &[Harness], library: &ConnectorLibrary) -> Collected {
        let mut all = Vec::new();
        let mut all_issues = Vec::new();
        for harness in harnesses {
            let sets = harness.load_all_pins();
            for connector in &harness.connectors {
                let Some(set) = sets.get(&connector.id) else {
                    continue;
                };
                let config = set.active_config();
                for pin in set.pins(&config) {
                    if PinState::parse(&pin.state) != PinState::Used {
                        continue;
                    }
                    let member = member_of(harness, connector, pin, library);
                    Self::pin_checks(&member, &mut all_issues);
                    all.push(member);
                }
            }
        }
        Collected {
            members: all,
            issues: all_issues,
        }
    }

    /// 单孔复核：端子压接范围、端子额定电流、孔位声明线径的载流。
    fn pin_checks(member: &CalcMember, issues: &mut Vec<CalcIssue>) {
        let Some(ma) = member.current_ma else {
            return;
        };
        if ma == 0 {
            return;
        }
        let base = member.stable_ref();
        let name = &member.title;
        if let (Some(rated), Some(series)) = (member.terminal_rating_ma, Some(member.terminal.trim()))
        {
            if ma > rated {
                let issue = CalcIssue {
                    fuse_id: String::new(),
                    harness_id: member.harness_id.clone(),
                    connector_id: member.connector_id.clone(),
                    pin: member.pin.clone(),
                    ..issue_base(
                        "pin-terminal-amp",
                        "warn",
                        format!("pin-terminal-amp:{base}"),
                        format!(
                            "{name} 的 {:.1} A 超过 {series} 系列端子的 {:.1} A",
                            ma as f64 / 1000.0,
                            rated as f64 / 1000.0
                        ),
                        "端子长期过流会发热退火；换更大电流的端子系列，或把负载拆到两个孔分流。".to_string(),
                    )
                };
                push_issue(issues, issue);
            }
        }
        if let (Some(wire), Some(can)) = (member.wire, member.wire_ampacity_ma) {
            if u64::from(ma) > can {
                let issue = CalcIssue {
                    fuse_id: String::new(),
                    harness_id: member.harness_id.clone(),
                    connector_id: member.connector_id.clone(),
                    pin: member.pin.clone(),
                    ..issue_base(
                        "pin-wire-amp",
                        "warn",
                        format!("pin-wire-amp:{base}"),
                        format!(
                            "{name} 的 {:.1} A 超过 {} mm² 成束载流量 {:.1} A",
                            ma as f64 / 1000.0,
                            wire as f64 / 100.0,
                            can as f64 / 1000.0
                        ),
                        member.recommended_wire.map_or_else(
                            || "载流按 ISO 6722 薄壁单根 30℃ × 成束 0.7；现有线径表覆盖不了该电流，请分流或换更大截面。".to_string(),
                            |rec| {
                                format!(
                                    "载流按 ISO 6722 薄壁单根 30℃ × 成束 0.7；建议至少换到 {} mm²，或降低负载。",
                                    rec as f64 / 100.0
                                )
                            },
                        ),
                    )
                };
                push_issue(issues, issue);
            }
        }
    }
}

/// 所有线束孔位的归集结果。
#[derive(Debug, Clone, Default)]
struct Collected {
    members: Vec<CalcMember>,
    issues: Vec<CalcIssue>,
}

fn member_of(
    harness: &Harness,
    connector: &Connector,
    pin: &Pin,
    library: &ConnectorLibrary,
) -> CalcMember {
    let series = pin.terminal.trim();
    let terminal_rating_ma = terminal_rating_for(library, series);
    let wire = pin.wire;
    let wire_ampacity_ma = wire_ampacity_ma(wire);
    let recommended_wire = recommended_wire_for(pin.current_ma);
    let signal = pin.signal.trim();
    let title = if signal.is_empty() {
        format!("{} 的 {} 号孔", connector.code.trim(), pin.no.trim())
    } else {
        format!(
            "{} 的 {} 号孔 {}",
            connector.code.trim(),
            pin.no.trim(),
            signal
        )
    };
    CalcMember {
        harness_id: harness.id.clone(),
        harness_code: harness.code.clone(),
        connector_id: connector.id.clone(),
        connector_code: connector.code.clone(),
        pin: pin.no.trim().to_string(),
        signal: signal.to_string(),
        desc: pin.desc.trim().to_string(),
        kind: pin.kind.trim().to_string(),
        current_ma: pin.current_ma,
        terminal: series.to_string(),
        terminal_rating_ma,
        wire,
        wire_ampacity_ma,
        recommended_wire,
        device_id: pin.device_id.trim().to_string(),
        device_port: pin.device_port.trim().to_string(),
        title,
    }
}

/// 一条保险丝的累计负载递归结果。
fn subtree_total(
    fuse_id: &str,
    children: &BTreeMap<String, Vec<String>>,
    direct: &BTreeMap<String, (u64, usize)>,
    visited: &mut BTreeSet<String>,
) -> (u64, usize) {
    if !visited.insert(fuse_id.to_string()) {
        return (0, 0);
    }
    let (mut total, mut missing) = direct.get(fuse_id).copied().unwrap_or((0, 0));
    if let Some(kids) = children.get(fuse_id) {
        for kid in kids {
            let (sum, miss) = subtree_total(kid, children, direct, visited);
            total += sum;
            missing += miss;
        }
    }
    (total, missing)
}

fn resolve_parent(
    fuse: &Fuse,
    boxes: &[DistributionBox],
) -> (Option<BoxFeed>, String) {
    let feed = resolve_fuse_feed(fuse, boxes);
    let parent = if let Some(found) = &feed {
        if !found.upstream.trim().is_empty() {
            found.upstream.trim().to_string()
        } else {
            fuse.upstream.trim().to_string()
        }
    } else {
        fuse.upstream.trim().to_string()
    };
    (feed, parent)
}

/// 每个保险丝的直接下级列表（只认真实保险丝，不把常量 / 盒体当保险丝）。
fn build_children(fuses: &[Fuse], parents: &BTreeMap<String, String>) -> BTreeMap<String, Vec<String>> {
    let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for fuse in fuses {
        let Some(parent) = parents.get(&fuse.id) else {
            continue;
        };
        if let Some(up) = find_fuse(fuses, parent) {
            if up.id != fuse.id {
                children.entry(up.id.clone()).or_default().push(fuse.id.clone());
            }
        }
    }
    children
}

/// 按保险丝汇总并生成每条保险丝的核算结果。
fn build_fuse_calcs(
    harnesses: &[Harness],
    fuses: &[Fuse],
    boxes: &[DistributionBox],
    members: &[CalcMember],
    profile: &PowerCalcProfile,
    issues: &mut Vec<CalcIssue>,
) -> Vec<FuseCalc> {
    // uses 带 pin.fuse 引用，按 (harness, connector, pin) 关联回 CalcMember。
    let uses = pin_uses(harnesses);
    let mut by_ref: BTreeMap<String, &PinUse> = BTreeMap::new();
    for item in &uses {
        let key = format!("{}:{}:{}", item.harness.trim(), item.connector.trim(), item.pin.trim());
        by_ref.insert(key, item);
    }
    let mut direct_members: BTreeMap<String, Vec<CalcMember>> = BTreeMap::new();
    for member in members {
        if member.kind != "电源" {
            continue;
        }
        let key = member.stable_ref();
        let Some(use_item) = by_ref.get(&key) else {
            continue;
        };
        if use_item.fuse_terminal == "IN" || use_item.fuse.trim().is_empty() {
            continue;
        }
        let Some(fuse) = find_fuse(fuses, &use_item.fuse) else {
            continue;
        };
        direct_members
            .entry(fuse.id.clone())
            .or_default()
            .push(member.clone());
    }

    let mut parents: BTreeMap<String, String> = BTreeMap::new();
    let mut feeds: BTreeMap<String, String> = BTreeMap::new();
    let mut feed_upstreams: BTreeMap<String, String> = BTreeMap::new();
    for fuse in fuses {
        let (feed, parent) = resolve_parent(fuse, boxes);
        if let Some(found) = feed {
            feeds.insert(fuse.id.clone(), found.code.trim().to_string());
            feed_upstreams.insert(fuse.id.clone(), found.upstream.trim().to_string());
        }
        parents.insert(fuse.id.clone(), parent);
    }
    let children = build_children(fuses, &parents);

    let mut direct_stats: BTreeMap<String, (u64, usize)> = BTreeMap::new();
    for fuse in fuses {
        let list = direct_members.get(&fuse.id).cloned().unwrap_or_default();
        let mut load = 0u64;
        let mut missing = 0usize;
        for member in &list {
            match member.current_ma {
                Some(ma) => load += u64::from(ma),
                None => missing += 1,
            }
        }
        direct_stats.insert(fuse.id.clone(), (load, missing));
    }

    let mut out = Vec::new();
    for fuse in fuses {
        let list = direct_members.get(&fuse.id).cloned().unwrap_or_default();
        let (load_ma, own_missing) = direct_stats.get(&fuse.id).copied().unwrap_or((0, 0));
        let child_ids = children.get(&fuse.id).cloned().unwrap_or_default();
        let mut visited = BTreeSet::new();
        let (total_ma, missing_current) =
            subtree_total(&fuse.id, &children, &direct_stats, &mut visited);
        let total_complete = missing_current == 0;
        let required_ma = if total_complete {
            required_rating_ma(total_ma, profile)
        } else {
            None
        };
        let recommended = recommended_fuse_ma(required_ma);
        let rating = fuse.rating_ma;
        let utilization_permille = rating.filter(|r| *r > 0).map(|r| {
            ((total_ma * 1000 + u64::from(r) / 2) / u64::from(r)) as u32
        });
        let status = fuse_status(
            list.is_empty() && child_ids.is_empty(),
            rating,
            total_ma,
            missing_current,
        );
        let (box_id, box_code, box_name) = owner_box(fuse, boxes);
        let feed_code = feeds.get(&fuse.id).cloned().unwrap_or_default();
        let feed_upstream = feed_upstreams.get(&fuse.id).cloned().unwrap_or_default();
        let effective_upstream = parents.get(&fuse.id).cloned().unwrap_or_default();
        emit_fuse_issues(
            fuse,
            &list,
            own_missing,
            total_ma,
            missing_current,
            required_ma,
            rating,
            &effective_upstream,
            status,
            profile.factor(),
            issues,
        );
        out.push(FuseCalc {
            fuse: fuse.clone(),
            box_id,
            box_code,
            box_name,
            feed_code,
            feed_upstream,
            upstream: effective_upstream,
            members: list,
            load_ma,
            total_ma,
            child_fuses: child_ids,
            missing_current,
            total_complete,
            required_ma,
            recommended_fuse_ma: recommended,
            utilization_permille,
            status,
        });
    }
    out
}

fn owner_box(fuse: &Fuse, boxes: &[DistributionBox]) -> (String, String, String) {
    let box_id = fuse.box_id.trim();
    let owner = if !box_id.is_empty() {
        boxes.iter().find(|item| item.id == box_id)
    } else {
        let place = fuse.place.trim();
        if place.is_empty() {
            None
        } else {
            boxes
                .iter()
                .find(|item| item.code.trim().eq_ignore_ascii_case(place))
        }
    };
    match owner {
        Some(item) => (
            item.id.clone(),
            item.code.trim().to_string(),
            item.name.trim().to_string(),
        ),
        None => (box_id.to_string(), String::new(), String::new()),
    }
}

fn fuse_status(
    spare: bool,
    rating: Option<u32>,
    total_ma: u64,
    missing_current: usize,
) -> PowerCalcStatus {
    if spare {
        return PowerCalcStatus::Spare;
    }
    if let Some(r) = rating.filter(|r| *r > 0) {
        if total_ma > u64::from(r) {
            return PowerCalcStatus::Overload;
        }
        if missing_current > 0 {
            return PowerCalcStatus::Unknown;
        }
        return PowerCalcStatus::Ok;
    }
    if missing_current > 0 {
        PowerCalcStatus::Unknown
    } else {
        PowerCalcStatus::MissingRating
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_fuse_issues(
    fuse: &Fuse,
    members: &[CalcMember],
    own_missing: usize,
    total_ma: u64,
    missing_current: usize,
    required_ma: Option<u64>,
    rating: Option<u32>,
    upstream: &str,
    status: PowerCalcStatus,
    load_factor_pct: u32,
    issues: &mut Vec<CalcIssue>,
) {
    let label = fuse_label_of(fuse);
    for member in members {
        if member.current_ma.is_some() {
            continue;
        }
        let key = format!("fuse-load-missing:{}:{}", fuse.id, member.stable_ref());
        issues.push(CalcIssue {
            fuse_id: fuse.id.clone(),
            harness_id: member.harness_id.clone(),
            connector_id: member.connector_id.clone(),
            pin: member.pin.clone(),
            ..issue_base(
                "fuse-load-missing",
                "warn",
                key,
                format!("{label} 下的 {} 没填负载电流", member.title),
                "缺电流的孔无法计入累计负载；补孔位额定电流，或确认这条支路是否为空置。"
                    .to_string(),
            )
        });
    }
    if members.is_empty() && missing_current == 0 {
        // 空保险丝是备用，不报问题。
    } else if let Some(r) = rating.filter(|r| *r > 0) {
        if total_ma > u64::from(r) {
            issues.push(CalcIssue {
                fuse_id: fuse.id.clone(),
                ..issue_base(
                    "fuse-overload",
                    "error",
                    format!("fuse-overload:{}", fuse.id),
                    format!(
                        "{label} 累计负载 {:.1} A 超过额定 {:.1} A",
                        total_ma as f64 / 1000.0,
                        r as f64 / 1000.0
                    ),
                    "累计负载包含下游保险丝；换大一档保险丝并确认导线 / 端子扛得住，或把负载分到别的保险丝。"
                        .to_string(),
                )
            });
        }
    } else if !(members.is_empty() && missing_current == 0) {
        issues.push(CalcIssue {
            fuse_id: fuse.id.clone(),
            ..issue_base(
                "fuse-rating-missing",
                "warn",
                format!("fuse-rating-missing:{}", fuse.id),
                format!("{label} 没填额定电流"),
                "没有额定电流就无法判断过载 / 余量；在电源页补上额定值。".to_string(),
            )
        });
    }
    if own_missing == 0
        && !members.is_empty()
        && status != PowerCalcStatus::Spare
        && upstream.trim().is_empty()
    {
        issues.push(CalcIssue {
            fuse_id: fuse.id.clone(),
            ..issue_base(
                "fuse-upstream-missing",
                "warn",
                format!("fuse-upstream-missing:{}", fuse.id),
                format!("{label} 没写上游"),
                "补上游（BAT / IG / ACC / 上游保险丝 / 配电盒馈电），否则查不出电从哪来。"
                    .to_string(),
            )
        });
    }
    if let (Some(need), Some(rec)) = (required_ma, recommended_fuse_ma(required_ma)) {
        if rating.filter(|r| *r > 0).is_some_and(|r| r < need as u32) {
            issues.push(CalcIssue {
                fuse_id: fuse.id.clone(),
                ..issue_base(
                    "fuse-margin-low",
                    "warn",
                    format!("fuse-margin-low:{}", fuse.id),
                    format!(
                        "{label} 额定 {:.1} A 低于按 {load_factor_pct}% 负载率的必要值 {:.1} A",
                        rating.unwrap_or(0) as f64 / 1000.0,
                        need as f64 / 1000.0
                    ),
                    format!(
                        "累计负载 {:.1} A，按 {load_factor_pct}% 负载率至少需要 {:.1} A；下一档标准保险丝为 {:.1} A。",
                        total_ma as f64 / 1000.0,
                        need as f64 / 1000.0,
                        rec as f64 / 1000.0
                    ),
                )
            });
        }
    }
}

/// 按配电盒 / 馈电汇总。
fn build_box_calcs(
    boxes: &[DistributionBox],
    fuses: &[FuseCalc],
    profile: &PowerCalcProfile,
    issues: &mut Vec<CalcIssue>,
) -> Vec<BoxCalc> {
    let mut out = Vec::new();
    for box_item in boxes {
        let feeds_raw = box_item.effective_feeds();
        let mut feed_calcs = Vec::new();
        for feed in feeds_raw {
            let feed_code = feed.code.trim();
            let in_feed: Vec<&FuseCalc> = fuses
                .iter()
                .filter(|calc| {
                    calc.box_id == box_item.id
                        && !calc.feed_code.is_empty()
                        && calc.feed_code.eq_ignore_ascii_case(feed_code)
                })
                .collect();
            let mut total_ma = 0u64;
            let mut missing = 0usize;
            for calc in &in_feed {
                // 如果它的上游保险丝也在同一路馈电里，父级累计已包含它，避免重复。
                let upstream = calc.upstream.trim();
                let parent_in_same = !upstream.is_empty()
                    && in_feed.iter().any(|other| {
                        other.fuse.id != calc.fuse.id
                            && (other.fuse.id == upstream
                                || (!other.fuse.code.trim().is_empty()
                                    && other.fuse.code.trim().eq_ignore_ascii_case(upstream)))
                    });
                if parent_in_same {
                    continue;
                }
                total_ma += calc.total_ma;
                missing += calc.missing_current;
            }
            let required = if missing == 0 {
                required_rating_ma(total_ma, profile)
            } else {
                None
            };
            let overloaded = feed.rating_ma.is_some_and(|r| r > 0 && total_ma > u64::from(r));
            if overloaded {
                let label = if feed_code.is_empty() { "（未命名）" } else { feed_code };
                issues.push(CalcIssue {
                    box_id: box_item.id.clone(),
                    feed_code: feed_code.to_string(),
                    ..issue_base(
                        "feed-overload",
                        "error",
                        format!("feed-overload:{}:{}", box_item.id, feed_code),
                        format!(
                            "配电盒 {} 的馈电 {label} 负载 {:.1} A 超过额定 {:.1} A",
                            box_item.code.trim(),
                            total_ma as f64 / 1000.0,
                            feed.rating_ma.unwrap_or(0) as f64 / 1000.0
                        ),
                        "这一路盒内母线的总负载已超过上游容量；把部分保险丝移到其它馈电或加大上游通道。"
                            .to_string(),
                    )
                });
            }
            feed_calcs.push(FeedCalc {
                box_id: box_item.id.clone(),
                box_code: box_item.code.trim().to_string(),
                box_name: box_item.name.trim().to_string(),
                code: feed.code.trim().to_string(),
                upstream: feed.upstream.trim().to_string(),
                upstream_port: feed.upstream_port.trim().to_string(),
                rating_ma: feed.rating_ma,
                fuse_ids: in_feed.iter().map(|c| c.fuse.id.clone()).collect(),
                load_ma: total_ma,
                total_ma,
                missing_current: missing,
                required_ma: required,
                overloaded,
            });
        }
        let total_ma = feed_calcs.iter().map(|feed| feed.total_ma).sum();
        out.push(BoxCalc {
            box_id: box_item.id.clone(),
            code: box_item.code.trim().to_string(),
            name: box_item.name.trim().to_string(),
            feeds: feed_calcs,
            fuse_count: fuses.iter().filter(|c| c.box_id == box_item.id).count(),
            total_ma,
        });
    }
    out
}

/// 接地点汇总：沿用容量分档，超容量给问题。
fn build_ground_calcs(
    harnesses: &[Harness],
    grounds: &[GroundPoint],
    issues: &mut Vec<CalcIssue>,
) -> Vec<GroundCalc> {
    let doc = build_power_with_boxes(harnesses, &[], grounds, &[]);
    let mut out = Vec::new();
    for item in doc.grounds {
        let cap = ground_capacity(&item.ground.mount);
        let count = item.members.len();
        let crowded = count > cap;
        if crowded {
            issues.push(CalcIssue {
                ground_id: item.ground.id.clone(),
                ..issue_base(
                    "ground-crowded",
                    "error",
                    format!("ground-crowded:{}", item.ground.id),
                    format!(
                        "{} 压了 {count} 根线，超过「{}」上限 {cap} 根",
                        ground_label(&item.ground),
                        if item.ground.mount.trim().is_empty() {
                            "螺栓搭铁"
                        } else {
                            item.ground.mount.trim()
                        }
                    ),
                    "按固定形式容量拆到第二个搭铁点，或束内并接后用一根大线径落到车身。".to_string(),
                )
            });
        }
        out.push(GroundCalc {
            ground: item.ground,
            members: item.members,
            capacity: cap,
            count,
            crowded,
        });
    }
    out
}

fn build_bare_issues(
    harnesses: &[Harness],
    issues: &mut Vec<CalcIssue>,
) {
    let uses = pin_uses(harnesses);
    for item in uses.iter().filter(|u| u.kind == "电源" && u.fuse.trim().is_empty()) {
        issues.push(CalcIssue {
            harness_id: item.harness.clone(),
            connector_id: item.connector.clone(),
            pin: item.pin.clone(),
            ..issue_base(
                "power-unassigned",
                "warn",
                format!("power-unassigned:{}:{}:{}", item.harness, item.connector, item.pin),
                format!("{} 是电源孔但没指定保险丝", item.title()),
                "在孔位表给电源孔指定保险丝，否则它不受任何回路保护。".to_string(),
            )
        });
    }
    for item in uses.iter().filter(|u| u.kind == "接地" && u.ground.trim().is_empty()) {
        issues.push(CalcIssue {
            harness_id: item.harness.clone(),
            connector_id: item.connector.clone(),
            pin: item.pin.clone(),
            ..issue_base(
                "ground-unset",
                "warn",
                format!("ground-unset:{}:{}:{}", item.harness, item.connector, item.pin),
                format!("{} 是接地孔但没指定接地点", item.title()),
                "在孔位表给接地孔指定接地点，否则接地回路不完整。".to_string(),
            )
        });
    }
}

/// 主入口：只读计算当前项目全部电源分配（默认负载率）。
pub fn calculate_power(
    harnesses: &[Harness],
    fuses: &[Fuse],
    grounds: &[GroundPoint],
    boxes: &[DistributionBox],
    library: &ConnectorLibrary,
    unreadable: Vec<String>,
) -> PowerCalcDoc {
    calculate_power_with_profile(
        harnesses,
        fuses,
        grounds,
        boxes,
        library,
        unreadable,
        PowerCalcProfile::default(),
    )
}

/// 带项目级负载率口径的核算入口。`profile` 会按允许区间归一化后写回结果。
pub fn calculate_power_with_profile(
    harnesses: &[Harness],
    fuses: &[Fuse],
    grounds: &[GroundPoint],
    boxes: &[DistributionBox],
    library: &ConnectorLibrary,
    unreadable: Vec<String>,
    profile: PowerCalcProfile,
) -> PowerCalcDoc {
    let profile = PowerCalcProfile {
        load_factor_pct: profile.factor(),
    };
    let mut issues: Vec<CalcIssue> = Vec::new();
    let collected = PinCollector::collect(harnesses, library);
    issues.extend(collected.issues);
    let fuse_calcs = build_fuse_calcs(
        harnesses,
        fuses,
        boxes,
        &collected.members,
        &profile,
        &mut issues,
    );
    let box_calcs = build_box_calcs(boxes, &fuse_calcs, &profile, &mut issues);
    let ground_calcs = build_ground_calcs(harnesses, grounds, &mut issues);
    build_bare_issues(harnesses, &mut issues);

    let mut summary = CalcSummary {
        fuse_count: fuse_calcs.len(),
        feed_count: box_calcs.iter().map(|b| b.feeds.len()).sum(),
        ground_count: ground_calcs.len(),
        ..CalcSummary::default()
    };
    for calc in &fuse_calcs {
        if !calc.members.is_empty() || !calc.child_fuses.is_empty() {
            summary.loaded_fuse_count += 1;
        }
        match calc.status {
            PowerCalcStatus::Overload => summary.overloaded_fuses += 1,
            PowerCalcStatus::MissingRating => summary.missing_rating_fuses += 1,
            PowerCalcStatus::Unknown => summary.unknown_fuses += 1,
            PowerCalcStatus::Spare => summary.spare_fuse_count += 1,
            PowerCalcStatus::Ok => {}
        }
    }
    summary.overloaded_feeds = box_calcs
        .iter()
        .flat_map(|b| &b.feeds)
        .filter(|f| f.overloaded)
        .count();
    summary.crowded_grounds = ground_calcs.iter().filter(|g| g.crowded).count();
    summary.error_count = issues.iter().filter(|i| i.severity == "error").count();
    summary.warning_count = issues.iter().filter(|i| i.severity == "warn").count();

    PowerCalcDoc {
        profile,
        fuses: fuse_calcs,
        boxes: box_calcs,
        grounds: ground_calcs,
        issues,
        summary,
        unreadable,
    }
}

const PROFILE_META_PREFIX: &str = "power_load_factor:";

/// 读项目的电源核算口径；没存过或存坏了回默认 70%。
pub fn load_power_profile(project: &str) -> PowerCalcProfile {
    let project = project.trim();
    if project.is_empty() {
        return PowerCalcProfile::default();
    }
    crate::db::with_conn(|conn| super::db::load_power_profile_conn(conn, project))
        .map(|pct| PowerCalcProfile {
            load_factor_pct: pct,
        })
        .unwrap_or_default()
}

/// 保存项目级负载率（10..=100），返回归一化后的口径。
pub fn save_power_profile(project: &str, load_factor_pct: u32) -> Result<PowerCalcProfile, String> {
    let project = project.trim();
    super::project::require_project(project)?;
    if !(PowerCalcProfile::MIN_LOAD_FACTOR_PCT..=PowerCalcProfile::MAX_LOAD_FACTOR_PCT)
        .contains(&load_factor_pct)
    {
        return Err(format!(
            "负载率要在 {}%–{}% 之间（当前 {load_factor_pct}%）",
            PowerCalcProfile::MIN_LOAD_FACTOR_PCT,
            PowerCalcProfile::MAX_LOAD_FACTOR_PCT
        ));
    }
    let key = format!("{PROFILE_META_PREFIX}{project}");
    crate::db::with_conn(|conn| {
        crate::db::meta_set(conn, &key, &load_factor_pct.to_string())
    })?;
    Ok(PowerCalcProfile {
        load_factor_pct,
    })
}

#[cfg(test)]
#[path = "power_calc_tests.rs"]
mod tests;
