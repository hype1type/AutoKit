//! 并接点：几根导线在这里压在一起（§23）。
//!
//! 图纸上它就是一个圆点：`466-0.75` 从三处汇过来，圆点之后变成 `466-1.5`
//! 去蓄电池。**没有并接点，电源网就画不成树** —— 要么把「一个孔接四根线」
//! 硬画成分叉（一个端子压不了四根，那是假图），要么干脆不画。
//!
//! ## 口径
//!
//! 1. **并接点是节点**（`Node`，`类型 = 并接点`），不是新实体。它已经有 id、
//!    名称、坐标，`导线端点指向节点` 这一步也是加法 —— 老数据一个字段都不用改。
//! 2. **一个端点只有一个落点**：指了节点就不能再指接插件孔。两个都填是数据冲突，
//!    不是「两个都连」—— 那会让一根线同时出现在两个位置。
//! 3. **并接点不参与走向树**（`tree.rs` 跳过它）。走向树问的是「线束物理上怎么
//!    分叉」，并接点问的是「哪几根线是通的」；把并接点塞进树里，孤立节点校验会
//!    把它判成错，而它本来就只挂在导线上。
//! 4. **名称是图上标的那串字**（`466`、`J1`），可改，不是 id。名称重复挡保存：
//!    图上两个 `466` 分不出是哪一个。
//! 5. **搭铁点也走同一个字段**（`起点节点` / `终点节点`），靠前缀区分：`gnd:gp-0001`
//!    是车身螺栓。理由见 `GND_PREFIX`。
//!
//! 设备本体（传感器、灯具、起动机这类「线直接进设备、中间没有护套」）**不新增端点
//! 类型**：把它建成一台 `角色 = 无线` 的接插件，孔位表照填，端点仍然是孔。真实
//! 线束图上它本来就画成一个方框 + 针号，和接插件是同一个符号。

use super::*;

/// 搭铁点端点值的前缀：`gnd:gp-0001`。
///
/// 为什么塞进 `Wire.from_node` 而不是新加「起点搭铁 / 终点搭铁」两个字段：那个字段
/// 本来的意思就是「不是某个孔的落点」。再加一组字段，一个端点就有四种选法，
/// 「只能有一个落点」的判定要写成六对互斥；加前缀只让程序多认一种开头，
/// 老数据（裸 `n-0007`）一个字节都不用改。
///
/// 前缀不会和节点 id 撞：节点 id 是 `n-0001`，带冒号的都不可能是它。
///
/// 为什么搭铁点必须能当端点：孔上的「接地点」属性只说得清「这个孔的这根线是地」，
/// 说不清「这根线的另一头压在哪个螺栓上」。而**哪个螺栓**是有意义的 —— 左前轮罩
/// 的地和尾舱的地不是一回事（电位差、腐蚀、拆装、检修时要拆哪颗螺丝）。§48
pub const GND_PREFIX: &str = "gnd:";

/// 器件功能端口直接作为导线端点：`port:<器件id>:<端口id>`。
///
/// 不是所有物理落点都经过接插件：蓄电池极柱、起动机螺栓、独立控制器端口
/// 这类「线直接进器件」的落点，没有孔位表可挂，但电气上就是器件的一个端口。
pub const PORT_PREFIX: &str = "port:";

/// 保险丝 / 配电盒端子直接作为导线端点：`fuse:<保险丝id>:<IN|OUT>`。
pub const FUSE_PREFIX: &str = "fuse:";

/// 一个端点落在哪儿。三选一，`node` 非空时前两项必为空。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WireEnd {
    pub connector: String,
    pub pin: String,
    /// 不是孔的落点：并接点 id（`n-0007`），或者 `gnd:` / `port:` / `fuse:` 开头的外部端点。
    pub node: String,
}

impl WireEnd {
    /// 什么都没选（新加的行）。
    pub fn is_empty(&self) -> bool {
        self.connector.trim().is_empty()
            && self.pin.trim().is_empty()
            && self.node.trim().is_empty()
    }

    /// `node` 上有落点（并接点、搭铁点、器件端口、保险丝端子都算）。
    pub fn is_node(&self) -> bool {
        !self.node.trim().is_empty()
    }

