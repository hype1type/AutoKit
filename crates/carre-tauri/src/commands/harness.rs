//! 线束：清单 / 内容 / 接插件 / 孔位 / 器件。
//!
//! 每个 `#[tauri::command]` 都是「取 State → 调同名内部函数」的两行壳，内部函数
//! 吃 `&AppState`，单测不用构造 Tauri 的 `State`（与 `commands/connector_library.rs` 一致）。
//!
//! **业务规则一条都不在这里**：孔号生成、id 分配、编号格式、三态语义、成环校验
//! 全在 `carre_core::harness` 里。这一层只翻译参数、把结果序列化。
//!
//! 线束**不进 AppState 快照**：它按需从磁盘读（一束一目录、孔位分片），
//! 不像接插件库那样「边打字边查」。列表页读 `index.json`，打开详情才读 meta。

mod extras;
mod harness_group_rows;
mod harness_power_rows;
mod harness_rows;
mod harness_schematic_rows;
mod history;
mod logical_wires;
mod power;
mod project;
mod recycle;
mod schematic;
mod splices;
mod wires;
pub use extras::*;
pub use harness_group_rows::*;
pub use harness_power_rows::*;
pub use harness_rows::*;
pub use harness_schematic_rows::*;
pub use history::*;
pub use logical_wires::*;
pub use power::*;
pub use project::*;
pub use recycle::*;
pub use schematic::*;
pub use splices::*;
pub use wires::*;

use serde::Serialize;
use tauri::State;

use carre_core::connector_library::ConnectorLibrary;
use carre_core::harness::{self, DrawingProps, Harness, Node, PinSet, RevisionEntry, Segment};

use crate::error::{invalid, CmdResult};
use crate::state::AppState;

/// `invalid` 只吃 `&str`，这里包一层方便直接拼 `format!`（本文件里全是拼好的长文案）。
fn bad(what: impl std::fmt::Display) -> String {
    invalid(&what.to_string())
}

/// `Result<_, String>::map_err` 要一个 `fn(String) -> String`，`invalid` 吃 `&str`。
fn invalid_owned(what: String) -> String {
    invalid(&what)
}

/// 一串问题折成一条错误：前几条全列，剩下的只报个数（一次给二十条反而看不清）。
fn problems_message(problems: &[String]) -> String {
    let mut message = problems
        .iter()
        .take(6)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    if problems.len() > 6 {
        message.push_str(&format!("\n…还有 {} 条", problems.len() - 6));
    }
    message
}

// ───────────────────────────── 内部实现 ─────────────────────────────

/// 清单（读本项目 `index.json`，不碰 meta）。
///
/// **每个线束命令都带 `project`**：项目之间一个文件都不共用，路径只能由
/// 「项目 + 名字」拼出来。少传一个参数不等于「全局」，等于「写进别的项目」。
pub fn list(project: &str) -> Vec<HarnessRow> {
    harness::load_index(project.trim())
        .iter()
        .map(HarnessRow::of)
        .collect()
}

/// 打开一条线束：meta + 每个接插件的孔位表 + 完成度。
pub fn load(project: &str, id: &str) -> CmdResult<HarnessDoc> {
    let harness = harness::load_in(project.trim(), id.trim()).map_err(invalid_owned)?;
    let sets = harness.load_pin_sets_in_order();
    let progress = harness::progress_of(&harness.connectors, &sets);
    Ok(HarnessDoc {
        id: harness.id.clone(),
        code: harness.code.clone(),
        name: harness.name.clone(),
        remark: harness.remark.clone(),
        drawings: harness.drawings.clone(),
        drawing_props: harness.drawing_props.clone(),
        revisions: harness.revisions.clone(),
        connectors: harness.connectors.iter().map(ConnectorRow::of).collect(),
        pins: sets.iter().map(PinSetRow::of).collect(),
        progress: ProgressRow::of(&progress),
    })
}

/// 新建一条线束（线束号只在本项目内查重）。
pub fn create(project: &str, code: &str, name: &str) -> CmdResult<HarnessRow> {
    let harness = harness::create(project.trim(), code, name).map_err(invalid_owned)?;
    Ok(HarnessRow::of(&harness.head()))
}

