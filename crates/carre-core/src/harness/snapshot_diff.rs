//! 两份整束快照的结构化差异。
//!
//! 只做「读两份数据 → 列出哪一条新增 / 删除 / 改了哪几格」的纯计算，
//! 不读盘、不碰界面。顺序按左版本的原始顺序走，右版本多出来的追加在后面 ——
//! 人看对比时最关心的是「我原来那条现在怎么样了」。

use serde::Serialize;

use super::*;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffField {
    pub field: String,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffRow {
    /// `added` / `removed` / `changed`
    pub change: String,
    pub label: String,
    /// 新增 / 删除时的一句摘要；修改时为空。
    pub note: String,
    /// 修改时的逐字段差异（只列改过的字段）。
    pub fields: Vec<DiffField>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffSection {
    pub key: String,
    pub title: String,
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    pub rows: Vec<DiffRow>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessDiff {
    pub left: HarnessVersionInfo,
    pub right: HarnessVersionInfo,
    pub total_changes: usize,
    pub sections: Vec<DiffSection>,
}

struct Entity {
    key: String,
    label: String,
    summary: String,
    fields: Vec<(String, String)>,
}

impl HarnessVersion {
    /// 和另一份快照比较（`self` 是旧的一端，`other` 是新的一端）。
    pub fn diff(&self, other: &HarnessVersion) -> HarnessDiff {
        let mut sections = Vec::new();
        if let Some(section) = diff_meta(&self.meta, &other.meta) {
            sections.push(section);
        }
        push_section(
            &mut sections,
            "connectors",
            "接插件",
            diff_entities(connector_entities(self), connector_entities(other)),
        );
        push_section(
            &mut sections,
            "pins",
            "孔位",
            diff_entities(pin_entities(self), pin_entities(other)),
        );
        push_section(
            &mut sections,
            "wires",
            "导线",
            diff_entities(wire_entities(self), wire_entities(other)),
        );
        push_section(
            &mut sections,
            "nodes",
            "走向节点",
            diff_entities(node_entities(self), node_entities(other)),
        );
        push_section(
            &mut sections,
            "segments",
            "分支段",
            diff_entities(segment_entities(self), segment_entities(other)),
        );
        push_section(
            &mut sections,
            "groups",
            "线组",
            diff_entities(group_entities(self), group_entities(other)),
        );
        let total_changes = sections
            .iter()
            .map(|item| item.added + item.removed + item.changed)
            .sum();
        HarnessDiff {
            left: HarnessVersionInfo::of(self),
            right: HarnessVersionInfo::of(other),
            total_changes,
            sections,
        }
    }
}

fn push_section(out: &mut Vec<DiffSection>, key: &str, title: &str, section: DiffSection) {
    if section.added + section.removed + section.changed > 0 {
        out.push(DiffSection {
            key: key.to_string(),
            title: title.to_string(),
            ..section
        });
    }
}

fn diff_meta(left: &Harness, right: &Harness) -> Option<DiffSection> {
    let pairs = [
        ("线束号", left.code.clone(), right.code.clone()),
        ("名称", left.name.clone(), right.name.clone()),
        ("备注", left.remark.clone(), right.remark.clone()),
        ("图号", left.drawings.join("、"), right.drawings.join("、")),
    ];
    let fields: Vec<DiffField> = pairs
        .into_iter()
        .filter(|(_, before, after)| before != after)
        .map(|(field, before, after)| DiffField {
            field: field.to_string(),
            before: dash(&before),
            after: dash(&after),
        })
        .collect();
    if fields.is_empty() {
        return None;
    }
    Some(DiffSection {
        key: "meta".to_string(),
        title: "基本信息".to_string(),
        added: 0,
        removed: 0,
        changed: 1,
        rows: vec![DiffRow {
            change: "changed".to_string(),
            label: "线束信息".to_string(),
            note: String::new(),
            fields,
        }],
    })
}

fn diff_entities(left: Vec<Entity>, right: Vec<Entity>) -> DiffSection {
    let mut section = DiffSection {
        key: String::new(),
        title: String::new(),
        added: 0,
        removed: 0,
        changed: 0,
        rows: Vec::new(),
    };
    let right_map: std::collections::HashMap<&str, &Entity> =
        right.iter().map(|item| (item.key.as_str(), item)).collect();
    let left_keys: std::collections::HashSet<&str> =
        left.iter().map(|item| item.key.as_str()).collect();

    for old in &left {
        match right_map.get(old.key.as_str()) {
            None => {
                section.removed += 1;
                section.rows.push(DiffRow {
                    change: "removed".to_string(),
                    label: old.label.clone(),
                    note: old.summary.clone(),
                    fields: Vec::new(),
                });
            }
            Some(new) => {
                let fields: Vec<DiffField> = old
                    .fields
                    .iter()
                    .filter_map(|(name, before)| {
                        let after = new
                            .fields
                            .iter()
                            .find(|(field, _)| field == name)
                            .map(|(_, value)| value.clone())
                            .unwrap_or_default();
                        (before != &after).then(|| DiffField {
                            field: name.clone(),
                            before: dash(before),
                            after: dash(&after),
                        })
                    })
                    .collect();
                if !fields.is_empty() {
                    section.changed += 1;
                    section.rows.push(DiffRow {
                        change: "changed".to_string(),
                        label: new.label.clone(),
                        note: String::new(),
                        fields,
                    });
                }
            }
        }
    }
    for new in &right {
        if left_keys.contains(new.key.as_str()) {
            continue;
        }
        section.added += 1;
        section.rows.push(DiffRow {
            change: "added".to_string(),
            label: new.label.clone(),
            note: new.summary.clone(),
            fields: Vec::new(),
        });
    }
    section
}

fn entity(
    key: impl Into<String>,
    label: String,
    summary: String,
    fields: Vec<(&str, String)>,
) -> Entity {
    Entity {
        key: key.into(),
        label,
        summary,
        fields: fields
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
    }
}

// ───────────────────────────── 各区块 ─────────────────────────────

fn connector_entities(version: &HarnessVersion) -> Vec<Entity> {
    version
        .meta
        .connectors
        .iter()
        .map(|connector| {
            let label = match (connector.code.trim(), connector.name.trim()) {
                ("", "") => connector.id.clone(),
                (code, "") => code.to_string(),
                ("", name) => format!("{}（{name}）", connector.id),
                (code, name) => format!("{code}（{name}）"),
            };
            let summary = format!(
                "{} · {}孔 · {}",
                dash(&connector.model),
                connector.cavities,
                dash(&connector.role)
            );
            entity(
                connector.id.clone(),
                label,
                summary,
                vec![
                    ("编号", connector.code.clone()),
                    ("名称", connector.name.clone()),
                    ("角色", connector.role.clone()),
                    ("型号", connector.model.clone()),
                    ("孔数", connector.cavities.to_string()),
                    ("所属器件", connector.device_id.clone()),
                    ("配对件", connector.mate.clone()),
                    ("孔号映射", connector.pin_map.clone()),
                    ("所在图页", connector.sheets.join("、")),
                    ("备注", connector.remark.clone()),
                ],
            )
        })
        .collect()
}

fn pin_entities(version: &HarnessVersion) -> Vec<Entity> {
    let mut out = Vec::new();
    for set in &version.pins {
        for (config, pins) in &set.configs {
            for pin in pins {
                let conn = connector_label(version, &set.connector);
                let pin_label = if config.as_str() == PinSet::DEFAULT_CONFIG {
                    format!("{}号孔", pin.no)
                } else {
                    format!("{config} · {}号孔", pin.no)
                };
                let summary = [
                    dash(&pin.state),
                    dash(&pin.signal),
                    dash(&pin.desc),
                    mm2(pin.wire),
                    amp(pin.current_ma),
                ]
                .into_iter()
                .filter(|text| text != "—")
                .collect::<Vec<_>>()
                .join(" · ");
                out.push(entity(
                    format!("{}|{}|{}", set.connector, config, pin.no),
                    format!("{conn} · {pin_label}"),
                    summary,
                    vec![
                        ("状态", pin.state.clone()),
                        ("信号名", pin.signal.clone()),
                        ("代号", pin.code.clone()),
                        ("功能", pin.desc.clone()),
                        ("描述来源", pin.desc_src.clone()),
                        ("类型", pin.kind.clone()),
                        ("方向", pin.dir.clone()),
                        ("额定电流", amp(pin.current_ma)),
                        ("线径", mm2(pin.wire)),
                        ("端子系列", pin.terminal.clone()),
                        ("保险丝", pin.fuse.clone()),
                        ("接地点", pin.ground.clone()),
                        ("备注", pin.remark.clone()),
                    ],
                ));
            }
        }
    }
    out
}

fn wire_entities(version: &HarnessVersion) -> Vec<Entity> {
    version
        .wires
        .iter()
        .map(|wire| {
            let from = endpoint(
                version,
                &wire.from_connector,
                &wire.from_pin,
                &wire.from_node,
            );
            let to = endpoint(version, &wire.to_connector, &wire.to_pin, &wire.to_node);
            let no = if wire.no.trim().is_empty() {
                format!("（未编号 {}）", wire.id)
            } else {
                wire.no.clone()
            };
            let summary = format!(
                "{from} → {to} · {} · {}{} · {} {}",
                mm2(wire.wire),
                dash(&wire.color),
                if wire.color2.trim().is_empty() {
                    String::new()
                } else {
                    format!("/{}", wire.color2.trim())
                },
                length(wire.length_mm),
                dash(&wire.length_src),
            );
            entity(
                if wire.id.trim().is_empty() {
                    format!("no:{}", wire.no)
                } else {
                    wire.id.clone()
                },
                no,
                summary,
                vec![
                    ("线号", wire.no.clone()),
                    ("起点", from.clone()),
                    ("终点", to.clone()),
                    ("线径", mm2(wire.wire)),
                    ("主色", wire.color.clone()),
                    ("条色", wire.color2.clone()),
                    ("长度", length(wire.length_mm)),
                    ("长度来源", wire.length_src.clone()),
                    ("线组", group_label(version, &wire.group)),
                    ("经过分支", wire.segments.join("、")),
                    ("备注", wire.remark.clone()),
                ],
            )
        })
        .collect()
}

fn node_entities(version: &HarnessVersion) -> Vec<Entity> {
    version
        .meta
        .nodes
        .iter()
        .map(|node| {
            let title = if node.name.trim().is_empty() {
                node.id.clone()
            } else {
                format!("{} · {}", dash(&node.name), node.id)
            };
            let summary = format!(
                "{} · {}{}",
                dash(&node.kind),
                if node.connector.trim().is_empty() {
                    String::new()
                } else {
                    format!("{} · ", connector_label(version, &node.connector))
                },
                dash(&node.remark),
            );
            entity(
                node.id.clone(),
                format!("{} {}", dash(&node.kind), title),
                summary,
                vec![
                    ("类型", node.kind.clone()),
                    ("关联接插件", connector_label(version, &node.connector)),
                    ("名称", node.name.clone()),
                    ("备注", node.remark.clone()),
                    ("坐标", node.coord.clone()),
                ],
            )
        })
        .collect()
}

fn segment_entities(version: &HarnessVersion) -> Vec<Entity> {
    version
        .meta
        .segments
        .iter()
        .map(|segment| {
            let from = node_label(version, &segment.from);
            let to = node_label(version, &segment.to);
            let summary = format!(
                "{from} → {to} · {} · {}",
                length(segment.length_mm),
                dash(&segment.length_src)
            );
            entity(
                segment.id.clone(),
                segment.id.clone(),
                summary,
                vec![
                    ("起点", from.clone()),
                    ("终点", to.clone()),
                    ("长度", length(segment.length_mm)),
                    ("长度来源", segment.length_src.clone()),
                    ("包扎方式", segment.wrap.clone()),
                    ("方向", segment.dir.clone()),
                ],
            )
        })
        .collect()
}

fn group_entities(version: &HarnessVersion) -> Vec<Entity> {
    version
        .meta
        .groups
        .iter()
        .map(|group| {
            let label = [group.code.trim(), group.name.trim()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let label = if label.is_empty() {
                group.id.clone()
            } else {
                label
            };
            let summary = format!(
                "{} · 节距 {} · {}",
                dash(&group.kind),
                length(group.pitch_mm),
                dash(&group.shield)
            );
            entity(
                group.id.clone(),
                label,
                summary,
                vec![
                    ("组号", group.code.clone()),
                    ("名称", group.name.clone()),
                    ("类型", group.kind.clone()),
                    ("节距", length(group.pitch_mm)),
                    ("屏蔽方式", group.shield.clone()),
                    ("引出线", group.drain.clone()),
                    ("备注", group.remark.clone()),
                ],
            )
        })
        .collect()
}

// ───────────────────────────── 文案小工具 ─────────────────────────────

fn dash(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        "—".to_string()
    } else {
        text.to_string()
    }
}

fn mm2(value: Option<u32>) -> String {
    match value {
        None => "—".to_string(),
        Some(value) => {
            let whole = value / 100;
            let frac = value % 100;
            if frac == 0 {
                format!("{whole} mm²")
            } else if frac % 10 == 0 {
                format!("{whole}.{} mm²", frac / 10)
            } else {
                format!("{whole}.{frac:02} mm²")
            }
        }
    }
}

fn length(value: Option<u32>) -> String {
    value
        .map(|mm| format!("{mm} mm"))
        .unwrap_or_else(|| "—".to_string())
}

fn amp(value: Option<u32>) -> String {
    match value {
        None => "—".to_string(),
        Some(ma) if ma % 1000 == 0 => format!("{} A", ma / 1000),
        Some(ma) => format!("{:.2} A", ma as f64 / 1000.0),
    }
}

fn connector_label(version: &HarnessVersion, id: &str) -> String {
    if id.trim().is_empty() {
        return "—".to_string();
    }
    match version.meta.connector(id) {
        None => id.to_string(),
        Some(connector) => {
            let base = if connector.code.trim().is_empty() {
                connector.id.clone()
            } else {
                connector.code.clone()
            };
            if connector.name.trim().is_empty() {
                base
            } else {
                format!("{base}（{}）", connector.name.trim())
            }
        }
    }
}

fn node_label(version: &HarnessVersion, id: &str) -> String {
    if id.trim().is_empty() {
        return "—".to_string();
    }
    match version.meta.nodes.iter().find(|node| node.id == id) {
        None => id.to_string(),
        Some(node) => {
            if node.name.trim().is_empty() {
                format!("{} {id}", dash(&node.kind))
            } else {
                format!("{} {}（{id}）", dash(&node.kind), node.name.trim())
            }
        }
    }
}

fn endpoint(version: &HarnessVersion, connector: &str, pin: &str, node: &str) -> String {
    if !node.trim().is_empty() {
        if let Some(label) = external_endpoint_label(node.trim()) {
            return label;
        }
        return format!("并接点 {}", node_label(version, node));
    }
    if connector.trim().is_empty() {
        return "—".to_string();
    }
    let pin_text = if pin.trim().is_empty() {
        "?".to_string()
    } else {
        format!("{}号孔", pin.trim())
    };
    format!("{} · {pin_text}", connector_label(version, connector))
}

fn group_label(version: &HarnessVersion, id: &str) -> String {
    if id.trim().is_empty() {
        return "—".to_string();
    }
    match version.meta.groups.iter().find(|group| group.id == id) {
        None => id.to_string(),
        Some(group) => {
            let title = [group.code.trim(), group.name.trim()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            if title.is_empty() {
                id.to_string()
            } else {
                format!("{title}（{id}）")
            }
        }
    }
}
