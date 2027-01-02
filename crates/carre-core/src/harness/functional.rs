//! 2.2 功能级表达：继电器 / 开关 / 配电盒。
//!
//! - 器件上的 `DeviceFunctional`：描述「对外端口 → 内部怎么通」，不画内部电路；
//! - `DistributionBox`：配电盒 / 保险丝盒的盒体与上游；
//! - 孔上的 `device_id` / `device_port`：把接插件孔绑到器件功能端口；
//! - 校验只报会让回路自相矛盾的错（端口悬空 / 联动不完整 / 档位引用了不存在的端口）。

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::types::{Device, Fuse, GroundPoint};

/// 器件功能类型。空串 = 未定义（按黑盒处理）。
///
/// 接插件代表物理线束接口，不在这里重复建模；搭铁点作为独立器件功能类型
/// （`ground`）与 `GroundPoint` 绑定，和保险丝 `fuse` 保持同一套模型。
pub const FUNCTIONAL_KINDS: [&str; 15] = [
    "relay", "switch", "fuseBox", "fuse", "ground", "load", "motor", "lamp", "horn", "heater",
    "valve", "source", "module", "sensor", "diode",
];

/// 器件的一个对外功能端口（不随接插件孔号变化）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FunctionalPort {
    /// 端口代号（同一器件内唯一，如 `86` / `30` / `87`）。
    pub id: String,
    /// 显示名（线圈 + / 公共端 / 常开）。
    pub name: String,
    /// 角色：coil+ / coil- / common / no / nc / in / out / supply / load。
    pub role: String,
    /// 仅 `fuseBox` 使用：这个对外端口落在绑定配电盒的哪个槽位（正整数，空 = 未指定）。
    ///
    /// 槽位级的物理含义：接插件导线经该端口进盒、落到这个槽位的保险丝上；
    /// 一只盒体里同一槽位只能被一个端口绑定。
    pub slot: String,
}

/// 继电器：一个线圈驱动一组触点（common 接 no 或 nc）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RelayLink {
    pub id: String,
    /// 线圈两端（端口 id）。
    pub coil_a: String,
    pub coil_b: String,
    /// 公共端 / 常开 / 常闭（端口 id，可空）。
    pub common: String,
    pub no: String,
    pub nc: String,
}

/// 开关的一个档位：这一档里哪些端口互相导通。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SwitchPosition {
    pub id: String,
    pub name: String,
    /// 本档导通的端口 id 对（[a, b]）。
    pub closed: Vec<[String; 2]>,
}

/// 器件功能定义（存在器件记录的「功能定义」里）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DeviceFunctional {
    /// `FUNCTIONAL_KINDS` 里的值，空 = 未定义。
    pub kind: String,
    /// 仅 `fuseBox` 使用：绑定的配电盒 id（`power.json` 的 `DistributionBox.id`）。
    ///
    /// 一台器件最多绑定一只盒体，一只盒体也只能被一台器件绑定；绑定后原理图在
    /// 这台器件卡片上直接展开盒内馈电与保险丝，并可从盒卡片反跳回器件。
    pub box_id: String,
    /// 仅 `fuse` 使用：绑定的电源分配页保险丝 id（`Fuse.id`）。
    ///
    /// 绑定后这台器件代表那条真实保险丝（额定 / 上游 / 配电盒槽位以电源页为准），
    /// A3 图纸与泳道按这个 id 落到保险丝节点；空 = 仅原理图示意，不参与电源分配。
    pub fuse_id: String,
    /// 仅 `ground` 使用：绑定的电源分配页接地点 id（`GroundPoint.id`）。
    ///
    /// 绑定后这台器件代表那个真实搭铁点（位置 / 固定形式以电源页为准）；
    /// 空 = 仅原理图示意，不参与物理搭铁汇总。
    pub ground_id: String,
    pub ports: Vec<FunctionalPort>,
    pub links: Vec<RelayLink>,
    pub positions: Vec<SwitchPosition>,
}

impl DeviceFunctional {
    pub fn is_empty(&self) -> bool {
        self.kind.trim().is_empty()
            && self.box_id.trim().is_empty()
            && self.fuse_id.trim().is_empty()
            && self.ground_id.trim().is_empty()
            && self.ports.is_empty()
            && self.links.is_empty()
            && self.positions.is_empty()
    }