/// 存一条线束的头 + 接插件（孔位表走 `save_pins`，不在这里）。
pub fn save(project: &str, row: HarnessDoc) -> CmdResult<HarnessRow> {
    if row.code.trim().is_empty() {
        return Err(invalid("线束号不能空"));
    }
    let mut harness = harness::load_in(project.trim(), row.id.trim()).map_err(invalid_owned)?;
    let before = harness.clone();
    harness.code = row.code.trim().to_string();
    harness.name = row.name;
    harness.remark = row.remark;
    harness.drawings = row.drawings;
    harness.drawing_props = row.drawing_props.normalized();
    harness.revisions = row
        .revisions
        .into_iter()
        .map(RevisionEntry::normalized)
        .filter(|entry| !entry.is_blank())
        .collect();

    // 界面传回来的是「这一条线束现在有哪些接插件」。整份换掉，但**新行（id 空）
    // 要边走边分配**：先 clear 再逐条 add，后面那条才能看到前面刚分配的 id 与编号。
    harness.connectors.clear();
    for item in row.connectors {
        let connector = item.into_connector();
        if connector.cavities == 0 {
            return Err(bad(format!(
                "{} 的孔数是 0：孔位定义的行数靠它生成，先补孔数",
                if connector.code.is_empty() {
                    "某个接插件"
                } else {
                    &connector.code
                }
            )));
        }
        // 图页格式当场挡：填错一个字，反查就永远搜不到它，而且没有任何地方会报
        let sheets = harness::connector_sheet_problems(&connector);
        if !sheets.is_empty() {
            return Err(bad(sheets.join("；")));
        }
        if connector.id.is_empty() {
            harness.add_connector(connector);
        } else {
            harness.connectors.push(connector);
        }
    }

    // 接插件清单是唯一事实源：新增的接插件补进走向树，删掉的接插件把它的节点摘掉
    // （保留子树与段长；已有节点 id 不动，导线端点不会悬空）。
    harness.sync_connector_nodes();

    // 成环校验：树必须无环（布局算法遇到环会直接崩）
    if harness::has_cycle(&harness.segments) {
        return Err(invalid("分支段里有环：走向必须是一棵树，先去掉回边"));
    }

    // 已有接插件改了孔数（含绑定不同孔数的护套型号）：孔位表跟着长 / 缩。
    // 先全部校验再落盘 —— 缩孔时被裁掉的孔如果填过内容或还有导线引用，整次保存拒绝，
    // 不能留下「接插件已经 2 孔、3 号孔上的线还悬着」的半截数据。
    let mut pin_updates: Vec<PinSet> = Vec::new();
    for connector in &harness.connectors {
        let Some(previous) = before.connector(&connector.id) else {
            continue;
        };
        if previous.cavities == connector.cavities {
            continue;
        }
        let mut set = harness.load_pins(&connector.id);
        if set.configs.is_empty() {
            continue;
        }
        let config = set.active_config();
        let current = set.pins(&config).to_vec();
        if current.is_empty() {
            continue;
        }
        if current.len() as u32 > connector.cavities {
            let wires = harness.load_wires();
            let problems =
                harness::pin_trim_problems(connector, &current, &wires, connector.cavities);
            if !problems.is_empty() {
                let label = if !connector.code.trim().is_empty() {
                    connector.code.trim()
                } else {
                    connector.id.trim()
                };
                return Err(bad(format!(
                    "{label} 的孔数从 {} 改成 {}，但多余孔位还在使用：\n{}",
                    previous.cavities,
                    connector.cavities,
                    problems_message(&problems)
                )));
            }
        }
        set.ensure_pins(&config, connector.cavities);
        pin_updates.push(set);
    }

    if before != harness || !pin_updates.is_empty() {
        before.snapshot_before_change().map_err(invalid_owned)?;
    }
    let head = harness::save(project.trim(), &harness).map_err(invalid_owned)?;
    for set in &pin_updates {
        harness.save_pins(set).map_err(invalid_owned)?;
    }
    Ok(HarnessRow::of(&head))
}

/// 只保存图纸属性和修订记录（1.1 / 1.2）。
///
/// 和 `save` 分开：标题栏在图纸窗口里改，和线束清单整份保存互不覆盖。
pub fn save_drawing_meta(
    project: &str,
    harness_id: &str,
    props: DrawingProps,
    revisions: Vec<RevisionEntry>,
) -> CmdResult<HarnessDoc> {
    let mut harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let before = harness.clone();
    harness.drawing_props = props.normalized();
    harness.revisions = revisions
        .into_iter()
        .map(RevisionEntry::normalized)
        .filter(|entry| !entry.is_blank())
        .collect();
    if before != harness {
        before.snapshot_before_change().map_err(invalid_owned)?;
    }
    harness::save(project.trim(), &harness).map_err(invalid_owned)?;
    let sets = harness.load_pin_sets_in_order();
    let progress = harness::progress_of(&harness.connectors, &sets);
    Ok(HarnessDoc {
        id: harness.id.clone(),
        code: harness.code.clone(),
        name: harness.name.clone(),
        remark: harness.remark.clone(),
        drawings: harness.drawings.clone(),
        drawing_props: harness.drawing_props.clone(),
        revisions: harness.revisions.clone(),
        connectors: harness.connectors.iter().map(ConnectorRow::of).collect(),
        pins: sets.iter().map(PinSetRow::of).collect(),
        progress: ProgressRow::of(&progress),
    })
}

/// 删一条线束（目录进本项目回收站，不真删）。
pub fn delete(project: &str, id: &str) -> CmdResult<bool> {
    harness::delete(project.trim(), id.trim()).map_err(invalid_owned)?;
    Ok(true)
}

/// 读一个接插件的孔位表；文件不存在就给一张按孔数铺好的空表。
///
/// 「按孔数铺好」很重要：界面打开就是「孔号已经在那儿、状态全是空置」，
/// 人只需要填功能 —— 孔号不许手打，这是消掉「孔号写错」的唯一办法。
pub fn pins(project: &str, harness_id: &str, connector_id: &str) -> CmdResult<PinSetRow> {
    let harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let connector = harness
        .connector(connector_id.trim())
        .ok_or_else(|| bad(format!("线束里没有接插件 {connector_id}")))?;
    let mut set = harness.load_pins(&connector.id);
    let config = set.active_config();
    if set.pins(&config).is_empty() {
        set.ensure_pins(&config, connector.cavities);
    }
    let mut row = PinSetRow::of(&set);
    fill_inherited_device(&connector.device_id, &mut row);
    Ok(row)
}

/// 接插件已经挂了器件时，没单独指定器件的孔位默认显示这台器件，等待人选端口。
///
/// 只在读出来的视图上补，不写进孔位文件：孔上的 `device_id` 语义是「已绑定的端口」，
/// 空端口时把它算成继承值，接插件以后换器件，未绑定的孔也会跟着换。
fn fill_inherited_device(connector_device: &str, row: &mut PinSetRow) {
    let device = connector_device.trim();
    if device.is_empty() {
        return;
    }
    for pins in row.configs.values_mut() {
        for pin in pins {
            if pin.device_id.trim().is_empty() {
                pin.device_id = device.to_string();
            }
        }
    }
}

