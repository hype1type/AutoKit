//! 变更影响：删之前先看「谁在用着它」（§18）。
//!
//! 为什么要有这一层：删接插件、删器件、删接插件库条目都是**一句话就能点下去**的操作，
//! 而它们留下的坑在别处 —— 导线还画着、头没了；配对件指向一条不存在的线束；
//! 物料清单按型号算不出护套。这些错在删除的当下看不见，等到打印图纸才发现。
//!
//! 只做**查询**，不做拦截：删不删由人定（有时候就是要清场）。分两档说清楚：
//!
//! - [`ImpactLevel::Broken`]：删了在别处留断引用，后面某个页面会报红；
//! - [`ImpactLevel::Lost`]：不留断引用，但这份数据跟着消失（孔位、走向树）。
//!
//! 两档必须分开：混成一句「有 5 处影响」，人分不出哪几处是自己要收拾的。

use super::*;

/// 一条影响的严重程度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImpactLevel {
    /// 删了会在别处留下断引用：导线指向不存在的接插件、配对件悬空、孔位没主。
    Broken,
    /// 不留断引用，但这块数据跟着消失。
    Lost,
}

impl ImpactLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Broken => "断引用",
            Self::Lost => "一起没了",
        }
    }
}

/// 一条影响。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImpactItem {
    /// 受牵连的东西：导线 / 配对件 / 走向节点 / 孔位 / 接插件 / 线束。
    pub kind: String,
    pub level: ImpactLevel,
    /// 在哪儿（`HX-0101 · HX-0101.C03`）。
    pub place: String,
    /// 一句话说清会怎么样。
    pub detail: String,
}

/// 一次查询的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Impact {
    /// 被删的那个东西的显示名。
    pub target: String,
    pub items: Vec<ImpactItem>,
}

impl Impact {
    /// 会留断引用的条数 —— 界面上要单独说，不能和「一起没了」加在一起。
    pub fn broken_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| item.level == ImpactLevel::Broken)
            .count()
    }

    /// 一处影响都没有：可以放心删。
    pub fn is_clear(&self) -> bool {
        self.items.is_empty()
    }
}

/// 接插件被谁用着：导线 / 配对件 / 走向节点 / 孔位。
///
/// `catalog` 必须是**全库**的（跨线束的配对件也指向它）；`harness` 取草稿对应的
/// 那条线束 —— 走向节点只有它自己有。
pub fn connector_impact(harness: &Harness, catalog: &MateCatalog, connector: &str) -> Impact {
    let id = connector.trim();
    let mut items = Vec::new();
    let label = |harness_id: &str, cid: &str| -> String {
        catalog
            .get(harness_id, cid)
            .map(MateEntry::label)
            .unwrap_or_else(|| cid.to_string())
    };

    // 导线：一端挂着它，删了就是「线还画着、头没了」。导线是逐个存盘的，
    // 只读得到磁盘上那份 —— 草稿里刚加的导线还没落盘，也就不存在。
    for wire in catalog.wires_of(&harness.id) {
        let from = wire.from_connector.trim() == id;
        let to = wire.to_connector.trim() == id;
        if !from && !to {
            continue;
        }
        let no = if wire.no.trim().is_empty() {
            wire.id.as_str()
        } else {
            wire.no.as_str()
        };
        items.push(ImpactItem {
            kind: "导线".into(),
            level: ImpactLevel::Broken,
            place: format!("{} · {}", harness.code, no),
            detail: format!(
                "{}:{} → {}:{}",
                label(&harness.id, &wire.from_connector),
                wire.from_pin,
                label(&harness.id, &wire.to_connector),
                wire.to_pin
            ),
        });
    }

    // 配对件：**别的线束也指得到它**，这是最容易漏的一类 —— 删完本束一身干净，
    // 另一条线束的连接分区红一片。
    for entry in catalog.all() {
        if entry.harness_id == harness.id && entry.id == id {
            continue;
        }
        let Some((mate_harness, mate_connector)) = parse_mate(&entry.mate) else {
            continue;
        };
        if mate_harness != harness.id || mate_connector != id {
            continue;
        }
        items.push(ImpactItem {
            kind: "配对件".into(),
            level: ImpactLevel::Broken,
            place: format!("{} · {}", entry.harness_code, entry.label()),
            detail: "配对到它，删了就悬空".into(),
        });
    }

    // 走向节点：节点还在树上，接插件没了 —— 这个节点永远等不到孔位表。
    for node in &harness.nodes {
        if NodeKind::parse(&node.kind) != NodeKind::Connector || node.connector.trim() != id {
            continue;
        }
        let name = if node.name.trim().is_empty() {
            node.id.as_str()
        } else {
            node.name.as_str()
        };
        items.push(ImpactItem {
            kind: "走向节点".into(),
            level: ImpactLevel::Broken,
            place: format!("{} · {}", harness.code, name),
            detail: "树上挂着它，删了节点没有接插件".into(),
        });
    }

    // 孔位：跟着删（文件不会再被读），填过的信号名就没了。
    let filled = catalog
        .pins_of(&harness.id, id)
        .iter()
        .filter(|pin| !pin.signal.trim().is_empty())
        .count();
    if filled > 0 {
        items.push(ImpactItem {
            kind: "孔位".into(),
            level: ImpactLevel::Lost,
            place: format!("{} · {}", harness.code, label(&harness.id, id)),
            detail: format!("{filled} 个孔填了信号名，孔位表会跟着删掉"),
        });
    }

    Impact {
        target: label(&harness.id, id),
        items,
    }
}

