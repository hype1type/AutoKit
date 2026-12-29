//! 配对件与全路径：图纸要回答的「谁和谁连」（`docs/harness-model.md` §2.4、§16）。
//!
//! 一条导线不跨线束。跨线束时它在对接处断开：`A 插头 ──配对── B 插座`，两边各自
//! 一根导线、同一个信号名。所以「从这根线能到哪儿」这件事，**存储里没有答案**，
//! 得靠配对件和信号名一条条追出来（§2.4 最后一条）。
//!
//! 这里只做三件纯事：
//!
//! 1. `mate_problems`：配对关系填得对不对（悬空 / 自指 / 只配了一头 / 两头配的人不一样）。
//! 2. `trace_terminal`：从一个端子往后追，穿导线、穿配对件，一直追到断头为止。
//! 3. `device_problems`：接插件挂的器件还在不在器件表里（删器件时故意不清引用，
//!    所以这条必须有人说出来，否则它和「没挂器件」长得一模一样）。
//!
//! 为什么要有 `MateCatalog`：配对是**跨线束**的，只看一份 `meta.json` 连对方在不在
//! 都不知道。所以先把全部线束的接插件 + 孔位 + 导线摊成一张索引，查询只看这张索引
//! （一个树结构里的指针互指，是查不出来的）。

use std::collections::{BTreeMap, BTreeSet};

use super::*;

/// 配对件的引用：`<线束 id>/<接插件 id>`，例如 `h-0002/c-0001`。
///
/// 为什么不是一个接插件 id：**接插件 id 只在一条线束里唯一** —— 每条线束的接插件都
/// 从 `c-0001` 开始（`next_id` 只看本束）。配对是跨线束的，只写 `c-0001` 到底指谁，
/// 得靠猜。所以引用必须带线束，和 `meta.json` 里的 `id` 一样**用内部 id 不用编号**
/// （编号会改，§5.1）。
pub fn mate_ref(harness_id: &str, connector: &str) -> String {
    format!("{}/{}", harness_id.trim(), connector.trim())
}

/// 拆 `h-0002/c-0001`。格式不对返回 `None` —— 调用方要把它报成问题，不能当没填。
pub fn parse_mate(raw: &str) -> Option<(String, String)> {
    let (harness, connector) = raw.trim().split_once('/')?;
    let (harness, connector) = (harness.trim(), connector.trim());
    if harness.is_empty() || connector.is_empty() {
        return None;
    }
    Some((harness.to_string(), connector.to_string()))
}

/// 索引里的一条：接插件 + 它在哪条线束（跨线束显示要这个）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MateEntry {
    pub id: String,
    pub harness_id: String,
    pub harness_code: String,
    pub code: String,
    /// 接插件名称（给人看的，图纸上写在编号下面）。
    pub name: String,
    pub device_id: String,
    pub role: String,
    pub model: String,
    pub cavities: u32,
    pub mate: String,
    /// 孔号映射 `1-2,2-1`：非 1-1 才填。追踪时先用它，没写才按信号名找。
    pub pin_map: String,
}

impl MateEntry {
    /// 自己的引用（`h-0002/c-0001`）：配对下拉的取值、配对件的比较都用它。
    pub fn key(&self) -> String {
        mate_ref(&self.harness_id, &self.id)
    }

    /// 界面上认的是编号；编号还没分配（新加的）就退回 id。
    pub fn label(&self) -> String {
        if self.code.trim().is_empty() {
            self.id.clone()
        } else {
            self.code.clone()
        }
    }

    /// 接插件的用途分类（只读派生，不新增落盘字段）：
    /// 挂了器件 = 器件端；没挂器件但填了配对件 = 线束对线束的中间对接；
    /// 两样都空 = 悬空端 / 未挂器件。
    pub fn purpose(&self) -> ConnectorPurpose {
        if !self.device_id.trim().is_empty() {
            ConnectorPurpose::Device
        } else if !self.mate.trim().is_empty() {
            ConnectorPurpose::Inline
        } else {
            ConnectorPurpose::Open
        }
    }
}

