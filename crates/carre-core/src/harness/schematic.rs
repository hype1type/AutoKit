//! 回路图（线维图）的网表：以某个接插件为中心，算出「每个孔连到哪儿」。
//!
//! **只算不存**：图上一个像素都不落盘，全部由导线表 + 孔位表推出来
//! （`docs/harness-model.md` §8 第 6 条「图是数据的视图」）。所以这个文件里
//! **没有任何写盘函数** —— 加一个就等于允许图和表各说一套。
//!
//! ## 一端可以是并接点
//!
//! 图上那种「466-0.75 汇到一个圆点，再变 466-1.5 去蓄电池」：圆点就是并接点
//! （§23）。导线一端落在它上面时，这一行的对端不是接插件框，而是一个圆点 ——
//! 所以 `SchematicRow.far_node` 有值时，`far_connector` / `far`（孔）都是空的。
//!
//! 仍然**不画**「同一个孔接四根线」：一个端子压不了四根，那是假分叉。

use std::cmp::Ordering;

use super::*;

/// 图上的一侧孔。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SchematicPin {
    pub no: String,
    pub signal: String,
    /// 功能描述（`车速信号输出(624*8)`）。
    pub desc: String,
    /// 信号 / 电源 / 接地。
    pub kind: String,
}

impl SchematicPin {
    /// 孔位表里的那一行。**找不到孔定义时也给一个**（只有孔号）——
    /// 导线指到不存在的孔是数据错，但图还得画出来让人看见它指向哪儿。
    fn of(no: &str, table: &[Pin]) -> Self {
        match table.iter().find(|pin| pin.no == no) {
            Some(pin) => Self {
                no: pin.no.clone(),
                signal: pin.signal.clone(),
                desc: pin.desc.clone(),
                kind: pin.kind.clone(),
            },
            None => Self {
                no: no.to_string(),
                ..Self::default()
            },
        }
    }
}

/// 图上的一根线（只留画图要用的字段）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SchematicWire {
    pub id: String,
    pub no: String,
    /// 线径，`mm² × 100`；`None` = 没填（画成 `?`，不是 0）。
    pub size: Option<u32>,
    pub color: String,
    /// 条色（日系双色）。
    pub color2: String,
    /// 线组组号（`P1`），空 = 不在任何组里。
    pub group: String,
}

/// 图上对端的那个圆点（并接点，§23）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SchematicSplice {
    pub id: String,
    /// 图上标的字（`466`；没起名时是 `（n-0007）`）。
    pub label: String,
    /// 这个并接点一共挂了几根线 —— 图上标「还有 N 路」。
    pub wires: usize,
}

/// 一行 = 一个连了线的孔。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SchematicRow {
    /// 本端（被画在中间这一侧的接插件）。
    pub near: SchematicPin,
    pub far: SchematicPin,
    /// 对端接插件 id。
    pub far_connector: String,
    /// 对端接插件编号（`CN1`）。
    pub far_code: String,
    pub wire: SchematicWire,
    /// 本端是导线**起点**（线从本端出去）。决定箭头方向。
    pub outward: bool,
    /// 对端是并接点（圆点）时非空；此时 `far` 与 `far_connector` 都是空的。
    pub far_node: Option<SchematicSplice>,
}

/// 一个接插件的回路图。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SchematicDoc {
    pub connector: String,
    pub code: String,
    pub model: String,
    pub cavities: u32,
    /// 连了线的孔，按孔号自然序。
    pub rows: Vec<SchematicRow>,
    /// 预留孔（图上画虚线标「备用」）。
    pub spare: Vec<SchematicPin>,
    /// 空置孔（要装盲堵，图上是空的）。
    pub empty: Vec<SchematicPin>,
    /// **已用但没接线**的孔：图上画不出来，必须单独报出来。
    pub dangling: Vec<SchematicPin>,
    /// 只提示的问题（不挡任何东西 —— 这一页是只读的）。
    pub notes: Vec<String>,
}

/// 接插件清单里的一行（回路图左上角的选择器用）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConnectorOutline {
    pub id: String,
    pub code: String,
    pub model: String,
    pub cavities: u32,
    /// 已用孔数。
    pub used: usize,
    /// 连了线的孔数。
    pub wired: usize,
}

/// 孔号排序：**数字按数值比**，否则按字面。
///
/// 纯字典序会把 `10` 排到 `2` 前面 —— 图上按孔号从上往下看是对的，
/// 眼一瞟就能对照护套，排错了就再也对不上了。
pub fn pin_order(left: &str, right: &str) -> Ordering {
    match (left.trim().parse::<i64>(), right.trim().parse::<i64>()) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        _ => left.cmp(right),
    }
}

