//! 线束：清单 / 内容 / 接插件 / 孔位 / 器件。
//!
//! 每个 `#[tauri::command]` 都是「取 State → 调同名内部函数」的两行壳，内部函数
//! 吃 `&AppState`，单测不用构造 Tauri 的 `State`（与 `commands/electric.rs` 一致）。
//!
//! **业务规则一条都不在这里**：孔号生成、id 分配、编号格式、三态语义、成环校验
//! 全在 `carre_core::harness` 里。这一层只翻译参数、把结果序列化。
//!
//! 线束**不进 AppState 快照**：它按需从磁盘读（一束一目录、孔位分片），
//! 不像电器库那样「边打字边查」。列表页读 `index.json`，打开详情才读 meta。

mod harness_group_rows;
mod harness_power_rows;
mod harness_rows;
mod harness_schematic_rows;
mod power;
mod schematic;
pub use harness_group_rows::*;
pub use harness_power_rows::*;
pub use harness_rows::*;
pub use harness_schematic_rows::*;
pub use power::*;
pub use schematic::*;

use tauri::State;

use carre_core::electric::Electric;
use carre_core::harness::{self, Harness, Node, PinSet, Segment, Wire};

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
    let mut message = problems.iter().take(6).cloned().collect::<Vec<_>>().join("\n");
    if problems.len() > 6 {
        message.push_str(&format!("\n…还有 {} 条", problems.len() - 6));
    }
    message
}

// ───────────────────────────── 内部实现 ─────────────────────────────

/// 清单（读 `index.json`，不碰 meta）。
pub fn list() -> Vec<HarnessRow> {
    harness::load_index().iter().map(HarnessRow::of).collect()
}

/// 打开一条线束：meta + 每个接插件的孔位表 + 完成度。
pub fn load(id: &str) -> CmdResult<HarnessDoc> {
    let harness = harness::Harness::load(id.trim()).map_err(invalid_owned)?;
    let sets: Vec<PinSet> = harness
        .connectors
        .iter()
        .map(|connector| harness.load_pins(&connector.id))
        .collect();
    let progress = harness::progress_of(&harness.connectors, &sets);
    Ok(HarnessDoc {
        id: harness.id.clone(),
        code: harness.code.clone(),
        name: harness.name.clone(),
        remark: harness.remark.clone(),
        drawings: harness.drawings.clone(),
        connectors: harness.connectors.iter().map(ConnectorRow::of).collect(),
        pins: sets.iter().map(PinSetRow::of).collect(),
        progress: ProgressRow::of(&progress),
    })
}

/// 新建一条线束。
pub fn create(code: &str, name: &str) -> CmdResult<HarnessRow> {
    let harness = harness::create(code, name).map_err(invalid_owned)?;
    Ok(HarnessRow::of(&harness.head()))
}