/// 接插件用途：把原来隐含在「器件为空 / 有没有配对件」里的语义说出来。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorPurpose {
    /// 挂在器件上的终端接插件。
    Device,
    /// 不挂器件、靠配对件把两条线束（或同一线束两段）对接起来的中间接插件。
    Inline,
    /// 既没挂器件也没配对件：暂未归属的悬空端。
    Open,
}

impl ConnectorPurpose {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Device => "器件端",
            Self::Inline => "中间对接",
            Self::Open => "未挂器件",
        }
    }
}

/// 配对的状态。**「没填」和「对方没填」必须分开**：前者是没录，后者是录了一半。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MateState {
    /// 没填配对件。
    None,
    /// 两头互指，没问题。
    Ok,
    /// 自己填了，对方没填（现实里常见：只有一头有数据）。
    OneWay,
    /// 指向的接插件不存在（那条线束可能被删了）。
    Missing,
}

impl MateState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "未配对",
            Self::Ok => "已配对",
            Self::OneWay => "单向",
            Self::Missing => "悬空",
        }
    }
}

/// 全部线束的接插件索引：配对校验与全路径追踪都要跨线束看。
#[derive(Debug, Clone, Default)]
pub struct MateCatalog {
    entries: BTreeMap<String, MateEntry>,
    /// 接插件 id → 孔位（当前配置）。
    pins: BTreeMap<String, Vec<Pin>>,
    /// 线束 id → 导线表。
    wires: BTreeMap<String, Vec<Wire>>,
}

impl MateCatalog {
    /// 从**已加载**的线束建索引。孔位与导线要读存储，所以这一步会访问磁盘 ——
    /// 命令层统一在建目录时读一次，别在循环里一条条读。每条线束的孔位 / 导线
    /// 走 `load_tables()` 一次读完，数据库模式下只开一次连接。
    pub fn of(harnesses: &[Harness]) -> Self {
        let mut entries = BTreeMap::new();
        let mut pins = BTreeMap::new();
        let mut wires = BTreeMap::new();

        for harness in harnesses {
            let tables = harness.load_tables();
            for connector in &harness.connectors {
                let key = mate_ref(&harness.id, &connector.id);
                let connector_pins = tables
                    .pins
                    .get(&connector.id)
                    .map(|set| set.pins(PinSet::DEFAULT_CONFIG).to_vec())
                    .unwrap_or_default();
                pins.insert(key.clone(), connector_pins);
                entries.insert(
                    key,
                    MateEntry {
                        id: connector.id.clone(),
                        harness_id: harness.id.clone(),
                        harness_code: harness.code.clone(),
                        code: connector.code.clone(),
                        name: connector.name.clone(),
                        device_id: connector.device_id.clone(),
                        role: connector.role.clone(),
                        model: connector.model.clone(),
                        cavities: connector.cavities,
                        mate: connector.mate.clone(),
                        pin_map: connector.pin_map.clone(),
                    },
                );
            }
            wires.insert(harness.id.clone(), tables.wires);
        }

        Self {
            entries,
            pins,
            wires,
        }
    }

    /// 按「线束 + 接插件」取（id 只在一条线束里唯一，不能只按接插件取）。
    pub fn get(&self, harness_id: &str, connector: &str) -> Option<&MateEntry> {
        self.entries.get(&mate_ref(harness_id, connector))
    }

    /// 全部接插件按「线束号 + 编号」排好 —— 界面上的配对下拉直接拿这个顺序。
    pub fn all(&self) -> Vec<&MateEntry> {
        let mut list: Vec<&MateEntry> = self.entries.values().collect();
        list.sort_by(|a, b| {
            (a.harness_code.as_str(), a.code.as_str())
                .cmp(&(b.harness_code.as_str(), b.code.as_str()))
        });
        list
    }

