//! 走向树：**能不能画**（布局算法在视图层，纯函数，坐标不进领域数据 —— §8 第 3、5 条）。
//!
//! 这里只回答一件事：这份「节点 + 分支段」画出来会不会是一团乱麻。四条硬条件：
//!
//! 1. 节点 id 唯一（边靠 id 连，重复就指到两个地方）；
//! 2. 边两头都有节点（悬空的边画不出来，也算不出长度）；
//! 3. 每个节点最多一个上级（两个上级不是树，是网）；
//! 4. 无环（布局递归会直接栈溢出）。
//!
//! 为什么不在这里算坐标：同一条线束要在图纸、画板、将来可能的 PDF 上各画一遍，
//! 布局参数一旦落进 `meta.json`，换个画布就得改数据。所以布局是「树 → 坐标」的
//! 纯函数，放在界面层（`ui/src/ui/harnessTree.ts`），组件只负责画。

use std::collections::{BTreeMap, BTreeSet};

use super::*;

/// 走向的问题清单（空 = 能画）。文案是给人看的，命令层直接往外抛。
///
/// 和 `wire_problems` 一样：有几条报几条，界面上一次看全，不用改一条存一次。
pub fn tree_problems(
    nodes: &[Node],
    segments: &[Segment],
    connectors: &[Connector],
) -> Vec<String> {
    let (mut problems, ids) = check_nodes(nodes, connectors);
    let scan = scan_segments(segments, &ids);
    problems.extend(scan.problems);

    for (id, count) in &scan.parents {
        if *count > 1 {
            let name = nodes
                .iter()
                .find(|node| node.id.trim() == *id)
                .map_or_else(|| (*id).to_string(), |node| label(node, connectors));
            problems.push(format!(
                "节点 {name} 有 {count} 个上级：树里每个节点只能挂在一个上级下"
            ));
        }
    }

    // 有坏边时不再判环：has_cycle 会把「空端点」也算成环，两条报错说的是同一件事
    if !scan.malformed && has_cycle(segments) {
        problems.push("分支段里有环：走向必须是一棵树，先去掉回边".to_string());
    }

    problems.extend(check_connectivity(
        nodes,
        &scan.parents,
        &scan.touched,
        connectors,
    ));
    problems
}

/// 节点自身的问题，顺便交出「有哪些节点 id」（边要靠它判悬空）。
fn check_nodes<'a>(
    nodes: &'a [Node],
    connectors: &[Connector],
) -> (Vec<String>, BTreeSet<&'a str>) {
    let mut problems = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    /*
     * 一台接插件只能挂一个节点：它在走向里只有一个位置（位置由挂它的那个节点给出）。
     *
     * 两个节点抢同一台时，画板会忠实地画出两台同名的护套，而导线只能算到其中一台 ——
     * 断面从那里开始错，图上还看不出来（两台长得一模一样）。UI 的接插件下拉已经会置灰，
     * 但历史上存过的数据、以及绕过 UI 的写法都得在这里挡住。
     */
    let mut owners: BTreeMap<&'a str, &'a Node> = BTreeMap::new();

    for (index, node) in nodes.iter().enumerate() {
        let id = node.id.trim();
        if id.is_empty() {
            problems.push(format!("第 {} 个节点没有 id", index + 1));
            continue;
        }
        if !seen.insert(id) {
            problems.push(format!("节点 id {id} 重复：边靠 id 连，重复就指到两个地方"));
            continue;
        }
        if NodeKind::parse(&node.kind) != NodeKind::Connector {
            continue;
        }
        if node.connector.trim().is_empty() {
            problems.push(format!(
                "节点 {} 是接插件类，但没选接插件",
                label(node, connectors)
            ));
        } else if !connectors.iter().any(|item| item.id == node.connector) {
            problems.push(format!(
                "节点 {} 指向的接插件不在线束里（可能被删了）",
                label(node, connectors)
            ));
        } else if let Some(first) = owners.get(node.connector.trim()) {
            problems.push(format!(
                "接插件 {} 被 2 个节点占用（节点 {id} 与 {}）：一台接插件在走向里只能挂一个位置",
                label(node, connectors),
                first.id.trim()
            ));
        } else {
            owners.insert(node.connector.trim(), node);
        }
    }
    (problems, seen)
}

