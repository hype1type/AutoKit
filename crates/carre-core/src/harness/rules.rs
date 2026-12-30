//! 纯规则（不碰磁盘，全部可单测）。
//!
//! 这些是「换个入口还得一模一样跑一遍」的东西：孔号怎么生成、id 怎么分配、
//! 编号怎么拼、树有没有环、完成度怎么算。放在这里就是为了能被单测钉住 ——
//! 一旦它们长在命令层，换个入口（批量导入、CLI）就会算出不同结果。

use std::collections::{BTreeMap, BTreeSet};

use super::*;

/// 一条可稳定比较的校验问题。
///
/// `key` 只由内部 id / 规则类型组成，不随编号、线号、名称这类显示字段变化；
/// `message` 是给人看的中文。界面与命令层继续只取 `message`，MCP 的「只拦新增问题」
/// 按 `key` 比较，避免改名把原有问题误判成新增。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HarnessProblem {
    pub key: String,
    pub message: String,
}

impl HarnessProblem {
    pub(crate) fn new(key: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            message: message.into(),
        }
    }
}

/// 按孔数生成孔号：`1..n`。
///
/// 单测钉住两件事：**0 孔给空表**（不是 `["1"]`）、**不许出现重复孔号**。
/// 孔号是接插件内的唯一键，重复会让孔位表串行。
pub fn pin_numbers(cavities: u32) -> Vec<String> {
    (1..=cavities).map(|index| index.to_string()).collect()
}

/// 下一个内部 id：`prefix` + 4 位序号，取现有最大值 + 1。
///
/// 不按长度数（删了中间一条会撞号），按**最大值**数。
pub fn next_id<'a>(existing: impl Iterator<Item = &'a str>, prefix: &str) -> String {
    next_id_after(existing, prefix, 0)
}

/// 同上，但不低于 `floor`（序号水位）。
///
/// 只按「现存最大值」数是不够的：删掉编号最大的那个节点，下一个新点会把这个号捡回来。
/// 以前看不出来（导线还没记节点端点），一旦并接点被导线指着，旧导线就会指到新节点 ——
/// 同一个 id、两个含义，而且这条线两端都「存在」，校验一条都不报。
pub fn next_id_after<'a>(
    existing: impl Iterator<Item = &'a str>,
    prefix: &str,
    floor: u32,
) -> String {
    let mut max = floor;
    for id in existing {
        let Some(rest) = id.strip_prefix(prefix) else {
            continue;
        };
        if let Ok(number) = rest.parse::<u32>() {
            max = max.max(number);
        }
    }
    format!("{prefix}{:04}", max + 1)
}

/// 接插件编号：`<线束代号><两位序号>`（`EN03` / `EN35`），序号按现有编号里的
/// 最大值 + 1。
///
/// 兼容两类旧写法里的序号：一是这条新格式（`EN35` / `EN03`），二是旧版
/// `<线束号>.C03` / 手写的 `CN1` —— 统一取尾部连续数字，避免删改后跟现存编号
/// 撞号。线束号本身可重复，接插件仍由内置唯一 id 区分（与编号显示无关）。
pub fn connector_code(harness_code: &str, existing: &[Connector]) -> String {
    let base = harness_code.trim();
    let base = if base.is_empty() { "HX" } else { base };
    let mut max = 0u32;
    for connector in existing {
        let code = connector.code.trim();
        // 新格式是 `<线束代号><两位序号>`：线束代号本身常以数字结尾（如 HX-0101），
        // 序号必须从「去掉线束代号后的尾部」取，否则会把线束号里的 0101 当成序号。
        let suffix = code
            .get(..base.len())
            .filter(|prefix| prefix.eq_ignore_ascii_case(base))
            .map(|_| &code[base.len()..])
            .unwrap_or(code);
        let digits: String = suffix
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if let Ok(number) = digits.parse::<u32>() {
            max = max.max(number);
        }
    }
    format!("{base}{:02}", max + 1)
}