    pub fn pins_of(&self, harness_id: &str, connector: &str) -> &[Pin] {
        self.pins
            .get(&mate_ref(harness_id, connector))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn wires_of(&self, harness_id: &str) -> &[Wire] {
        self.wires
            .get(harness_id.trim())
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn state(&self, entry: &MateEntry) -> MateState {
        let mate = entry.mate.trim();
        if mate.is_empty() {
            return MateState::None;
        }
        let Some((harness, connector)) = parse_mate(mate) else {
            return MateState::Missing;
        };
        let Some(other) = self.get(&harness, &connector) else {
            return MateState::Missing;
        };
        if other.mate.trim() == entry.key() {
            return MateState::Ok;
        }
        MateState::OneWay
    }
}

/// 一条显式对接关系：把配对表从「每个接插件各自填一个 mate 字段」收成一对一对。
///
/// 互指的一对只输出一次；单向也保留，`b` 是可选的对端；悬空 / 自指时 `b` 为空。
/// `inline = true` 只给「双方都没挂器件且互指」的中间接插件 —— 这样器件视角
/// 才能把「线束对线束的中间对接」和「暂时没挂器件的悬空端」分开显示。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatePair {
    pub a: MateEntry,
    pub b: Option<MateEntry>,
    pub state: MateState,
    pub inline: bool,
}

/// 把全部接插件按配对关系收成一对一对（稳定顺序：按配对两端的 key 排序）。
pub fn mate_pairs(catalog: &MateCatalog) -> Vec<MatePair> {
    let mut pairs = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    for entry in catalog.all() {
        let raw = entry.mate.trim();
        if raw.is_empty() {
            continue;
        }
        let key = entry.key();
        let Some((harness, connector)) = parse_mate(raw) else {
            pairs.push(MatePair {
                a: entry.clone(),
                b: None,
                state: MateState::Missing,
                inline: false,
            });
            continue;
        };
        if harness == entry.harness_id && connector == entry.id {
            pairs.push(MatePair {
                a: entry.clone(),
                b: None,
                state: MateState::Missing,
                inline: false,
            });
            continue;
        }
        let Some(other) = catalog.get(&harness, &connector) else {
            pairs.push(MatePair {
                a: entry.clone(),
                b: None,
                state: MateState::Missing,
                inline: false,
            });
            continue;
        };
        let other_key = other.key();
        let pair_key = if key <= other_key {
            format!("{key}|{other_key}")
        } else {
            format!("{other_key}|{key}")
        };
        if !seen.insert(pair_key) {
            continue;
        }
        let state = catalog.state(entry);
        let inline = state == MateState::Ok
            && entry.device_id.trim().is_empty()
            && other.device_id.trim().is_empty();
        pairs.push(MatePair {
            a: entry.clone(),
            b: Some(other.clone()),
            state,
            inline,
        });
    }

    pairs.sort_by(|left, right| {
        (left.a.harness_id.as_str(), left.a.code.as_str(), left.a.id.as_str()).cmp(&(
            right.a.harness_id.as_str(),
            right.a.code.as_str(),
            right.a.id.as_str(),
        ))
    });
    pairs
}

/// 配对关系填得对不对（空 = 没问题）。
///
/// 不报「没填配对件」：现实里一条线束的大半接插件是对接件或悬空端，全都报一遍
/// 只会让人把红字当背景。**填了才校验**（§9 里那条「先要求填了就要对」）。
pub fn mate_problems(harness: &Harness, catalog: &MateCatalog) -> Vec<String> {
    let mut problems = Vec::new();

    for connector in &harness.connectors {
        let Some(entry) = catalog.get(&harness.id, &connector.id) else {
            continue;
        };
        let raw = connector.mate.trim();
        if raw.is_empty() {
            continue;
        }
        let Some((mate_harness, mate_connector)) = parse_mate(raw) else {
            problems.push(format!(
                "{} 的配对件「{}」写得看不懂：要写成 线束id/接插件id（如 h-0002/c-0001）",
                entry.label(),
                raw
            ));
            continue;
        };
        if mate_harness == harness.id && mate_connector == connector.id {
            problems.push(format!("{} 的配对件写的是它自己", entry.label()));
            continue;
        }
        let Some(other) = catalog.get(&mate_harness, &mate_connector) else {
            problems.push(format!(
                "{} 的配对件 {raw} 不在任何线束里（那条线束或那个接插件可能被删了）",
                entry.label()
            ));
            continue;
        };
        if other.mate.trim() != entry.key() {
            let back = if other.mate.trim().is_empty() {
                "对方还没填".to_string()
            } else {
                format!("对方填的是 {}", other.mate.trim())
            };
            problems.push(format!(
                "{} 配 {}，但{back}：配对只填了一头，追溯会在这里断掉",
                entry.label(),
                other.label()
            ));
        }
        // 公配公、母配母：不是绝对错（板端座有同向对接），但值得人看一眼
        if !connector.role.trim().is_empty() && connector.role.trim() == other.role.trim() {
            problems.push(format!(
                "{} 和 {} 的角色都是「{}」：确认下是不是同向对接",
                entry.label(),
                other.label(),
                connector.role.trim()
            ));
        }
        let mate_cavities = if other.cavities > 0 {
            Some(other.cavities)
        } else {
            None
        };
        if let Some(issue) =
            pin_map_issue_with_mate(&connector.pin_map, connector.cavities, mate_cavities)
        {
            problems.push(format!(
                "{} 的孔号映射「{}」{}",
                entry.label(),
                connector.pin_map,
                issue
            ));
        }
        if let Some(issue) = pin_map_symmetry_issue(&connector.pin_map, &other.pin_map) {
            problems.push(format!(
                "{} 与 {} 的孔号映射对不上：{}",
                entry.label(),
                other.label(),
                issue
            ));
        }
    }

    problems
}

/// 孔号映射的格式校验：`1-2,2-1`，两端都是孔数范围内的数字。
///
/// `mate_cavities` 是对方接插件的孔数：有值时 `to` 按对方孔数校验；没有时（对方孔数
/// 没录 / 单测只给一端）退回按本端孔数兜底，保持老数据的兼容口径。
fn pin_map_issue_with_mate(
    pin_map: &str,
    cavities: u32,
    mate_cavities: Option<u32>,
) -> Option<String> {
    let raw = pin_map.trim();
    if raw.is_empty() {
        return None;
    }
    let mut seen_from: BTreeSet<&str> = BTreeSet::new();
    let mut seen_to: BTreeSet<&str> = BTreeSet::new();
    for pair in raw.split(',') {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        let Some((from, to)) = pair.split_once('-') else {
            return Some("看不懂：要写成 1-2,2-1".to_string());
        };
        let (from, to) = (from.trim(), to.trim());
        let (Ok(from_no), Ok(to_no)) = (from.parse::<u32>(), to.parse::<u32>()) else {
            return Some("里有不是数字的孔号".to_string());
        };
        if cavities > 0 && (from_no == 0 || from_no > cavities) {
            return Some(format!("里有超出孔数（{} 孔）的孔号", cavities));
        }
        let to_limit = mate_cavities.filter(|limit| *limit > 0).unwrap_or(cavities);
        if to_limit > 0 && (to_no == 0 || to_no > to_limit) {
            return Some(if mate_cavities.is_some() {
                format!("里映射到对方 {to_no} 号孔，但对方只有 {to_limit} 孔")
            } else {
                format!("里有超出孔数（{to_limit} 孔）的孔号")
            });
        }
        if !seen_from.insert(from) {
            return Some("里同一个孔写了两次".to_string());
        }
        if !seen_to.insert(to) {
            return Some(format!("里两个孔都映射到对方 {to} 号孔"));
        }
    }
    None
}

fn pin_map_issue(pin_map: &str, cavities: u32) -> Option<String> {
    pin_map_issue_with_mate(pin_map, cavities, None)
}

/// 两端都填了孔号映射时查反向是否一致：
/// A 写 `1-2`，反方向就必须是 `2-1`；两边都写 `1-2` 只会让追溯在两个方向得到不同结果。
fn pin_map_symmetry_issue(a_map: &str, b_map: &str) -> Option<String> {
    let a_raw = a_map.trim();
    let b_raw = b_map.trim();
    if a_raw.is_empty() || b_raw.is_empty() {
        return None;
    }
    let parse = |raw: &str| -> Vec<(String, String)> {
        raw.split(',')
            .filter_map(|pair| {
                let (from, to) = pair.trim().split_once('-')?;
                let (from, to) = (from.trim(), to.trim());
                if from.is_empty() || to.is_empty() {
                    None
                } else {
                    Some((from.to_string(), to.to_string()))
                }
            })
            .collect()
    };
    let b_pairs = parse(b_raw);
    for (from, to) in parse(a_raw) {
        if let Some((_, back)) = b_pairs.iter().find(|(left, _)| left == &to) {
            if back != &from {
                return Some(format!(
                    "本端 {from} 号接对方 {to} 号，对方 {to} 号却接本端 {back} 号"
                ));
            }
        }
    }
    None
}

/// 路径上的一站。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hop {
    pub harness: String,
    pub connector: String,
    pub pin: String,
    pub signal: String,
    /// 到达这一站用的线号；**空 = 是穿过配对件过来的**（不是一个端子到另一个端子）。
    pub wire: String,
}

