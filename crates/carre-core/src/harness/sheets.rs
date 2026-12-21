//! 图纸索引：一个接插件画在哪张图的第几页，以及按图号反查（§17）。
//!
//! **不建「图纸」实体**。`docs/harness-model.md` §1.3 第 3 条定过：图纸（图号 / 页次 /
//! 版本）是线束的**属性**，不是容器 —— 一条线束可以有好几张图，一张图上也可能画两条
//! 线束的对接关系。所以这里不引 `d-0001` 这种图纸 id，只认图号字符串（`HX-0101-00`），
//! 图名 / 版本 / 图纸文件仍在图纸本身上（或在「原理图信息」那些块里）。
//!
//! 图页标注**只标在接插件上**：
//!
//! - 导线几百根，一根根标「在第几页」必然和实际对不上，而且改一版图要改几百行；
//! - 接插件几十个，标完导线就自动继承（[`wire_sheets`] 取两端接插件的并集）——
//!   一根线的两端总在图上，不可能只画一半。
//!
//! 反向索引回答的是三句人话：
//!
//! 1. 「`HX-0101.C03` 这张图上有吗、第几页？」→ 接插件条目
//! 2. 「`W0001` 画在哪？」→ 导线条目（从两端接插件继承）
//! 3. 「这张图上画了谁的什么？」→ [`SheetStat`]（图号 → 线束 / 接插件数 / 导线数）

use std::collections::{BTreeMap, BTreeSet};

use super::*;

/// 一个图页引用（`图号/页次`）拆开的样子。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetRef {
    /// 图号（`HX-0101-00`）。可以含 `-` / `.`，**不许含 `/`**。
    pub code: String,
    /// 页次（`2` / `B4`）：空 = 整张图（单页图就不填）。
    pub page: String,
}

/// 拼一个图页引用。页次空就只存图号 —— 不留结尾那个 `/`，
/// 否则同一个意思有两种写法，去重和比较都要多写一遍。
pub fn sheet_ref(code: &str, page: &str) -> String {
    let code = code.trim();
    let page = page.trim();
    if page.is_empty() {
        code.to_string()
    } else {
        format!("{code}/{page}")
    }
}

/// 拆 `HX-0101-00/2`。图号空就是写坏了，返回 `None`（调用方要报出来）。
pub fn parse_sheet(raw: &str) -> Option<SheetRef> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let (code, page) = match raw.split_once('/') {
        Some((code, page)) => (code.trim(), page.trim()),
        None => (raw, ""),
    };
    if code.is_empty() {
        return None;
    }
    Some(SheetRef {
        code: code.to_string(),
        page: page.to_string(),
    })
}

/// 图页的显示文案：`HX-0101-00 第 2 页`。解析不了就原样返回（别在界面上吞掉证据）。
pub fn sheet_label(raw: &str) -> String {
    let raw = raw.trim();
    match parse_sheet(raw) {
        Some(sheet) if sheet.page.is_empty() => sheet.code,
        Some(sheet) => format!("{} 第 {} 页", sheet.code, sheet.page),
        None => raw.to_string(),
    }
}

/// 一个接插件画在哪些图页上（已转成显示文案，顺序保持录入顺序）。
pub fn connector_sheets(harness: &Harness, connector_id: &str) -> Vec<String> {
    harness
        .connector(connector_id)
        .map(|connector| connector.sheets.as_slice())
        .unwrap_or(&[])
        .iter()
        .map(|raw| sheet_label(raw))
        .collect()
}

/// 一根导线画在哪些图页上：**两端接插件的并集**。
///
/// 一根线的两个端子必然都在图上有位置，所以不存在「只有一端有」的正确数据；
/// 并集之外再补一句都没有的情况由界面提示（两端接插件都没标图页）。
pub fn wire_sheets(wire: &Wire, harness: &Harness) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    // 起点与终点可能是同一个接插件（同一插头内部跳线），去重靠 `contains`
    for id in [&wire.from_connector, &wire.to_connector] {
        for label in connector_sheets(harness, id) {
            if !list.contains(&label) {
                list.push(label);
            }
        }
    }
    list
}

/// 一根导线落在哪些**图号**上（去重）：统计「这张图上有几根线」用。
///
/// 和 [`wire_sheets`] 分开是因为两件事差一层：显示要页次（`第 2 页`），
/// 统计只认图号（同一张图的两页是同一张图，不能算两根线）。
pub fn wire_sheet_codes(wire: &Wire, harness: &Harness) -> Vec<String> {
    let mut codes: BTreeSet<String> = BTreeSet::new();
    for id in [&wire.from_connector, &wire.to_connector] {
        let Some(connector) = harness.connector(id) else {
            continue;
        };
        for raw in &connector.sheets {
            if let Some(sheet) = parse_sheet(raw) {
                codes.insert(sheet.code);
            }
        }
    }
    codes.into_iter().collect()
}