    /// 落在搭铁点上时给出搭铁点 id（`gp-0001`）。
    pub fn ground_id(&self) -> Option<&str> {
        let node = self.node.trim();
        let id = node.strip_prefix(GND_PREFIX)?.trim();
        if id.is_empty() {
            None
        } else {
            Some(id)
        }
    }

    /// 落在器件功能端口上时给出 `(器件 id, 端口 id)`。
    pub fn device_port(&self) -> Option<(&str, &str)> {
        let rest = self.node.trim().strip_prefix(PORT_PREFIX)?;
        let (device, port) = rest.split_once(':')?;
        let device = device.trim();
        let port = port.trim();
        if device.is_empty() || port.is_empty() {
            None
        } else {
            Some((device, port))
        }
    }

    /// 落在保险丝端子上时给出 `(保险丝 id, IN|OUT)`。
    pub fn fuse_terminal(&self) -> Option<(&str, &str)> {
        let rest = self.node.trim().strip_prefix(FUSE_PREFIX)?;
        let (fuse, terminal) = rest.split_once(':')?;
        let fuse = fuse.trim();
        let terminal = terminal.trim();
        if fuse.is_empty() || (terminal != "IN" && terminal != "OUT") {
            None
        } else {
            Some((fuse, terminal))
        }
    }

    /// 落在并接点上。**只有裸 id 才算** —— `gnd:` / `port:` / `fuse:` 是外部端点，
    /// 拿去并接点表里查永远查不到，当成并接点只会得到一句「并接点不存在」的假错。
    pub fn is_splice(&self) -> bool {
        self.is_node() && !has_external_prefix(self.node.trim())
    }

    /// 两个字段填了不一样的落点 —— 数据坏了，不是「两个都连」。
    pub fn is_conflict(&self) -> bool {
        !self.node.trim().is_empty()
            && (!self.connector.trim().is_empty() || !self.pin.trim().is_empty())
    }
}

/// 端点值是否带外部端点前缀（搭铁 / 器件端口 / 保险丝端子）。
pub fn has_external_prefix(node: &str) -> bool {
    let text = node.trim();
    text.starts_with(GND_PREFIX)
        || text.starts_with(PORT_PREFIX)
        || text.starts_with(FUSE_PREFIX)
}

/// 外部端点的可读文字；并接点（裸 id）返回 `None`。
///
/// 图纸 / 校验 / 快照共用一套说法，避免 `port:d-1:1` 这种内部键漏到界面上。
pub fn external_endpoint_label(node: &str) -> Option<String> {
    let text = node.trim();
    if let Some(id) = text.strip_prefix(GND_PREFIX) {
        let id = id.trim();
        return Some(if id.is_empty() {
            "搭铁点（未填）".to_string()
        } else {
            format!("搭铁 {id}")
        });
    }
    if let Some(rest) = text.strip_prefix(PORT_PREFIX) {
        return Some(match rest.split_once(':') {
            Some((device, port)) if !device.trim().is_empty() && !port.trim().is_empty() => {
                format!("端口 {}.{}", device.trim(), port.trim())
            }
            _ => format!("端口（格式不对）{rest}"),
        });
    }
    if let Some(rest) = text.strip_prefix(FUSE_PREFIX) {
        return Some(match rest.split_once(':') {
            Some((fuse, terminal))
                if !fuse.trim().is_empty() && (terminal.trim() == "IN" || terminal.trim() == "OUT") =>
            {
                format!("保险丝 {} {}", fuse.trim(), terminal.trim())
            }
            _ => format!("保险丝（格式不对）{rest}"),
        });
    }
    None
}

/// 取导线的一端。
pub fn wire_end(wire: &Wire, from: bool) -> WireEnd {
    if from {
        WireEnd {
            connector: wire.from_connector.clone(),
            pin: wire.from_pin.clone(),
            node: wire.from_node.clone(),
        }
    } else {
        WireEnd {
            connector: wire.to_connector.clone(),
            pin: wire.to_pin.clone(),
            node: wire.to_node.clone(),
        }
    }
}