    /// 去空白 + 丢掉空端口，限制数量。返回是否发生了改动（调用方可据此决定是否写盘）。
    pub fn normalize(&mut self) -> bool {
        let before = self.clone();
        self.kind = self.kind.trim().to_string();
        self.box_id = self.box_id.trim().to_string();
        // 绑定只对配电盒有意义：换了别的类型就清掉，别把旧绑定带到无关器件上。
        if self.kind != "fuseBox" {
            self.box_id.clear();
        }
        self.fuse_id = self.fuse_id.trim().to_string();
        // 保险丝绑定只对 fuse 有意义：换了别的类型就清掉，别把旧绑定带到无关器件上。
        if self.kind != "fuse" {
            self.fuse_id.clear();
        }
        self.ground_id = self.ground_id.trim().to_string();
        if self.kind != "ground" {
            self.ground_id.clear();
        }
        self.ports.truncate(64);
        for port in &mut self.ports {
            port.id = port.id.trim().to_string();
            port.name = port.name.trim().to_string();
            port.role = port.role.trim().to_string();
            port.slot = port.slot.trim().to_string();
            // 槽位只对配电盒有意义：别的类型清掉，别把旧槽位带到无关器件上。
            if self.kind != "fuseBox" {
                port.slot.clear();
            }
        }
        self.ports.retain(|port| !port.id.is_empty());
        self.links.truncate(16);
        for link in &mut self.links {
            link.id = link.id.trim().to_string();
            link.coil_a = link.coil_a.trim().to_string();
            link.coil_b = link.coil_b.trim().to_string();
            link.common = link.common.trim().to_string();
            link.no = link.no.trim().to_string();
            link.nc = link.nc.trim().to_string();
        }
        self.positions.truncate(16);
        for position in &mut self.positions {
            position.id = position.id.trim().to_string();
            position.name = position.name.trim().to_string();
            position
                .closed
                .retain(|pair| !pair[0].trim().is_empty() && !pair[1].trim().is_empty());
            for pair in &mut position.closed {
                pair[0] = pair[0].trim().to_string();
                pair[1] = pair[1].trim().to_string();
            }
        }
        *self != before
    }

    /// 保存前校验：返回会挡保存的错误。空定义（未启用功能）永远合法。
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let kind = self.kind.trim();
        if kind.is_empty() {
            if !self.ports.is_empty()
                || !self.links.is_empty()
                || !self.positions.is_empty()
                || !self.fuse_id.trim().is_empty()
                || !self.ground_id.trim().is_empty()
            {
                out.push("填了功能端口 / 联动 / 绑定，但没选功能类型".to_string());
            }
            return out;
        }
        if !FUNCTIONAL_KINDS.contains(&kind) {
            out.push(format!("未知的功能类型：{kind}"));
            return out;
        }
        if !self.box_id.trim().is_empty() && kind != "fuseBox" {
            out.push(format!(
                "只有功能类型为「配电盒」的器件才能绑定配电盒，当前类型是 {}",
                kind
            ));
        }
        if !self.fuse_id.trim().is_empty() && kind != "fuse" {
            out.push(format!(
                "只有功能类型为「保险丝 / 熔断器」的器件才能绑定电源页保险丝，当前类型是 {}",
                kind
            ));
        }
        if !self.ground_id.trim().is_empty() && kind != "ground" {
            out.push(format!(
                "只有功能类型为「搭铁点」的器件才能绑定电源页接地点，当前类型是 {}",
                kind
            ));
        }
        if kind != "fuseBox" && self.ports.iter().any(|port| !port.slot.trim().is_empty()) {
            out.push("只有功能类型为「配电盒」的器件才能给端口绑定槽位".to_string());
        }
        let mut ids = BTreeSet::new();
        for port in &self.ports {
            if !ids.insert(port.id.as_str()) {
                out.push(format!("功能端口代号 {} 重复了", port.id));
            }
        }
        let has = |id: &str| ids.contains(id);
        match kind {
            "relay" => {
                if self.links.is_empty() {
                    out.push("继电器没有定义线圈 → 触点联动".to_string());
                }
                for (index, link) in self.links.iter().enumerate() {
                    let label = if link.id.is_empty() {
                        format!("第 {} 组联动", index + 1)
                    } else {
                        link.id.clone()
                    };
                    for (field, value, required) in [
                        ("线圈 A 端", &link.coil_a, true),
                        ("线圈 B 端", &link.coil_b, true),
                        ("公共端", &link.common, true),
                        ("常开端", &link.no, false),
                        ("常闭端", &link.nc, false),
                    ] {
                        if value.is_empty() {
                            if required {
                                out.push(format!("{label} 缺少{field}"));
                            }
                        } else if !has(value) {
                            out.push(format!("{label} 的{field} {value} 不在功能端口里"));
                        }
                    }
                    if link.no.is_empty() && link.nc.is_empty() {
                        out.push(format!("{label} 至少要有一个常开或常闭触点"));
                    }
                }
            }
            "switch" => {
                if self.positions.is_empty() {
                    out.push("开关没有定义任何档位".to_string());
                }
                let mut names = BTreeSet::new();
                for (index, position) in self.positions.iter().enumerate() {
                    let label = if position.name.is_empty() {
                        format!("第 {} 档", index + 1)
                    } else {
                        position.name.clone()
                    };
                    if !names.insert(label.clone()) {
                        out.push(format!("开关档位 {label} 重名了"));
                    }
                    // 「断开」档本来就没有导通对，允许为空
                    for pair in &position.closed {
                        for value in pair {
                            if !has(value) {
                                out.push(format!("开关档位 {label} 引用了不存在的端口 {value}"));
                            }
                        }
                        if pair[0] == pair[1] {
                            out.push(format!(
                                "开关档位 {label} 有一对端口自己连自己：{}",
                                pair[0]
                            ));
                        }
                    }
                }
            }
            "fuseBox" => {
                if self.ports.is_empty() {
                    out.push("配电盒功能至少需要一个输入 / 输出端口".to_string());
                }
                let mut slots: BTreeSet<u32> = BTreeSet::new();
                for port in &self.ports {
                    let slot = port.slot.trim();
                    if slot.is_empty() {
                        continue;
                    }
                    if self.box_id.trim().is_empty() {
                        out.push(format!(
                            "端口 {} 绑定了槽位 {slot}，但还没绑定配电盒",
                            port.id
                        ));
                        continue;
                    }
                    match slot.parse::<u32>() {
                        Ok(number) if number >= 1 => {
                            if !slots.insert(number) {
                                out.push(format!("槽位 {number} 被多个端口重复绑定"));
                            }
                        }
                        _ => out.push(format!(
                            "端口 {} 的槽位 {slot} 不是正整数槽位号",
                            port.id
                        )),
                    }
                }
            }
            "fuse" => {
                if self.ports.len() < 2 {
                    out.push("保险丝功能至少需要输入、输出两个端口".to_string());
                }
            }
            "ground" => {
                if self.ports.is_empty() {
                    out.push("搭铁功能至少需要一个接地端口".to_string());
                } else if !self.ports.iter().any(|port| port.role.trim() == "ground") {
                    out.push("搭铁功能至少需要一个角色为「地 / 搭铁」的端口".to_string());
                }
            }
            "diode" => {
                if self.ports.len() < 2 {
                    out.push("二极管功能至少需要阳极、阴极两个端口".to_string());
                }
            }
            "source" => {
                if self.ports.is_empty() {
                    out.push("电源功能至少需要一个对外端口".to_string());
                }
            }
            "module" => {
                if self.ports.is_empty() {
                    out.push("控制器 / 模块功能至少需要一个端口".to_string());
                }
            }
            "sensor" => {
                if self.ports.is_empty() {
                    out.push("传感器功能至少需要一个端口（供电 / 地 / 信号）".to_string());
                }
            }
            "load" | "motor" | "lamp" | "horn" | "heater" | "valve" => {
                if self.ports.is_empty() {
                    out.push("负载功能至少需要一个对外端口".to_string());
                }
            }
            _ => {}
        }
        out
    }

    /// 端口 id → 端口（用于校验孔位绑定）。
    pub fn port(&self, id: &str) -> Option<&FunctionalPort> {
        self.ports.iter().find(|port| port.id == id.trim())
    }
}