/// 全部接插件：每个有多少已用孔、多少连了线。
///
/// 只读一遍导线表：几百根线在这里不心疼，界面上每切一次接插件都重读才心疼。
pub fn outline(item: &Harness) -> Vec<ConnectorOutline> {
    let wires = item.load_wires();
    let mut rows: Vec<ConnectorOutline> = item
        .connectors
        .iter()
        .map(|connector| {
            let pins = item.load_pins(&connector.id);
            let table = pins
                .configs
                .get(PinSet::DEFAULT_CONFIG)
                .cloned()
                .unwrap_or_default();
            let used = table
                .iter()
                .filter(|pin| PinState::parse(&pin.state) == PinState::Used)
                .count();
            let wired = wires
                .iter()
                .filter(|wire| {
                    wire.from_connector == connector.id || wire.to_connector == connector.id
                })
                .count();
            ConnectorOutline {
                id: connector.id.clone(),
                code: connector.code.clone(),
                model: connector.model.clone(),
                cavities: connector.cavities,
                used,
                wired,
            }
        })
        .collect();
    rows.sort_by(|a, b| a.code.cmp(&b.code));
    rows
}

/// 以 `connector` 为中心画一张回路图。
pub fn schematic(item: &Harness, connector: &str) -> Result<SchematicDoc, String> {
    let target = item
        .connector(connector)
        .ok_or_else(|| format!("这条线束里没有接插件 {connector}"))?;
    let pins = item.load_pins(connector);
    let table = pins
        .configs
        .get(PinSet::DEFAULT_CONFIG)
        .cloned()
        .unwrap_or_default();
    let wires = item.load_wires();
    // 每个并接点挂几根线：一次算完，别在循环里重复读盘（几百根线会读几百次）
    let splice_load = splice_uses(&item.nodes, &wires, &item.connectors);

    let mut doc = SchematicDoc {
        connector: target.id.clone(),
        code: target.code.clone(),
        model: target.model.clone(),
        cavities: target.cavities,
        ..SchematicDoc::default()
    };

    for wire in &wires {
        let (near_no, far_end, outward) = if wire.from_connector == connector {
            (
                wire.from_pin.clone(),
                wire_end(wire, false),
                true,
            )
        } else if wire.to_connector == connector {
            (
                wire.to_pin.clone(),
                wire_end(wire, true),
                false,
            )
        } else {
            continue;
        };

        // 对端是并接点：图上是圆点，没有框也没有孔
        let far_node = if far_end.is_node() {
            let node = find_splice(&item.nodes, &far_end.node);
            let label = node.map_or_else(|| "（已删除）".to_string(), splice_label);
            let wires = splice_load
                .iter()
                .find(|row| row.id == far_end.node.trim())
                .map_or(0, |row| row.wires);
            Some(SchematicSplice {
                id: far_end.node.clone(),
                label,
                wires,
            })
        } else {
            None
        };

        let far_connector = if far_end.is_node() {
            String::new()
        } else {
            far_end.connector.clone()
        };
        let far_code = if let Some(node) = &far_node {
            node.label.clone()
        } else {
            match item.connector(&far_connector) {
                Some(far) => far.code.clone(),
                // 导线指到别的线束去了：图上只能标 id，并单独报一句。
                None => {
                    doc.notes.push(format!(
                        "{} 的对端接插件 {} 不在本线束里（跨线束的线要拆成两根，用配对件接起来）",
                        wire.no, far_connector
                    ));
                    far_connector.clone()
                }
            }
        };
        doc.rows.push(SchematicRow {
            near: SchematicPin::of(&near_no, &table),
            far: if far_node.is_some() {
                SchematicPin::default()
            } else {
                SchematicPin::of(&far_end.pin, &item_pins(item, &far_connector))
            },
            far_connector,
            far_code,
            wire: SchematicWire {
                id: wire.id.clone(),
                no: wire.no.clone(),
                size: wire.wire,
                color: wire.color.clone(),
                color2: wire.color2.clone(),
                group: group_code(item, &wire.group),
            },
            outward,
            far_node,
        });
    }
    doc.rows.sort_by(|a, b| pin_order(&a.near.no, &b.near.no));

    classify(&table, &mut doc);
    audit(&table, &doc.rows, &mut doc.notes);

    Ok(doc)
}