/// 分支段里有没有环。**树必须无环**，布局算法遇到环会直接崩（§8 第 4 条）。
///
/// 三个节点、两条边连成三角形就算环；自环（起点=终点）也算。
pub fn has_cycle(segments: &[Segment]) -> bool {
    let mut parent: BTreeMap<&str, &str> = BTreeMap::new();
    fn find<'a>(parent: &BTreeMap<&'a str, &'a str>, mut node: &'a str) -> &'a str {
        while let Some(&next) = parent.get(node) {
            if next == node {
                break;
            }
            node = next;
        }
        node
    }
    for segment in segments {
        let (a, b) = (segment.from.as_str(), segment.to.as_str());
        if a.is_empty() || b.is_empty() || a == b {
            return true;
        }
        parent.entry(a).or_insert(a);
        parent.entry(b).or_insert(b);
        let (root_a, root_b) = (find(&parent, a), find(&parent, b));
        if root_a == root_b {
            return true;
        }
        parent.insert(root_a, root_b);
    }
    false
}

/// 下一个线号：`W` + 4 位，按现有最大号 + 1。
///
/// 和 [`next_id`] 一样按**最大值**数，不按行数：删了中间一根线再新建，
/// 不能撞上还在用的线号。认不出的线号（人改过的）直接跳过，不参与取最大值。
pub fn wire_no(existing: &[Wire]) -> String {
    let mut max = 0u32;
    for wire in existing {
        let Some(rest) = wire.no.trim().strip_prefix('W') else {
            continue;
        };
        if let Ok(number) = rest.parse::<u32>() {
            max = max.max(number);
        }
    }
    format!("W{:04}", max + 1)
}

/// 「已用」的孔：`(接插件 id, 孔号)`。
///
/// 导线只能落在已用孔上 —— 空置孔没端子、预留孔是将来用的，接上去图纸就是错的。
fn used_pins(connectors: &[Connector], sets: &[PinSet]) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for connector in connectors {
        let Some(set) = sets.iter().find(|set| set.connector == connector.id) else {
            continue;
        };
        let config = set.active_config();
        for pin in set.pins(&config) {
            if PinState::parse(&pin.state) == PinState::Used {
                out.insert((connector.id.clone(), pin.no.clone()));
            }
        }
    }
    out
}

/// 缩孔前检查哪些孔会被裁掉、其中有没有还在用的。
///
/// 「孔数先行」的未绑定接插件绑定护套型号时，型号孔数可能比当前少；
/// 空置 / 预留且没有导线引用的多余孔可以裁掉，但**填过内容或还有导线指着的孔
/// 绝不能悄悄删** —— 删了会让导线端点悬空、填过的信号丢失。
///
/// 返回给人看的中文问题列表；空 = 可以安全裁掉。
pub fn pin_trim_problems(
    connector: &Connector,
    pins: &[Pin],
    wires: &[Wire],
    cavities: u32,
) -> Vec<String> {
    let keep: BTreeSet<String> = pin_numbers(cavities).into_iter().collect();
    let label = if !connector.code.trim().is_empty() {
        connector.code.trim()
    } else if !connector.name.trim().is_empty() {
        connector.name.trim()
    } else if !connector.id.trim().is_empty() {
        connector.id.trim()
    } else {
        "接插件"
    };
    let mut problems = Vec::new();
    for pin in pins.iter().filter(|pin| !keep.contains(&pin.no)) {
        let mut reasons = Vec::new();
        let has_content = PinState::parse(&pin.state) == PinState::Used
            || !pin.signal.trim().is_empty()
            || !pin.code.trim().is_empty()
            || !pin.desc.trim().is_empty()
            || !pin.desc_src.trim().is_empty()
            || !pin.kind.trim().is_empty()
            || !pin.dir.trim().is_empty()
            || pin.current_ma.is_some()
            || pin.wire.is_some()
            || !pin.terminal.trim().is_empty()
            || !pin.fuse.trim().is_empty()
            || !pin.ground.trim().is_empty()
            || !pin.device_id.trim().is_empty()
            || !pin.device_port.trim().is_empty()
            || !pin.remark.trim().is_empty();
        if has_content {
            reasons.push("已填了内容或状态是「已用」".to_string());
        }
        let wired: Vec<String> = wires
            .iter()
            .enumerate()
            .filter(|(_, wire)| {
                (wire.from_connector == connector.id && wire.from_pin == pin.no)
                    || (wire.to_connector == connector.id && wire.to_pin == pin.no)
            })
            .map(|(index, wire)| {
                let no = wire.no.trim();
                if no.is_empty() {
                    format!("第 {} 行", index + 1)
                } else {
                    no.to_string()
                }
            })
            .collect();
        if !wired.is_empty() {
            reasons.push(format!("还有导线引用（{}）", wired.join("、")));
        }
        if !reasons.is_empty() {
            problems.push(format!(
                "{label}：{} 号孔{}，不能随缩孔裁掉",
                pin.no,
                reasons.join("，")
            ));
        }
    }
    problems
}