/// 配电盒的一路盒内馈电 / 虚拟母线。
///
/// 同一只保险丝盒里常有多路进线（`BAT` / `IG` / `ACC` 各一路），它们**不能并成
/// 一根母线**。`code` 是盒内唯一的馈电代号，保险丝用 `Fuse.feed` 引用它；
/// `upstream` 是这一路电从哪来（常量、保险丝或上游盒体）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BoxFeed {
    /// 馈电代号（盒内唯一，如 `BAT` / `IG` / `ACC`）。
    pub code: String,
    /// 上游来源：`BAT` / `IG` / `ACC`、上游保险丝 id，或上游配电盒 id。
    pub upstream: String,
    /// 结构化上游端口引用（`器件id:端口id`）；填了优先于 `upstream`。
    pub upstream_port: String,
    /// 这一路馈电 / 母线的额定电流（mA）；`None` = 未填，不判过载。
    pub rating_ma: Option<u32>,
}

impl BoxFeed {
    pub fn normalize(&mut self) {
        self.code = self.code.trim().to_string();
        self.upstream = self.upstream.trim().to_string();
        self.upstream_port = self.upstream_port.trim().to_string();
    }
}

/// 配电盒 / 保险丝盒（`power.json` 的「配电盒」）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DistributionBox {
    /// 内部 id（`box-0001`），永不改。
    pub id: String,
    /// 盒体代号（`IP-1` / `E/R-B`）。
    pub code: String,
    /// 名称（仪表板保险丝盒）。
    pub name: String,
    /// 旧版单路进线：`BAT` / `IG` / `ACC` 或上游保险丝 / 配电盒 id。
    ///
    /// 只为了让老数据 / 老版本软件还能读。新版以 `feeds` 为准；`feeds` 为空时
    /// 把 `supply` 当作唯一一路馈电（`effective_feeds`）。
    pub supply: String,
    /// 多路盒内馈电 / 虚拟母线。空 = 老数据，按 `supply` 合成一路。
    pub feeds: Vec<BoxFeed>,
    /// 槽位总数（如 10 槽的盒体填 10）；`0` = 未设置，不枚举空槽。
    /// 槽位号是 1..=slot_count 的数字，落在这之外算越界（挡保存）。
    pub slot_count: u32,
    pub remark: String,
}