/// 存一条线束的头 + 接插件（孔位表走 `save_pins`，不在这里）。
pub fn save(row: HarnessDoc) -> CmdResult<HarnessRow> {
    if row.code.trim().is_empty() {
        return Err(invalid("线束号不能空"));
    }
    let mut harness = Harness::load(row.id.trim()).map_err(invalid_owned)?;
    harness.code = row.code.trim().to_string();
    harness.name = row.name;
    harness.remark = row.remark;
    harness.drawings = row.drawings;

    // 界面传回来的是「这一条线束现在有哪些接插件」。整份换掉，但**新行（id 空）
    // 要边走边分配**：先 clear 再逐条 add，后面那条才能看到前面刚分配的 id 与编号。
    harness.connectors.clear();
    for item in row.connectors {
        let connector = item.into_connector();
        if connector.model.is_empty() {
            return Err(bad(format!(
                "{} 没有型号：接插件必须指向电器库里的一个件号",
                if connector.code.is_empty() {
                    "某个接插件"
                } else {
                    &connector.code
                }
            )));
        }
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

    // 成环校验：树必须无环（布局算法遇到环会直接崩）
    if harness::has_cycle(&harness.segments) {
        return Err(invalid("分支段里有环：走向必须是一棵树，先去掉回边"));
    }

    let head = harness::save(&harness).map_err(invalid_owned)?;
    Ok(HarnessRow::of(&head))
}

/// 删一条线束（目录进回收站，不真删）。
pub fn delete(id: &str) -> CmdResult<bool> {
    harness::delete(id.trim()).map_err(invalid_owned)?;
    Ok(true)
}

/// 读一个接插件的孔位表；文件不存在就给一张按孔数铺好的空表。
///
/// 「按孔数铺好」很重要：界面打开就是「孔号已经在那儿、状态全是空置」，
/// 人只需要填功能 —— 孔号不许手打，这是消掉「孔号写错」的唯一办法。
pub fn pins(harness_id: &str, connector_id: &str) -> CmdResult<PinSetRow> {
    let harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
    let connector = harness
        .connector(connector_id.trim())
        .ok_or_else(|| bad(format!("线束里没有接插件 {connector_id}")))?;
    let mut set = harness.load_pins(&connector.id);
    let config = set.active_config();
    if set.pins(&config).is_empty() {
        set.ensure_pins(&config, connector.cavities);
    }
    Ok(PinSetRow::of(&set))
}

/// 存一个接插件的孔位表。孔号以「接插件孔数」为准，多出来的裁掉。
pub fn save_pins(harness_id: &str, mut set: PinSetRow) -> CmdResult<PinSetRow> {
    let harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
    let connector = harness
        .connector(set.connector.trim())
        .ok_or_else(|| bad(format!("线束里没有接插件 {}", set.connector)))?;
    let inner = set.configs.remove(harness::PinSet::DEFAULT_CONFIG).unwrap_or_default();
    if inner.is_empty() {
        return Err(invalid("孔位表是空的：先按孔数铺行，再填功能"));
    }
    for pin in &inner {
        if pin.no.trim().is_empty() {
            return Err(invalid("有孔位没填孔号"));
        }
        if pin.state.trim().is_empty() {
            return Err(bad(format!("{} 号孔没有状态：已用 / 空置 / 预留 三选一", pin.no)));
        }
    }
    // 保险丝 / 接地点的引用当场校验：悬空引用看着像填好了（图上画着 F07，盒子里
    // 却没有这条），没填的一眼看得出来，悬空的要装车才发现（§21）。
    let pins: Vec<harness::Pin> = inner.into_iter().map(PinRow::into_pin).collect();
    let power = harness::load_power();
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
    saved.configs.insert(
        harness::PinSet::DEFAULT_CONFIG.to_string(),
        pins,
    );
    // 孔数变了就按新孔数重铺（保留同号孔上填过的东西）
    saved.ensure_pins(harness::PinSet::DEFAULT_CONFIG, connector.cavities);
    harness.save_pins(&saved).map_err(invalid_owned)?;
    Ok(PinSetRow::of(&saved))
}

/// 打开导线页：全表 + 统计 + 历史清单。
pub fn wire_doc(harness_id: &str) -> CmdResult<WireDoc> {
    let harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
    Ok(collect_wire_doc(&harness))
}

/// 组装导线页：表从分片读，统计与历史都是现算的（**不落盘**）。
fn collect_wire_doc(harness: &Harness) -> WireDoc {
    let wires = harness.load_wires();
    let sets: Vec<PinSet> = harness
        .connectors
        .iter()
        .map(|connector| harness.load_pins(&connector.id))
        .collect();
    let stats = harness::wire_stats(&wires, &harness.connectors, &sets);
    WireDoc {
        wires: wires.iter().map(WireRow::of).collect(),
        stats: WireStatsRow::of(&stats),
        history: harness
            .wire_history()
            .iter()
            .map(|item| WireHistoryRow {
                stamp: item.stamp.clone(),
                at: item.at.clone(),
                rows: item.wires.len(),
            })
            .collect(),
    }
}

/// 存导线表。
///
/// 顺序很重要：**先补 id 与线号，再校验**。反过来的话「新加的那根没线号」
/// 会被当成错误报出来，人看到的是「你自己没填」——其实是后端还没分配。
pub fn save_wires(harness_id: &str, rows: Vec<WireRow>) -> CmdResult<WireDoc> {
    let harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
    let mut wires: Vec<Wire> = rows.into_iter().map(WireRow::into_wire).collect();

    // 边走边分配：后面那根要能看到前面刚占用的号，否则一次加十根会全是 W0001
    let mut taken: Vec<Wire> = wires
        .iter()
        .filter(|wire| !wire.no.trim().is_empty())
        .cloned()
        .collect();
    let mut ids: Vec<String> = wires
        .iter()
        .map(|wire| wire.id.clone())
        .filter(|id| !id.trim().is_empty())
        .collect();
    for wire in wires.iter_mut() {
        if wire.no.trim().is_empty() {
            wire.no = harness::wire_no(&taken);
            taken.push(wire.clone());
        }
        if wire.id.trim().is_empty() {
            wire.id = harness::next_id(ids.iter().map(String::as_str), "w-");
            ids.push(wire.id.clone());
        }
    }

    let sets: Vec<PinSet> = harness
        .connectors
        .iter()
        .map(|connector| harness.load_pins(&connector.id))
        .collect();
    let problems = harness::wire_problems(&wires, &harness.connectors, &sets);
    if !problems.is_empty() {
        return Err(invalid(&problems_message(&problems)));
    }

    harness.save_wires(&wires).map_err(invalid_owned)?;
    Ok(collect_wire_doc(&harness))
}

/// 恢复到某份历史快照。
///
/// 恢复**本身也是一次保存**：当前内容会先被存成一份新快照，所以「恢复错了」
/// 还能再恢复回来。
pub fn restore_wires(harness_id: &str, stamp: &str) -> CmdResult<WireDoc> {
    let harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
    let wires = harness.snapshot(stamp.trim()).map_err(invalid_owned)?;
    harness.save_wires(&wires).map_err(invalid_owned)?;
    Ok(collect_wire_doc(&harness))
}

/// 物料清单（从孔位表 + 导线 + 电器库现算）。
pub fn bom(harness_id: &str, electric: &Electric) -> CmdResult<BomRow> {
    let harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
    Ok(collect_bom(&harness, electric))
}

/// 物料清单导出成 CSV 文本（前端拿「另存为」的路径写盘）。
///
/// 不在后端写文件：写哪个目录、叫什么名是用户的决定，界面已经有现成的对话框。
pub fn bom_csv(harness_id: &str, electric: &Electric) -> CmdResult<String> {
    let harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
    let output = harness::bom_of(
        &harness.connectors,
        &load_sets(&harness),
        &harness.load_wires(),
        electric,
    );
    Ok(harness::to_csv(&output))
}

fn collect_bom(harness: &Harness, electric: &Electric) -> BomRow {
    let output = harness::bom_of(
        &harness.connectors,
        &load_sets(harness),
        &harness.load_wires(),
        electric,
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
    harness
        .connectors
        .iter()
        .map(|connector| harness.load_pins(&connector.id))
        .collect()
}

/// 走向树（节点 + 分支段 + 能不能画）。布局不在这里算。
pub fn tree(harness_id: &str) -> CmdResult<TreeDoc> {
    let harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
    Ok(TreeDoc::of(&harness))
}

/// 「按接插件铺一版」走向：只在还没有走向时允许，**绝不覆盖人改过的那棵**。
pub fn seed_tree(harness_id: &str) -> CmdResult<TreeDoc> {
    let mut harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
    if !harness.nodes.is_empty() {
        return Err(invalid("这条线束已经有走向了：直接改那棵，不要重铺"));
    }
    if harness.connectors.is_empty() {
        return Err(invalid("还没有接插件：先加接插件，走向才有东西可连"));
    }
    let (nodes, segments) = harness::seed_chain(&harness.connectors);
    harness.nodes = nodes;
    harness.segments = segments;
    harness::save(&harness).map_err(invalid_owned)?;
    Ok(TreeDoc::of(&harness))
}

/// 存走向树。///
/// 顺序和导线一样：**先补 id，再校验**。反过来的话「新加的节点还没 id」会被当成
/// 错误报出来，人看到的是「你自己没填」—— 其实是后端还没分配。
///
/// 校验是硬门：环、两个上级、悬空的边、孤立节点、有长度没来源，全都拒。
/// 这些不是风格问题 —— 布局算法遇到任何一个都会画出一团，或者直接递归到崩。
pub fn save_tree(
    harness_id: &str,
    nodes: Vec<NodeRow>,
    segments: Vec<SegmentRow>,
) -> CmdResult<TreeDoc> {
    let mut harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
    let mut nodes: Vec<Node> = nodes.into_iter().map(NodeRow::into_node).collect();
    let mut segments: Vec<Segment> = segments.into_iter().map(SegmentRow::into_segment).collect();

    // 新节点 / 新边带的是占位 id（`new-1`）：正式 id 在这里分配，边两端一起改过来
    // （否则新节点一存就成孤儿 —— 前端不可能知道 `n-0007` 是不是已经用掉了）
    harness::assign_ids(&mut nodes, &mut segments);

    let problems = harness::tree_problems(&nodes, &segments, &harness.connectors);
    if !problems.is_empty() {
        return Err(invalid(&problems_message(&problems)));
    }

    harness.nodes = nodes;
    harness.segments = segments;
    harness::save(&harness).map_err(invalid_owned)?;
    Ok(TreeDoc::of(&harness))
}

/// 器件清单（全局，跨线束）。
pub fn devices() -> Vec<DeviceRow> {
    harness::load_devices().iter().map(DeviceRow::of).collect()
}

/// 新增 / 覆写一个器件（按 id）。
pub fn save_device(row: DeviceRow) -> CmdResult<DeviceRow> {
    let mut device = row.into_device();
    if device.tag.is_empty() {
        return Err(invalid("器件位号不能空（A1 / K3 / M12）"));
    }
    let mut all = harness::load_devices();
    if device.id.is_empty() {
        device.id = harness::next_id(all.iter().map(|item| item.id.as_str()), "d-");
    }
    match all.iter_mut().find(|item| item.id == device.id) {
        Some(slot) => *slot = device.clone(),
        None => all.push(device.clone()),
    }
    harness::save_devices(&mut all).map_err(invalid_owned)?;
    Ok(DeviceRow::of(&device))
}

/// 删一个器件。已经指向它的接插件**不会**被跟着改（引用留下，界面上标出来）。
pub fn remove_device(id: &str) -> CmdResult<bool> {
    let mut all = harness::load_devices();
    let before = all.len();
    all.retain(|item| item.id != id.trim());
    harness::save_devices(&mut all).map_err(invalid_owned)?;
    Ok(all.len() != before)
}

// ─────────────────────── 线组（双绞 / 屏蔽） ───────────────────────

/// 线组 + 从导线反查出来的成员 + 结构问题。
pub fn groups(harness_id: &str) -> CmdResult<GroupDoc> {
    let harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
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
pub fn save_groups(harness_id: &str, rows: Vec<GroupRow>) -> CmdResult<GroupDoc> {
    let mut harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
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

    let problems = harness::group_problems(
        &groups,
        &wires,
        &harness.connectors,
        &load_sets(&harness),
    );
    if !problems.is_empty() {
        return Err(invalid(&problems_message(&problems)));
    }

    harness.groups = groups;
    harness::save(&harness).map_err(invalid_owned)?;
    if cleared > 0 {
        harness.save_wires(&wires).map_err(invalid_owned)?;
    }
    Ok(collect_group_doc(&harness, cleared))
}

// ───────────────────────────── Tauri 壳 ─────────────────────────────

#[tauri::command]
pub fn harness_list(_state: State<'_, AppState>) -> CmdResult<Vec<HarnessRow>> {
    Ok(list())
}

#[tauri::command]
pub fn harness_load(_state: State<'_, AppState>, id: String) -> CmdResult<HarnessDoc> {
    load(&id)
}

#[tauri::command]
pub fn harness_create(
    _state: State<'_, AppState>,
    code: String,
    name: String,
) -> CmdResult<HarnessRow> {
    create(&code, &name)
}

#[tauri::command]
pub fn harness_save(_state: State<'_, AppState>, harness: HarnessDoc) -> CmdResult<HarnessRow> {
    save(harness)
}

#[tauri::command]
pub fn harness_delete(_state: State<'_, AppState>, id: String) -> CmdResult<bool> {
    delete(&id)
}

#[tauri::command]
pub fn harness_pins(
    _state: State<'_, AppState>,
    harness_id: String,
    connector_id: String,
) -> CmdResult<PinSetRow> {
    pins(&harness_id, &connector_id)
}

#[tauri::command]
pub fn harness_save_pins(
    _state: State<'_, AppState>,
    harness_id: String,
    pins: PinSetRow,
) -> CmdResult<PinSetRow> {
    save_pins(&harness_id, pins)
}

#[tauri::command]
pub fn harness_wires(_state: State<'_, AppState>, harness_id: String) -> CmdResult<WireDoc> {
    wire_doc(&harness_id)
}

#[tauri::command]
pub fn harness_save_wires(
    _state: State<'_, AppState>,
    harness_id: String,
    wires: Vec<WireRow>,
) -> CmdResult<WireDoc> {
    save_wires(&harness_id, wires)
}

#[tauri::command]
pub fn harness_restore_wires(
    _state: State<'_, AppState>,
    harness_id: String,
    stamp: String,
) -> CmdResult<WireDoc> {
    restore_wires(&harness_id, &stamp)
}

#[tauri::command]
pub fn harness_bom(state: State<'_, AppState>, harness_id: String) -> CmdResult<BomRow> {
    bom(&harness_id, &state.electric())
}

#[tauri::command]
pub fn harness_bom_csv(state: State<'_, AppState>, harness_id: String) -> CmdResult<String> {
    bom_csv(&harness_id, &state.electric())
}

#[tauri::command]
pub fn harness_tree(_state: State<'_, AppState>, harness_id: String) -> CmdResult<TreeDoc> {
    tree(&harness_id)
}

#[tauri::command]
pub fn harness_save_tree(
    _state: State<'_, AppState>,
    harness_id: String,
    nodes: Vec<NodeRow>,
    segments: Vec<SegmentRow>,
) -> CmdResult<TreeDoc> {
    save_tree(&harness_id, nodes, segments)
}

#[tauri::command]
pub fn harness_seed_tree(_state: State<'_, AppState>, harness_id: String) -> CmdResult<TreeDoc> {
    seed_tree(&harness_id)
}

#[tauri::command]
pub fn harness_devices(_state: State<'_, AppState>) -> CmdResult<Vec<DeviceRow>> {
    Ok(devices())
}

#[tauri::command]
pub fn harness_save_device(_state: State<'_, AppState>, device: DeviceRow) -> CmdResult<DeviceRow> {
    save_device(device)
}

#[tauri::command]
pub fn harness_remove_device(_state: State<'_, AppState>, id: String) -> CmdResult<bool> {
    remove_device(&id)
}

#[tauri::command]
pub fn harness_groups(_state: State<'_, AppState>, harness_id: String) -> CmdResult<GroupDoc> {
    groups(&harness_id)
}

#[tauri::command]
pub fn harness_save_groups(
    _state: State<'_, AppState>,
    harness_id: String,
    groups: Vec<GroupRow>,
) -> CmdResult<GroupDoc> {
    save_groups(&harness_id, groups)
}

// ─────────────────────── 配对 / 全路径（跨线束） ───────────────────────

/// 读全部线束，用来建跨线束索引。
///
/// 读坏的那条**跳过并记下来**：一条数据坏了不该让整个配对页白屏，但也不能当没
/// 发生 —— 少一条线束，配对就会显示成「悬空」，人会去改本该正确的数据。
fn load_all() -> (Vec<Harness>, Vec<String>) {
    let mut list = Vec::new();
    let mut notes = Vec::new();
    for head in harness::load_index() {
        match Harness::load(&head.id) {
            Ok(item) => list.push(item),
            Err(err) => notes.push(format!("线束 {} 读不出来：{err}", head.code)),
        }
    }
    (list, notes)
}

/// 全部线束的接插件（配对下拉要跨线束选）。
pub fn catalog() -> CmdResult<Vec<MateRow>> {
    let (all, _) = load_all();
    let book = harness::MateCatalog::of(&all);
    Ok(book.all().into_iter().map(|item| MateRow::of(item, &book)).collect())
}

/// 连接页：配对表 + 配对问题 + 器件视角。
pub fn connections(harness_id: &str) -> CmdResult<ConnectionsDoc> {
    let harness = Harness::load(harness_id.trim()).map_err(invalid_owned)?;
    let (all, mut problems) = load_all();
    let book = harness::MateCatalog::of(&all);

    problems.extend(harness::mate_problems(&harness, &book));
    let (groups, orphans) = harness::device_groups(&book, &harness::load_devices());

    Ok(ConnectionsDoc {
        mates: harness
            .connectors
            .iter()
            .filter_map(|connector| book.get(&harness.id, &connector.id))
            .map(|entry| MateRow::of(entry, &book))
            .collect(),
        problems,
        devices: groups
            .into_iter()
            .map(|group| DeviceConnRow {
                id: group.device.id,
                tag: group.device.tag,
                name: group.device.name,
                category: group.device.category,
                connectors: group
                    .connectors
                    .iter()
                    .map(|entry| MateRow::of(entry, &book))
                    .collect(),
            })
            .collect(),
        orphans: orphans.iter().map(|entry| MateRow::of(entry, &book)).collect(),
    })
}

/// 从一个端子往后追全路径（穿导线、穿配对件）。
pub fn trace(harness_id: &str, connector: &str, pin: &str) -> CmdResult<TraceDoc> {
    let (all, _) = load_all();
    let book = harness::MateCatalog::of(&all);
    Ok(TraceDoc::of(&harness::trace_terminal(
        &book,
        harness_id,
        connector,
        pin,
    )))
}

// ─────────────────────── 反向索引（图纸 / 接插件 / 导线 / 器件） ───────────────────────

/// 全库反查索引。**一次给全量**，界面自己过滤。
///
/// 为什么不接一个 `query` 参数在后端筛：筛一次就要把全部线束的导线从盘上再读一遍，
/// 打字时每敲一个字都读一遍，几百毫秒起步。一次给全、前端 `contains`，
/// 现在的数据量（几条线束）不到一秒就建完。真到上万根线再改成后端分页。
pub fn index() -> CmdResult<IndexDocRow> {
    let (all, mut problems) = load_all();
    let mut doc = harness::build_index(&all, &harness::load_devices());
    // 读不出来的线束排在最前面：索引少一条，反查就会「明明有却搜不到」
    problems.extend(doc.problems);
    doc.problems = problems;
    Ok(IndexDocRow::of(&doc))
}

// ───────────────────────────── 变更影响（删之前看引用） ─────────────────────────────

/// 删之前：谁在用着它。
///
/// `kind` 是 `connector` / `device` / `harness` / `part`（电器库件）。接插件和线束
/// 必须带 `harness_id`：接插件 id 只在一束里唯一，不带线束到底查哪一条得靠猜。
///
/// **只查询、不拦截**：删不删由人定，这一层只把「删了会怎样」说清。
pub fn impact(kind: &str, id: &str, harness_id: &str) -> CmdResult<ImpactDocRow> {
    let (all, _) = load_all();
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
            let device = harness::load_devices()
                .into_iter()
                .find(|item| item.id == id)
                .ok_or_else(|| bad(format!("没有器件 {id}")))?;
            harness::device_impact(&book, &device)
        }
        "part" => harness::part_impact(id, &book),
        other => return Err(bad(format!("不认识的影响类型「{other}」"))),
    };

    Ok(ImpactDocRow::of(&impact))
}

#[tauri::command]
pub fn harness_catalog() -> CmdResult<Vec<MateRow>> {
    catalog()
}

#[tauri::command]
pub fn harness_connections(
    _state: State<'_, AppState>,
    harness_id: String,
) -> CmdResult<ConnectionsDoc> {
    connections(&harness_id)
}

#[tauri::command]
pub fn harness_trace(harness_id: String, connector: String, pin: String) -> CmdResult<TraceDoc> {
    trace(&harness_id, &connector, &pin)
}

#[tauri::command]
pub fn harness_index() -> CmdResult<IndexDocRow> {
    index()
}

#[tauri::command]
pub fn harness_impact(kind: String, id: String, harness_id: String) -> CmdResult<ImpactDocRow> {
    impact(&kind, &id, &harness_id)
}

#[cfg(test)]
#[path = "harness_tests.rs"]
mod tests;