/// 这一端是不是落在并接点上（外部端点不算）。
pub fn end_is_splice(wire: &Wire, from: bool) -> bool {
    wire_end(wire, from).is_splice()
}

/// 本束的全部并接点（按名称排序，空的排后面）。
pub fn splices(nodes: &[Node]) -> Vec<&Node> {
    let mut rows: Vec<&Node> = nodes
        .iter()
        .filter(|node| NodeKind::parse(&node.kind) == NodeKind::Splice)
        .collect();
    rows.sort_by(|a, b| {
        let left = a.name.trim();
        let right = b.name.trim();
        // 没名字的排最后：它们在图上会被标成 id，本来就该先被补上名字
        left.is_empty().cmp(&right.is_empty()).then(left.cmp(right))
    });
    rows
}

/// 并接点在图上 / 表里显示的那串字。
///
/// 没填名称时退回 id 并加一个前缀 —— **不编一个 `J1` 出来**：编出来的名字
/// 会和真的 `J1` 撞号，人就分不清哪个是图上标的。
pub fn splice_label(node: &Node) -> String {
    match node.name.trim() {
        "" => format!("（{}）", node.id.trim()),
        name => name.to_string(),
    }
}

/// 按 id 找并接点。找不到（导线指着一个被删掉的节点）返回 `None`。
pub fn find_splice<'a>(nodes: &'a [Node], id: &str) -> Option<&'a Node> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    nodes
        .iter()
        .find(|node| node.id.trim() == id && NodeKind::parse(&node.kind) == NodeKind::Splice)
}

/// 下一个默认名称：`J1`、`J2`……
///
/// 默认值只是「别让它空着」；图纸上真正的名字通常是那根线号（`466`），
/// 建完要让人改。
pub fn next_splice_name(nodes: &[Node]) -> String {
    let mut index = 1;
    loop {
        let name = format!("J{index}");
        if !nodes
            .iter()
            .any(|node| node.name.trim().eq_ignore_ascii_case(&name))
        {
            return name;
        }
        index += 1;
    }
}

/// 一个并接点下面挂了几根线、通到哪几个接插件。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpliceUse {
    pub id: String,
    /// 图上那串字（名称，没填就是 `（id）`）。
    pub label: String,
    /// 挂在这儿的导线根数。
    pub wires: usize,
    /// 这些线另一头落在哪些接插件上（编号），去重后按字母序。
    pub connectors: Vec<String>,
}

/// 每个并接点挂了几根线。
///
/// `wires` 传本束全表；`connectors` 用来把接插件 id 翻成编号（翻不到就用 id）。
pub fn splice_uses(nodes: &[Node], wires: &[Wire], connectors: &[Connector]) -> Vec<SpliceUse> {
    let mut rows: Vec<SpliceUse> = splices(nodes)
        .into_iter()
        .map(|node| SpliceUse {
            id: node.id.clone(),
            label: splice_label(node),
            ..SpliceUse::default()
        })
        .collect();

    for wire in wires {
        for from in [true, false] {
            let end = wire_end(wire, from);
            // 只有裸 id 才是并接点：`gnd:` / `port:` / `fuse:` 是外部端点，去 rows 里查是白查
            if !end.is_splice() {
                continue;
            }
            let Some(row) = rows.iter_mut().find(|row| row.id == end.node.trim()) else {
                continue;
            };
            row.wires += 1;
            // 另一头落在哪个接插件上；另一头也是并接点时不重复计数
            let other = wire_end(wire, !from);
            if other.is_node() || other.connector.trim().is_empty() {
                continue;
            }
            let code = connectors
                .iter()
                .find(|item| item.id == other.connector.trim())
                .map_or_else(
                    || other.connector.trim().to_string(),
                    |item| {
                        if item.code.trim().is_empty() {
                            item.id.clone()
                        } else {
                            item.code.clone()
                        }
                    },
                );
            row.connectors.push(code);
        }
    }

    for row in &mut rows {
        row.connectors.sort();
        row.connectors.dedup();
    }
    rows
}