/// 扫一遍边得到的三样东西：问题、每个节点的上级数、被边碰过的节点。
struct EdgeScan<'a> {
    problems: Vec<String>,
    parents: BTreeMap<&'a str, usize>,
    touched: BTreeSet<&'a str>,
    /// 有坏边（空端点 / 自环 / 端点不在节点里）。有坏边就不再判环：同一件事不报两遍。
    malformed: bool,
}

fn scan_segments<'a>(segments: &'a [Segment], ids: &BTreeSet<&str>) -> EdgeScan<'a> {
    let mut scan = EdgeScan {
        problems: Vec::new(),
        parents: BTreeMap::new(),
        touched: BTreeSet::new(),
        malformed: false,
    };
    for (index, segment) in segments.iter().enumerate() {
        let line = index + 1;
        let (from, to) = (segment.from.trim(), segment.to.trim());
        if from.is_empty() || to.is_empty() {
            let missing = if from.is_empty() { "起点" } else { "终点" };
            scan.problems
                .push(format!("第 {line} 条分支段没有{missing}"));
            scan.malformed = true;
            continue;
        }
        if from == to {
            scan.problems
                .push(format!("分支段 {from} 的起点和终点是同一个节点"));
            scan.malformed = true;
            continue;
        }
        if !ids.contains(from) {
            scan.problems
                .push(format!("分支段 {from}→{to} 的起点 {from} 不在节点里"));
            scan.malformed = true;
        }
        if !ids.contains(to) {
            scan.problems
                .push(format!("分支段 {from}→{to} 的终点 {to} 不在节点里"));
            scan.malformed = true;
        }
        *scan.parents.entry(to).or_insert(0) += 1;
        scan.touched.insert(from);
        scan.touched.insert(to);
        if segment.length_mm.is_some() && segment.length_src.trim().is_empty() {
            scan.problems.push(format!(
                "分支段 {from}→{to}：填了长度但没写来源（实测 / 计算 / 估算）"
            ));
        }
    }
    scan
}

/// 一个根、没有孤立节点 —— 一句话：这条走向是**连通的一棵树**。
fn check_connectivity(
    nodes: &[Node],
    parents: &BTreeMap<&str, usize>,
    touched: &BTreeSet<&str>,
    connectors: &[Connector],
) -> Vec<String> {
    let mut problems = Vec::new();
    // 并接点不算走向树的节点（§23 第 3 条）：它只挂在导线上，没有边是正常的
    let live: Vec<&Node> = nodes
        .iter()
        .filter(|node| !node.id.trim().is_empty())
        .filter(|node| NodeKind::parse(&node.kind) != NodeKind::Splice)
        .collect();
    if live.len() <= 1 {
        return problems;
    }

    let roots: Vec<&Node> = live
        .iter()
        .copied()
        .filter(|node| !parents.contains_key(node.id.trim()))
        .collect();
    if roots.len() > 1 {
        let names: Vec<String> = roots
            .iter()
            .take(3)
            .map(|node| label(node, connectors))
            .collect();
        problems.push(format!(
            "走向有 {} 个起点（{}）：一条线束的走向只有一个根，其余要挂上去",
            roots.len(),
            names.join("、")
        ));
    }
    for node in &live {
        if !touched.contains(node.id.trim()) {
            problems.push(format!(
                "节点 {} 没有连到任何分支段（孤立节点画不出走向）",
                label(node, connectors)
            ));
        }
    }
    problems
}

/// 新节点 / 新边的**占位** id 前缀。
///
/// 前端不能自己排 `n-0001`：换个入口（批量导入、复制一条线束）就会撞号，而撞号是
/// 静默的 —— 两条边指到同一个节点，图上看着只是少了几个盒子。所以前端只给占位值
/// （`new-1`），正式 id 在保存时由这里分配。
///
/// 但边必须能指到刚加的节点，占位 id 于是必须**边两端一起换**，否则新节点一存
/// 就成孤儿（`tree_problems` 会报「起点不在节点里」，看着像是前端乱发的 id）。
pub const NEW_PREFIX: &str = "new-";

/// 占位 id：空，或者 `new-` 开头。
fn is_placeholder(id: &str) -> bool {
    let id = id.trim();
    id.is_empty() || id.starts_with(NEW_PREFIX)
}