/// 保存前清掉「继承来的、还没选端口」的器件值：它还没形成绑定，不该落盘。
fn clear_inherited_device(connector_device: &str, pins: &mut [PinRow]) {
    let device = connector_device.trim();
    if device.is_empty() {
        return;
    }
    for pin in pins {
        if pin.device_port.trim().is_empty() && pin.device_id.trim() == device {
            pin.device_id.clear();
        }
    }
}

/// 存一个接插件的孔位表。孔号以「接插件孔数」为准，多出来的裁掉。
pub fn save_pins(project: &str, harness_id: &str, mut set: PinSetRow) -> CmdResult<PinSetRow> {
    let harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let connector = harness
        .connector(set.connector.trim())
        .ok_or_else(|| bad(format!("线束里没有接插件 {}", set.connector)))?;
    let inner = set
        .configs
        .remove(harness::PinSet::DEFAULT_CONFIG)
        .unwrap_or_default();
    if inner.is_empty() {
        return Err(invalid("孔位表是空的：先按孔数铺行，再填功能"));
    }
    let mut inner = inner;
    clear_inherited_device(&connector.device_id, &mut inner);
    for pin in &inner {
        if pin.no.trim().is_empty() {
            return Err(invalid("有孔位没填孔号"));
        }
        if pin.state.trim().is_empty() {
            return Err(bad(format!(
                "{} 号孔没有状态：已用 / 空置 / 预留 三选一",
                pin.no
            )));
        }
    }
    // 保险丝 / 接地点的引用当场校验：悬空引用看着像填好了（图上画着 F07，盒子里
    // 却没有这条），没填的一眼看得出来，悬空的要装车才发现（§21）。
    let pins: Vec<harness::Pin> = inner.into_iter().map(PinRow::into_pin).collect();
    let devices = harness::load_devices(project.trim());
    let bindings: Vec<(String, String, String)> = pins
        .iter()
        .filter(|pin| !pin.device_id.trim().is_empty() || !pin.device_port.trim().is_empty())
        .map(|pin| {
            (
                format!("{} {} 号孔", connector.code, pin.no),
                pin.device_id.clone(),
                pin.device_port.clone(),
            )
        })
        .collect();
    let bind_problems = harness::pin_binding_problems(&devices, &bindings);
    if !bind_problems.is_empty() {
        return Err(bad(format!(
            "{}\n先在「器件」页给器件定义功能端口，或清空孔上的绑定",
            problems_message(&bind_problems)
        )));
    }
    let power = harness::load_power(project.trim());
    let mut refs = Vec::new();
    for pin in &pins {
        refs.extend(harness::pin_ref_problems(pin, &power.fuses, &power.grounds));
    }
    if !refs.is_empty() {
        return Err(bad(format!(
            "{}\n先在「电源分配 / 接地」里建好保险丝与接地点，再回来指过来",
            problems_message(&refs)
        )));
    }
    let mut saved = PinSet {
        connector: connector.id.clone(),
        configs: std::collections::BTreeMap::new(),
    };
    saved
        .configs
        .insert(harness::PinSet::DEFAULT_CONFIG.to_string(), pins);
    // 孔数变了就按新孔数重铺（保留同号孔上填过的东西）
    saved.ensure_pins(harness::PinSet::DEFAULT_CONFIG, connector.cavities);
    let existing = harness.load_pins(&connector.id);
    if existing != saved {
        harness.snapshot_before_change().map_err(invalid_owned)?;
    }
    harness.save_pins(&saved).map_err(invalid_owned)?;
    let mut row = PinSetRow::of(&saved);
    fill_inherited_device(&connector.device_id, &mut row);
    Ok(row)
}

/// 物料清单（从孔位表 + 导线 + 接插件库现算）。
pub fn bom(project: &str, harness_id: &str, connector_library: &ConnectorLibrary) -> CmdResult<BomRow> {
    let harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    Ok(collect_bom(&harness, connector_library))
}

/// 物料清单导出成 CSV 文本（前端拿「另存为」的路径写盘）。
///
/// 不在后端写文件：写哪个目录、叫什么名是用户的决定，界面已经有现成的对话框。
pub fn bom_csv(project: &str, harness_id: &str, connector_library: &ConnectorLibrary) -> CmdResult<String> {
    let harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let output = harness::bom_of_with_extras(
        &harness.connectors,
        &load_sets(&harness),
        &harness.load_wires(),
        connector_library,
        &harness.fixed_points,
        &harness.protections,
        &harness.attachments,
    );
    Ok(harness::to_csv(&output))
}

fn collect_bom(harness: &Harness, connector_library: &ConnectorLibrary) -> BomRow {
    let output = harness::bom_of_with_extras(
        &harness.connectors,
        &load_sets(harness),
        &harness.load_wires(),
        connector_library,
        &harness.fixed_points,
        &harness.protections,
        &harness.attachments,
    );
    BomRow {
        materials: output.materials.iter().map(MaterialRow::of).collect(),
        gaps: output.gaps,
        wire_count: output.wire_count,
        wire_length_mm: output.wire_length_mm,
        wire_no_length: output.wire_no_length,
        wire_no_src: output.wire_no_src,
    }
}

/// 各接插件的孔位表（按接插件顺序，没建过的也在里面但内容为空）。
fn load_sets(harness: &Harness) -> Vec<PinSet> {
    harness.load_pin_sets_in_order()
}

/// 走向树（节点 + 分支段 + 能不能画）。布局不在这里算。
pub fn tree(project: &str, harness_id: &str) -> CmdResult<TreeDoc> {
    let harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    Ok(TreeDoc::of(&harness))
}