/// 并接点自身的硬门（挡保存）。
pub fn splice_problems(nodes: &[Node]) -> Vec<String> {
    splice_problem_items(nodes)
        .into_iter()
        .map(|problem| problem.message)
        .collect()
}

/// 与 [`splice_problems`] 同一套规则，额外带按并接点 id 生成的稳定 `key`。
pub fn splice_problem_items(nodes: &[Node]) -> Vec<HarnessProblem> {
    let mut problems = Vec::new();
    let mut seen: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();

    for node in splices(nodes) {
        let name = node.name.trim();
        if name.is_empty() {
            // 名字空着不挡：图上有 id 兜底，人能看出「这个还没起名」。
            continue;
        }
        let key = name.to_lowercase();
        if let Some(first) = seen.get(&key) {
            let mut ids = [first.as_str(), node.id.as_str()];
            ids.sort_unstable();
            problems.push(HarnessProblem::new(
                format!("splice-name-dup|{}|{}", ids[0], ids[1]),
                format!(
                    "并接点名称 {name} 用了两次（另一个是 {first}）：图上两个一样的名字分不出是哪一个"
                ),
            ));
        } else {
            seen.insert(key, node.id.clone());
        }
    }
    problems
}

/// 导线的两个端点是不是都合法（并接点 / 搭铁点那两条路）。
///
/// 只判「不是孔」的那半：接插件孔那半在 `rules::wire_problems` 里（要用孔位表）。
///
/// `grounds` 用来确认 `gnd:` 指着的搭铁点还在 —— 搭铁点被删了而导线还指它，
/// 图上就会画出「接到一个不存在的螺栓」，这比孔指错更难发现。
pub fn wire_end_problems(
    wire: &Wire,
    nodes: &[Node],
    grounds: &[GroundPoint],
    devices: &[Device],
    fuses: &[Fuse],
) -> Vec<String> {
    let key = {
        let id = wire.id.trim();
        if id.is_empty() {
            wire.no.trim().to_string()
        } else {
            id.to_string()
        }
    };
    wire_end_problem_items_keyed(wire, &key, nodes, grounds, devices, fuses)
        .into_iter()
        .map(|problem| problem.message)
        .collect()
}

