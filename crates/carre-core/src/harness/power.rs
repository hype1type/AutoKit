//! 电源分配与接地策略（契约见 `docs/harness-model.md` §21）。
//!
//! 这里只有两个**全局**实体（`power.json`）：保险丝与接地点。孔上只存一句引用
//! （`Pin.fuse` / `Pin.ground`），供电链路和接地汇总都是顺着引用走出来的，不落盘
//! —— 存一份「分配表」就必然和孔位表对不上（同 §3.6 的 BOM 不落盘）。
//!
//! 为什么保险丝和接地点是全局的：
//!
//! - 保险丝盒是整车的一个零件，一条保险丝下面挂的孔通常跨好几条线束；
//! - 一个搭铁螺柱被几条线束共用是常态（接地线的惯例就是「就近凑到一个螺柱上」）。
//!
//! 挂在线束里的话，同一条 `F02` 会被各束各写一份：额定电流改一次要改五处，
//! 而「这条保险丝上到底挂了谁」「这个螺柱上压了几根线」永远答不出来 ——
//! 这两句正是做电源 / 接地策略要问的全部。
//!
//! 两档问题照旧分开（§20 第 6 条的教训）：
//!
//! - [`power_problems`]：**挡保存**的错（编号重复、上游不存在 / 成环、引用悬空）；
//! - [`power_notes`]：**只提示**（还没填上游、还没挂负载、负载超过额定）。
//!
//! 「还没挂负载」绝不能被当成错 —— 先有保险丝才有得挂，先挂才有保险丝，
//! 挡起来的话这个顺序一步都走不过去。

use std::collections::BTreeSet;

use super::*;

/// 上游的三个常量：常电 / 点火 / 附件。
///
/// 只认这三个字，别的一律要能追到一条保险丝 —— 「从哪儿来电」这个问题的答案，
/// 要么是一个已知的常量，要么是一条具体的保险丝，没有第三种。
pub const SOURCE_CONSTANTS: [&str; 3] = ["BAT", "IG", "ACC"];

/// 上游写的是不是那三个常量之一（大小写不敏感）。
pub fn is_constant_source(raw: &str) -> bool {
    let raw = raw.trim();
    SOURCE_CONSTANTS
        .iter()
        .any(|item| item.eq_ignore_ascii_case(raw))
}

/// 下一个保险丝编号（`F01`、`F02`…）。
///
/// 按**最大值**数，不按条数：删掉 `F02` 再新建，不该又生出 `F02`（盒子上已经
/// 印着这个号了）。两位补零是因为保险丝盒的丝印就是 `F01` 起。
pub fn next_fuse_code(fuses: &[Fuse]) -> String {
    let mut max = 0u32;
    for fuse in fuses {
        let Some(rest) = fuse.code.trim().strip_prefix('F') else {
            continue;
        };
        if let Ok(number) = rest.parse::<u32>() {
            max = max.max(number);
        }
    }
    format!("F{:02}", max + 1)
}

/// 下一个接地点编号（`G1`、`G2`…）。不补零：车身标签上写的就是 `G1`。
pub fn next_ground_code(grounds: &[GroundPoint]) -> String {
    let mut max = 0u32;
    for ground in grounds {
        let Some(rest) = ground.code.trim().strip_prefix('G') else {
            continue;
        };
        if let Ok(number) = rest.parse::<u32>() {
            max = max.max(number);
        }
    }
    format!("G{}", max + 1)
}

/// 找保险丝：先认 id，再认编号。
///
/// **宽容解析**是故意的：孔位表里那一格人照着保险丝盒手填过 `F02`；改成 id 引用
/// 之后，那些旧值不该突然全变成「不存在的保险丝」（同 `find_group`，§20 第 5 条）。
pub fn find_fuse<'a>(fuses: &'a [Fuse], key: &str) -> Option<&'a Fuse> {
    let key = key.trim();
    if key.is_empty() || is_constant_source(key) {
        return None;
    }
    fuses.iter().find(|fuse| fuse.id == key).or_else(|| {
        fuses
            .iter()
            .find(|fuse| !fuse.code.trim().is_empty() && fuse.code.trim().eq_ignore_ascii_case(key))
    })
}