impl Hop {
    pub fn via_mate(&self) -> bool {
        self.wire.trim().is_empty()
    }
}

/// 从一个端子追出来的全路径。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trace {
    /// 从起点开始，一站一站往下。
    pub hops: Vec<Hop>,
    /// 在哪里断的、为什么断 —— 断头必须说清楚，不能悄悄少显示几站。
    pub notes: Vec<String>,
}

/// 从一个端子往后追：导线 → 对方端子 → 配对件 → 同信号名的孔 → 导线 → …
///
/// 三条规则：同一条线束里靠**导线**（一个端子只有一根线），跨线束靠**配对件 +
/// 信号名**（§2.4）。走到没有导线 / 没填配对件 / 对方没这个信号就停，并把原因写进
/// `notes` —— 图上少一站和「这里本来就断了」是两件事。
pub fn trace_terminal(
    catalog: &MateCatalog,
    harness_id: &str,
    connector: &str,
    pin: &str,
) -> Trace {
    let mut trace = Trace::default();
    let mut seen: BTreeSet<(String, String, String)> = BTreeSet::new();
    let mut cursor = (
        harness_id.trim().to_string(),
        connector.trim().to_string(),
        pin.trim().to_string(),
    );
    let mut arrive = String::new();

    loop {
        if trace.hops.len() > 64 {
            trace
                .notes
                .push("追了 64 站还没到底：数据可能成了环".to_string());
            break;
        }
        if !seen.insert(cursor.clone()) {
            trace
                .notes
                .push("又回到了走过的端子：配对件或导线成了环".to_string());
            break;
        }
        let Some(hop) = hop_at(catalog, &cursor.0, &cursor.1, &cursor.2, &arrive) else {
            trace
                .notes
                .push(missing_note(catalog, &cursor.0, &cursor.1, &cursor.2));
            break;
        };
        let (harness_code, connector_label) = (hop.harness.clone(), hop.connector.clone());
        trace.hops.push(hop);

        // ① 同一条线束里，这个端子连的导线
        let wire = catalog
            .wires_of(&cursor.0)
            .iter()
            .find(|item| endpoint_is(item, &cursor.1, &cursor.2))
            .cloned();
        let Some(wire) = wire else {
            trace
                .notes
                .push(format!("{connector_label} 孔 {} 没有导线", cursor.2));
            break;
        };
        let far = far_end(&wire, &cursor.1, &cursor.2);

        // ② 导线另一头：也是一站，得显示出来（人看的是「这条线从哪到哪」）
        let far_key = (cursor.0.clone(), far.0.clone(), far.1.clone());
        if !seen.insert(far_key) {
            trace
                .notes
                .push("导线两头接回了同一个端子：数据有问题".to_string());
            break;
        }
        let Some(far_hop) = hop_at(catalog, &cursor.0, &far.0, &far.1, &wire.no) else {
            trace
                .notes
                .push(missing_note(catalog, &cursor.0, &far.0, &far.1));
            break;
        };
        let far_signal = far_hop.signal.clone();
        trace.hops.push(far_hop);

        // ③ 跨线束的断点：配对件 + 信号名
        let Some(far_entry) = catalog.get(&cursor.0, &far.0) else {
            trace
                .notes
                .push(format!("{harness_code} 里找不到 {} 这个接插件", far.0));
            break;
        };
        let raw_mate = far_entry.mate.trim().to_string();
        if raw_mate.is_empty() {
            trace.notes.push(format!(
                "{} 没填配对件：这条路径到这条线束为止",
                far_entry.label()
            ));
            break;
        }
        let Some((mate_harness, mate_connector)) = parse_mate(&raw_mate) else {
            trace.notes.push(format!(
                "{} 的配对件「{raw_mate}」写得看不懂：要写成 线束id/接插件id",
                far_entry.label()
            ));
            break;
        };
        let Some(mate_entry) = catalog.get(&mate_harness, &mate_connector) else {
            trace.notes.push(format!(
                "{} 的配对件 {raw_mate} 不在任何线束里（那条线束可能被删了）",
                far_entry.label()
            ));
            break;
        };
        let Some(next_pin) = mate_pin(catalog, far_entry, &far.1, &far_signal) else {
            trace.notes.push(format!(
                "{} 的配对件 {} 里没有信号「{}」的孔：换个信号名或补孔位",
                far_entry.label(),
                mate_entry.label(),
                if far_signal.trim().is_empty() {
                    "（空）"
                } else {
                    &far_signal
                }
            ));
            break;
        };

        cursor = (mate_harness, mate_connector, next_pin);
        arrive = String::new();
    }

    trace
}

