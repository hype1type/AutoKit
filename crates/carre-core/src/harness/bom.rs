//! 物料清单（BOM）：从孔位表**推导**出来，不落盘。
//!
//! ## 为什么不存一份
//!
//! 用量是孔位表的函数：已用孔数决定端子数、每孔的线径决定防水栓型号、空置孔数
//! 决定盲堵数。存一份用量必然和孔位表不一致 —— 而没人会记得在改孔位之后回去
//! 同步 BOM。所以每次打开现算，贵不了多少（一束几十个接插件、几百个孔）。
//!
//! ## 展开规则
//!
//! ```text
//! 一个接插件（型号指向接插件库里的一个护套）
//!   ├─ 护套 × 1
//!   └─ 每个孔
//!        ├─ 已用 → 端子 × 1（按孔的线径 + 端子系列挑）
//!        │        防水栓 × 1（**只在护套标了防水等级时**）
//!        ├─ 空置 → 盲堵 × 1
//!        └─ 预留 → 不装（图纸上要标，但物料里不该出现）
//! ```
//!
//! 「空置」和「预留」分开，正是为了这一步：合成一个「空」状态，盲堵数量就会多算
//! （预留孔是将来要装端子的，堵上还得再拆下来）。
//!
//! 导线不是库件，按线径分组统计「几根 / 合计多长」；长度来源单独汇总 ——
//! 实测和估算混在一起报一个总数，那批长度就不能用来下料。
//!
//! ## 缺项必须显示
//!
//! 库里查不到型号、没有适配端子、护套没标防水等级……这些都不许静默跳过。
//! 一份少了三种端子的 BOM 比没有 BOM 更危险 —— 用的人会以为那就是全部。

use std::collections::{BTreeMap, BTreeSet};

use crate::connector_library::{ConnectorLibrary, ConnectorPart, PartKind};

use super::*;

/// 物料行的单位。导线也按「根」计，长度另记一列。
pub const UNIT_PIECE: &str = "个";

/// 类别在清单里的固定顺序：护套 → 端子 → 防水栓 → 盲堵 → 导线。
///
/// 跟着装配顺序走：先装护套、再压端子、穿防水栓、堵空孔，最后才是线。
pub const KIND_ORDER: [&str; 5] = ["护套", "端子", "防水栓", "盲堵", "导线"];

/// 一行物料。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Material {
    /// 护套 / 端子 / 防水栓 / 盲堵 / 导线。
    pub kind: String,
    /// 件号；导线这一行是线径标签（它不是库件）。
    pub code: String,
    pub name: String,
    pub qty: u32,
    pub unit: String,
    /// 长度合计（mm）。只有导线填。
    pub length_mm: u64,
    /// 用在哪：接插件编号（`HX-0101.C01`），去重后有序。
    pub used_in: Vec<String>,
    /// 备注：导线行记长度来源的分布（「实测」「估算」…）。
    pub remark: Vec<String>,
}

/// 一份 BOM。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bom {
    pub materials: Vec<Material>,
    /// 算不出来 / 算不全的地方。**必须显示**（见文件头）。
    pub gaps: Vec<String>,
    pub wire_count: usize,
    pub wire_length_mm: u64,
    /// 没有长度的导线根数。
    pub wire_no_length: usize,
    /// 填了长度但没写来源的根数 —— 这些长度不能直接下料。
    pub wire_no_src: usize,
}

/// 聚合用的桶：同一件号在多个接插件上出现要合成一行。
#[derive(Default)]
struct Bucket {
    name: String,
    qty: u32,
    length_mm: u64,
    used_in: BTreeSet<String>,
    remark: BTreeSet<String>,
}

fn add(
    buckets: &mut BTreeMap<(String, String), Bucket>,
    kind: &str,
    code: &str,
    name: &str,
    qty: u32,
    used_in: &str,
) {
    let entry = buckets
        .entry((kind.to_string(), code.to_string()))
        .or_insert_with(|| Bucket {
            name: name.to_string(),
            ..Bucket::default()
        });
    entry.qty += qty;
    let label = used_in.trim();
    if !label.is_empty() {
        entry.used_in.insert(label.to_string());
    }
}

