//! 电源分配计算的传输结构（只读派生，不落盘）。

use serde::{Deserialize, Serialize};

use carre_core::harness::{
    self, BoxCalc, CalcIssue, CalcMember, CalcSummary, FeedCalc, FuseCalc, GroundCalc, PinUse,
    PowerCalcDoc, PowerCalcProfile,
};

use super::{BoxRow, FuseRow, GroundRow, PinUseRow};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerCalcProfileRow {
    pub load_factor_pct: u32,
}

impl From<&PowerCalcProfile> for PowerCalcProfileRow {
    fn from(item: &PowerCalcProfile) -> Self {
        Self {
            load_factor_pct: item.load_factor_pct,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalcMemberRow {
    pub harness_id: String,
    pub harness_code: String,
    pub connector_id: String,
    pub connector_code: String,
    pub pin: String,
    pub signal: String,
    pub desc: String,
    pub kind: String,
    pub current_ma: Option<u32>,
    pub terminal: String,
    pub terminal_rating_ma: Option<u32>,
    pub wire: Option<u32>,
    pub wire_ampacity_ma: Option<u64>,
    pub recommended_wire: Option<u32>,
    pub device_id: String,
    pub device_port: String,
    pub title: String,
}

impl From<&CalcMember> for CalcMemberRow {
    fn from(item: &CalcMember) -> Self {
        Self {
            harness_id: item.harness_id.clone(),
            harness_code: item.harness_code.clone(),
            connector_id: item.connector_id.clone(),
            connector_code: item.connector_code.clone(),
            pin: item.pin.clone(),
            signal: item.signal.clone(),
            desc: item.desc.clone(),
            kind: item.kind.clone(),
            current_ma: item.current_ma,
            terminal: item.terminal.clone(),
            terminal_rating_ma: item.terminal_rating_ma,
            wire: item.wire,
            wire_ampacity_ma: item.wire_ampacity_ma,
            recommended_wire: item.recommended_wire,
            device_id: item.device_id.clone(),
            device_port: item.device_port.clone(),
            title: item.title.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FuseCalcRow {
    pub fuse: FuseRow,
    pub box_id: String,
    pub box_code: String,
    pub box_name: String,
    pub feed_code: String,
    pub feed_upstream: String,
    pub upstream: String,
    pub members: Vec<CalcMemberRow>,
    pub load_ma: u64,
    pub total_ma: u64,
    pub child_fuses: Vec<String>,
    pub missing_current: usize,
    pub total_complete: bool,
    pub required_ma: Option<u64>,
    pub recommended_fuse_ma: Option<u32>,
    pub utilization_permille: Option<u32>,
    pub status: String,
}

impl From<&FuseCalc> for FuseCalcRow {
    fn from(item: &FuseCalc) -> Self {
        Self {
            fuse: FuseRow::of(&item.fuse),
            box_id: item.box_id.clone(),
            box_code: item.box_code.clone(),
            box_name: item.box_name.clone(),
            feed_code: item.feed_code.clone(),
            feed_upstream: item.feed_upstream.clone(),
            upstream: item.upstream.clone(),
            members: item.members.iter().map(CalcMemberRow::from).collect(),
            load_ma: item.load_ma,
            total_ma: item.total_ma,
            child_fuses: item.child_fuses.clone(),
            missing_current: item.missing_current,
            total_complete: item.total_complete,
            required_ma: item.required_ma,
            recommended_fuse_ma: item.recommended_fuse_ma,
            utilization_permille: item.utilization_permille,
            status: item.status.as_str().to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedCalcRow {
    pub box_id: String,
    pub box_code: String,
    pub box_name: String,
    pub code: String,
    pub upstream: String,
    pub upstream_port: String,
    pub rating_ma: Option<u32>,
    pub fuse_ids: Vec<String>,
    pub load_ma: u64,
    pub total_ma: u64,
    pub missing_current: usize,
    pub required_ma: Option<u64>,
    pub overloaded: bool,
}

impl From<&FeedCalc> for FeedCalcRow {
    fn from(item: &FeedCalc) -> Self {
        Self {
            box_id: item.box_id.clone(),
            box_code: item.box_code.clone(),
            box_name: item.box_name.clone(),
            code: item.code.clone(),
            upstream: item.upstream.clone(),
            upstream_port: item.upstream_port.clone(),
            rating_ma: item.rating_ma,
            fuse_ids: item.fuse_ids.clone(),
            load_ma: item.load_ma,
            total_ma: item.total_ma,
            missing_current: item.missing_current,
            required_ma: item.required_ma,
            overloaded: item.overloaded,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxCalcRow {
    pub box_id: String,
    pub code: String,
    pub name: String,
    pub feeds: Vec<FeedCalcRow>,
    pub fuse_count: usize,
    pub total_ma: u64,
}

impl From<&BoxCalc> for BoxCalcRow {
    fn from(item: &BoxCalc) -> Self {
        Self {
            box_id: item.box_id.clone(),
            code: item.code.clone(),
            name: item.name.clone(),
            feeds: item.feeds.iter().map(FeedCalcRow::from).collect(),
            fuse_count: item.fuse_count,
            total_ma: item.total_ma,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroundCalcRow {
    pub ground: GroundRow,
    pub members: Vec<PinUseRow>,
    pub capacity: usize,
    pub count: usize,
    pub crowded: bool,
}

fn pin_use_row(item: &PinUse) -> PinUseRow {
    PinUseRow::of(item)
}

impl From<&GroundCalc> for GroundCalcRow {
    fn from(item: &GroundCalc) -> Self {
        Self {
            ground: GroundRow::of(&item.ground),
            members: item.members.iter().map(pin_use_row).collect(),
            capacity: item.capacity,
            count: item.count,
            crowded: item.crowded,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalcIssueRow {
    pub key: String,
    pub rule: String,
    pub severity: String,
    pub title: String,
    pub detail: String,
    pub fuse_id: String,
    pub box_id: String,
    pub feed_code: String,
    pub ground_id: String,
    pub harness_id: String,
    pub connector_id: String,
    pub pin: String,
    pub wire_id: String,
}

impl From<&CalcIssue> for CalcIssueRow {
    fn from(item: &CalcIssue) -> Self {
        Self {
            key: item.key.clone(),
            rule: item.rule.clone(),
            severity: item.severity.clone(),
            title: item.title.clone(),
            detail: item.detail.clone(),
            fuse_id: item.fuse_id.clone(),
            box_id: item.box_id.clone(),
            feed_code: item.feed_code.clone(),
            ground_id: item.ground_id.clone(),
            harness_id: item.harness_id.clone(),
            connector_id: item.connector_id.clone(),
            pin: item.pin.clone(),
            wire_id: item.wire_id.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalcSummaryRow {
    pub fuse_count: usize,
    pub loaded_fuse_count: usize,
    pub spare_fuse_count: usize,
    pub overloaded_fuses: usize,
    pub missing_rating_fuses: usize,
    pub unknown_fuses: usize,
    pub feed_count: usize,
    pub overloaded_feeds: usize,
    pub ground_count: usize,
    pub crowded_grounds: usize,
    pub error_count: usize,
    pub warning_count: usize,
}

impl From<&CalcSummary> for CalcSummaryRow {
    fn from(item: &CalcSummary) -> Self {
        Self {
            fuse_count: item.fuse_count,
            loaded_fuse_count: item.loaded_fuse_count,
            spare_fuse_count: item.spare_fuse_count,
            overloaded_fuses: item.overloaded_fuses,
            missing_rating_fuses: item.missing_rating_fuses,
            unknown_fuses: item.unknown_fuses,
            feed_count: item.feed_count,
            overloaded_feeds: item.overloaded_feeds,
            ground_count: item.ground_count,
            crowded_grounds: item.crowded_grounds,
            error_count: item.error_count,
            warning_count: item.warning_count,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerCalcDocRow {
    pub profile: PowerCalcProfileRow,
    pub fuses: Vec<FuseCalcRow>,
    pub boxes: Vec<BoxCalcRow>,
    pub grounds: Vec<GroundCalcRow>,
    pub issues: Vec<CalcIssueRow>,
    pub summary: CalcSummaryRow,
    pub unreadable: Vec<String>,
}

impl PowerCalcDocRow {
    pub fn of(doc: &PowerCalcDoc) -> Self {
        Self {
            profile: PowerCalcProfileRow::from(&doc.profile),
            fuses: doc.fuses.iter().map(FuseCalcRow::from).collect(),
            boxes: doc.boxes.iter().map(BoxCalcRow::from).collect(),
            grounds: doc.grounds.iter().map(GroundCalcRow::from).collect(),
            issues: doc.issues.iter().map(CalcIssueRow::from).collect(),
            summary: CalcSummaryRow::from(&doc.summary),
            unreadable: doc.unreadable.clone(),
        }
    }
}

/// 草稿预览请求里的可选覆盖（缺省 = 用已保存数据）。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PowerCalcDraft {
    pub fuses: Option<Vec<FuseRow>>,
    pub grounds: Option<Vec<GroundRow>>,
    pub boxes: Option<Vec<BoxRow>>,
    pub load_factor_pct: Option<u32>,
}

/// 把草稿转成 core 结构；没有覆盖的数组保持已保存值。
pub fn merge_draft(
    saved: &harness::PowerSet,
    draft: PowerCalcDraft,
) -> harness::PowerSet {
    let fuses = match draft.fuses {
        Some(rows) => rows.into_iter().map(FuseRow::into_fuse).collect(),
        None => saved.fuses.clone(),
    };
    let grounds = match draft.grounds {
        Some(rows) => rows.into_iter().map(GroundRow::into_ground).collect(),
        None => saved.grounds.clone(),
    };
    let boxes = match draft.boxes {
        Some(rows) => rows.into_iter().map(BoxRow::into_box).collect(),
        None => saved.boxes.clone(),
    };
    harness::PowerSet {
        fuses,
        grounds,
        boxes,
    }
}