/// 找接地点：先认 id，再认编号。
pub fn find_ground<'a>(grounds: &'a [GroundPoint], key: &str) -> Option<&'a GroundPoint> {
    let key = key.trim();
    if key.is_empty() {
        return None;
    }
    grounds.iter().find(|ground| ground.id == key).or_else(|| {
        grounds.iter().find(|ground| {
            !ground.code.trim().is_empty() && ground.code.trim().eq_ignore_ascii_case(key)
        })
    })
}

/// 界面上怎么称呼它：编号优先，没编号就退回 id（空着也能选中，不显示成空白）。
pub fn fuse_label(fuse: &Fuse) -> String {
    let code = fuse.code.trim();
    if code.is_empty() {
        fuse.id.clone()
    } else {
        code.to_string()
    }
}

pub fn ground_label(ground: &GroundPoint) -> String {
    let code = ground.code.trim();
    if code.is_empty() {
        ground.id.clone()
    } else {
        code.to_string()
    }
}

/// 一个搭铁点按固定形式最多能并几根线（与前端 `groundCapacity` 同一口径）。
///
/// 认不出来的固定形式（自由文本 / 老数据空着）按最宽的螺栓搭铁 6 根计，宁可少报
/// 也不因没填形式把所有搭铁点判成拥挤。这里只给出上限，是否拥挤由调用方拿
/// 实际成员数比较。
pub fn ground_capacity(mount: &str) -> usize {
    match mount.trim() {
        "螺栓搭铁" => 6,
        "螺纹孔搭铁" => 3,
        "穿孔螺栓搭铁" => 2,
        "快插搭铁" => 2,
        "接地夹" => 1,
        "编织带" => 2,
        _ => 6,
    }
}

/// 上游的中文写法：`常电 BAT` / `上游 F02` / `未填`。
///
/// 常量翻译成人话（`BAT` 对新人不是「常电」），指到保险丝的写「上游 F02」——
/// 电源树就是靠这一列一行行读下去的。
pub fn source_text(upstream: &str, fuses: &[Fuse]) -> String {
    let raw = upstream.trim();
    if raw.is_empty() {
        return "未填".to_string();
    }
    if raw.eq_ignore_ascii_case("BAT") {
        return "常电 BAT".to_string();
    }
    if raw.eq_ignore_ascii_case("IG") {
        return "点火 IG".to_string();
    }
    if raw.eq_ignore_ascii_case("ACC") {
        return "附件 ACC".to_string();
    }
    match find_fuse(fuses, raw) {
        Some(fuse) => format!("上游 {}", fuse_label(fuse)),
        // 指到一条不存在的保险丝：原样显示，让人看见写的是什么（`power_problems` 会挡）
        None => raw.to_string(),
    }
}

/// 顺着「上游」往上走：`[F02, F01, BAT]`，第一个是自己。
///
/// 成环就停下（不无限转）—— 环靠 [`power_problems`] 挡，这里只保证界面不卡死。
pub fn fuse_chain(fuse: &Fuse, fuses: &[Fuse]) -> Vec<String> {
    let mut chain = vec![fuse_label(fuse)];
    let mut seen: BTreeSet<String> = BTreeSet::new();
    seen.insert(fuse.id.clone());
    let mut current = fuse.clone();
    // 上限只是防呆：真实的电源树最多三四层
    for _ in 0..12 {
        let next = current.upstream.trim().to_string();
        if next.is_empty() {
            break;
        }
        if is_constant_source(&next) {
            chain.push(source_text(&next, fuses));
            break;
        }
        let Some(up) = find_fuse(fuses, &next) else {
            chain.push(next);
            break;
        };
        if !seen.insert(up.id.clone()) {
            chain.push(format!("{}（成环）", fuse_label(up)));
            break;
        }
        chain.push(fuse_label(up));
        current = up.clone();
    }
    chain
}

/// 保存前的硬校验（有几条报几条）。
///
/// 只报**会让这份策略自相矛盾**的错：编号重复（盒子上分不清）、上游指到不存在的
/// 保险丝（链路断了，查不出电从哪来）、上游成环（永远走不到电源）。
pub fn power_problems(fuses: &[Fuse], grounds: &[GroundPoint]) -> Vec<String> {
    power_problems_with_boxes(fuses, grounds, &[])
}