/// 给新节点 / 新边分配正式 id（`n-0001` / `s-0001`），并把边的两端跟着改过来。
///
/// 顺序是「先节点后边」：节点 id 变了，边才有东西可指。没被改到的边原样保留 ——
/// 已经存在的节点不该因为旁边加了个人就换号（图纸上写着 `n-0007` 呢）。
///
/// `floors` 是上次保存留下的序号水位（`Harness::node_seq` / `segment_seq`）：新号
/// **不低于**它，所以删掉末尾那个节点以后，它的号不会被下一个新点捡走。返回值是
/// 这次用到的最高序号，调用方要写回 `meta.json` —— 只存在内存里，重启就退回去了。
pub fn assign_ids(nodes: &mut [Node], segments: &mut [Segment], floors: (u32, u32)) -> (u32, u32) {
    let (node_floor, segment_floor) = floors;
    let mut taken: Vec<String> = nodes
        .iter()
        .map(|node| node.id.trim().to_string())
        .filter(|id| !is_placeholder(id))
        .collect();
    let mut renames: BTreeMap<String, String> = BTreeMap::new();

    for node in nodes.iter_mut() {
        let old = node.id.trim().to_string();
        if !is_placeholder(&old) {
            continue;
        }
        let fresh = next_id_after(taken.iter().map(String::as_str), "n-", node_floor);
        taken.push(fresh.clone());
        if !old.is_empty() {
            renames.insert(old, fresh.clone());
        }
        node.id = fresh;
    }

    for segment in segments.iter_mut() {
        if let Some(fresh) = renames.get(segment.from.trim()) {
            segment.from.clone_from(fresh);
        }
        if let Some(fresh) = renames.get(segment.to.trim()) {
            segment.to.clone_from(fresh);
        }
    }

    let mut seg_taken: Vec<String> = segments
        .iter()
        .map(|segment| segment.id.trim().to_string())
        .filter(|id| !is_placeholder(id))
        .collect();
    for segment in segments.iter_mut() {
        if !is_placeholder(&segment.id) {
            continue;
        }
        let fresh = next_id_after(seg_taken.iter().map(String::as_str), "s-", segment_floor);
        seg_taken.push(fresh.clone());
        segment.id = fresh;
    }

    (
        max_number(nodes.iter().map(|node| node.id.as_str()), "n-").max(node_floor),
        max_number(segments.iter().map(|segment| segment.id.as_str()), "s-").max(segment_floor),
    )
}

/// 一串 id 里 `prefix` 之后的最大号（认不出的跳过）。
fn max_number<'a>(ids: impl Iterator<Item = &'a str>, prefix: &str) -> u32 {
    let mut max = 0u32;
    for id in ids {
        let Some(rest) = id.trim().strip_prefix(prefix) else {
            continue;
        };
        if let Ok(number) = rest.parse::<u32>() {
            max = max.max(number);
        }
    }
    max
}

/// 「按接插件铺一版」：每个接插件一个节点，按现有顺序串成一条链。
///
/// 这是**初版，不是自动布局的结果**：链的顺序没有物理含义，人要自己改。有它只是
/// 为了不用从零一个个加节点 —— 空画布上没人知道从哪下手。也正因为它是猜的，
/// 命令层只在「还没有走向」时才允许调用，绝不覆盖人改过的东西。
///
/// id 在这里分配（`n-0001` / `s-0001`）：前端拿不到新节点的 id，让前端拼一套临时
/// id 会把这套临时值写进 `meta.json`，以后换入口（批量导入）就会撞号。
///
/// `floor` 是序号水位：并接点和结构节点共用 `n-` 号池，先存了导线（并接点占了
/// `n-0001`）再铺走向时，结构节点必须从它后面起 —— 否则同一个 id 既是接插件
/// 又是并接点，并接点就成了「指向自己」，图上算不出压接位置。
pub fn seed_chain(connectors: &[Connector], floor: u32) -> (Vec<Node>, Vec<Segment>) {
    let mut nodes: Vec<Node> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    for connector in connectors {
        let id = next_id_after(ids.iter().map(String::as_str), "n-", floor);
        ids.push(id.clone());
        nodes.push(Node {
            id,
            kind: NodeKind::Connector.as_str().to_string(),
            connector: connector.id.clone(),
            name: connector.code.clone(),
            remark: String::new(),
            coord: String::new(),
        });
    }
    let segments = chain_segments(&nodes);
    (nodes, segments)
}