/// 一站：接插件 + 孔号 + 信号名，`wire` 是「怎么到这儿的」。
fn hop_at(
    catalog: &MateCatalog,
    harness_id: &str,
    connector: &str,
    pin: &str,
    wire: &str,
) -> Option<Hop> {
    let entry = catalog.get(harness_id, connector)?;
    let current = catalog
        .pins_of(harness_id, connector)
        .iter()
        .find(|item| item.no == pin)?;
    Some(Hop {
        harness: entry.harness_code.clone(),
        connector: entry.label(),
        pin: current.no.clone(),
        signal: current.signal.clone(),
        wire: wire.to_string(),
    })
}

fn missing_note(catalog: &MateCatalog, harness_id: &str, connector: &str, pin: &str) -> String {
    match catalog.get(harness_id, connector) {
        None => format!("{harness_id} 里找不到 {connector} 这个接插件"),
        Some(entry) => format!(
            "{} 里还没有 {pin} 号孔（孔位没录，或者接插件换了型号）",
            entry.label()
        ),
    }
}

fn endpoint_is(wire: &Wire, connector: &str, pin: &str) -> bool {
    (wire.from_connector == connector && wire.from_pin == pin)
        || (wire.to_connector == connector && wire.to_pin == pin)
}

fn far_end(wire: &Wire, connector: &str, pin: &str) -> (String, String) {
    if wire.from_connector == connector && wire.from_pin == pin {
        (wire.to_connector.clone(), wire.to_pin.clone())
    } else {
        (wire.from_connector.clone(), wire.from_pin.clone())
    }
}

