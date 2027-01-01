//! 接插件物料的使用关系与变更影响（项目视角）。
//!
//! 库里一条物料被谁用着有两类来源，必须分开说：
//! - **直接引用**：护套由接插件的「型号」字段直接点名（`Connector.model`）；
//! - **BOM 推导**：端子 / 防水栓 / 盲堵不落引用，是 [`bom_of_with_extras`] 按孔的
//!   状态、线径、端子系列和库里的适配规则现算出来的。
//!
//! 改一条库物料（孔数 / 密封等级 / 线径范围 / 适配覆盖）会不会改变某条线束的
//! 物料清单，也只能拿同一个 BOM 函数算前后两份再比 —— 这里不另写一套判定。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::connector_library::{ConnectorLibrary, ConnectorPart};

use super::*;

/// 一条使用关系（给界面展示，也用于删除前的影响列表）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PartUsageRow {
    /// `直接引用` / `BOM 推导`。
    pub role: String,
    pub harness: String,
    pub harness_code: String,
    /// 具体位置：`HX-0101 · EN03` 或 `HX-0101 · EN03、EN05`。
    pub place: String,
    /// 用量：直接引用按接插件台数记 1；BOM 推导取物料行数量。
    pub qty: u32,
    pub detail: String,
}

/// 一条物料在当前项目里的全部使用关系。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PartUsageDoc {
    pub code: String,
    pub kind: String,
    pub name: String,
    /// 护套等被接插件「型号」直接点名的引用。
    pub direct: Vec<PartUsageRow>,
    /// 端子 / 防水栓 / 盲堵 / 附件等由 BOM 推导出的使用。
    pub derived: Vec<PartUsageRow>,
    pub harness_count: usize,
    pub connector_count: usize,
    pub total_qty: u32,
    pub notes: Vec<String>,
}