/// 由「接插件 + 各自的孔位表 + 导线 + 接插件库」算一份 BOM。
///
/// 不收 `Harness` 本体：单测要能不建目录就算出一份，而 BOM 只关心这四样东西。
pub fn bom_of(
    connectors: &[Connector],
    sets: &[PinSet],
    wires: &[Wire],
    connector_library: &ConnectorLibrary,
) -> Bom {
    bom_of_with_extras(connectors, sets, wires, connector_library, &[], &[], &[])
}

/// 在孔位推导之外，把阶段 3 的固定点 / 包覆 / 手工附件并进 BOM（3.2 / 3.3 / 3.5）。
///
/// 它们不是库件推导出来的，但同样是物料：固定点（卡扣 / 扎带 / 支架）、包覆（胶带 /
/// 波纹管 / 热缩管…）与支架 / 搭铁端子 / 标签等手工附件。缺件号时仍计一行并报缺项。
pub fn bom_of_with_extras(
    connectors: &[Connector],
    sets: &[PinSet],
    wires: &[Wire],
    connector_library: &ConnectorLibrary,
    fixed_points: &[FixedPoint],
    protections: &[Protection],
    attachments: &[Attachment],
) -> Bom {
    let mut buckets: BTreeMap<(String, String), Bucket> = BTreeMap::new();
    let mut gaps: Vec<String> = Vec::new();

    for connector in connectors {
        expand_connector(connector, sets, connector_library, &mut buckets, &mut gaps);
    }
    let totals = collect_wires(wires, &mut buckets, &mut gaps);
    add_extras(
        &mut buckets,
        &mut gaps,
        fixed_points,
        protections,
        attachments,
    );

    let mut materials: Vec<Material> = buckets
        .into_iter()
        .map(|((kind, code), bucket)| Material {
            kind,
            code,
            name: bucket.name,
            qty: bucket.qty,
            unit: UNIT_PIECE.to_string(),
            length_mm: bucket.length_mm,
            used_in: bucket.used_in.into_iter().collect(),
            remark: bucket.remark.into_iter().collect(),
        })
        .collect();
    materials.sort_by(|a, b| {
        kind_rank(&a.kind)
            .cmp(&kind_rank(&b.kind))
            .then_with(|| a.code.cmp(&b.code))
    });

    Bom {
        materials,
        gaps,
        wire_count: totals.count,
        wire_length_mm: totals.length_mm,
        wire_no_length: totals.no_length,
        wire_no_src: totals.no_src,
    }
}

/// 展开一个接插件：护套 × 1，再按每个孔的状态算端子 / 防水栓 / 盲堵。
fn expand_connector(
    connector: &Connector,
    sets: &[PinSet],
    connector_library: &ConnectorLibrary,
    buckets: &mut BTreeMap<(String, String), Bucket>,
    gaps: &mut Vec<String>,
) {
    let label = connector_label(connector);
    let host = look_up(connector_library, connector, &label, gaps);
    if let Some(part) = host {
        add(buckets, "护套", &part.code, &part.name, 1, &label);
    }

    let set = sets.iter().find(|set| set.connector == connector.id);
    let filled = set.filter(|set| !set.pins(&set.active_config()).is_empty());
    let Some(set) = filled else {
        gaps.push(format!(
            "{label}：还没建孔位表 —— 只算了护套，端子 / 防水栓 / 盲堵都没算"
        ));
        return;
    };
    // 型号查不到就推不出任何配件：孔位上写着「已用」也没用
    let Some(host) = host else { return };

    let sealed = !host.sealing().trim().is_empty();
    if !sealed {
        gaps.push(format!(
            "{label}（{}）：护套没标防水等级 —— 按非防水处理，未计防水栓",
            host.code
        ));
    }

    for pin in set.pins(&set.active_config()) {
        match PinState::parse(&pin.state) {
            PinState::Used => {
                let wire = pin.wire;
                match connector_library.pick_series(host, PartKind::Terminal, wire, &pin.terminal) {
                    Some(part) => add(buckets, "端子", &part.code, &part.name, 1, &label),
                    None => gaps.push(format!(
                        "{label} 的 {} 号孔：库里找不到适配端子（系列{}，线径 {}）",
                        pin.no,
                        if pin.terminal.trim().is_empty() {
                            "未填".to_string()
                        } else {
                            format!("「{}」", pin.terminal.trim())
                        },
                        wire_label(wire)
                    )),
                }
                if sealed {
                    match connector_library.pick_series(host, PartKind::Seal, wire, "") {
                        Some(part) => add(buckets, "防水栓", &part.code, &part.name, 1, &label),
                        None => gaps.push(format!(
                            "{label} 的 {} 号孔：护套是防水的，但库里没有覆盖 {} 的防水栓",
                            pin.no,
                            wire_label(wire)
                        )),
                    }
                }
            }
            PinState::Blank => match connector_library.pick_series(host, PartKind::Plug, None, "") {
                Some(part) => add(buckets, "盲堵", &part.code, &part.name, 1, &label),
                None => gaps.push(format!(
                    "{label} 的 {} 号孔是空置，但库里没有适配这个护套的盲堵",
                    pin.no
                )),
            },
            // 预留孔不装任何东西 —— 算进盲堵就得多买一批用不上的
            PinState::Reserved => {}
        }
    }
}

