//! 电源分配 / 接地的**传输结构**（§21）。
//!
//! 和 `harness_group_rows.rs` 同一个理由单独成文件：这些结构只增不减，混进
//! 命令函数里会把那个已经贴线的文件推过上限。
//!
//! **成员不在这里存**：`FuseUseRow.members` / `GroundUseRow.members` 是后端从
//! 全部线束的孔位表反查出来的，传回来时当作没看见 —— 写回一份成员清单就和孔位表
//! 对不上了（同 §3.6 的 BOM 不落盘）。

use serde::{Deserialize, Serialize};

use carre_core::harness::{self, Fuse, FuseUse, GroundPoint, GroundUse, PinUse};

/// 一条保险丝。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FuseRow {
    /// 空的由后端分配（`f-0001`）；孔引用的是它，不是编号。
    pub id: String,
    /// 盒子上印的编号（`F01`）。
    pub code: String,
    /// 额定电流，mA（与孔的额定电流同一套单位）。
    pub rating_ma: Option<u32>,
    /// 片式 / 方体 / MEGA / 主保险。
    pub kind: String,
    /// `BAT` / `IG` / `ACC`，或上游保险丝 id。
    pub upstream: String,
    /// 结构化上游端口引用（`器件id:端口id`）；填了优先于 `upstream`。
    #[serde(default)]
    pub upstream_port: String,
    pub place: String,
    #[serde(default)]
    pub box_id: String,
    /// 所属盒内馈电 / 母线代号；空 = 按上游自动匹配。
    #[serde(default)]
    pub feed: String,
    #[serde(default)]
    pub slot: String,
    #[serde(default)]
    pub remark: String,
}

impl FuseRow {
    pub(super) fn of(fuse: &Fuse) -> Self {
        Self {
            id: fuse.id.clone(),
            code: fuse.code.clone(),
            rating_ma: fuse.rating_ma,
            kind: fuse.kind.clone(),
            upstream: fuse.upstream.clone(),
            upstream_port: fuse.upstream_port.clone(),
            place: fuse.place.clone(),
            box_id: fuse.box_id.clone(),
            feed: fuse.feed.clone(),
            slot: fuse.slot.clone(),
            remark: fuse.remark.clone(),
        }
    }

    pub(super) fn into_fuse(self) -> Fuse {
        Fuse {
            id: self.id.trim().to_string(),
            code: self.code.trim().to_string(),
            rating_ma: self.rating_ma,
            kind: self.kind.trim().to_string(),
            upstream: self.upstream.trim().to_string(),
            upstream_port: self.upstream_port.trim().to_string(),
            place: self.place.trim().to_string(),
            box_id: self.box_id.trim().to_string(),
            feed: self.feed.trim().to_string(),
            slot: self.slot.trim().to_string(),
            remark: self.remark,
        }
    }
}

/// 配电盒的一路盒内馈电 / 虚拟母线。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BoxFeedRow {
    pub code: String,
    pub upstream: String,
    /// 结构化上游端口引用（`器件id:端口id`）；填了优先于 `upstream`。
    pub upstream_port: String,
    /// 这一路馈电的额定电流（mA）；`None` = 未填，不判过载。
    pub rating_ma: Option<u32>,
}

impl BoxFeedRow {
    fn of(feed: &harness::BoxFeed) -> Self {
        Self {
            code: feed.code.clone(),
            upstream: feed.upstream.clone(),
            upstream_port: feed.upstream_port.clone(),
            rating_ma: feed.rating_ma,
        }
    }

    fn into_feed(self) -> harness::BoxFeed {
        let mut feed = harness::BoxFeed {
            code: self.code,
            upstream: self.upstream,
            upstream_port: self.upstream_port,
            rating_ma: self.rating_ma,
        };
        feed.normalize();
        feed
    }
}

/// 配电盒 / 保险丝盒（2.2）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BoxRow {
    pub id: String,
    pub code: String,
    pub name: String,
    pub supply: String,
    /// 多路盒内馈电 / 虚拟母线；老数据为空时由 `supply` 合成一路。
    pub feeds: Vec<BoxFeedRow>,
    /// 槽位总数；`0` = 未设置，不枚举空槽。
    pub slot_count: u32,
    pub remark: String,
}

impl Default for BoxRow {
    fn default() -> Self {
        Self {
            id: String::new(),
            code: String::new(),
            name: String::new(),
            supply: String::new(),
            feeds: Vec::new(),
            slot_count: 0,
            remark: String::new(),
        }
    }
}

impl BoxRow {
    pub(super) fn of(item: &carre_core::harness::DistributionBox) -> Self {
        Self {
            id: item.id.clone(),
            code: item.code.clone(),
            name: item.name.clone(),
            supply: item.supply.clone(),
            feeds: item
                .effective_feeds()
                .iter()
                .map(BoxFeedRow::of)
                .collect(),
            slot_count: item.slot_count,
            remark: item.remark.clone(),
        }
    }

    pub(super) fn into_box(self) -> carre_core::harness::DistributionBox {
        let mut item = carre_core::harness::DistributionBox {
            id: self.id,
            code: self.code,
            name: self.name,
            supply: self.supply,
            feeds: self.feeds.into_iter().map(BoxFeedRow::into_feed).collect(),
            slot_count: self.slot_count,
            remark: self.remark,
        };
        item.normalize();
        item
    }
}