/// 图页标注填得对不对（空 = 没问题）。
///
/// 只查两件**硬错**：格式看不懂（`/` 左边是空图号）、同一个图页标了两遍。
/// **不查「图号在不在 `drawings` 里」**：那份列表是给人选的候选，现实中图纸常带
/// 临时号、改版号，拿它当白名单会逼人先去维护列表才有资格标图页。
pub fn sheet_problems(harness: &Harness) -> Vec<String> {
    harness
        .connectors
        .iter()
        .flat_map(connector_sheet_problems)
        .collect()
}

/// 单个接插件的问题（保存时先过这一道，不必等索引页）。
///
/// 比配对松紧不同：图页是**当场录入的一个短串**，写错了当次就能改；
/// 配对是跨线束的外键，保存时看不见对方，只能到连接页去判（§16）。
pub fn connector_sheet_problems(connector: &Connector) -> Vec<String> {
    let name = if connector.code.trim().is_empty() {
        format!("接插件 {}", connector.id)
    } else {
        format!("接插件 {}", connector.code)
    };
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    for raw in &connector.sheets {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        if parse_sheet(raw).is_none() {
            problems.push(format!("{name} 的图页「{raw}」看不懂：应写成「图号/页次」"));
            continue;
        }
        if !seen.insert(raw.to_string()) {
            problems.push(format!("{name} 把图页「{raw}」标了两遍"));
        }
    }
    problems
}

/// 一条索引：反查结果表里的一行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    /// `图纸` / `接插件` / `导线` / `器件`。
    pub kind: &'static str,
    /// 主要认的那个名字（接插件编号 / 线号 / 图号 / 位号）。
    pub title: String,
    /// 补充一行（型号 / 两端 / 名称）。
    pub subtitle: String,
    pub harness_id: String,
    pub harness_code: String,
    /// 接插件 id（点一行要跳到线束详情并选中它）；图纸 / 器件条目为空。
    pub connector: String,
    /// 所在图页（显示文案）。
    pub sheets: Vec<String>,
    /// 装配位置 / 坐标（器件才有，接插件从所属器件继承）。
    pub place: String,
    /// 预拼好的小写搜索串：前端只做 `contains`，不在界面里再拼一遍。
    pub search: String,
}

/// 一张图的汇总：图上画了谁。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetStat {
    pub code: String,
    /// 涉及哪些线束（线束号，去重后排序）。
    pub harnesses: Vec<String>,
    pub connectors: usize,
    /// 落到这张图上的导线数（按图号去重，同一根线画在两页上只算一次）。
    pub wires: usize,
}

/// 反查页要的全部。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IndexDoc {
    pub entries: Vec<IndexEntry>,
    pub sheets: Vec<SheetStat>,
    /// 图页标注的问题 + 读不出来的线束（命令层追加）。
    pub problems: Vec<String>,
}

/// 拼搜索串：统一小写，字段之间用空格隔开（`contains` 不看位置）。
fn search_text(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|text| text.trim().to_lowercase())
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// 建索引时按图号攒的那一份（三个集合，最后各自数个数）。
#[derive(Default)]
struct SheetSlot {
    harnesses: BTreeSet<String>,
    /// `线束id/接插件id` —— 同一个接插件在两页上只算一个。
    connectors: BTreeSet<String>,
    wires: BTreeSet<String>,
}

/// 建索引。**导线要读盘**（分片存储），所以命令层只调一次，别在循环里调。
pub fn build_index(harnesses: &[Harness], devices: &[Device]) -> IndexDoc {
    let mut entries = Vec::new();
    let mut problems = Vec::new();
    let mut sheets: BTreeMap<String, SheetSlot> = BTreeMap::new();

    for harness in harnesses {
        problems.extend(sheet_problems(harness));
        for connector in &harness.connectors {
            entries.push(connector_entry(harness, connector, devices));
            for raw in &connector.sheets {
                let Some(sheet) = parse_sheet(raw) else {
                    continue;
                };
                let slot = sheets.entry(sheet.code).or_default();
                slot.harnesses.insert(harness.code.clone());
                slot.connectors
                    .insert(format!("{}/{}", harness.id, connector.id));
            }
        }
        for wire in harness.load_wires() {
            entries.push(wire_entry(harness, &wire));
            for code in wire_sheet_codes(&wire, harness) {
                sheets
                    .entry(code)
                    .or_default()
                    .wires
                    .insert(wire.id.clone());
            }
        }
    }

    for device in devices {
        entries.push(device_entry(device, harnesses));
    }

    entries.sort_by(|a, b| {
        (a.kind, a.harness_code.as_str(), a.title.as_str()).cmp(&(
            b.kind,
            b.harness_code.as_str(),
            b.title.as_str(),
        ))
    });

    let sheets = sheets
        .into_iter()
        .map(|(code, slot)| SheetStat {
            code,
            harnesses: slot.harnesses.into_iter().collect(),
            connectors: slot.connectors.len(),
            wires: slot.wires.len(),
        })
        .collect();

    IndexDoc {
        entries,
        sheets,
        problems,
    }
}