/// 对端接插件的孔位表（找不到就是空表：图上标孔号，不标信号）。
fn item_pins(item: &Harness, connector: &str) -> Vec<Pin> {
    item.load_pins(connector)
        .configs
        .get(PinSet::DEFAULT_CONFIG)
        .cloned()
        .unwrap_or_default()
}

/// 没连线的孔分三档：预留（画备用）、空置（要盲堵）、已用（数据缺了线）。
fn classify(table: &[Pin], doc: &mut SchematicDoc) {
    // 先把「连了线的孔号」抄出来：后面要往 doc 里写，不能一边读 rows 一边改它
    let wired: Vec<&str> = doc.rows.iter().map(|row| row.near.no.as_str()).collect();
    for pin in table {
        if wired.iter().any(|no| *no == pin.no) {
            continue;
        }
        let view = SchematicPin::of(&pin.no, table);
        match PinState::parse(&pin.state) {
            PinState::Reserved => doc.spare.push(view),
            PinState::Blank => doc.empty.push(view),
            PinState::Used => doc.dangling.push(view),
        }
    }
    doc.spare.sort_by(|a, b| pin_order(&a.no, &b.no));
    doc.empty.sort_by(|a, b| pin_order(&a.no, &b.no));
    doc.dangling.sort_by(|a, b| pin_order(&a.no, &b.no));

    if !doc.dangling.is_empty() {
        let list: Vec<String> = doc
            .dangling
            .iter()
            .map(|pin| {
                if pin.signal.is_empty() {
                    format!("{} 号孔", pin.no)
                } else {
                    format!("{} 号孔（{}）", pin.no, pin.signal)
                }
            })
            .collect();
        doc.notes.push(format!(
            "{} 有 {} 个已用孔没接线：{} —— 图上画不出来，先补导线",
            doc.code,
            doc.dangling.len(),
            list.join("、")
        ));
    }
    if !doc.empty.is_empty() {
        doc.notes.push(format!(
            "{} 有 {} 个空置孔（要装盲堵），图上不画",
            doc.code,
            doc.empty.len()
        ));
    }
}

/// 逐行挑毛病：孔号在孔位表里找不到、同一个孔接了两根线、线径与孔位要求不一致。
fn audit(table: &[Pin], rows: &[SchematicRow], notes: &mut Vec<String>) {
    for row in rows {
        let Some(pin) = table.iter().find(|pin| pin.no == row.near.no) else {
            notes.push(format!(
                "{} 接在本接插件的 {} 号孔上，但孔位表里没有这个孔",
                row.wire.no, row.near.no
            ));
            continue;
        };
        // 孔上写了「线径要求」，实际下的线不一样 —— 两头都对不上时只提示一次
        if let (Some(want), Some(got)) = (pin.wire, row.wire.size) {
            if want != got {
                notes.push(format!(
                    "{} 号孔要求 {} 的线，实际是 {}（{}）",
                    row.near.no,
                    size_text(Some(want)),
                    size_text(Some(got)),
                    row.wire.no
                ));
            }
        }
        if row.wire.size.is_none() {
            notes.push(format!("{} 没填线径，图上只能标成 ?", row.wire.no));
        }
    }

    // 同一个孔被两根线占了：物理上不可能，多半是录重复了
    for (index, row) in rows.iter().enumerate() {
        if let Some(first) = rows[..index]
            .iter()
            .find(|other| other.near.no == row.near.no)
        {
            notes.push(format!(
                "{} 号孔接了不止一根线（{} 与 {}），一个端子只压得下一根",
                row.near.no, first.wire.no, row.wire.no
            ));
        }
    }
}

/// 线组组号：`g-0001` 是内部 id，图上要显示人认得的 `P1`。
fn group_code(item: &Harness, group: &str) -> String {
    if group.trim().is_empty() {
        return String::new();
    }
    match item.groups.iter().find(|row| row.id == group) {
        Some(row) if !row.code.trim().is_empty() => row.code.clone(),
        _ => group.to_string(),
    }
}

/// 线径的文字形态（`0.75` / `1.5` / `?`）。图和表必须是同一个写法，所以放在 core。
///
/// 去掉尾零：图纸上写 `1.5`，不写 `1.50`（前端 `mm2Text` 是同一条规则 —— 
/// 两处写法不一致，图上和表里就会出现「0.8」与「0.80」被当成两个值）。
pub fn size_text(size: Option<u32>) -> String {
    match size {
        Some(value) => {
            let text = format!("{:.2}", value as f64 / 100.0);
            text.trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        }
        None => "?".to_string(),
    }
}

#[cfg(test)]
#[path = "schematic_tests.rs"]
mod tests;