impl DistributionBox {
    pub fn normalize(&mut self) {
        self.id = self.id.trim().to_string();
        self.code = self.code.trim().to_string();
        self.name = self.name.trim().to_string();
        self.supply = self.supply.trim().to_string();
        self.remark = self.remark.trim().to_string();
        for feed in &mut self.feeds {
            feed.normalize();
        }
        // 有 feeds 时把旧的单路 `supply` 同步成第一路的上游，老版本读到的至少不是空。
        if let Some(first) = self.effective_feeds().into_iter().next() {
            if !self.feeds.is_empty() {
                self.supply = if first.upstream.is_empty() {
                    first.code
                } else {
                    first.upstream
                };
            }
        }
    }

    /// 真正生效的馈电列表：显式 `feeds` 优先；老数据没写 `feeds` 时把 `supply`
    /// 合成唯一一路 `{ code: supply, upstream: supply }`。
    pub fn effective_feeds(&self) -> Vec<BoxFeed> {
        let feeds: Vec<BoxFeed> = self
            .feeds
            .iter()
            .filter(|feed| !feed.code.trim().is_empty() || !feed.upstream.trim().is_empty())
            .map(|feed| {
                let mut feed = feed.clone();
                feed.normalize();
                feed
            })
            .collect();
        if !feeds.is_empty() {
            return feeds;
        }
        let legacy = self.supply.trim();
        if legacy.is_empty() {
            Vec::new()
        } else {
            vec![BoxFeed {
                code: legacy.to_string(),
                upstream: legacy.to_string(),
                upstream_port: String::new(),
                rating_ma: None,
            }]
        }
    }
}

/// 在盒内按代号找馈电（忽略大小写）。
pub fn find_box_feed(target: &DistributionBox, key: &str) -> Option<BoxFeed> {
    let key = key.trim();
    if key.is_empty() {
        return None;
    }
    target
        .effective_feeds()
        .into_iter()
        .find(|feed| feed.code.trim().eq_ignore_ascii_case(key))
}

/// 一条盒内保险丝解析到哪一路馈电 / 母线。
///
/// - 显式写了 `fuse.feed`：按馈电代号找；找不到就是没归属（不改绑）。
/// - 没写 `feed`：按 `fuse.upstream` 去匹配馈电的 `code` 或 `upstream`；匹配不到
///   或匹配到多路都不猜，返回 `None` —— 宁可提示，不能悄悄并到别的母线。
pub fn resolve_fuse_feed(fuse: &Fuse, boxes: &[DistributionBox]) -> Option<BoxFeed> {
    let box_id = fuse.box_id.trim();
    if box_id.is_empty() {
        return None;
    }
    let box_found = boxes.iter().find(|item| item.id == box_id)?;
    let feeds = box_found.effective_feeds();
    let explicit = fuse.feed.trim();
    if !explicit.is_empty() {
        return feeds
            .into_iter()
            .find(|feed| feed.code.eq_ignore_ascii_case(explicit));
    }
    let upstream = fuse.upstream.trim();
    if upstream.is_empty() {
        return if feeds.len() == 1 {
            feeds.into_iter().next()
        } else {
            None
        };
    }
    let mut matches: Vec<BoxFeed> = feeds
        .into_iter()
        .filter(|feed| {
            feed.code.eq_ignore_ascii_case(upstream)
                || (!feed.upstream.is_empty() && feed.upstream.eq_ignore_ascii_case(upstream))
        })
        .collect();
    if matches.len() == 1 {
        matches.pop()
    } else {
        None
    }
}