/// 「重铺一版」：形状和 [`seed_chain`] 一样（接插件按顺序串成一条链），但**接插件节点的
/// id 一律沿用旧树里的那一个**。
///
/// 为什么不能重编号：导线端点存的就是节点 id（`Wire.from_node` / `to_node`）。重铺时给
/// 接插件换一批新号，那些导线会指向不存在的节点 —— 界面上只剩一排「终点不在已用孔上」，
/// 几百根线一起坏，人第一反应是导线表填错了，实际是走向把号换了。
/// （`h-0001` 上 273 处这个报错就是这么来的。）
///
/// 分支点 / 过孔 / 固定点**不保留**：重铺的定义就是「这棵树推倒重来」，硬留它们会留下
/// 指向已删节点的段，反而更坏。名字保留：那是人写的备注，不是布局结果。
pub fn seed_chain_keeping(
    connectors: &[Connector],
    existing: &[Node],
    floor: u32,
) -> (Vec<Node>, Vec<Segment>) {
    let old: Vec<&Node> = existing
        .iter()
        .filter(|node| {
            NodeKind::parse(&node.kind) == NodeKind::Connector
                && !node.id.trim().is_empty()
                && !node.connector.trim().is_empty()
        })
        .collect();
    let mut nodes: Vec<Node> = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    for connector in connectors {
        // 同一个接插件只认一台（数据里本来就不许两台指同一件）；已经用过的不再给第二台
        let hit = old.iter().find(|node| {
            node.connector == connector.id && !taken.iter().any(|id| id == node.id.trim())
        });
        let node = match hit {
            Some(previous) => Node {
                id: previous.id.trim().to_string(),
                kind: NodeKind::Connector.as_str().to_string(),
                connector: connector.id.clone(),
                name: previous.name.clone(),
                remark: previous.remark.clone(),
                coord: String::new(),
            },
            None => Node {
                id: next_id_after(taken.iter().map(String::as_str), "n-", floor),
                kind: NodeKind::Connector.as_str().to_string(),
                connector: connector.id.clone(),
                name: connector.code.clone(),
                remark: String::new(),
                coord: String::new(),
            },
        };
        taken.push(node.id.clone());
        nodes.push(node);
    }
    let segments = chain_segments(&nodes);
    (nodes, segments)
}

/// 当前树里哪些接插件还没有自己的走向节点（按显示编号给出名字）。
///
/// 接插件清单是唯一事实源：路线树只保留每台接插件的一个位置。正常保存/读取时
/// [`sync_connector_nodes`] 会补齐；这里留给保存走向时做最后一道门，防止前端把
/// 接插件节点删掉或改成别的类型后悄悄落盘，造成「线束清单 15 台、节点 13 个」。
pub fn missing_connector_nodes(connectors: &[Connector], nodes: &[Node]) -> Vec<String> {
    let owned: BTreeSet<&str> = nodes
        .iter()
        .filter(|node| {
            !node.id.trim().is_empty() && NodeKind::parse(&node.kind) == NodeKind::Connector
        })
        .map(|node| node.connector.trim())
        .filter(|id| !id.is_empty())
        .collect();
    connectors
        .iter()
        .filter(|connector| !owned.contains(connector.id.trim()))
        .map(|connector| {
            if !connector.code.trim().is_empty() {
                connector.code.trim().to_string()
            } else {
                connector.id.trim().to_string()
            }
        })
        .collect()
}

fn length_src_rank(src: &str) -> u8 {
    match src.trim() {
        "实测" => 3,
        "计算" => 2,
        "估算" => 1,
        _ => 0,
    }
}

fn length_src_from_rank(rank: u8) -> &'static str {
    match rank {
        3 => "实测",
        2 => "计算",
        1 => "估算",
        _ => "",
    }
}

/// 删掉中间节点、把上下游接起来时，两段的长度与来源按前端 `mergeLength` 同一规则合并：
/// 长度相加；来源取更弱的一边；包扎方式不同就留空，不猜。
fn merge_route_length(into: &Segment, out: &Segment) -> (Option<u32>, String, String) {
    let wrap = if into.wrap == out.wrap {
        into.wrap.clone()
    } else {
        String::new()
    };
    match (into.length_mm, out.length_mm) {
        (Some(a), Some(b)) => {
            let rank = length_src_rank(&into.length_src).min(length_src_rank(&out.length_src));
            (
                Some(a.saturating_add(b)),
                length_src_from_rank(rank).to_string(),
                wrap,
            )
        }
        _ => (None, String::new(), wrap),
    }
}