/// 固定点 / 包覆 / 附件并入 bucket。件号或名称缺失时仍计一行并记 `gaps`。
fn add_extras(
    buckets: &mut BTreeMap<(String, String), Bucket>,
    gaps: &mut Vec<String>,
    fixed_points: &[FixedPoint],
    protections: &[Protection],
    attachments: &[Attachment],
) {
    for item in fixed_points {
        let kind = if item.kind.trim().is_empty() {
            "卡扣"
        } else {
            item.kind.trim()
        };
        let code = if item.code.trim().is_empty() {
            gaps.push(format!(
                "固定点 {}（{kind}）没填件号 —— 已按未填件号计入",
                item.id
            ));
            "（未填件号）"
        } else {
            item.code.trim()
        };
        let name = if item.name.trim().is_empty() {
            kind
        } else {
            item.name.trim()
        };
        let used = if item.segment_id.trim().is_empty() {
            "整束".to_string()
        } else {
            format!("段 {}", item.segment_id.trim())
        };
        add(buckets, kind, code, name, 1, &used);
    }
    for item in protections {
        let kind = if item.material.trim().is_empty() {
            "胶带"
        } else {
            item.material.trim()
        };
        let code = if item.spec.trim().is_empty() {
            "（未填规格）"
        } else {
            item.spec.trim()
        };
        if item.spec.trim().is_empty() {
            gaps.push(format!(
                "包覆 {}（{kind}）没填规格 —— 已按未填规格计入",
                item.id
            ));
        }
        let name = if item.spec.trim().is_empty() {
            kind.to_string()
        } else {
            format!("{kind} {}", item.spec.trim())
        };
        let used = if item.segment_id.trim().is_empty() {
            "整束".to_string()
        } else {
            format!("段 {}", item.segment_id.trim())
        };
        add(buckets, kind, code, &name, 1, &used);
    }
    for item in attachments {
        let kind = if item.kind.trim().is_empty() {
            "附件"
        } else {
            item.kind.trim()
        };
        let code = if item.code.trim().is_empty() {
            "（未填件号）"
        } else {
            item.code.trim()
        };
        if item.code.trim().is_empty() && item.name.trim().is_empty() {
            gaps.push(format!(
                "附件 {} 没有件号和名称 —— 已按未填件号计入",
                item.id
            ));
        }
        let name = if item.name.trim().is_empty() {
            kind
        } else {
            item.name.trim()
        };
        let qty = if item.qty == 0 { 1 } else { item.qty };
        add(buckets, kind, code, name, qty, "整束");
    }
}

/// 导线的合计：根数、总长、缺长度 / 缺来源的根数。
#[derive(Default)]
struct WireTotals {
    count: usize,
    length_mm: u64,
    no_length: usize,
    no_src: usize,
}