/// 多路馈电 / 盒内母线的**只提示**问题：保险丝没落进任何一路馈电、显式写的
/// 馈电不在盒里、馈电没填上游。
pub fn power_feed_notes(fuses: &[Fuse], boxes: &[DistributionBox]) -> Vec<String> {
    let mut out = Vec::new();
    for item in boxes {
        let code = item.code.trim();
        if code.is_empty() {
            continue;
        }
        for feed in item.effective_feeds() {
            if feed.upstream.is_empty() {
                out.push(format!(
                    "配电盒 {code} 的馈电 {} 没填上游：它从哪一路电来？",
                    if feed.code.is_empty() {
                        "（未命名）"
                    } else {
                        feed.code.trim()
                    }
                ));
            }
        }
    }
    for fuse in fuses {
        let box_id = fuse.box_id.trim();
        if box_id.is_empty() {
            continue;
        }
        let Some(box_found) = boxes.iter().find(|item| item.id == box_id) else {
            continue;
        };
        if resolve_fuse_feed(fuse, boxes).is_some() {
            continue;
        }
        let label = fuse.code.trim();
        let label = if label.is_empty() {
            fuse.id.trim()
        } else {
            label
        };
        let box_code = box_found.code.trim();
        let feeds: Vec<String> = box_found
            .effective_feeds()
            .into_iter()
            .map(|feed| feed.code)
            .filter(|code| !code.is_empty())
            .collect();
        let feed_text = if feeds.is_empty() {
            "还没有馈电".to_string()
        } else {
            format!("馈电列表是 {}", feeds.join(" / "))
        };
        let explicit = fuse.feed.trim();
        if !explicit.is_empty() {
            out.push(format!(
                "保险丝 {label} 指定的馈电 {explicit} 不在配电盒 {box_code} 里（{feed_text}）：保存后它不会并到任何母线"
            ));
        } else {
            let upstream = fuse.upstream.trim();
            let up_text = if upstream.is_empty() {
                "未填"
            } else {
                upstream
            };
            out.push(format!(
                "保险丝 {label} 在配电盒 {box_code} 里，上游 {up_text} 对不上任何馈电（{feed_text}）：补一路馈电或明确指定所属馈电，别让它悄悄并到别的母线上"
            ));
        }
    }
    out
}

/// 下一个配电盒 id（`box-0001`）。
pub fn next_box_id(boxes: &[DistributionBox]) -> String {
    let mut max = 0u32;
    for item in boxes {
        if let Some(rest) = item.id.strip_prefix("box-") {
            if let Ok(number) = rest.parse::<u32>() {
                max = max.max(number);
            }
        }
    }
    format!("box-{:04}", max + 1)
}

/// 一条保险丝装在哪个配电盒里：优先 `box_id`，老数据才按 `place` 对盒体编号。
fn box_owner_of_fuse<'a>(fuse: &Fuse, boxes: &'a [DistributionBox]) -> Option<&'a DistributionBox> {
    let box_id = fuse.box_id.trim();
    if !box_id.is_empty() {
        return boxes.iter().find(|item| item.id == box_id);
    }
    let place = fuse.place.trim();
    if place.is_empty() {
        return None;
    }
    boxes
        .iter()
        .find(|item| !item.code.trim().is_empty() && item.code.trim().eq_ignore_ascii_case(place))
}

/// 一路馈电的 `upstream` 最终挂到哪只盒子上；常量 / 独立保险丝 / 不存在返回 `None`。
fn feed_upstream_box_index(
    source: &str,
    fuses: &[Fuse],
    boxes: &[DistributionBox],
) -> Option<usize> {
    let key = source.trim();
    if key.is_empty() || super::is_constant_source(key) {
        return None;
    }
    if let Some(fuse) = super::find_fuse(fuses, key) {
        return box_owner_of_fuse(fuse, boxes)
            .and_then(|owner| boxes.iter().position(|b| b.id == owner.id));
    }
    boxes
        .iter()
        .position(|other| other.id == key || other.code.trim().eq_ignore_ascii_case(key))
}

/// 从 `cur` 沿「上游盒体 / 上游保险丝所属盒体」往上游走，能不能走回 `start`。
fn box_path_reaches(
    start: usize,
    cur: usize,
    path: &mut Vec<usize>,
    seen: &mut BTreeSet<usize>,
    fuses: &[Fuse],
    boxes: &[DistributionBox],
) -> bool {
    if cur == start {
        return true;
    }
    if !seen.insert(cur) {
        return false;
    }
    path.push(cur);
    for feed in boxes[cur].effective_feeds() {
        let Some(next) = feed_upstream_box_index(&feed.upstream, fuses, boxes) else {
            continue;
        };
        if box_path_reaches(start, next, path, seen, fuses, boxes) {
            return true;
        }
    }
    path.pop();
    seen.remove(&cur);
    false
}