/// 与 [`wire_end_problems`] 同一套规则，`wire_key` 由调用方传入稳定导线标识。
pub(crate) fn wire_end_problem_items_keyed(
    wire: &Wire,
    wire_key: &str,
    nodes: &[Node],
    grounds: &[GroundPoint],
    devices: &[Device],
    fuses: &[Fuse],
) -> Vec<HarnessProblem> {
    let mut problems = Vec::new();
    let name = if wire.no.trim().is_empty() {
        String::new()
    } else {
        wire.no.trim().to_string()
    };
    let label = |text: String| {
        if text.is_empty() {
            "这一行".to_string()
        } else {
            text
        }
    };
    for (from, side, side_key) in [(true, "起点", "from"), (false, "终点", "to")] {
        let end = wire_end(wire, from);
        if end.is_conflict() {
            problems.push(HarnessProblem::new(
                format!("wire-end|{wire_key}|{side_key}|conflict"),
                format!(
                    "{}{side}同时指了节点和接插件孔：一个端点只能有一个落点",
                    label(name.clone())
                ),
            ));
            continue;
        }
        if !end.is_node() {
            continue;
        }
        let node = end.node.trim();
        // `gnd:` 后面空着（只手打了前缀）也当没填：指不到具体螺栓就是接不上
        if node.starts_with(GND_PREFIX) {
            match end.ground_id() {
                None => problems.push(HarnessProblem::new(
                    format!("wire-end|{wire_key}|{side_key}|gnd-empty"),
                    format!(
                        "{}{side}写了搭铁点前缀却没写是哪一个（`gnd:gp-0001` 这种）",
                        label(name.clone())
                    ),
                )),
                Some(id) if !grounds.iter().any(|item| item.id.trim() == id) => {
                    problems.push(HarnessProblem::new(
                        format!("wire-end|{wire_key}|{side_key}|gnd-missing|{id}"),
                        format!(
                            "{}{side}指向的搭铁点 {id} 不存在（可能被删了）",
                            label(name.clone())
                        ),
                    ))
                }
                Some(_) => {}
            }
            continue;
        }
        if node.starts_with(PORT_PREFIX) {
            match end.device_port() {
                None => problems.push(HarnessProblem::new(
                    format!("wire-end|{wire_key}|{side_key}|port-format"),
                    format!(
                        "{}{side}的器件端口格式不对（应写 `port:器件id:端口id`）",
                        label(name.clone())
                    ),
                )),
                Some((device_id, port_id)) => match devices.iter().find(|item| item.id.trim() == device_id) {
                    None => problems.push(HarnessProblem::new(
                        format!("wire-end|{wire_key}|{side_key}|port-device-missing|{device_id}"),
                        format!(
                            "{}{side}指向的器件 {device_id} 不存在（可能被删了）",
                            label(name.clone())
                        ),
                    )),
                    Some(device)
                        if !device.functional.ports.iter().any(|port| port.id.trim() == port_id) =>
                    {
                        problems.push(HarnessProblem::new(
                            format!(
                                "wire-end|{wire_key}|{side_key}|port-missing|{device_id}|{port_id}"
                            ),
                            format!(
                                "{}{side}指向 {} 上不存在的端口 {port_id}",
                                label(name.clone()),
                                if device.tag.trim().is_empty() { device_id } else { device.tag.trim() }
                            ),
                        ))
                    }
                    Some(_) => {}
                },
            }
            continue;
        }
        if node.starts_with(FUSE_PREFIX) {
            match end.fuse_terminal() {
                None => problems.push(HarnessProblem::new(
                    format!("wire-end|{wire_key}|{side_key}|fuse-format"),
                    format!(
                        "{}{side}的保险丝端子格式不对（应写 `fuse:保险丝id:IN` 或 `fuse:保险丝id:OUT`）",
                        label(name.clone())
                    ),
                )),
                Some((fuse_id, _)) if !fuses.iter().any(|item| item.id.trim() == fuse_id) => {
                    problems.push(HarnessProblem::new(
                        format!("wire-end|{wire_key}|{side_key}|fuse-missing|{fuse_id}"),
                        format!(
                            "{}{side}指向的保险丝 {fuse_id} 不存在（可能被删了）",
                            label(name.clone())
                        ),
                    ))
                }
                Some(_) => {}
            }
            continue;
        }
        match find_splice(nodes, &end.node) {
            None => problems.push(HarnessProblem::new(
                format!("wire-end|{wire_key}|{side_key}|splice-missing|{}", end.node.trim()),
                format!(
                    "{}{side}指向的并接点不存在（可能被删了）",
                    label(name.clone())
                ),
            )),
            Some(node) if node.name.trim().is_empty() => problems.push(HarnessProblem::new(
                format!("wire-end|{wire_key}|{side_key}|splice-unnamed|{}", node.id.trim()),
                format!(
                    "{}{side}连在没起名的并接点上：先在导线表里给它一个名字",
                    label(name.clone())
                ),
            )),
            Some(_) => {}
        }
    }
    problems
}

/// 并接点的软提示（不挡保存）。
pub fn splice_notes(nodes: &[Node], wires: &[Wire]) -> Vec<String> {
    let uses = splice_uses(nodes, wires, &[]);
    let mut notes = Vec::new();

    for row in &uses {
        if row.wires == 0 {
            notes.push(format!(
                "并接点 {} 下面还没挂线：先有并接点才有得挂，图上会是个孤立圆点",
                row.label
            ));
        } else if row.wires == 1 {
            notes.push(format!(
                "并接点 {} 只挂了 1 根线：并接点的意义是「几根线是通的」，一根线不该有并接点",
                row.label
            ));
        }
    }
    let unnamed = splices(nodes)
        .iter()
        .filter(|node| node.name.trim().is_empty())
        .count();
    if unnamed > 0 {
        notes.push(format!(
            "{unnamed} 个并接点没起名：图上只能标内部编号，人对着图纸找不到它"
        ));
    }
    notes
}

#[cfg(test)]
#[path = "junction_tests.rs"]
mod tests;
