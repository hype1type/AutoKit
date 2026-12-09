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

use super::*;

/// 一个端点落在哪儿。三选一，`node` 非空时前两项必为空。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WireEnd {
    pub connector: String,
    pub pin: String,
    /// 并接点的节点 id。
    pub node: String,
}

impl WireEnd {
    /// 什么都没选（新加的行）。
    pub fn is_empty(&self) -> bool {
        self.connector.trim().is_empty() && self.pin.trim().is_empty() && self.node.trim().is_empty()
    }

    /// 落在并接点上。
    pub fn is_node(&self) -> bool {
        !self.node.trim().is_empty()
    }

    /// 两个字段填了不一样的落点 —— 数据坏了，不是「两个都连」。
    pub fn is_conflict(&self) -> bool {
        !self.node.trim().is_empty()
            && (!self.connector.trim().is_empty() || !self.pin.trim().is_empty())
    }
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

/// 这一端是不是落在并接点上。
pub fn end_is_splice(wire: &Wire, from: bool) -> bool {
    wire_end(wire, from).is_node()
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
            if !end.is_node() {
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
                .map_or_else(|| other.connector.trim().to_string(), |item| {
                    if item.code.trim().is_empty() {
                        item.id.clone()
                    } else {
                        item.code.clone()
                    }
                });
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
            problems.push(format!(
                "并接点名称 {name} 用了两次（另一个是 {first}）：图上两个一样的名字分不出是哪一个"
            ));
        } else {
            seen.insert(key, node.id.clone());
        }
    }
    problems
}

/// 导线的两个端点是不是都合法（并接点那条路）。
///
/// 只判并接点相关的那半：接插件孔那半在 `rules::wire_problems` 里（要用孔位表）。
pub fn wire_end_problems(wire: &Wire, nodes: &[Node]) -> Vec<String> {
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
    for (from, side) in [(true, "起点"), (false, "终点")] {
        let end = wire_end(wire, from);
        if end.is_conflict() {
            problems.push(format!(
                "{}{side}同时指了并接点和接插件孔：一个端点只能有一个落点",
                label(name.clone())
            ));
            continue;
        }
        if !end.is_node() {
            continue;
        }
        match find_splice(nodes, &end.node) {
            None => problems.push(format!(
                "{}{side}指向的并接点不存在（可能被删了）",
                label(name.clone())
            )),
            Some(node) if node.name.trim().is_empty() => problems.push(format!(
                "{}{side}连在没起名的并接点上：先在导线表里给它一个名字",
                label(name.clone())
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