/// 配电盒校验（挡保存）：编号必填且唯一、上游不能指向不存在的东西、不能自己供自己。
///
/// 盒内保险丝不能反过来给同一个盒子馈电（成环）；跨盒引用另一只盒子的保险丝或盒体
/// 是允许的，但整条「盒 → 盒」链路绕回自己同样拦住。
pub fn power_box_problems(fuses: &[Fuse], boxes: &[DistributionBox]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, item) in boxes.iter().enumerate() {
        let code = item.code.trim();
        if code.is_empty() {
            out.push("有一个配电盒没填编号：先给它盒体上的记号（IP-1）".to_string());
            continue;
        }
        if !seen.insert(code.to_lowercase()) {
            out.push(format!("配电盒编号 {code} 重复了"));
        }
        let feeds = item.effective_feeds();
        if !feeds.is_empty() {
            let mut feed_codes = BTreeSet::new();
            for feed in &feeds {
                let feed_code = feed.code.trim();
                let feed_label = if feed_code.is_empty() {
                    "（未命名馈电）".to_string()
                } else {
                    format!("的馈电 {feed_code}")
                };
                if feed_code.is_empty() {
                    out.push(format!(
                    "配电盒 {code} 有一路馈电没填代号：给它一个盒内唯一的记号（BAT / IG / ACC）"
                ));
                } else if !feed_codes.insert(feed_code.to_lowercase()) {
                    out.push(format!(
                    "配电盒 {code} 的馈电代号 {feed_code} 重复了：同盒内每一路母线必须有不同代号"
                ));
                }
                let supply = feed.upstream.trim();
                if supply.is_empty() || super::is_constant_source(supply) {
                    continue;
                }
                let fuse = super::find_fuse(fuses, supply);
                let box_ref = boxes.iter().position(|other| {
                    other.id == supply || other.code.trim().eq_ignore_ascii_case(supply)
                });
                if fuse.is_none() && box_ref.is_none() {
                    out.push(format!("配电盒 {code}{feed_label} 的上游 {supply} 不存在"));
                    continue;
                }
                if box_ref == Some(index) {
                    out.push(format!("配电盒 {code}{feed_label} 的上游指向了自己"));
                    continue;
                }
                if let Some(fuse) = fuse {
                    let belongs_here = box_owner_of_fuse(fuse, boxes)
                        .is_some_and(|owner| !owner.id.is_empty() && owner.id == item.id);
                    if belongs_here {
                        out.push(format!(
                            "配电盒 {code}{feed_label} 的上游 {} 属于这个盒体自身（盒内上游成环）",
                            fuse.code.trim()
                        ));
                        continue;
                    }
                }
                // 跨盒引用（无论指到上游盒体还是上游盒内的保险丝）允许，但不能绕回自己。
                if let Some(next) = feed_upstream_box_index(supply, fuses, boxes) {
                    if next == index {
                        out.push(format!(
                        "配电盒 {code}{feed_label} 的上游 {supply} 属于这个盒体自身（盒内上游成环）"
                    ));
                        continue;
                    }
                    let mut path = Vec::new();
                    let mut seen_boxes = BTreeSet::new();
                    if box_path_reaches(index, next, &mut path, &mut seen_boxes, fuses, boxes) {
                        let names: Vec<String> =
                            std::iter::once(code.to_string())
                                .chain(path.iter().filter_map(|&i| {
                                    boxes.get(i).map(|b| b.code.trim().to_string())
                                }))
                                .collect();
                        out.push(format!(
                            "配电盒 {code}{feed_label} 的上游经 {} 绕回了自己（成环）",
                            names.join(" → ")
                        ));
                    }
                }
            }
        }
        // 槽位占用：同一只盒里的槽位号不能重复（大小写 / 空格不敏感）；空槽位不参与。
        let mut slots: std::collections::BTreeMap<String, (String, Vec<String>)> =
            std::collections::BTreeMap::new();
        for fuse in fuses {
            if !box_owner_of_fuse(fuse, boxes).is_some_and(|owner| std::ptr::eq(owner, item)) {
                continue;
            }
            let slot = fuse.slot.trim();
            if slot.is_empty() {
                continue;
            }
            let label = if fuse.code.trim().is_empty() {
                fuse.id.trim().to_string()
            } else {
                fuse.code.trim().to_string()
            };
            if item.slot_count > 0 {
                if let Ok(number) = slot.parse::<u32>() {
                    if number == 0 || number > item.slot_count {
                        out.push(format!(
                            "保险丝 {label} 在配电盒 {code} 的槽位 {slot} 越界：槽位号只能是 1~{}",
                            item.slot_count
                        ));
                    }
                }
            }
            let entry = slots
                .entry(slot.to_lowercase())
                .or_insert_with(|| (slot.to_string(), Vec::new()));
            entry.1.push(label);
        }
        for (_, (slot, codes)) in slots {
            if codes.len() > 1 {
                out.push(format!(
                    "配电盒 {code} 的槽位 {slot} 被 {} 重复占用：同一个槽位只能放一条保险丝",
                    codes.join("、")
                ));
            }
        }
    }
    for fuse in fuses {
        let box_id = fuse.box_id.trim();
        if box_id.is_empty() {
            continue;
        }
        if !boxes.iter().any(|item| item.id == box_id) {
            out.push(format!(
                "保险丝 {} 指向的配电盒不存在：先建盒体或清空这个槽位",
                fuse.code.trim()
            ));
        }
    }
    out
}