/// 导线不是库件：按线径分组统计「几根 / 合计多长」，长度来源单独汇总。
fn collect_wires(
    wires: &[Wire],
    buckets: &mut BTreeMap<(String, String), Bucket>,
    gaps: &mut Vec<String>,
) -> WireTotals {
    let mut totals = WireTotals::default();
    for wire in wires {
        totals.count += 1;
        let label = wire_label(wire.wire);
        add(buckets, "导线", &label, &format!("导线 {label}"), 1, "");
        let Some(bucket) = buckets.get_mut(&("导线".to_string(), label)) else {
            continue;
        };
        match wire.length_mm {
            Some(length) => {
                bucket.length_mm += length as u64;
                totals.length_mm += length as u64;
            }
            None => totals.no_length += 1,
        }
        let source = wire.length_src.trim();
        if source.is_empty() {
            if wire.length_mm.is_some() {
                totals.no_src += 1;
            }
        } else {
            bucket.remark.insert(source.to_string());
        }
    }

    if totals.no_length > 0 {
        gaps.push(format!(
            "有 {} 根导线没有长度 —— 下料长度算不出来",
            totals.no_length
        ));
    }
    if totals.no_src > 0 {
        gaps.push(format!(
            "有 {} 根导线填了长度但没写来源（实测 / 计算 / 估算）—— 这批长度不能直接下料",
            totals.no_src
        ));
    }
    totals
}

/// CSV（给 WPS / Excel）。列固定，表头带单位 —— 少一列单位，下次就有人按米下单。
///
/// 前面加 UTF-8 BOM：不加的话 Excel 会把中文表头读成乱码（与表格块的导出一致）。
/// 缺项放在最后，首列以 `#` 开头：不破坏列对齐，但也不能假装它不存在。
pub fn to_csv(bom: &Bom) -> String {
    let escape = |value: &str| -> String {
        if value.contains([',', '"', '\r', '\n']) {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value.to_string()
        }
    };
    let mut lines: Vec<String> =
        vec!["类别,件号,名称,数量,单位,长度合计(mm),用在哪,备注".to_string()];
    for item in &bom.materials {
        let length = if item.length_mm > 0 {
            item.length_mm.to_string()
        } else {
            String::new()
        };
        let cells = [
            item.kind.clone(),
            item.code.clone(),
            item.name.clone(),
            item.qty.to_string(),
            item.unit.clone(),
            length,
            item.used_in.join(" "),
            item.remark.join(" "),
        ];
        lines.push(
            cells
                .iter()
                .map(|cell| escape(cell))
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    if !bom.gaps.is_empty() {
        lines.push(String::new());
        lines.push(format!(
            "# 缺项 {} 条（这些物料没算进去，补完数据再导一次）",
            bom.gaps.len()
        ));
        for gap in &bom.gaps {
            lines.push(escape(gap));
        }
    }
    format!("\u{feff}{}\r\n", lines.join("\r\n"))
}

/// 线径的显示文本：`35` → `0.35 mm²`（存的是 `mm² × 100`，§6）。
pub fn wire_label(wire: Option<u32>) -> String {
    match wire {
        None => "线径未定".to_string(),
        Some(value) => {
            let mut text = format!("{:.2}", value as f64 / 100.0);
            while text.ends_with('0') {
                text.pop();
            }
            if text.ends_with('.') {
                text.pop();
            }
            format!("{text} mm²")
        }
    }
}

fn kind_rank(kind: &str) -> usize {
    KIND_ORDER
        .iter()
        .position(|item| *item == kind)
        .unwrap_or(KIND_ORDER.len())
}

pub(crate) fn connector_label(connector: &Connector) -> String {
    let code = connector.code.trim();
    if !code.is_empty() {
        return code.to_string();
    }
    let id = connector.id.trim();
    if id.is_empty() {
        "某个接插件".to_string()
    } else {
        id.to_string()
    }
}

/// 从接插件库找这个接插件对应的护套。找不到就把原因记进 `gaps`（不许静默跳过）。
fn look_up<'a>(
    connector_library: &'a ConnectorLibrary,
    connector: &Connector,
    label: &str,
    gaps: &mut Vec<String>,
) -> Option<&'a ConnectorPart> {
    let model = connector.model.trim();
    if model.is_empty() {
        gaps.push(format!("{label}：没有型号 —— 物料一项都算不出来"));
        return None;
    }
    match connector_library.get(model) {
        Some(part) if part.kind() == PartKind::Sheath => Some(part),
        Some(part) => {
            gaps.push(format!(
                "{label}：型号 {model} 在接插件库里是{}，不是护套 —— 端子 / 防水栓 / 盲堵都没算",
                part.kind().as_str()
            ));
            None
        }
        None => {
            gaps.push(format!(
                "{label}：接插件库里没有 {model} —— 先把这条录进去，或改接插件型号"
            ));
            None
        }
    }
}

#[cfg(test)]
#[path = "bom_tests.rs"]
mod tests;