impl PartUsageDoc {
    /// 有人用着吗（删之前要不要拦一下）。
    pub fn is_used(&self) -> bool {
        !self.direct.is_empty() || !self.derived.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PartHarnessChange {
    pub harness: String,
    pub harness_code: String,
    pub lines: Vec<String>,
}

/// 保存前预览：谁用着它 + 保存后各线束 BOM 会怎么变。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PartChangePreview {
    pub code: String,
    pub references: Vec<PartUsageRow>,
    pub changes: Vec<PartHarnessChange>,
    pub change_count: usize,
    pub notes: Vec<String>,
}

fn eq_code(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

fn bom_of_harness(harness: &Harness, library: &ConnectorLibrary) -> Bom {
    let tables = harness.load_tables();
    let sets: Vec<PinSet> = harness
        .connectors
        .iter()
        .map(|connector| {
            tables
                .pins
                .get(&connector.id)
                .cloned()
                .unwrap_or_else(|| empty_pins(&connector.id))
        })
        .collect();
    bom_of_with_extras(
        &harness.connectors,
        &sets,
        &tables.wires,
        library,
        &harness.fixed_points,
        &harness.protections,
        &harness.attachments,
    )
}

fn used_pin_counts(harness: &Harness, connector_id: &str) -> (usize, usize, Vec<String>) {
    let set = harness.load_pins(connector_id);
    let pins = set.pins(&set.active_config());
    let used = pins
        .iter()
        .filter(|pin| PinState::parse(&pin.state) == PinState::Used)
        .count();
    let terminals: BTreeSet<String> = pins
        .iter()
        .map(|pin| pin.terminal.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect();
    (used, pins.len(), terminals.into_iter().collect())
}

/// 汇总一条物料在当前项目全部线束里的使用关系。
pub fn part_usage(code: &str, harnesses: &[Harness], library: &ConnectorLibrary) -> PartUsageDoc {
    let mut doc = PartUsageDoc {
        code: code.trim().to_string(),
        ..PartUsageDoc::default()
    };
    let target = code.trim();
    if target.is_empty() {
        doc.notes.push("件号为空，无法查询使用关系".into());
        return doc;
    }
    if let Some(part) = library.get(target) {
        doc.code = part.code.clone();
        doc.kind = part.kind().as_str().to_string();
        doc.name = part.name.clone();
    }
    doc.harness_count = harnesses.len();

    for harness in harnesses {
        let harness_code = if harness.code.trim().is_empty() {
            harness.id.clone()
        } else {
            harness.code.clone()
        };
        for connector in &harness.connectors {
            if !eq_code(&connector.model, target) {
                continue;
            }
            doc.connector_count += 1;
            let (used, total, terminals) = used_pin_counts(harness, &connector.id);
            let mut bits = vec!["型号引用".to_string()];
            if total == 0 {
                bits.push("还没建孔位表".into());
            } else {
                bits.push(format!("孔位 {used}/{total} 已用"));
                if !terminals.is_empty() {
                    bits.push(format!("端子系列 {}", terminals.join("、")));
                }
            }
            doc.direct.push(PartUsageRow {
                role: "直接引用".into(),
                harness: harness.id.clone(),
                harness_code: harness_code.clone(),
                place: format!("{harness_code} · {}", connector_label(connector)),
                qty: 1,
                detail: bits.join(" · "),
            });
        }

        let bom = bom_of_harness(harness, library);
        for material in &bom.materials {
            if material.kind == "导线" || material.kind == "护套" {
                continue;
            }
            if !eq_code(&material.code, target) {
                continue;
            }
            let used_in = if material.used_in.is_empty() {
                "未标注接插件".to_string()
            } else {
                material.used_in.join("、")
            };
            doc.derived.push(PartUsageRow {
                role: "BOM 推导".into(),
                harness: harness.id.clone(),
                harness_code: harness_code.clone(),
                place: format!("{harness_code} · {used_in}"),
                qty: material.qty,
                detail: format!(
                    "{} · 用量 {} {} · 用于 {}",
                    material.kind, material.qty, material.unit, used_in
                ),
            });
        }
    }

    // 台数与总用量在界面/删除确认里单独展示：护套按台数，配件按件数。
    doc.total_qty = if !doc.derived.is_empty() {
        doc.derived.iter().map(|row| row.qty).sum()
    } else {
        doc.direct.iter().map(|row| row.qty).sum()
    };
    if !doc.is_used() {
        let kind = if doc.kind.is_empty() {
            "这条物料"
        } else {
            doc.kind.as_str()
        };
        doc.notes
            .push(format!("当前项目的 {} 条线束里没有引用{kind} {target}", harnesses.len()));
    }
    doc
}

fn bom_map(bom: &Bom) -> BTreeMap<(String, String), (u32, String)> {
    bom.materials
        .iter()
        .map(|row| ((row.kind.clone(), row.code.clone()), (row.qty, row.name.clone())))
        .collect()
}

/// 拿「当前库」与「保存草稿后的库」对每条线束各算一次 BOM，再比差异。
pub fn preview_part_change(
    draft: &ConnectorPart,
    harnesses: &[Harness],
    library: &ConnectorLibrary,
) -> PartChangePreview {
    let mut after_library = library.clone();
    after_library.upsert(draft.clone());

    let usage = part_usage(&draft.code, harnesses, library);
    let mut references = usage.direct.clone();
    references.extend(usage.derived.clone());

    let mut preview = PartChangePreview {
        code: draft.code.trim().to_string(),
        references,
        ..PartChangePreview::default()
    };

    if library.get(&draft.code).is_none() {
        preview
            .notes
            .push("这是新增件，库里原来没有它，现有线束不会立刻改物料清单".into());
        return preview;
    }

    for harness in harnesses {
        let before = bom_of_harness(harness, library);
        let after = bom_of_harness(harness, &after_library);
        let mut lines = Vec::new();
        let before_map = bom_map(&before);
        let after_map = bom_map(&after);
        let keys: BTreeSet<(String, String)> = before_map
            .keys()
            .chain(after_map.keys())
            .cloned()
            .collect();
        for key in keys {
            let (kind, code) = key;
            let old = before_map.get(&(kind.clone(), code.clone()));
            let new = after_map.get(&(kind.clone(), code.clone()));
            match (old, new) {
                (Some((old_qty, _)), Some((new_qty, _))) if old_qty != new_qty => {
                    lines.push(format!("{kind} {code}：{old_qty} → {new_qty}"));
                }
                (Some((_, old_name)), Some((_, new_name))) if old_name != new_name => {
                    lines.push(format!("{kind} {code}：名称「{old_name}」→「{new_name}」"));
                }
                (Some((old_qty, _)), None) => {
                    lines.push(format!("{kind} {code}：移除（原 {old_qty} 件）"));
                }
                (None, Some((new_qty, _))) => {
                    lines.push(format!("{kind} {code}：新增 {new_qty} 件"));
                }
                _ => {}
            }
        }
        let old_gaps: BTreeSet<&String> = before.gaps.iter().collect();
        let new_gaps: BTreeSet<&String> = after.gaps.iter().collect();
        for gap in old_gaps.difference(&new_gaps) {
            lines.push(format!("缺口消失：{gap}"));
        }
        for gap in new_gaps.difference(&old_gaps) {
            lines.push(format!("新增缺口：{gap}"));
        }
        if lines.is_empty() {
            continue;
        }
        preview.change_count += lines.len();
        preview.changes.push(PartHarnessChange {
            harness: harness.id.clone(),
            harness_code: if harness.code.trim().is_empty() {
                harness.id.clone()
            } else {
                harness.code.clone()
            },
            lines,
        });
    }

    if preview.changes.is_empty() && !preview.references.is_empty() {
        preview.notes.push(
            "这次改动不影响已用到它的物料清单用量或缺口（名称/备注等展示字段除外）".into(),
        );
    }
    if preview.references.is_empty() {
        preview.notes.push("当前项目没有线束引用这条物料".into());
    }
    preview
}

/// 删除物料前的完整影响：直接引用（护套型号）+ BOM 推导使用（端子/防水栓/盲堵）。
///
/// 旧版只扫了 `Connector.model`，删一个端子时界面会显示「没有影响」；现在把 BOM
/// 推导出来的配件使用也扫进来，避免删完物料清单才发现端子 / 防水栓缺项。
pub fn part_impact_full(
    harnesses: &[Harness],
    library: &ConnectorLibrary,
    code: &str,
) -> Impact {
    let target = code.trim();
    let mut items = Vec::new();
    let mut target_name = target.to_string();
    if let Some(part) = library.get(target) {
        target_name = if part.name.trim().is_empty() {
            part.code.clone()
        } else {
            format!("{} · {}", part.code, part.name)
        };
    }
    for harness in harnesses {
        let harness_code = if harness.code.trim().is_empty() {
            harness.id.clone()
        } else {
            harness.code.clone()
        };
        for connector in &harness.connectors {
            if !eq_code(&connector.model, target) {
                continue;
            }
            items.push(ImpactItem {
                kind: "接插件".into(),
                level: ImpactLevel::Broken,
                place: format!("{harness_code} · {}", connector_label(connector)),
                detail: "型号引用了这个护套物料，删了物料清单算不出护套".into(),
            });
        }
        let bom = bom_of_harness(harness, library);
        for material in &bom.materials {
            if material.kind == "导线" || material.kind == "护套" {
                continue;
            }
            if !eq_code(&material.code, target) {
                continue;
            }
            let place = if material.used_in.is_empty() {
                harness_code.clone()
            } else {
                format!("{harness_code} · {}", material.used_in.join("、"))
            };
            items.push(ImpactItem {
                kind: "物料清单".into(),
                level: ImpactLevel::Broken,
                place,
                detail: format!(
                    "BOM 按孔位推导用到{} {}（{} 件），删了物料清单会缺项 / 缺口变多",
                    material.kind, material.code, material.qty
                ),
            });
        }
    }
    Impact {
        target: target_name,
        items,
    }
}