/// 器件功能 ↔ 配电盒绑定校验（挡保存 + 器件页提示）。
///
/// 规则：只有 `fuseBox` 能绑定；一只盒体最多被一台器件绑定；绑定的盒体必须存在。
/// 删除被绑定的盒体同样会被这里拦住，先把器件解绑再删。
pub fn box_binding_problems(devices: &[Device], boxes: &[DistributionBox]) -> Vec<String> {
    let mut out = Vec::new();
    let mut owners: std::collections::BTreeMap<&str, Vec<&Device>> =
        std::collections::BTreeMap::new();
    for device in devices {
        let box_id = device.functional.box_id.trim();
        if box_id.is_empty() {
            continue;
        }
        let label = if device.tag.trim().is_empty() {
            device.id.trim()
        } else {
            device.tag.trim()
        };
        if device.functional.kind.trim() != "fuseBox" {
            out.push(format!("器件 {label} 的功能类型不是配电盒，不能绑定配电盒"));
            continue;
        }
        let Some(target_box) = boxes.iter().find(|item| item.id == box_id) else {
            out.push(format!(
                "器件 {label} 绑定的配电盒不存在：去电源页选一只盒体或清空绑定"
            ));
            continue;
        };
        // 槽位级绑定：端口填了槽位号时必须落在盒体槽位范围内（盒体未设槽位总数时不限）。
        if target_box.slot_count > 0 {
            let box_code = target_box.code.trim();
            for port in &device.functional.ports {
                let slot = port.slot.trim();
                if slot.is_empty() {
                    continue;
                }
                if let Ok(number) = slot.parse::<u32>() {
                    if number == 0 || number > target_box.slot_count {
                        out.push(format!(
                            "器件 {label} 的端口 {} 绑定槽位 {slot} 越界：配电盒 {box_code} 只有 1~{} 槽",
                            port.id, target_box.slot_count
                        ));
                    }
                }
            }
        }
        owners.entry(box_id).or_default().push(device);
    }
    for (box_id, list) in owners {
        if list.len() < 2 {
            continue;
        }
        let box_code = boxes
            .iter()
            .find(|item| item.id == box_id)
            .map(|item| item.code.trim())
            .filter(|code| !code.is_empty())
            .unwrap_or(box_id);
        let names: Vec<&str> = list
            .iter()
            .map(|device| {
                if device.tag.trim().is_empty() {
                    device.id.trim()
                } else {
                    device.tag.trim()
                }
            })
            .collect();
        out.push(format!(
            "配电盒 {box_code} 被多个器件绑定：{}；一只盒体只能绑定一台配电盒器件",
            names.join("、")
        ));
    }
    out
}

/// 器件功能 ↔ 电源页保险丝绑定校验（挡保存 + 器件页提示）。
///
/// 规则：只有 `fuse` 能绑定；一条保险丝最多被一台器件绑定；绑定的保险丝必须存在。
/// 空绑定 = 仅原理图示意（不参与电源分配），不报错；删除被绑定的保险丝同样会被这里拦住。
pub fn fuse_binding_problems(devices: &[Device], fuses: &[Fuse]) -> Vec<String> {
    let mut out = Vec::new();
    let mut owners: std::collections::BTreeMap<&str, Vec<&Device>> =
        std::collections::BTreeMap::new();
    for device in devices {
        let fuse_id = device.functional.fuse_id.trim();
        if fuse_id.is_empty() {
            continue;
        }
        let label = if device.tag.trim().is_empty() {
            device.id.trim()
        } else {
            device.tag.trim()
        };
        if device.functional.kind.trim() != "fuse" {
            out.push(format!(
                "器件 {label} 的功能类型不是保险丝，不能绑定电源页保险丝"
            ));
            continue;
        }
        if !fuses.iter().any(|item| item.id == fuse_id) {
            out.push(format!(
                "器件 {label} 绑定的保险丝不存在：去电源页选一条保险丝或清空绑定"
            ));
            continue;
        }
        owners.entry(fuse_id).or_default().push(device);
    }
    for (fuse_id, list) in owners {
        if list.len() < 2 {
            continue;
        }
        let fuse_code = fuses
            .iter()
            .find(|item| item.id == fuse_id)
            .map(|item| item.code.trim())
            .filter(|code| !code.is_empty())
            .unwrap_or(fuse_id);
        let names: Vec<&str> = list
            .iter()
            .map(|device| {
                if device.tag.trim().is_empty() {
                    device.id.trim()
                } else {
                    device.tag.trim()
                }
            })
            .collect();
        out.push(format!(
            "保险丝 {fuse_code} 被多个器件绑定：{}；一条保险丝只能绑定一台保险丝器件",
            names.join("、")
        ));
    }
    out
}