/// 节点 id 集合（并接点端点要靠它判「这个并接点还在不在」）。
fn node_ids(nodes: &[Node]) -> BTreeSet<&str> {
    nodes
        .iter()
        .filter(|node| NodeKind::parse(&node.kind) == NodeKind::Splice)
        .map(|node| node.id.trim())
        .filter(|id| !id.is_empty())
        .collect()
}

/// 这一端有没有落到一个**真存在的**落点上。
fn end_ok(
    wire: &Wire,
    from: bool,
    used: &BTreeSet<(String, String)>,
    live: &BTreeSet<&str>,
    grounds: &[GroundPoint],
    devices: &[Device],
    fuses: &[Fuse],
) -> bool {
    let end = wire_end(wire, from);
    if end.is_conflict() {
        return false;
    }
    if let Some(id) = end.ground_id() {
        return grounds.iter().any(|item| item.id.trim() == id);
    }
    if end.node.trim().starts_with(PORT_PREFIX) {
        let Some((device_id, port_id)) = end.device_port() else {
            return false;
        };
        return devices.iter().any(|device| {
            device.id.trim() == device_id
                && device
                    .functional
                    .ports
                    .iter()
                    .any(|port| port.id.trim() == port_id)
        });
    }
    if end.node.trim().starts_with(FUSE_PREFIX) {
        let Some((fuse_id, _)) = end.fuse_terminal() else {
            return false;
        };
        return fuses.iter().any(|fuse| fuse.id.trim() == fuse_id);
    }
    if end.is_node() {
        return live.contains(end.node.trim());
    }
    used.contains(&(end.connector.clone(), end.pin.clone()))
}

/// 导线的完成度统计（**只统计，不判对错**）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WireStats {
    pub total: usize,
    /// 没填线径。
    pub no_wire: usize,
    /// 没填长度。
    pub no_length: usize,
    /// 填了长度但没写来源 —— 比没长度更危险，因为看着像可信数据。
    pub no_length_src: usize,
    /// 端点不在「已用」孔上（接插件删了 / 孔位改了 / 孔还没定义）。
    pub dangling: usize,
    /// 重复线号的**多余行数**（`W0007` 出现三次算 2）。
    pub duplicate_no: usize,
}

pub fn wire_stats(
    wires: &[Wire],
    connectors: &[Connector],
    sets: &[PinSet],
    nodes: &[Node],
    grounds: &[GroundPoint],
    devices: &[Device],
    fuses: &[Fuse],
) -> WireStats {
    let used = used_pins(connectors, sets);
    let live = node_ids(nodes);
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut out = WireStats {
        total: wires.len(),
        ..WireStats::default()
    };
    for wire in wires {
        if wire.wire.is_none() {
            out.no_wire += 1;
        }
        match wire.length_mm {
            None => out.no_length += 1,
            Some(_) if wire.length_src.trim().is_empty() => out.no_length_src += 1,
            Some(_) => {}
        }
        if !end_ok(wire, true, &used, &live, grounds, devices, fuses)
            || !end_ok(wire, false, &used, &live, grounds, devices, fuses)
        {
            out.dangling += 1;
        }
        *seen.entry(wire.no.trim()).or_insert(0) += 1;
    }
    out.duplicate_no = seen
        .values()
        .filter(|count| **count > 1)
        .map(|count| count - 1)
        .sum();
    out
}