/// 一个接地点。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroundRow {
    pub id: String,
    /// 车身标签上的记号（`G1`）。
    pub code: String,
    pub place: String,
    /// 车身搭铁 / 发动机搭铁 / 蓄电池负极 / 模块内部。
    pub kind: String,
    /// 怎么固定在车身上（螺栓搭铁 / 螺纹孔搭铁 / …），空串 = 没填。
    pub mount: String,
    pub remark: String,
}

impl GroundRow {
    pub(super) fn of(ground: &GroundPoint) -> Self {
        Self {
            id: ground.id.clone(),
            code: ground.code.clone(),
            place: ground.place.clone(),
            kind: ground.kind.clone(),
            mount: ground.mount.clone(),
            remark: ground.remark.clone(),
        }
    }

    pub(super) fn into_ground(self) -> GroundPoint {
        GroundPoint {
            id: self.id.trim().to_string(),
            code: self.code.trim().to_string(),
            place: self.place.trim().to_string(),
            kind: self.kind.trim().to_string(),
            mount: self.mount.trim().to_string(),
            remark: self.remark,
        }
    }
}

/// 挂在一个保险丝 / 接地点上的孔（跨线束）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinUseRow {
    pub harness_id: String,
    pub harness_code: String,
    pub connector_id: String,
    pub connector_code: String,
    pub pin: String,
    pub signal: String,
    pub desc: String,
    /// 电源 / 接地。
    pub kind: String,
    pub current_ma: Option<u32>,
    /// 界面上的一行：`HX-0101.C03 的 5 号孔 KL30`（点它要跳到那条线束）。
    pub title: String,
}

impl PinUseRow {
    pub(super) fn of(item: &PinUse) -> Self {
        Self {
            harness_id: item.harness.clone(),
            harness_code: item.harness_code.clone(),
            connector_id: item.connector.clone(),
            connector_code: item.connector_code.clone(),
            pin: item.pin.clone(),
            signal: item.signal.clone(),
            desc: item.desc.clone(),
            kind: item.kind.clone(),
            current_ma: item.current_ma,
            title: item.title(),
        }
    }
}

/// 一条保险丝 + 它下面挂着的孔。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FuseUseRow {
    pub fuse: FuseRow,
    pub members: Vec<PinUseRow>,
    /// 下游额定电流之和，mA。
    pub load_ma: u64,
    /// 上游链路：`[F02, F01, 常电 BAT]`（人话，界面上直接连成一串）。
    pub chain: Vec<String>,
    /// 上游的显示写法：`常电 BAT` / `上游 F01` / `未填`。
    pub source_text: String,
    pub overload: bool,
}

impl FuseUseRow {
    pub(super) fn of(item: &FuseUse, fuses: &[Fuse]) -> Self {
        let load_ma = item.load_ma;
        Self {
            fuse: FuseRow::of(&item.fuse),
            members: item.members.iter().map(PinUseRow::of).collect(),
            load_ma,
            chain: item.chain.clone(),
            source_text: harness::source_text(&item.fuse.upstream, fuses),
            overload: item.overload(),
        }
    }
}

/// 一个接地点 + 压在它上面的孔。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroundUseRow {
    pub ground: GroundRow,
    pub members: Vec<PinUseRow>,
}

impl GroundUseRow {
    pub(super) fn of(item: &GroundUse) -> Self {
        Self {
            ground: GroundRow::of(&item.ground),
            members: item.members.iter().map(PinUseRow::of).collect(),
        }
    }
}

/// 电源分配 / 接地页要的全部。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerDocRow {
    pub fuses: Vec<FuseUseRow>,
    pub grounds: Vec<GroundUseRow>,
    /// 配电盒 / 保险丝盒（2.2）。
    pub boxes: Vec<BoxRow>,
    /// 类型是「电源」但还没指定保险丝的孔。
    pub bare_power: Vec<PinUseRow>,
    /// 类型是「接地」但还没指定接地点的孔。
    pub bare_ground: Vec<PinUseRow>,
    /// **挡保存**的问题。
    pub problems: Vec<String>,
    /// **只提示**的问题：还没挂孔、没填额定、
    /// 负载超过额定、还有孔没指定来源。
    pub notes: Vec<String>,
    /// 读某条线束失败时的说明（少一条线束，汇总就不全，必须说出来）。
    pub unreadable: Vec<String>,
}

impl PowerDocRow {
    pub(super) fn of(
        doc: &harness::PowerDoc,
        fuses: &[Fuse],
        boxes: &[carre_core::harness::DistributionBox],
        unreadable: Vec<String>,
    ) -> Self {
        let problems = doc.problems.clone();
        Self {
            fuses: doc
                .fuses
                .iter()
                .map(|item| FuseUseRow::of(item, fuses))
                .collect(),
            grounds: doc.grounds.iter().map(GroundUseRow::of).collect(),
            boxes: boxes.iter().map(BoxRow::of).collect(),
            bare_power: doc.bare_power.iter().map(PinUseRow::of).collect(),
            bare_ground: doc.bare_ground.iter().map(PinUseRow::of).collect(),
            problems,
            notes: doc.notes.clone(),
            unreadable,
        }
    }
}