/// 带配电盒的完整校验：在 [`power_problems`] 的基础上追加盒体 / 槽位问题。
pub fn power_problems_with_boxes(
    fuses: &[Fuse],
    grounds: &[GroundPoint],
    boxes: &[DistributionBox],
) -> Vec<String> {
    let mut problems = Vec::new();
    // 小写当键（`f01` 和 `F01` 在盒子上分不清），但报错要写**人填的那个写法**
    let mut seen: std::collections::BTreeMap<String, (usize, String)> =
        std::collections::BTreeMap::new();

    for fuse in fuses {
        let code = fuse.code.trim();
        if code.is_empty() {
            problems.push("有一条保险丝没填编号：先给它盒子上的那个记号（F01）".to_string());
            continue;
        }
        let slot = seen
            .entry(code.to_lowercase())
            .or_insert_with(|| (0, code.to_string()));
        slot.0 += 1;
    }
    for (count, code) in seen.values() {
        if *count > 1 {
            problems.push(format!(
                "保险丝编号 {code} 用了 {count} 次：盒子上只有一个这个号，改掉重复的"
            ));
        }
    }

    let mut ground_seen: std::collections::BTreeMap<String, (usize, String)> =
        std::collections::BTreeMap::new();
    for ground in grounds {
        let code = ground.code.trim();
        if code.is_empty() {
            problems.push("有一个接地点没填编号：先给它车身标签上的那个记号（G1）".to_string());
            continue;
        }
        let slot = ground_seen
            .entry(code.to_lowercase())
            .or_insert_with(|| (0, code.to_string()));
        slot.0 += 1;
    }
    for (count, code) in ground_seen.values() {
        if *count > 1 {
            problems.push(format!(
                "接地点编号 {code} 用了 {count} 次：一个螺柱只该有一个号，改掉重复的"
            ));
        }
    }

    for fuse in fuses {
        let label = fuse_label(fuse);
        let upstream = fuse.upstream.trim();
        if upstream.is_empty() || is_constant_source(upstream) {
            continue;
        }
        if find_fuse(fuses, upstream).is_none() {
            problems.push(format!(
                "{label} 的上游写的是 {upstream}，但没有这条保险丝：链路断了，查不出电从哪来"
            ));
            continue;
        }
        // 只看「绕回自己」：更长的环在下面逐条走的时候会各自被自己的那一圈撞上
        let chain = fuse_chain(fuse, fuses);
        if chain.iter().any(|item| item.ends_with("（成环）")) {
            problems.push(format!(
                "{label} 的上游绕回了自己（{}）：链路成环，永远走不到电源",
                chain.join(" → ")
            ));
        }
    }
    problems.extend(power_box_problems(fuses, boxes));
    problems
}

/// 一个电源 / 接地孔的实际用法（跨线束汇总出来的一行）。
///
/// `harness_code` / `connector_code` 是显示用的编号：报错里写 `HX-0101.C03 的 5 号孔`
/// 人才找得到，写 `h-0001/c-0003` 得先去猜。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PinUse {
    pub harness: String,
    pub harness_code: String,
    pub connector: String,
    pub connector_code: String,
    pub pin: String,
    pub signal: String,
    pub desc: String,
    pub kind: String,
    pub current_ma: Option<u32>,
    pub fuse: String,
    /// 保险丝虚拟端子（`IN` / `OUT` / 空）。空按 `OUT`；`IN` 是进线，不算保险丝下游负载。
    pub fuse_terminal: String,
    pub ground: String,
}

impl PinUse {
    /// 报错与界面上的一行：`HX-0101.C03 的 5 号孔 KL30`。
    pub fn title(&self) -> String {
        let signal = self.signal.trim();
        let head = format!("{} 的 {} 号孔", self.connector_code, self.pin);
        if signal.is_empty() {
            head
        } else {
            format!("{head} {signal}")
        }
    }
}

/// 一条保险丝 + 它下面挂着的孔（跨线束）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FuseUse {
    pub fuse: Fuse,
    pub members: Vec<PinUse>,
    /// 下游额定电流之和，mA。
    pub load_ma: u64,
    /// 上游链路：`[F02, F01, 常电 BAT]`。
    pub chain: Vec<String>,
    /// 解析到的盒内馈电代号（没进盒 / 对不上任何馈电时为空）。
    pub feed_code: String,
    /// 解析到的馈电上游（盒内虚拟母线的来源）。
    pub feed_upstream: String,
}