/// 从走向树里移除一个节点：下级挂到它的上级，段长合并（与界面 `removeNode` 一致）。
fn remove_route_node(
    nodes: &mut Vec<Node>,
    segments: &mut Vec<Segment>,
    id: &str,
    placeholder_seq: &mut usize,
) {
    let incoming = segments.iter().find(|segment| segment.to == id).cloned();
    let outgoing: Vec<Segment> = segments
        .iter()
        .filter(|segment| segment.from == id && segment.to != id)
        .cloned()
        .collect();
    nodes.retain(|node| node.id != id);
    segments.retain(|segment| segment.from != id && segment.to != id);
    let Some(into) = incoming else {
        return;
    };
    for out in outgoing {
        let (length_mm, length_src, wrap) = merge_route_length(&into, &out);
        *placeholder_seq += 1;
        segments.push(Segment {
            id: format!("{NEW_PREFIX}sync-seg-{placeholder_seq}"),
            from: into.from.clone(),
            to: out.to,
            length_mm,
            length_src,
            wrap,
            dir: String::new(),
        });
    }
}

/// 只补不删：读取旧数据时用，避免把本来就坏着的孤立节点从视图里悄悄抹掉。
pub fn ensure_connector_nodes(
    connectors: &[Connector],
    nodes: &mut Vec<Node>,
    segments: &mut Vec<Segment>,
    node_floor: u32,
    segment_floor: u32,
) -> (u32, u32) {
    sync_connector_nodes_impl(
        connectors,
        nodes,
        segments,
        node_floor,
        segment_floor,
        false,
    )
}

/// 把走向树和线束接插件清单对齐：**每台接插件在树里有且只有一个接插件节点**。
///
/// 线束清单是唯一事实源，走向树只是这些接插件的位置关系。历史上新增接插件只写
/// `harness.connectors`，树里没有对应节点，于是线束清单/图纸显示 15 台、节点模块只有 13 个。
/// 这里统一收口：
/// - 指向已删接插件的节点、重复占用同一接插件的节点会清掉（保留子树与段长）；
/// - 还没挂进树的接插件自动补节点：树已有结构时接到最后一个末端节点后面，
///   不动现有人工搭好的分支点、段长与节点 id；树为空时不擅自铺一版。
///
/// 新节点/新段用占位 id，最后一次性交给 [`assign_ids`] 发正式号；返回更新后的
/// `(node_seq, segment_seq)` 水位，调用方要写回线束。
pub fn sync_connector_nodes(
    connectors: &[Connector],
    nodes: &mut Vec<Node>,
    segments: &mut Vec<Segment>,
    node_floor: u32,
    segment_floor: u32,
) -> (u32, u32) {
    sync_connector_nodes_impl(
        connectors,
        nodes,
        segments,
        node_floor,
        segment_floor,
        true,
    )
}