/// 保存前的硬校验（有几条报几条，界面上一次看全，不用改一遍存一遍）。
///
/// 这些是**会做出错图纸**的错，不是风格问题：线号重复 → 找不到是哪根线；
/// 端点悬空 → 图纸上连线连到不存在的孔；有长度没来源 → 数据看着可信其实是拍的。
///
/// `grounds` 是给「导线直接压在搭铁螺栓上」这种端点做存在性校验的（§48）—— 搭铁点
/// 不在本束的接插件里，得从电源页传进来。
///
/// 设备本体（传感器、灯具这类「线直接进设备」）**不用新参数**：它是一个
/// `角色 = 无线` 的接插件，孔就在 `sets` 里。
///
/// 返回的是给人看的中文，命令层直接往外抛。
pub fn wire_problems(
    wires: &[Wire],
    connectors: &[Connector],
    sets: &[PinSet],
    nodes: &[Node],
    grounds: &[GroundPoint],
    devices: &[Device],
    fuses: &[Fuse],
) -> Vec<String> {
    wire_problem_items(wires, connectors, sets, nodes, grounds, devices, fuses)
        .into_iter()
        .map(|problem| problem.message)
        .collect()
}

/// 与 [`wire_problems`] 同一套规则、同样顺序，额外带不随显示字段变化的稳定 `key`。
pub fn wire_problem_items(
    wires: &[Wire],
    connectors: &[Connector],
    sets: &[PinSet],
    nodes: &[Node],
    grounds: &[GroundPoint],
    devices: &[Device],
    fuses: &[Fuse],
) -> Vec<HarnessProblem> {
    let used = used_pins(connectors, sets);
    let mut problems = splice_problem_items(nodes);
    let mut seen: BTreeMap<&str, Vec<String>> = BTreeMap::new();

    for (index, wire) in wires.iter().enumerate() {
        let line = index + 1;
        let wire_id = {
            let id = wire.id.trim();
            if id.is_empty() {
                format!("row-{line}")
            } else {
                id.to_string()
            }
        };
        let name = if wire.no.trim().is_empty() {
            format!("第 {line} 行")
        } else {
            wire.no.trim().to_string()
        };
        if wire.no.trim().is_empty() {
            problems.push(HarnessProblem::new(
                format!("wire|{wire_id}|no-empty"),
                format!("第 {line} 行没有线号"),
            ));
        } else {
            seen.entry(wire.no.trim()).or_default().push(wire_id.clone());
        }
        // 「不是孔」的那一半（并接点 / 搭铁点）单独判
        problems.extend(wire_end_problem_items_keyed(
            wire, &wire_id, nodes, grounds, devices, fuses,
        ));

        for (from, side, side_key) in [(true, "起点", "from"), (false, "终点", "to")] {
            let end = wire_end(wire, from);
            if end.is_empty() {
                problems.push(HarnessProblem::new(
                    format!("wire|{wire_id}|end-empty|{side_key}"),
                    format!(
                        "{name}：{side}没选（接插件孔、并接点、搭铁点、器件端口或保险丝端子）"
                    ),
                ));
            } else if end.is_node() {
                // 并接点、搭铁点都算有落点，存在性由上面那条判
                continue;
            } else if !used.contains(&(end.connector.clone(), end.pin.clone())) {
                problems.push(HarnessProblem::new(
                    format!(
                        "wire|{wire_id}|pin-not-used|{side_key}|{}|{}",
                        end.connector.trim(),
                        end.pin.trim()
                    ),
                    format!(
                        "{name}：{side} {} 不在已用孔上（孔位表里没有，或不是「已用」）",
                        end.pin.trim()
                    ),
                ));
            }
        }
        if wire.is_self_loop() {
            problems.push(HarnessProblem::new(
                format!("wire|{wire_id}|self-loop"),
                format!("{name}：起点和终点是同一个孔"),
            ));
        }
        if wire.length_mm.is_some() && wire.length_src.trim().is_empty() {
            problems.push(HarnessProblem::new(
                format!("wire|{wire_id}|length-no-source"),
                format!("{name}：填了长度但没写来源（实测 / 计算 / 估算）"),
            ));
        }
    }

    for (no, ids) in &seen {
        if ids.len() > 1 {
            let mut sorted = ids.clone();
            sorted.sort();
            problems.push(HarnessProblem::new(
                format!("wire-no-dup|{}", sorted.join("|")),
                format!(
                    "线号 {no} 有 {} 根：线号是这根线的钥匙，必须唯一",
                    ids.len()
                ),
            ));
        }
    }
    problems
}