impl FuseUse {
    /// 过载：有额定值、有负载，且负载超过了额定。
    ///
    /// **只提示不挡**：过载有时是「这条保险丝该换了」，有时是「孔上的额定值抄错了」，
    /// 机器分不出是哪种 —— 但两种都得让人看见。
    pub fn overload(&self) -> bool {
        match self.fuse.rating_ma {
            Some(rating) if rating > 0 => self.load_ma > u64::from(rating),
            _ => false,
        }
    }
}

/// 一个接地点 + 压在它上面的孔（跨线束）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GroundUse {
    pub ground: GroundPoint,
    pub members: Vec<PinUse>,
}

/// 电源分配 / 接地页要的全部。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PowerDoc {
    pub fuses: Vec<FuseUse>,
    pub grounds: Vec<GroundUse>,
    /// 类型是「电源」但还没指定保险丝的孔。
    pub bare_power: Vec<PinUse>,
    /// 类型是「接地」但还没指定接地点的孔。
    pub bare_ground: Vec<PinUse>,
    /// **挡保存**的问题。
    pub problems: Vec<String>,
    /// **只提示**的问题。
    pub notes: Vec<String>,
}

/// 从全部线束里把「电源 / 接地」孔捞出来（跨线束，按线束顺序）。
///
/// 只认「已用」孔：空置 / 预留的孔没有电气含义，连进去只会把负载算错。
pub fn pin_uses(harnesses: &[Harness]) -> Vec<PinUse> {
    let mut uses = Vec::new();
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
                let kind = pin.kind.trim();
                if kind != "电源" && kind != "接地" {
                    continue;
                }
                uses.push(PinUse {
                    harness: harness.id.clone(),
                    harness_code: harness.code.clone(),
                    connector: connector.id.clone(),
                    connector_code: connector.code.clone(),
                    pin: pin.no.trim().to_string(),
                    signal: pin.signal.trim().to_string(),
                    desc: pin.desc.trim().to_string(),
                    kind: kind.to_string(),
                    current_ma: pin.current_ma,
                    fuse: pin.fuse.trim().to_string(),
                    fuse_terminal: pin.fuse_terminal.trim().to_ascii_uppercase(),
                    ground: pin.ground.trim().to_string(),
                });
            }
        }
    }
    uses
}

/// 汇总：每条保险丝挂谁、每个接地点压谁，以及两档问题。
pub fn build_power(harnesses: &[Harness], fuses: &[Fuse], grounds: &[GroundPoint]) -> PowerDoc {
    build_power_with_boxes(harnesses, fuses, grounds, &[])
}

/// 带配电盒的汇总：除了 [`build_power`] 的内容，还解析每条盒内保险丝落在哪一路
/// 馈电上，并对「对不上任何馈电」给出只提示不挡保存的说明。
pub fn build_power_with_boxes(
    harnesses: &[Harness],
    fuses: &[Fuse],
    grounds: &[GroundPoint],
    boxes: &[DistributionBox],
) -> PowerDoc {
    let uses = pin_uses(harnesses);
    let mut doc = PowerDoc {
        problems: power_problems_with_boxes(fuses, grounds, boxes),
        ..PowerDoc::default()
    };

    for fuse in fuses {
        let members: Vec<PinUse> = uses
            .iter()
            .filter(|item| {
                !item.fuse.is_empty()
                    && item.fuse_terminal != "IN"
                    && find_fuse(fuses, &item.fuse).map(|hit| hit.id == fuse.id) == Some(true)
            })
            .cloned()
            .collect();
        let load_ma = members
            .iter()
            .filter_map(|item| item.current_ma)
            .map(u64::from)
            .sum();
        let feed = resolve_fuse_feed(fuse, boxes).unwrap_or_default();
        doc.fuses.push(FuseUse {
            fuse: fuse.clone(),
            members,
            load_ma,
            chain: fuse_chain(fuse, fuses),
            feed_code: feed.code.trim().to_string(),
            feed_upstream: feed.upstream.trim().to_string(),
        });
    }

    for ground in grounds {
        let members: Vec<PinUse> = uses
            .iter()
            .filter(|item| {
                !item.ground.is_empty()
                    && find_ground(grounds, &item.ground).map(|hit| hit.id == ground.id)
                        == Some(true)
            })
            .cloned()
            .collect();
        doc.grounds.push(GroundUse {
            ground: ground.clone(),
            members,
        });
    }

    doc.bare_power = uses
        .iter()
        .filter(|item| item.kind == "电源" && item.fuse.is_empty())
        .cloned()
        .collect();
    doc.bare_ground = uses
        .iter()
        .filter(|item| item.kind == "接地" && item.ground.is_empty())
        .cloned()
        .collect();

    doc.notes = power_notes(&doc);
    doc.notes.extend(power_feed_notes(fuses, boxes));
    doc
}