/// 器件功能 ↔ 电源页接地点绑定校验（挡保存 + 器件页提示）。
///
/// 规则：只有 `ground` 能绑定；一个接地点最多被一台器件绑定；绑定接地点必须存在。
/// 空绑定 = 仅原理图示意，不报错；删除被绑定的接地点同样会被这里拦住。
pub fn ground_binding_problems(devices: &[Device], grounds: &[GroundPoint]) -> Vec<String> {
    let mut out = Vec::new();
    let mut owners: std::collections::BTreeMap<&str, Vec<&Device>> =
        std::collections::BTreeMap::new();
    for device in devices {
        let ground_id = device.functional.ground_id.trim();
        if ground_id.is_empty() {
            continue;
        }
        let label = if device.tag.trim().is_empty() {
            device.id.trim()
        } else {
            device.tag.trim()
        };
        if device.functional.kind.trim() != "ground" {
            out.push(format!(
                "器件 {label} 的功能类型不是搭铁点，不能绑定电源页接地点"
            ));
            continue;
        }
        if !grounds.iter().any(|item| item.id == ground_id) {
            out.push(format!(
                "器件 {label} 绑定的接地点不存在：去电源页选一个接地点或清空绑定"
            ));
            continue;
        }
        owners.entry(ground_id).or_default().push(device);
    }
    for (ground_id, list) in owners {
        if list.len() < 2 {
            continue;
        }
        let ground_code = grounds
            .iter()
            .find(|item| item.id == ground_id)
            .map(super::power::ground_label)
            .filter(|code| !code.trim().is_empty())
            .unwrap_or_else(|| ground_id.to_string());
        let names: Vec<&str> = list
            .iter()
            .map(|device| {
                if device.tag.trim().is_empty() {
                    device.id.trim()
                } else {
                    device.tag.trim()
                }
            })
            .collect();
        out.push(format!(
            "接地点 {ground_code} 被多个器件绑定：{}；一个接地点只能绑定一台搭铁器件",
            names.join("、")
        ));
    }
    out
}

/// 拆一条端口引用 `器件id:端口id`；格式不对（缺冒号 / 任一段为空）返回 `None`。
pub fn split_port_ref(raw: &str) -> Option<(&str, &str)> {
    let (device_id, port_id) = raw.trim().split_once(':')?;
    let device_id = device_id.trim();
    let port_id = port_id.trim();
    if device_id.is_empty() || port_id.is_empty() {
        None
    } else {
        Some((device_id, port_id))
    }
}

/// 结构化上游端口引用校验（挡保存）：格式必须对、器件与端口必须存在。
///
/// 端口角色不符（例如把负载端当地源）不在这里挡：老数据 / 临时定义都可能先填后改，
/// 由界面给提示；这里只拦「引用本身不存在」这种会让图画不出来的错。
pub fn upstream_port_problems(
    fuses: &[Fuse],
    boxes: &[DistributionBox],
    devices: &[Device],
) -> Vec<String> {
    let mut out = Vec::new();
    let device_label = |device: &Device| {
        if device.tag.trim().is_empty() {
            device.id.trim().to_string()
        } else {
            device.tag.trim().to_string()
        }
    };
    let mut check = |owner: String, raw: &str| {
        let raw = raw.trim();
        if raw.is_empty() {
            return;
        }
        let Some((device_id, port_id)) = split_port_ref(raw) else {
            out.push(format!(
                "{owner} 的上游端口「{raw}」格式不对：应为 器件id:端口id"
            ));
            return;
        };
        let Some(device) = devices.iter().find(|item| item.id == device_id) else {
            out.push(format!(
                "{owner} 的上游端口指向不存在的器件：{device_id}"
            ));
            return;
        };
        if device.functional.port(port_id).is_none() {
            out.push(format!(
                "{owner} 的上游端口 {port_id} 在器件 {} 的功能定义里不存在",
                device_label(device)
            ));
        }
    };
    for fuse in fuses {
        check(format!("保险丝 {}", fuse.code.trim()), &fuse.upstream_port);
    }
    for item in boxes {
        let code = item.code.trim();
        for feed in item.effective_feeds() {
            let feed_code = feed.code.trim();
            let owner = if feed_code.is_empty() {
                format!("配电盒 {code} 的馈电")
            } else {
                format!("配电盒 {code} 的馈电 {feed_code}")
            };
            check(owner, &feed.upstream_port);
        }
    }
    out
}

/// 孔位表上的器件端口绑定校验（挡保存）：引用的器件必须存在、端口必须在器件的功能定义里。
pub fn pin_binding_problems(
    devices: &[Device],
    bindings: &[(String, String, String)],
) -> Vec<String> {
    // bindings: (位置标签, device_id, device_port)
    let mut out = Vec::new();
    for (label, device_id, device_port) in bindings {
        let device_id = device_id.trim();
        let device_port = device_port.trim();
        if device_id.is_empty() && device_port.is_empty() {
            continue;
        }
        if device_id.is_empty() {
            out.push(format!("{label} 填了功能端口 {device_port}，但没选器件"));
            continue;
        }
        let Some(device) = devices.iter().find(|item| item.id == device_id) else {
            out.push(format!("{label} 绑定的器件不存在：{device_id}"));
            continue;
        };
        if device_port.is_empty() {
            out.push(format!("{label} 选了器件 {} 但没填功能端口", device.tag));
            continue;
        }
        if device.functional.port(device_port).is_none() {
            out.push(format!(
                "{label}：器件 {} 的功能定义里没有端口 {device_port}",
                device.tag
            ));
        }
    }
    out
}