/// 完成度：一条线束现在缺什么（只统计，不判对错 —— 校核页 v1 不做）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    pub connectors: usize,
    /// 还没建孔位表的接插件数。
    pub missing_pins: usize,
    /// 已用孔但没填信号名的个数。
    pub pins_without_signal: usize,
    /// 空置孔数（要装盲堵的）。
    pub blank_pins: usize,
    /// 预留孔数（**不装盲堵**，所以单独数）。
    pub reserved_pins: usize,
}

/// 按「接插件 + 各自的孔位表」算完成度。
///
/// 孔位表按 id 对上接插件；对不上的（接插件删了但文件还在）直接忽略 ——
/// 那是历史残留，不该算进完成度。
pub fn progress_of(connectors: &[Connector], sets: &[PinSet]) -> Progress {
    let mut out = Progress {
        connectors: connectors.len(),
        ..Progress::default()
    };
    for connector in connectors {
        let Some(set) = sets.iter().find(|set| set.connector == connector.id) else {
            out.missing_pins += 1;
            continue;
        };
        let config = set.active_config();
        let pins = set.pins(&config);
        if pins.is_empty() {
            out.missing_pins += 1;
            continue;
        }
        for pin in pins {
            match PinState::parse(&pin.state) {
                PinState::Used => {
                    if pin.signal.trim().is_empty() {
                        out.pins_without_signal += 1;
                    }
                }
                PinState::Reserved => out.reserved_pins += 1,
                PinState::Blank => out.blank_pins += 1,
            }
        }
    }
    out
}

/// 器件功能类型 → 自动位号前缀（项目级「前缀 + 数字流水号」）。
///
/// 前缀是跨入口的统一口径：器件页新建建议、后端保存兜底、原理图回写都要用
/// 同一份映射，避免同一类器件在不同页面拿到互相冲突的位号。
pub fn device_tag_prefix(kind: &str) -> &'static str {
    match kind.trim() {
        "source" => "BT",
        "fuse" => "FU",
        "fuseBox" => "FB",
        "ground" => "G",
        "relay" => "K",
        "switch" => "S",
        "motor" => "M",
        "lamp" => "EL",
        "horn" => "HA",
        "heater" => "EH",
        "valve" => "YV",
        "sensor" => "B",
        "module" => "ECU",
        "diode" => "VD",
        "load" => "R",
        _ => "E",
    }
}

/// 按项目已有位号分配下一个「前缀 + 数字」位号：只统计同前缀的纯数字位号，
/// 取最大号 + 1；不把 `A1` / `K3A` 这类手写位号算进流水，避免把表格当数字解析。
pub fn next_device_tag<'a>(existing: impl IntoIterator<Item = &'a str>, kind: &str) -> String {
    let prefix = device_tag_prefix(kind);
    let mut max = 0u32;
    for tag in existing {
        let Some(rest) = tag.trim().strip_prefix(prefix) else {
            continue;
        };
        if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if let Ok(number) = rest.parse::<u32>() {
            max = max.max(number);
        }
    }
    format!("{prefix}{}", max + 1)
}