/// 配对件上对应哪个孔：**先看孔号映射**（`1-2` 表示本端 1 号接对方 2 号），
/// 没映射就按信号名找。两条都不成立就是断了。
fn mate_pin(catalog: &MateCatalog, from: &MateEntry, pin: &str, signal: &str) -> Option<String> {
    let (mate_harness, mate_connector) = parse_mate(&from.mate)?;
    if let Some(mapped) = mapped_pin(&from.pin_map, pin) {
        // 映射写了但对方没这个孔：不硬撑，交给调用方报断点
        if catalog
            .pins_of(&mate_harness, &mate_connector)
            .iter()
            .any(|item| item.no == mapped)
        {
            return Some(mapped);
        }
    }
    if signal.is_empty() {
        return None;
    }
    catalog
        .pins_of(&mate_harness, &mate_connector)
        .iter()
        .find(|item| item.signal.trim() == signal && PinState::parse(&item.state) == PinState::Used)
        .map(|item| item.no.clone())
}

/// `1-2,2-1` 里查出 `pin` 对应的对方孔号。
fn mapped_pin(pin_map: &str, pin: &str) -> Option<String> {
    for pair in pin_map.split(',') {
        let (from, to) = pair.split_once('-')?;
        if from.trim() == pin.trim() {
            return Some(to.trim().to_string());
        }
    }
    None
}