/// 接插件条目：位置从所属器件继承（器件是全局的，接插件自己不带坐标）。
fn connector_entry(harness: &Harness, connector: &Connector, devices: &[Device]) -> IndexEntry {
    let device = devices.iter().find(|item| item.id == connector.device_id);
    let title = if connector.code.trim().is_empty() {
        connector.id.clone()
    } else {
        connector.code.clone()
    };
    let mut subtitle = connector.model.clone();
    if let Some(device) = device {
        let name = if device.name.trim().is_empty() {
            device.tag.clone()
        } else {
            format!("{} {}", device.tag, device.name)
        };
        subtitle = format!("{subtitle} · {name}")
            .trim_matches(|ch| ch == '·' || ch == ' ')
            .to_string();
    }
    let place = device.map(place_of).unwrap_or_default();
    let sheets = connector_sheets(harness, &connector.id);
    IndexEntry {
        kind: "接插件",
        search: search_text(&[
            &title,
            &connector.id,
            &subtitle,
            &harness.code,
            &harness.name,
            &sheets.join(" "),
            &place,
        ]),
        title,
        subtitle,
        harness_id: harness.id.clone(),
        harness_code: harness.code.clone(),
        connector: connector.id.clone(),
        sheets,
        place,
    }
}

/// 导线条目：图页、位置都从两端接插件继承。
fn wire_entry(harness: &Harness, wire: &Wire) -> IndexEntry {
    let end = |connector: &str, pin: &str| -> String {
        let code = harness
            .connector(connector)
            .map(|item| {
                if item.code.trim().is_empty() {
                    item.id.clone()
                } else {
                    item.code.clone()
                }
            })
            .unwrap_or_else(|| connector.to_string());
        format!("{code}:{pin}")
    };
    let subtitle = format!(
        "{} → {}",
        end(&wire.from_connector, &wire.from_pin),
        end(&wire.to_connector, &wire.to_pin)
    );
    let sheets = wire_sheets(wire, harness);
    IndexEntry {
        kind: "导线",
        search: search_text(&[
            &wire.no,
            &wire.id,
            &subtitle,
            &harness.code,
            &harness.name,
            &sheets.join(" "),
            &wire.color,
        ]),
        title: if wire.no.trim().is_empty() {
            wire.id.clone()
        } else {
            wire.no.clone()
        },
        subtitle,
        harness_id: harness.id.clone(),
        harness_code: harness.code.clone(),
        connector: String::new(),
        sheets,
        place: String::new(),
    }
}

/// 器件条目：全局的，可能挂了好几条线束的接插件 —— 都要列出来（§2.2）。
fn device_entry(device: &Device, harnesses: &[Harness]) -> IndexEntry {
    let mut sheets: Vec<String> = Vec::new();
    let mut harness_codes: Vec<String> = Vec::new();
    for harness in harnesses {
        for connector in harness
            .connectors
            .iter()
            .filter(|item| item.device_id == device.id)
        {
            harness_codes.push(harness.code.clone());
            for label in connector_sheets(harness, &connector.id) {
                if !sheets.contains(&label) {
                    sheets.push(label);
                }
            }
        }
    }
    harness_codes.sort();
    harness_codes.dedup();
    let place = place_of(device);
    IndexEntry {
        kind: "器件",
        search: search_text(&[
            &device.tag,
            &device.name,
            &device.category,
            &device.system_tag,
            &device.location,
            &place,
            &harness_codes.join(" "),
            &sheets.join(" "),
        ]),
        title: if device.tag.trim().is_empty() {
            device.name.clone()
        } else {
            device.tag.clone()
        },
        subtitle: device.name.clone(),
        harness_id: String::new(),
        harness_code: harness_codes.join(" / "),
        connector: String::new(),
        sheets,
        place,
    }
}

/// 器件的装配位置：位置描述 + 坐标，有什么给什么。
pub fn place_of(device: &Device) -> String {
    let coord = device.coord.trim();
    let location = device.location.trim();
    match (location.is_empty(), coord.is_empty()) {
        (false, false) => format!("{location} · {coord}"),
        (true, false) => coord.to_string(),
        _ => location.to_string(),
    }
}

#[cfg(test)]
#[path = "sheets_tests.rs"]
mod tests;