/// 「按接插件铺一版」走向：只在还没有走向时允许，**绝不覆盖人改过的那棵**。
/// 「按接插件铺一版」走向。
///
/// `force = false`：只在还没有走向时允许，**绝不覆盖人改过的那棵**（留给第一次上手用）。
/// `force = true`：人明确点了「重铺」并确认过 —— 结构节点与分支段推倒重来，但
/// **接插件节点的 id 必须沿用**（导线端点存的是节点 id，换号等于把导线表全弄坏），
/// 并接点也不在走向树里，一并保住。
pub fn seed_tree(project: &str, harness_id: &str, force: bool) -> CmdResult<TreeDoc> {
    let mut harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let before = harness.clone();
    // 只看走向树里的节点：并接点不算「已经有走向」，否则建了几个并接点就再也铺不了树
    let seeded = harness
        .nodes
        .iter()
        .any(|node| harness::NodeKind::parse(&node.kind) != harness::NodeKind::Splice);
    if seeded && !force {
        return Err(invalid(
            "这条线束已经有走向了：要按接插件重排一遍，用「重铺」（会清掉现有的分支点与段长）",
        ));
    }
    if harness.connectors.is_empty() {
        return Err(invalid("还没有接插件：先加接插件，走向才有东西可连"));
    }
    // 水位要让开已有并接点的号：先存导线、后铺树时，结构节点不能再从 `n-0001` 起
    let splice_floor = harness
        .nodes
        .iter()
        .filter(|node| harness::NodeKind::parse(&node.kind) == harness::NodeKind::Splice)
        .filter_map(|node| node.id.trim().strip_prefix("n-"))
        .filter_map(|rest| rest.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    // 重铺时水位要把**旧结构节点的号**也算进去：刚删掉的那些号不再复用（数据里可能还有
    // 指向它们的历史引用），从旧水位往上发新号最省事
    let floor = if force {
        harness.node_seq.max(splice_floor)
    } else {
        splice_floor
    };
    let (mut nodes, segments) = if force {
        harness::seed_chain_keeping(&harness.connectors, &harness.nodes, floor)
    } else {
        harness::seed_chain(&harness.connectors, floor)
    };
    // 铺树只铺接插件那一条链，并接点不在链上 —— 但它不能被顺手删掉
    nodes.extend(splice_nodes(&harness));
    harness.nodes = nodes;
    harness.segments = segments;
    if before != harness {
        before.snapshot_before_change().map_err(invalid_owned)?;
    }
    harness::save(project.trim(), &harness).map_err(invalid_owned)?;
    Ok(TreeDoc::of(&harness))
}

/// 存走向树。///
/// 顺序和导线一样：**先补 id，再校验**。反过来的话「新加的节点还没 id」会被当成
/// 错误报出来，人看到的是「你自己没填」—— 其实是后端还没分配。
///
/// 校验是硬门：环、两个上级、悬空的边、孤立节点、有长度没来源，全都拒。
/// 这些不是风格问题 —— 布局算法遇到任何一个都会画出一团，或者直接递归到崩。
pub fn save_tree(
    project: &str,
    harness_id: &str,
    nodes: Vec<NodeRow>,
    segments: Vec<SegmentRow>,
) -> CmdResult<TreeDoc> {
    let mut harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let before = harness.clone();
    let mut nodes: Vec<Node> = nodes.into_iter().map(NodeRow::into_node).collect();
    let mut segments: Vec<Segment> = segments.into_iter().map(SegmentRow::into_segment).collect();

    // **并接点不归走向树管**（§23 第 3 条）：存一次走向就把它全删掉，
    // 导线会集体指向不存在的节点。这里把它们从原数据里捞回来。
    let keep = splice_nodes(&harness);
    nodes.retain(|node| harness::NodeKind::parse(&node.kind) != harness::NodeKind::Splice);

    // 新节点 / 新边带的是占位 id（`new-1`）：正式 id 在这里分配，边两端一起改过来
    // （否则新节点一存就成孤儿 —— 前端不可能知道 `n-0007` 是不是已经用掉了）
    //
    // 序号水位（`node_seq` / `segment_seq`）一起传进去：删掉末尾那个节点以后，
    // 它的号不会被下一个新点捡走（并接点被导线指着时，捡回去就是「同一 id 两个含义」）
    //
    // **并接点也在同一个 `n-` 号池里**：补号时必须把上面捞回来的并接点一起算进去，
    // 否则「先存导线（并接点拿 `n-0001`）、再铺走向（水位还是 0，结构节点也从 `n-0001` 起）」
    // 就会撞成同一个 id —— 并接点变成「指向自己」，图上算不出压接位置、彻底不显示。
    let splice_floor = keep
        .iter()
        .filter_map(|node| node.id.trim().strip_prefix("n-"))
        .filter_map(|rest| rest.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    let seq = harness::assign_ids(
        &mut nodes,
        &mut segments,
        (harness.node_seq.max(splice_floor), harness.segment_seq),
    );
    harness.node_seq = seq.0;
    harness.segment_seq = seq.1;

    let problems = harness::tree_problems(&nodes, &segments, &harness.connectors);
    if !problems.is_empty() {
        return Err(invalid(&problems_message(&problems)));
    }
    let missing = harness::missing_connector_nodes(&harness.connectors, &nodes);
    if !missing.is_empty() {
        return Err(bad(format!(
            "接插件 {} 还没有走向节点：每台接插件必须在走向里有且只有一个节点；要删除接插件请到线束清单",
            missing.join("、")
        )));
    }

    nodes.extend(keep);
    harness.nodes = nodes;
    harness.segments = segments;
    if before != harness {
        before.snapshot_before_change().map_err(invalid_owned)?;
    }
    harness::save(project.trim(), &harness).map_err(invalid_owned)?;
    Ok(TreeDoc::of(&harness))
}

/// 本束的全部并接点（走向树的三个命令都要把它们原样带回去，§23 第 3 条）。
fn splice_nodes(harness: &Harness) -> Vec<Node> {
    harness
        .nodes
        .iter()
        .filter(|node| harness::NodeKind::parse(&node.kind) == harness::NodeKind::Splice)
        .cloned()
        .collect()
}

/// 器件清单（本项目；器件跨线束，但不跨项目）。
pub fn devices(project: &str) -> Vec<DeviceRow> {
    harness::load_devices(project.trim())
        .iter()
        .map(DeviceRow::of)
        .collect()
}

/// 新增 / 覆写一个器件（按 id）。
pub fn save_device(project: &str, row: DeviceRow) -> CmdResult<DeviceRow> {
    let mut device = row.into_device();
    let mut functional = device.functional.clone();
    functional.normalize();
    device.functional = functional;
    let problems = device.functional.problems();
    if !problems.is_empty() {
        return Err(bad(problems_message(&problems)));
    }
    let mut all = harness::load_devices(project.trim());
    if device.tag.is_empty() {
        device.tag = harness::next_device_tag(
            all.iter().map(|item| item.tag.as_str()),
            &device.functional.kind,
        );
    }
    if device.id.is_empty() {
        device.id = harness::next_id(all.iter().map(|item| item.id.as_str()), "d-");
    }
    if let Some(other) = all
        .iter()
        .find(|item| item.id != device.id && item.tag == device.tag)
    {
        return Err(bad(format!(
            "本项目已经有位号「{}」的器件了（{}），换个位号",
            device.tag,
            if other.name.trim().is_empty() {
                other.id.as_str()
            } else {
                other.name.as_str()
            }
        )));
    }
    let mut candidate = all.clone();
    match candidate.iter_mut().find(|item| item.id == device.id) {
        Some(slot) => *slot = device.clone(),
        None => candidate.push(device.clone()),
    }
    let power = harness::load_power(project.trim());
    let mut binding = harness::box_binding_problems(&candidate, &power.boxes);
    binding.extend(harness::fuse_binding_problems(&candidate, &power.fuses));
    binding.extend(harness::ground_binding_problems(&candidate, &power.grounds));
    if !binding.is_empty() {
        return Err(bad(problems_message(&binding)));
    }
    all = candidate;
    harness::save_devices(project.trim(), &mut all).map_err(invalid_owned)?;
    Ok(DeviceRow::of(&device))
}

/// 器件页：全部器件 + 跨线束挂接的接插件 + 没挂器件/失效引用 + 问题。
pub fn device_doc(project: &str) -> CmdResult<DeviceDoc> {
    let (all, mut problems) = load_all(project);
    let book = harness::MateCatalog::of(&all);
    let devices = harness::load_devices(project.trim());
    problems.extend(harness::device_problems(&book, &devices));
    let power = harness::load_power(project.trim());
    problems.extend(harness::box_binding_problems(&devices, &power.boxes));
    problems.extend(harness::fuse_binding_problems(&devices, &power.fuses));
    problems.extend(harness::ground_binding_problems(&devices, &power.grounds));
    let wires = harness::load_logical_wires(project.trim());
    problems.extend(harness::logical_wire_problems(&wires, &devices));
    let (groups, orphans) = harness::device_groups(&book, &devices);
    let device_ids: Vec<String> = devices.iter().map(|item| item.id.clone()).collect();
    let mut bindings_by_device = harness::device_bindings_many(&all, &device_ids);
    let mut rows = Vec::with_capacity(groups.len());
    for group in groups {
        let core_bindings = bindings_by_device
            .remove(&group.device.id)
            .unwrap_or_default();
        let core_links = harness::device_links(
            &group.device,
            &devices,
            &wires,
            &power.fuses,
            &power.grounds,
            &power.boxes,
        );
        let mut electrical = harness::device_electrical_info(
            &group.device,
            &core_bindings,
            &devices,
            &power.fuses,
            &power.grounds,
            &power.boxes,
        );
        harness::merge_logical_links(&group.device, &core_links, &mut electrical);
        let bindings = core_bindings.iter().map(DeviceBindingRow::of).collect();
        let links = core_links.iter().map(DeviceLinkRow::of).collect();
        rows.push(DeviceConnRow {
            id: group.device.id,
            tag: group.device.tag,
            name: group.device.name,
            category: group.device.category,
            system_tag: group.device.system_tag,
            location: group.device.location,
            coord: group.device.coord,
            functional: group.device.functional,
            symbol_id: group.device.symbol_id,
            remark: group.device.remark,
            connectors: group
                .connectors
                .iter()
                .map(|entry| MateRow::of(entry, &book))
                .collect(),
            bindings,
            links,
            electrical,
        });
    }
    Ok(DeviceDoc {
        devices: rows,
        orphans: orphans
            .iter()
            .map(|entry| MateRow::of(entry, &book))
            .collect(),
        problems,
    })
}

/// 删一个器件。已经指向它的接插件**不会**被跟着改（引用留下，界面上标出来）。
pub fn remove_device(project: &str, id: &str) -> CmdResult<bool> {
    let mut all = harness::load_devices(project.trim());
    let before = all.len();
    all.retain(|item| item.id != id.trim());
    harness::save_devices(project.trim(), &mut all).map_err(invalid_owned)?;
    Ok(all.len() != before)
}

// ─────────────────────── 线组（双绞 / 屏蔽） ───────────────────────

/// 线组 + 从导线反查出来的成员 + 结构问题。
pub fn groups(project: &str, harness_id: &str) -> CmdResult<GroupDoc> {
    let harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    Ok(collect_group_doc(&harness, 0))
}

fn collect_group_doc(harness: &Harness, cleared: usize) -> GroupDoc {
    let wires = harness.load_wires();
    let problems = harness::group_problems(
        &harness.groups,
        &wires,
        &harness.connectors,
        &load_sets(harness),
    );
    let notes = harness::group_notes(&harness.groups, &wires);
    let mut doc = GroupDoc::of(&harness.groups, &wires, problems, notes);
    doc.cleared = cleared;
    doc
}

/// 存线组。**成员不在这里存** —— 导线表里「线组」那一格才是真的（§20）。
///
/// 删掉的组会顺手把指向它的导线清成未分组：拦着不让删，只会逼人先去导线表把
/// 几百根线一根根清空。清掉几根要如实报回去（`cleared`），界面上得告诉人
/// 「有 3 根线失去了分组」—— 静默改别人的数据比报错更坏。
pub fn save_groups(project: &str, harness_id: &str, rows: Vec<GroupRow>) -> CmdResult<GroupDoc> {
    let mut harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let before = harness.clone();
    let mut groups: Vec<harness::WireGroup> = rows.into_iter().map(GroupRow::into_group).collect();

    // 先补 id：导线引用的是 id，新组没有 id 就永远引用不到
    let mut ids: Vec<String> = groups
        .iter()
        .map(|group| group.id.clone())
        .filter(|id| !id.trim().is_empty())
        .collect();
    for group in groups.iter_mut() {
        if group.id.trim().is_empty() {
            group.id = harness::next_id(ids.iter().map(String::as_str), "g-");
            ids.push(group.id.clone());
        }
    }

    // 先清失效引用再校验：不清的话「删组」这件事自己就会被报成错误，永远删不掉
    let mut wires = harness.load_wires();
    let cleared = harness::detach_missing(&groups, &mut wires);

    let problems =
        harness::group_problems(&groups, &wires, &harness.connectors, &load_sets(&harness));
    if !problems.is_empty() {
        return Err(invalid(&problems_message(&problems)));
    }

    harness.groups = groups;
    if before != harness || cleared > 0 {
        before.snapshot_before_change().map_err(invalid_owned)?;
    }
    harness::save(project.trim(), &harness).map_err(invalid_owned)?;
    if cleared > 0 {
        harness.save_wires(&wires).map_err(invalid_owned)?;
    }
    Ok(collect_group_doc(&harness, cleared))
}

// ───────────────────────────── Tauri 壳 ─────────────────────────────

#[tauri::command]
pub fn harness_list(_state: State<'_, AppState>, project: String) -> CmdResult<Vec<HarnessRow>> {
    Ok(list(&project))
}

#[tauri::command]
pub fn harness_load(
    _state: State<'_, AppState>,
    project: String,
    id: String,
) -> CmdResult<HarnessDoc> {
    load(&project, &id)
}

#[tauri::command]
pub fn harness_create(
    _state: State<'_, AppState>,
    project: String,
    code: String,
    name: String,
) -> CmdResult<HarnessRow> {
    create(&project, &code, &name)
}

#[tauri::command]
pub fn harness_save(
    _state: State<'_, AppState>,
    project: String,
    harness: HarnessDoc,
) -> CmdResult<HarnessRow> {
    save(&project, harness)
}

#[tauri::command]
pub fn harness_save_drawing_meta(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    props: DrawingProps,
    revisions: Vec<RevisionEntry>,
) -> CmdResult<HarnessDoc> {
    save_drawing_meta(&project, &harness_id, props, revisions)
}

#[tauri::command]
pub fn harness_delete(_state: State<'_, AppState>, project: String, id: String) -> CmdResult<bool> {
    delete(&project, &id)
}

#[tauri::command]
pub fn harness_pins(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    connector_id: String,
) -> CmdResult<PinSetRow> {
    pins(&project, &harness_id, &connector_id)
}

#[tauri::command]
pub fn harness_save_pins(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    pins: PinSetRow,
) -> CmdResult<PinSetRow> {
    save_pins(&project, &harness_id, pins)
}

#[tauri::command]
pub fn harness_bom(
    state: State<'_, AppState>,
    project: String,
    harness_id: String,
) -> CmdResult<BomRow> {
    bom(&project, &harness_id, &state.connector_library())
}

#[tauri::command]
pub fn harness_bom_csv(
    state: State<'_, AppState>,
    project: String,
    harness_id: String,
) -> CmdResult<String> {
    bom_csv(&project, &harness_id, &state.connector_library())
}

#[tauri::command]
pub fn harness_tree(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
) -> CmdResult<TreeDoc> {
    tree(&project, &harness_id)
}

#[tauri::command]
pub fn harness_save_tree(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    nodes: Vec<NodeRow>,
    segments: Vec<SegmentRow>,
) -> CmdResult<TreeDoc> {
    save_tree(&project, &harness_id, nodes, segments)
}

#[tauri::command]
pub fn harness_seed_tree(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    force: Option<bool>,
) -> CmdResult<TreeDoc> {
    seed_tree(&project, &harness_id, force.unwrap_or(false))
}

#[tauri::command]
pub fn harness_devices(_state: State<'_, AppState>, project: String) -> CmdResult<Vec<DeviceRow>> {
    Ok(devices(&project))
}

#[tauri::command]
pub fn harness_device_doc(_state: State<'_, AppState>, project: String) -> CmdResult<DeviceDoc> {
    device_doc(&project)
}

#[tauri::command]
pub fn harness_save_device(
    _state: State<'_, AppState>,
    project: String,
    device: DeviceRow,
) -> CmdResult<DeviceRow> {
    save_device(&project, device)
}

#[tauri::command]
pub fn harness_remove_device(
    _state: State<'_, AppState>,
    project: String,
    id: String,
) -> CmdResult<bool> {
    remove_device(&project, &id)
}

#[tauri::command]
pub fn harness_groups(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
) -> CmdResult<GroupDoc> {
    groups(&project, &harness_id)
}

#[tauri::command]
pub fn harness_save_groups(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
    groups: Vec<GroupRow>,
) -> CmdResult<GroupDoc> {
    save_groups(&project, &harness_id, groups)
}

// ─────────────────────── 配对 / 全路径（跨线束） ───────────────────────

/// 读**本项目**全部线束，用来建跨线束索引。
///
/// 只读本项目是隔离的一半：配对候选、反查、电源汇总都从这里出发，只要漏掉一处
/// 「按项目过滤」，别的项目的接插件就会出现在下拉里，配对能真的追过去 ——
/// 追出一条物理上不存在的线，且全程不报错。
///
/// 读坏的那条**跳过并记下来**：一条数据坏了不该让整个配对页白屏，但也不能当没
/// 发生 —— 少一条线束，配对就会显示成「悬空」，人会去改本该正确的数据。
pub(crate) fn load_all(project: &str) -> (Vec<Harness>, Vec<String>) {
    let mut list = Vec::new();
    let mut notes = Vec::new();
    for head in harness::load_index(project.trim()) {
        match harness::load_in(project.trim(), &head.id) {
            Ok(item) => list.push(item),
            Err(err) => notes.push(format!("线束 {} 读不出来：{err}", head.code)),
        }
    }
    (list, notes)
}

/// 本项目全部线束的接插件（配对下拉要跨线束选，但**不跨项目**）。
pub fn catalog(project: &str) -> CmdResult<Vec<MateRow>> {
    let (all, _) = load_all(project);
    let book = harness::MateCatalog::of(&all);
    Ok(book
        .all()
        .into_iter()
        .map(|item| MateRow::of(item, &book))
        .collect())
}

/// 连接页：配对表 + 配对问题 + 器件视角。
pub fn connections(project: &str, harness_id: &str) -> CmdResult<ConnectionsDoc> {
    let harness = harness::load_in(project.trim(), harness_id.trim()).map_err(invalid_owned)?;
    let (all, mut problems) = load_all(project);
    let book = harness::MateCatalog::of(&all);

    problems.extend(harness::mate_problems(&harness, &book));
    let devices = harness::load_devices(project.trim());
    problems.extend(harness::device_problems(&book, &devices));
    let power = harness::load_power(project.trim());
    problems.extend(harness::box_binding_problems(&devices, &power.boxes));
    problems.extend(harness::fuse_binding_problems(&devices, &power.fuses));
    problems.extend(harness::ground_binding_problems(&devices, &power.grounds));
    let wires = harness::load_logical_wires(project.trim());
    problems.extend(harness::logical_wire_problems(&wires, &devices));
    let (groups, orphans) = harness::device_groups(&book, &devices);
    let device_ids: Vec<String> = devices.iter().map(|item| item.id.clone()).collect();
    let mut bindings_by_device = harness::device_bindings_many(&all, &device_ids);
    let mut device_rows = Vec::with_capacity(groups.len());
    for group in groups {
        let core_bindings = bindings_by_device
            .remove(&group.device.id)
            .unwrap_or_default();
        let core_links = harness::device_links(
            &group.device,
            &devices,
            &wires,
            &power.fuses,
            &power.grounds,
            &power.boxes,
        );
        let mut electrical = harness::device_electrical_info(
            &group.device,
            &core_bindings,
            &devices,
            &power.fuses,
            &power.grounds,
            &power.boxes,
        );
        harness::merge_logical_links(&group.device, &core_links, &mut electrical);
        let bindings = core_bindings.iter().map(DeviceBindingRow::of).collect();
        let links = core_links.iter().map(DeviceLinkRow::of).collect();
        device_rows.push(DeviceConnRow {
            id: group.device.id,
            tag: group.device.tag,
            name: group.device.name,
            category: group.device.category,
            system_tag: group.device.system_tag,
            location: group.device.location,
            coord: group.device.coord,
            functional: group.device.functional,
            symbol_id: group.device.symbol_id,
            remark: group.device.remark,
            connectors: group
                .connectors
                .iter()
                .map(|entry| MateRow::of(entry, &book))
                .collect(),
            bindings,
            links,
            electrical,
        });
    }

    Ok(ConnectionsDoc {
        mates: harness
            .connectors
            .iter()
            .filter_map(|connector| book.get(&harness.id, &connector.id))
            .map(|entry| MateRow::of(entry, &book))
            .collect(),
        problems,
        devices: device_rows,
        orphans: orphans
            .iter()
            .map(|entry| MateRow::of(entry, &book))
            .collect(),
    })
}

/// 从一个端子往后追全路径（穿导线、穿配对件）。
pub fn trace(project: &str, harness_id: &str, connector: &str, pin: &str) -> CmdResult<TraceDoc> {
    let (all, _) = load_all(project);
    let book = harness::MateCatalog::of(&all);
    Ok(TraceDoc::of(&harness::trace_terminal(
        &book, harness_id, connector, pin,
    )))
}

// ─────────────────────── 反向索引（图纸 / 接插件 / 导线 / 器件） ───────────────────────

/// 本项目反查索引。**一次给全量**，界面自己过滤。
///
/// 为什么不接一个 `query` 参数在后端筛：筛一次就要把全部线束的导线从盘上再读一遍，
/// 打字时每敲一个字都读一遍，几百毫秒起步。一次给全、前端 `contains`，
/// 现在的数据量（几条线束）不到一秒就建完。真到上万根线再改成后端分页。
pub fn index(project: &str) -> CmdResult<IndexDocRow> {
    let (all, mut problems) = load_all(project);
    let mut doc = harness::build_index(&all, &harness::load_devices(project.trim()));
    // 读不出来的线束排在最前面：索引少一条，反查就会「明明有却搜不到」
    problems.extend(doc.problems);
    doc.problems = problems;
    Ok(IndexDocRow::of(&doc))
}

// ───────────────────────────── 变更影响（删之前看引用） ─────────────────────────────

/// 删之前：谁在用着它。
///
/// `kind` 是 `connector` / `device` / `harness` / `part`（接插件库条目）。接插件和线束
/// 必须带 `harness_id`：接插件 id 只在一束里唯一，不带线束到底查哪一条得靠猜。
///
/// **只查询、不拦截**：删不删由人定，这一层只把「删了会怎样」说清。
pub fn impact(project: &str, kind: &str, id: &str, harness_id: &str) -> CmdResult<ImpactDocRow> {
    impact_with_library(project, kind, id, harness_id, &ConnectorLibrary::empty())
}

/// 带接插件库快照的变更影响：`part` 除了直接引用的护套，还会把 BOM 推导用到的
/// 端子 / 防水栓 / 盲堵一起列出来（否则删配件时界面会说「没有影响」）。
pub fn impact_with_library(
    project: &str,
    kind: &str,
    id: &str,
    harness_id: &str,
    library: &ConnectorLibrary,
) -> CmdResult<ImpactDocRow> {
    let (all, _) = load_all(project);
    let book = harness::MateCatalog::of(&all);
    let id = id.trim();

    let impact = match kind.trim() {
        "connector" | "harness" => {
            let item = all
                .iter()
                .find(|item| item.id == harness_id.trim())
                .ok_or_else(|| bad(format!("读不到线束 {harness_id}")))?;
            if kind.trim() == "harness" {
                harness::harness_impact(item, &book)
            } else {
                harness::connector_impact(item, &book, id)
            }
        }
        "device" => {
            let device = harness::load_devices(project.trim())
                .into_iter()
                .find(|item| item.id == id)
                .ok_or_else(|| bad(format!("没有器件 {id}")))?;
            let wires = harness::load_logical_wires(project.trim());
            let power = harness::load_power(project.trim());
            harness::device_impact_full(
                &book,
                &device,
                &wires,
                &power.fuses,
                &power.boxes,
            )
        }
        "part" => harness::part_impact_full(&all, library, id),
        other => return Err(bad(format!("不认识的影响类型「{other}」"))),
    };

    Ok(ImpactDocRow::of(&impact))
}

#[tauri::command]
pub fn harness_catalog(project: String) -> CmdResult<Vec<MateRow>> {
    catalog(&project)
}

#[tauri::command]
pub fn harness_connections(
    _state: State<'_, AppState>,
    project: String,
    harness_id: String,
) -> CmdResult<ConnectionsDoc> {
    connections(&project, &harness_id)
}

#[tauri::command]
pub fn harness_trace(
    project: String,
    harness_id: String,
    connector: String,
    pin: String,
) -> CmdResult<TraceDoc> {
    trace(&project, &harness_id, &connector, &pin)
}

#[tauri::command]
pub fn harness_index(project: String) -> CmdResult<IndexDocRow> {
    index(&project)
}

#[tauri::command]
pub fn harness_impact(
    state: State<'_, AppState>,
    project: String,
    kind: String,
    id: String,
    harness_id: String,
) -> CmdResult<ImpactDocRow> {
    let library = state.connector_library();
    impact_with_library(&project, &kind, &id, &harness_id, &library)
}

// ───────────────────────────── 编号规则预览 ─────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NumberingHarnessRow {
    pub harness_id: String,
    pub harness_code: String,
    pub harness_name: String,
    pub connector_count: usize,
    pub next_connector_code: String,
    pub wire_count: usize,
    pub next_wire_no: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NumberingDeviceRow {
    pub kind: String,
    pub prefix: String,
    pub existing_count: usize,
    pub next_tag: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NumberingPreviewRow {
    pub harnesses: Vec<NumberingHarnessRow>,
    pub devices: Vec<NumberingDeviceRow>,
    pub notes: Vec<String>,
}

/// 只读预览当前项目的「下一号」：接插件编号、线号、器件位号。
///
/// 规则全在 core 里算（`connector_code` / `wire_no` / `next_device_tag`），
/// 这里只汇总数据，保证预览和真正新建时发出来的号一致。
pub fn numbering_preview(project: &str) -> CmdResult<NumberingPreviewRow> {
    let (all, mut notes) = load_all(project);
    let mut doc = NumberingPreviewRow::default();
    for harness in &all {
        let tables = harness.load_tables();
        let code = if harness.code.trim().is_empty() {
            harness.id.clone()
        } else {
            harness.code.clone()
        };
        doc.harnesses.push(NumberingHarnessRow {
            harness_id: harness.id.clone(),
            harness_code: code.clone(),
            harness_name: if harness.name.trim().is_empty() {
                code
            } else {
                harness.name.clone()
            },
            connector_count: harness.connectors.len(),
            next_connector_code: harness::connector_code(&harness.code, &harness.connectors),
            wire_count: tables.wires.len(),
            next_wire_no: harness::wire_no(&tables.wires),
        });
    }
    let devices = harness::load_devices(project.trim());
    let tags: Vec<&str> = devices.iter().map(|item| item.tag.as_str()).collect();
    for kind in [
        "source", "fuse", "fuseBox", "ground", "relay", "switch", "motor", "lamp", "horn",
        "heater", "valve", "sensor", "module", "diode", "load",
    ] {
        let prefix = harness::device_tag_prefix(kind);
        let existing_count = tags
            .iter()
            .filter(|tag| {
                let raw = tag.trim();
                raw.strip_prefix(prefix)
                    .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
            })
            .count();
        doc.devices.push(NumberingDeviceRow {
            kind: kind.to_string(),
            prefix: prefix.to_string(),
            existing_count,
            next_tag: harness::next_device_tag(tags.iter().copied(), kind),
        });
    }
    doc.notes.append(&mut notes);
    if doc.harnesses.is_empty() {
        doc.notes.push("当前项目还没有线束".into());
    }
    Ok(doc)
}

#[tauri::command]
pub fn harness_numbering_preview(project: String) -> CmdResult<NumberingPreviewRow> {
    numbering_preview(&project)
}

#[cfg(test)]
#[path = "harness_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "harness/history_tests.rs"]
mod history_tests;