/// 一个器件下的接插件（跨线束）：回答「用电器有哪些接插件」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceGroup {
    pub device: Device,
    pub connectors: Vec<MateEntry>,
}

/// 按器件分组；没挂器件的接插件（对接件 / 悬空端）单独留在 `orphans` 里。
pub fn device_groups(
    catalog: &MateCatalog,
    devices: &[Device],
) -> (Vec<DeviceGroup>, Vec<MateEntry>) {
    let mut groups: Vec<DeviceGroup> = devices
        .iter()
        .map(|device| DeviceGroup {
            device: device.clone(),
            connectors: Vec::new(),
        })
        .collect();
    let mut orphans = Vec::new();

    for entry in catalog.all() {
        let device = entry.device_id.trim();
        if device.is_empty() {
            orphans.push(entry.clone());
            continue;
        }
        match groups.iter_mut().find(|group| group.device.id == device) {
            Some(group) => group.connectors.push(entry.clone()),
            // 器件被删了但接插件还挂着它：不能悄悄丢掉，留给界面报出来
            None => orphans.push(entry.clone()),
        }
    }
    (groups, orphans)
}

/// 接插件挂的器件还在不在器件表里（空 = 没问题）。
///
/// 和 `mate_problems` 同一条口径：**「没挂」不报**（对接件 / 悬空端本来就该是空的），
/// 只报「挂了一个查不到的 id」。
///
/// 这种状态是**正常流程留下的**，不是坏数据：删器件时故意不跟着清接插件的字段
/// （§18 第 7 条），留着才看得出「原来挂的是谁」。但它必须被说出来 —— 在器件视角里
/// 它会落到 `orphans`，和「本来就没挂器件」长得一样，一台电器的第三个插头就这么没了。
pub fn device_problems(catalog: &MateCatalog, devices: &[Device]) -> Vec<String> {
    let mut problems = Vec::new();

    for entry in catalog.all() {
        let device = entry.device_id.trim();
        if device.is_empty() {
            continue;
        }
        if devices.iter().any(|item| item.id == device) {
            continue;
        }
        let at = if entry.harness_code.trim().is_empty() {
            entry.harness_id.clone()
        } else {
            entry.harness_code.clone()
        };
        problems.push(format!(
            "线束 {at} 的 {} 挂的器件 {device} 在器件表里找不到（那台电器可能被删了）：清空它，或者改挂一台",
            entry.label()
        ));
    }

    problems
}

#[cfg(test)]
#[path = "mate_tests.rs"]
mod tests;
