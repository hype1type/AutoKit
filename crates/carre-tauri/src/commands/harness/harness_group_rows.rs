//! 线组的传输结构（双绞 / 屏蔽）。
//!
//! 从 `harness_rows.rs` 拆出来的：那个文件已经 800 行贴着上限，而线组这块
//! 自己还会长（以后加屏蔽层材料、加「同一组里能不能混线径」的规则）。
//!
//! **成员不在这里**：`GroupRow.members` 是后端从导线表反查出来的线号，
//! 传进来时不被使用（`into_group` 直接丢掉）—— 写回一份成员清单，就和导线表
//! 对不上了（同 §3.6 的 BOM 不落盘）。

use serde::{Deserialize, Serialize};

use carre_core::harness::{self, Wire};

/// 一个线组。`members` 是**从导线表反查出来的线号**（线组自己不存成员）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupRow {
    /// 空的由后端分配（`g-0001`）；导线引用的是它。
    pub id: String,
    pub code: String,
    pub name: String,
    /// 双绞 / 屏蔽 / 双绞屏蔽。
    pub kind: String,
    /// 节距 mm（双绞才有；公差写备注）。
    pub pitch_mm: Option<u32>,
    pub shield: String,
    /// 引出线：`c-0001/3`，空 = 靠屏蔽夹接车身。
    pub drain: String,
    pub remark: String,
    pub members: Vec<String>,
}

impl GroupRow {
    pub(super) fn of(group: &harness::WireGroup, wires: &[Wire]) -> Self {
        Self {
            id: group.id.clone(),
            code: group.code.clone(),
            name: group.name.clone(),
            kind: group.kind.clone(),
            pitch_mm: group.pitch_mm,
            shield: group.shield.clone(),
            drain: group.drain.clone(),
            remark: group.remark.clone(),
            members: harness::group_members(wires, group)
                .iter()
                .map(|wire| wire.no.trim().to_string())
                .collect(),
        }
    }

    pub(super) fn into_group(self) -> harness::WireGroup {
        harness::WireGroup {
            id: self.id.trim().to_string(),
            code: self.code.trim().to_string(),
            name: self.name.trim().to_string(),
            kind: self.kind.trim().to_string(),
            pitch_mm: self.pitch_mm,
            shield: self.shield.trim().to_string(),
            drain: self.drain.trim().to_string(),
            remark: self.remark,
        }
    }
}

/// 线组页要的全部。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupDoc {
    pub groups: Vec<GroupRow>,
    /// 还没分组的导线数。
    pub unassigned: usize,
    /// **挡保存**的问题：组号重复、类型看不懂、引出线指错孔。
    pub problems: Vec<String>,
    /// **只提示**的问题：双绞还没成对、屏蔽束里还没线、组号空着。
    /// 这两档必须分开显示 —— 混在一起，「还没填完」和「填错了」看起来一样。
    pub notes: Vec<String>,
    /// 这次保存把几根线的（失效）线组清掉了 —— 只在保存后有值。
    pub cleared: usize,
}

impl GroupDoc {
    pub(super) fn of(
        groups: &[harness::WireGroup],
        wires: &[Wire],
        problems: Vec<String>,
        notes: Vec<String>,
    ) -> Self {
        Self {
            groups: groups
                .iter()
                .map(|group| GroupRow::of(group, wires))
                .collect(),
            unassigned: wires
                .iter()
                .filter(|wire| {
                    wire.group.trim().is_empty()
                        || harness::find_group(groups, &wire.group).is_none()
                })
                .count(),
            problems,
            notes,
            cleared: 0,
        }
    }
}