/// 只提示的问题（不挡保存）。从汇总结果里出，因为「还没挂孔」这类问题
/// 只有把全部线束看过一遍才知道。
fn power_notes(doc: &PowerDoc) -> Vec<String> {
    let mut notes = Vec::new();

    for item in &doc.fuses {
        let label = fuse_label(&item.fuse);
        if item.fuse.rating_ma.is_none() {
            notes.push(format!("{label} 没填额定电流：过载算不出来"));
        }
        if item.overload() {
            notes.push(format!(
                "{label} 上挂了 {} 个孔、额定电流合计 {}，已经超过保险丝的 {}：要么该换条大的，要么孔上的额定值抄错了",
                item.members.len(),
                amp_text(item.load_ma),
                amp_text(u64::from(item.fuse.rating_ma.unwrap_or(0)))
            ));
        }
        if item.members.is_empty() {
            notes.push(format!("{label} 上还没挂孔"));
        }
        if item.fuse.upstream.trim().is_empty() {
            notes.push(format!(
                "{label} 没写上游：它是主保险直连蓄电池，还是从别处来？"
            ));
        }
    }

    for item in &doc.grounds {
        if item.members.is_empty() {
            notes.push(format!("{} 上还没接孔", ground_label(&item.ground)));
        }
    }

    if !doc.bare_power.is_empty() {
        notes.push(format!(
            "还有 {} 个电源孔没指定保险丝：没接保险丝的电源孔，图上等于没画",
            doc.bare_power.len()
        ));
    }
    if !doc.bare_ground.is_empty() {
        notes.push(format!(
            "还有 {} 个接地孔没指定接地点",
            doc.bare_ground.len()
        ));
    }
    notes
}

/// 电流的显示写法：`15 A` / `0.5 A`（mA 存、A 显示，§6）。
pub fn amp_text(ma: u64) -> String {
    if ma % 1000 == 0 {
        format!("{} A", ma / 1000)
    } else {
        format!("{:.1} A", ma as f64 / 1000.0)
    }
}

/// 存孔位表时的引用校验：指到不存在的保险丝 / 接地点就挡。
///
/// 悬空引用比「没填」坏得多：**没填**一眼看得出来，悬空看着像填好了 ——
/// 图上画了保险丝 `F07`，盒子里却没有这条，装车时才发现（同 §20 第 7 条的引出线）。
pub fn pin_ref_problems(pin: &Pin, fuses: &[Fuse], grounds: &[GroundPoint]) -> Vec<String> {
    let mut problems = Vec::new();
    if PinState::parse(&pin.state) != PinState::Used {
        return problems;
    }
    let no = pin.no.trim();
    let fuse = pin.fuse.trim();
    if !fuse.is_empty() && find_fuse(fuses, fuse).is_none() {
        problems.push(format!("{no} 号孔指向的保险丝 {fuse} 不存在"));
    }
    let terminal = pin.fuse_terminal.trim();
    let upper = terminal.to_ascii_uppercase();
    if !terminal.is_empty() && upper != "IN" && upper != "OUT" {
        problems.push(format!(
            "{no} 号孔的保险丝端子 {terminal} 认不出：只能是 IN 或 OUT"
        ));
    }
    let ground = pin.ground.trim();
    if !ground.is_empty() && find_ground(grounds, ground).is_none() {
        problems.push(format!("{no} 号孔指向的接地点 {ground} 不存在"));
    }
    problems
}

#[cfg(test)]
#[path = "power_tests.rs"]
mod tests;