/// 器件被哪些接插件挂着。器件是跨线束的，所以要全库扫。
pub fn device_impact(catalog: &MateCatalog, device: &Device) -> Impact {
    let mut items = Vec::new();
    for entry in catalog.all() {
        if entry.device_id.trim() != device.id {
            continue;
        }
        items.push(ImpactItem {
            kind: "接插件".into(),
            level: ImpactLevel::Broken,
            place: format!("{} · {}", entry.harness_code, entry.label()),
            detail: "挂着这个器件，删了它就变成「没挂器件」".into(),
        });
    }
    let name = if device.tag.trim().is_empty() {
        device.id.clone()
    } else {
        format!("{} {}", device.tag, device.name)
    };
    Impact {
        target: name,
        items,
    }
}

/// 器件被删除时在别处留下的断引用：除孔位绑定外，还包括显式逻辑导线、
/// 保险丝 / 配电盒馈电的结构化上游端口引用。
pub fn device_impact_full(
    catalog: &MateCatalog,
    device: &Device,
    wires: &[LogicalWire],
    fuses: &[Fuse],
    boxes: &[DistributionBox],
) -> Impact {
    let mut impact = device_impact(catalog, device);
    let id = device.id.as_str();
    for wire in wires {
        if wire.from_device.trim() != id && wire.to_device.trim() != id {
            continue;
        }
        let side = if wire.from_device.trim() == id {
            format!("{}:{}", device.tag.trim(), wire.from_port)
        } else {
            format!("{}:{}", device.tag.trim(), wire.to_port)
        };
        impact.items.push(ImpactItem {
            kind: "逻辑导线".into(),
            level: ImpactLevel::Broken,
            place: wire.label(),
            detail: format!("端点引用了器件端口 {side}，删了就悬空"),
        });
    }
    let mut add_upstream = |raw: &str, owner: String| {
        let Some((device_id, port_id)) = split_port_ref(raw) else {
            return;
        };
        if device_id != id {
            return;
        }
        impact.items.push(ImpactItem {
            kind: "上游端口".into(),
            level: ImpactLevel::Broken,
            place: owner,
            detail: format!(
                "上游端口引用 {}:{port_id}，删了电源链路就断了",
                device.tag.trim()
            ),
        });
    };
    for fuse in fuses {
        add_upstream(&fuse.upstream_port, format!("保险丝 {}", fuse_label(fuse)));
    }
    for item in boxes {
        for feed in &item.feeds {
            add_upstream(
                &feed.upstream_port,
                format!("配电盒 {} · 馈电 {}", item.code, feed.code),
            );
        }
    }
    impact
}

/// 整条线束删掉（进回收站）会牵动谁。
pub fn harness_impact(harness: &Harness, catalog: &MateCatalog) -> Impact {
    let mut items = Vec::new();

    // 别的线束配到本束的接插件：删完整条线束一身干净，对端红一片。
    for entry in catalog.all() {
        if entry.harness_id == harness.id {
            continue;
        }
        let Some((mate_harness, _)) = parse_mate(&entry.mate) else {
            continue;
        };
        if mate_harness != harness.id {
            continue;
        }
        items.push(ImpactItem {
            kind: "配对件".into(),
            level: ImpactLevel::Broken,
            place: format!("{} · {}", entry.harness_code, entry.label()),
            detail: "配对到本线束的接插件，线束删了它就悬空".into(),
        });
    }

    let wires = catalog.wires_of(&harness.id).len();
    let nodes = harness.nodes.len();
    let filled = harness
        .connectors
        .iter()
        .map(|connector| {
            catalog
                .pins_of(&harness.id, &connector.id)
                .iter()
                .filter(|pin| !pin.signal.trim().is_empty())
                .count()
        })
        .sum::<usize>();
    if !harness.connectors.is_empty() || wires > 0 || nodes > 0 || filled > 0 {
        items.push(ImpactItem {
            kind: "线束内容".into(),
            level: ImpactLevel::Lost,
            place: harness.code.clone(),
            detail: format!(
                "{} 个接插件、{wires} 根导线、{nodes} 个走向节点、{filled} 个填过的孔一起进回收站",
                harness.connectors.len()
            ),
        });
    }

    Impact {
        target: harness.code.clone(),
        items,
    }
}

/// 接插件库里的件被谁引用了型号。**只认 `型号`**：BOM 按型号反查护套，
/// 型号指向一条不存在的件，物料清单直接少算一组。
pub fn part_impact(code: &str, catalog: &MateCatalog) -> Impact {
    let target = code.trim();
    let mut items = Vec::new();
    for entry in catalog.all() {
        if !same_code(&entry.model, target) {
            continue;
        }
        items.push(ImpactItem {
            kind: "接插件".into(),
            level: ImpactLevel::Broken,
            place: format!("{} · {}", entry.harness_code, entry.label()),
            detail: format!("型号是 {}，删了物料清单算不出护套", entry.model),
        });
    }
    Impact {
        target: target.to_string(),
        items,
    }
}

/// 件号比较：忽略大小写与首尾空格（`dj7021` 和 `DJ7021` 是同一个件）。
fn same_code(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

#[cfg(test)]
#[path = "impact_tests.rs"]
mod tests;
