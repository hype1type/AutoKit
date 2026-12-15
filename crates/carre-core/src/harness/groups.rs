//! 线组：双绞 / 屏蔽的结构校验与成员反查（契约见 `docs/harness-model.md` §20）。
//!
//! 一个线组**只是属性**：组号、类型、节距、屏蔽方式、引出线。成员不存这里 ——
//! 哪几根线属于它，看导线表的「线组」那一格（`Wire.group`）。存一份成员清单就
//! 必然和导线表对不上（§3.6 的 BOM 不落盘是同一个理由），而且删一根线还得记得
//! 回来改清单，那是两处写。
//!
//! 所以这个模块做的事只有两件：**从导线反查成员**，以及**在保存前把结构错误挡住**。

use super::*;

/// 屏蔽方式的候选。**不设白名单**：编织 / 铝箔之外还有「热缩管 + 编织」这类写法，
/// 界面给候选、允许自己写。
pub const SHIELD_MATERIALS: [&str; 3] = ["编织", "铝箔", "缠绕"];

/// 组号的前缀：双绞 `P`、屏蔽 `S`、双绞屏蔽 `PS`。
fn code_prefix(kind: GroupKind) -> &'static str {
    match kind {
        GroupKind::Twisted => "P",
        GroupKind::Shielded => "S",
        GroupKind::Both => "PS",
    }
}

/// 下一个组号（`P1`、`P2`…）。
///
/// 按**最大值**数，不按组数：删掉 `P2` 再新建，不该又生出 `P2`（图纸上已经有
/// 人认这个号了）。认不出的组号（人改成 `CAN-P`）不参与取最大值。
pub fn next_group_code(groups: &[WireGroup], kind: GroupKind) -> String {
    let prefix = code_prefix(kind);
    let mut max = 0u32;
    for group in groups {
        let Some(rest) = group.code.trim().strip_prefix(prefix) else {
            continue;
        };
        if let Ok(number) = rest.parse::<u32>() {
            max = max.max(number);
        }
    }
    format!("{prefix}{}", max + 1)
}

/// 界面与报错里用的名字：`P1 双绞`（组号 + 类型），没组号就退回 id。
///
/// 名称是自由文本（`CAN 双绞`），报错里带上它太长 —— 只带组号，人一眼能对上
/// 图纸上标的那几个字。
pub fn group_title(group: &WireGroup) -> String {
    let code = group.code.trim();
    let kind = GroupKind::parse(&group.kind)
        .map(GroupKind::as_str)
        .unwrap_or(group.kind.trim());
    match (code.is_empty(), kind.is_empty()) {
        (true, _) => group.id.clone(),
        (false, true) => code.to_string(),
        (false, false) => format!("{code} {kind}"),
    }
}

/// 找线组：先认 id，再认组号。
///
/// **宽容解析**是故意的：`线组` 这一格在阶段 3 就有了，人照着图纸手填过 `P1`；
/// 改成 id 引用之后，那些旧值不该突然全变成「不存在的线组」。
pub fn find_group<'a>(groups: &'a [WireGroup], key: &str) -> Option<&'a WireGroup> {
    let key = key.trim();
    if key.is_empty() {
        return None;
    }
    groups
        .iter()
        .find(|group| group.id == key)
        .or_else(|| {
            groups
                .iter()
                .find(|group| group.code.trim().eq_ignore_ascii_case(key))
        })
}

/// 这个组里的线，**按导线表顺序**（线号不排序：人看到的顺序就是表里的顺序）。
pub fn group_members<'a>(wires: &'a [Wire], group: &WireGroup) -> Vec<&'a Wire> {
    let code = group.code.trim();
    wires
        .iter()
        .filter(|wire| {
            let key = wire.group.trim();
            !key.is_empty()
                && (key == group.id || (!code.is_empty() && key.eq_ignore_ascii_case(code)))
        })
        .collect()
}

/// 引出线 `c-0001/3` 拆成（接插件、孔号）。格式不对就是 `None`。
pub fn drain_parts(drain: &str) -> Option<(String, String)> {
    let (connector, pin) = drain.trim().split_once('/')?;
    let (connector, pin) = (connector.trim(), pin.trim());
    if connector.is_empty() || pin.is_empty() {
        return None;
    }
    Some((connector.to_string(), pin.to_string()))
}