fn sync_connector_nodes_impl(
    connectors: &[Connector],
    nodes: &mut Vec<Node>,
    segments: &mut Vec<Segment>,
    node_floor: u32,
    segment_floor: u32,
    prune: bool,
) -> (u32, u32) {
    let valid: BTreeSet<String> = connectors
        .iter()
        .map(|connector| connector.id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect();
    let mut placeholder_seq = 0usize;
    if prune {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut invalid: Vec<String> = Vec::new();
        for node in nodes.iter() {
            if NodeKind::parse(&node.kind) != NodeKind::Connector {
                continue;
            }
            let connector_id = node.connector.trim().to_string();
            if connector_id.is_empty()
                || !valid.contains(&connector_id)
                || !seen.insert(connector_id)
            {
                invalid.push(node.id.clone());
            }
        }
        for id in invalid {
            if id.trim().is_empty() {
                continue;
            }
            let has_incoming = segments.iter().any(|segment| segment.to == id);
            let child_count = segments
                .iter()
                .filter(|segment| segment.from == id && segment.to != id)
                .count();
            // 根节点下面有多条分支时直接删会拆成多个起点；原地改成分支点保住整棵树。
            if !has_incoming && child_count > 1 {
                if let Some(node) = nodes.iter_mut().find(|node| node.id == id) {
                    let old_connector = node.connector.trim().to_string();
                    let old_code = connectors
                        .iter()
                        .find(|item| item.id.trim() == old_connector)
                        .map(|item| item.code.trim().to_string())
                        .unwrap_or_default();
                    node.kind = NodeKind::Junction.as_str().to_string();
                    node.connector.clear();
                    if !old_code.is_empty() && node.name.trim() == old_code {
                        node.name.clear();
                    }
                }
            } else {
                remove_route_node(nodes, segments, &id, &mut placeholder_seq);
            }
        }
    }

    let owned: BTreeSet<String> = nodes
        .iter()
        .filter(|node| {
            !node.id.trim().is_empty() && NodeKind::parse(&node.kind) == NodeKind::Connector
        })
        .map(|node| node.connector.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect();
    let missing: Vec<&Connector> = connectors
        .iter()
        .filter(|connector| {
            let id = connector.id.trim();
            !id.is_empty() && !owned.contains(id)
        })
        .collect();

    if !missing.is_empty() {
        let structural: Vec<String> = nodes
            .iter()
            .filter(|node| {
                !node.id.trim().is_empty() && NodeKind::parse(&node.kind) != NodeKind::Splice
            })
            .map(|node| node.id.trim().to_string())
            .collect();
        // 还没有走向（树为空）时不擅自铺一版：保留「按接插件铺一版」空态与先存导线的流程。
        // 一旦树里有任何结构节点，就补齐缺的接插件节点，不再让清单与节点数量分叉。
        if !structural.is_empty() {
            let has_outgoing: BTreeSet<String> = segments
                .iter()
                .filter(|segment| segment.from != segment.to)
                .map(|segment| segment.from.trim().to_string())
                .collect();
            let anchor = structural
                .iter()
                .rev()
                .find(|id| {
                    !has_outgoing.contains(id.as_str())
                        && nodes.iter().any(|node| {
                            node.id.trim() == id.as_str()
                                && NodeKind::parse(&node.kind) == NodeKind::Connector
                        })
                })
                .or_else(|| structural.iter().rev().find(|id| !has_outgoing.contains(id.as_str())))
                .unwrap_or_else(|| structural.last().expect("上面已判空"));
            let mut previous = anchor.clone();
            for connector in &missing {
                placeholder_seq += 1;
                let node_id = format!("{NEW_PREFIX}sync-node-{placeholder_seq}");
                nodes.push(Node {
                    id: node_id.clone(),
                    kind: NodeKind::Connector.as_str().to_string(),
                    connector: connector.id.trim().to_string(),
                    name: connector.code.clone(),
                    remark: String::new(),
                    coord: String::new(),
                });
                placeholder_seq += 1;
                segments.push(Segment {
                    id: format!("{NEW_PREFIX}sync-seg-{placeholder_seq}"),
                    from: previous.clone(),
                    to: node_id.clone(),
                    ..Segment::default()
                });
                previous = node_id;
            }
        }
    }

    assign_ids(nodes, segments, (node_floor, segment_floor))
}

/// 把一串节点按顺序连成链的段（`s-0001` 起）。
///
/// 段 id 重编没有风险：导线只引用节点 id，不引用段 id。
fn chain_segments(nodes: &[Node]) -> Vec<Segment> {
    let mut segments = Vec::new();
    for index in 1..nodes.len() {
        segments.push(Segment {
            id: format!("s-{index:04}"),
            from: nodes[index - 1].id.clone(),
            to: nodes[index].id.clone(),
            ..Segment::default()
        });
    }
    segments
}

/// 节点在界面上的名字：先名称，再接插件编号，最后退回 id。
///
/// 不在这里补「接插件类节点自动用编号当名字」：`name` 是给人写的备注，
/// 留空就该显示编号，但落盘时不要偷偷填 —— 人会以为自己写过。
fn label(node: &Node, connectors: &[Connector]) -> String {
    if !node.name.trim().is_empty() {
        return node.name.trim().to_string();
    }
    if let Some(connector) = connectors.iter().find(|item| item.id == node.connector) {
        if !connector.code.trim().is_empty() {
            return connector.code.trim().to_string();
        }
        if !connector.model.trim().is_empty() {
            return connector.model.trim().to_string();
        }
    }
    if node.id.trim().is_empty() {
        "（没有 id 的节点）".to_string()
    } else {
        node.id.trim().to_string()
    }
}