/// 保存前的硬校验（有几条报几条）。
///
/// 只报**会让这条线束做不出来 / 做错**的错：组号重复（图纸上分不清是哪组）、
/// 类型看不懂（决定要不要绞、要不要屏蔽，看不懂就没法下料）、引出线指到不存在的
/// 孔（屏蔽等于没接地）。这些挡保存 —— 存下去就是一条自相矛盾的记录。
///
/// **不挡**的见 [`group_notes`]：那些是「还没填完」，不是「填错了」。
pub fn group_problems(
    groups: &[WireGroup],
    wires: &[Wire],
    connectors: &[Connector],
    sets: &[PinSet],
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();

    for group in groups {
        let title = group_title(group);
        let code = group.code.trim();
        if !code.is_empty() {
            *seen.entry(code.to_lowercase()).or_insert(0) += 1;
        }
        if GroupKind::parse(&group.kind).is_none() {
            problems.push(format!(
                "{title}：类型「{}」看不懂（双绞 / 屏蔽 / 双绞屏蔽 三选一）",
                group.kind.trim()
            ));
            continue;
        }
        problems.extend(drain_problems(group, connectors, sets));
    }

    for (code, count) in &seen {
        if *count > 1 {
            problems.push(format!("组号 {code} 有 {count} 组：图纸上分不清是哪一组"));
        }
    }

    // 导线指着一个不存在的组：多半是组被删了。清引用是 `detach_missing` 的事，
    // 这里只负责让它在界面上说得出口（否则那几根线看着像是「没分组」）。
    for wire in wires {
        if !wire.group.trim().is_empty() && find_group(groups, &wire.group).is_none() {
            problems.push(format!(
                "{} 的线组「{}」不存在（保存线组时会清成未分组）",
                wire.no.trim(),
                wire.group.trim()
            ));
        }
    }
    problems
}

/// 只提示、**不挡保存**的问题：还没填完的那些。
///
/// 为什么分开：`双绞只有一根线` 在「刚建好组、还没来得及去导线表挂第二根」时
/// 也成立 —— 挡下来的话，这一步根本走不过去（先有组才有得挂，先挂线才有组）。
/// 早先版本把它当硬错，结果是**空组永远存不进去**，功能直接不可用。
///
/// 但它们仍然要说：一对绞线只挂了一根，图纸上照样标「P1 双绞」，没人会发现。
pub fn group_notes(groups: &[WireGroup], wires: &[Wire]) -> Vec<String> {
    let mut notes = Vec::new();
    for group in groups {
        let title = group_title(group);
        if group.code.trim().is_empty() {
            notes.push(format!("{title}：组号空着（图纸上要靠它认这一组）"));
        }
        let Some(kind) = GroupKind::parse(&group.kind) else {
            continue;
        };
        let members = group_members(wires, group);
        if kind.twisted() && members.len() < 2 {
            notes.push(format!(
                "{title}：只有 {} 根线{}，双绞要成对",
                members.len(),
                if members.is_empty() {
                    String::new()
                } else {
                    format!(
                        "（{}）",
                        members
                            .iter()
                            .map(|wire| wire.no.trim())
                            .collect::<Vec<_>>()
                            .join("、")
                    )
                }
            ));
        }
        if kind.twisted() && group.pitch_mm.is_none() {
            notes.push(format!(
                "{title}：双绞没填节距（图纸上要标「20±5」这种，绞线机按它调）"
            ));
        }
        if kind.shielded() && members.is_empty() {
            notes.push(format!("{title}：屏蔽束里还没有线"));
        }
    }
    notes
}

/// 引出线的三条硬错（格式 / 接插件 / 孔的「已用」）。
///
/// 空着不算错：两端靠屏蔽夹接车身是常规做法，逼人填一个孔只会逼出假数据。
fn drain_problems(group: &WireGroup, connectors: &[Connector], sets: &[PinSet]) -> Vec<String> {
    let title = group_title(group);
    if group.drain.trim().is_empty() {
        return Vec::new();
    }
    let Some((connector, pin)) = drain_parts(&group.drain) else {
        return vec![format!(
            "{title}：引出线「{}」看不懂：应写成 `接插件 id/孔号`（`c-0001/3`）",
            group.drain.trim()
        )];
    };
    if connectors.iter().all(|item| item.id != connector) {
        return vec![format!("{title}：引出线指向的接插件 {connector} 不在本束")];
    }
    let used = sets
        .iter()
        .find(|set| set.connector == connector)
        .map(|set| {
            let config = set.active_config();
            set.pins(&config)
                .iter()
                .filter(|item| PinState::parse(&item.state) == PinState::Used)
                .any(|item| item.no == pin)
        })
        .unwrap_or(false);
    if used {
        return Vec::new();
    }
    vec![format!(
        "{title}：引出线接的 {pin} 号孔不在「已用」孔上（屏蔽没地方落）"
    )]
}

/// 清掉指向不存在的线组的 `Wire.group`，返回改了几根。
///
/// 删线组时**顺手清引用**，而不是拦着不让删：删组的场景通常是「这一组建错了」，
/// 拦下来只会逼人先去导线表把几百根线一个个清空。
pub fn detach_missing(groups: &[WireGroup], wires: &mut [Wire]) -> usize {
    let mut cleared = 0;
    for wire in wires.iter_mut() {
        if wire.group.trim().is_empty() {
            continue;
        }
        if find_group(groups, &wire.group).is_none() {
            wire.group.clear();
            cleared += 1;
        }
    }
    cleared
}

/// 导线属于哪个组（`None` = 没分组，或填的是个不存在的组）。
pub fn group_of<'a>(groups: &'a [WireGroup], wire: &Wire) -> Option<&'a WireGroup> {
    find_group(groups, &wire.group)
}

#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;
