//! 线束数据（契约见 `docs/harness-model.md`）。
//!
//! 三个不可逆的决定都在那份文档里定死了，这里只照抄：
//!
//! 1. **一条线束 = 一个物理总成**（能独立装配、有唯一件号）。
//! 2. **器件跨线束，接插件归属线束** —— 所以 `Device` 存在全局的 `devices.json`，
//!    `Connector` 挂在某个 `h-xxxx/meta.json` 里。
//! 3. **引用一律用内部 id**（`c-0001`），编号只是显示用的（`EN03`）。
//!
//! 存储是**一束一目录 + 分片**（§7）：清单读 `index.json`，打开一条才读 meta 与
//! 各接插件的孔位文件。为什么不进 page：page 是「自由 schema + 表格块」，导线表
//! 上千行会把单文件撑爆，而且它给不了强类型（孔号生成、端点必须选）——
//! 这两件事正是线束数据可信的全部来源。
//!
//! 这个文件只放 [`Harness`] 本体与它的目录操作，其余按用途分开：
//!
//! - `types`：数据结构与 json 序列化（`Pin` / `Connector` / `PinSet` / `Wire` …）
//! - `rules`：纯规则（孔号生成、id 分配、成环校验、导线校验、完成度），全部可单测
//! - `store`：清单 / 器件 / 建删线束
//! - `wires`：导线表的分片存储与历史快照
//! - `bom`：物料清单（从孔位推导，不落盘）+ CSV 导出
//! - `tree`：走向树的结构校验（布局在界面层，坐标不进领域数据）
//! - `mates`：配对件校验与全路径追踪（跨线束查询，回答「谁和谁连」）
//! - `sheets`：图页标注与反向索引（回答「这个接插件画在哪张图第几页」）
//! - `impact`：变更影响（删之前看「谁在用着它」，只查询、不拦截）
//! - `groups`：线组（双绞 / 屏蔽）的结构校验与成员反查
//! - `power`：电源分配与接地策略（保险丝 / 接地点是全局的，链路顺着引用走出来）
//! - `junction`：并接点（几根线在这里是通的；导线端点可以指向它）
//! - `schematic`：回路图的网表（以接插件为中心，图是数据的视图，不落盘）
//!
//! 三条分开的理由是「改一边不该碰到另一边」：加字段动 `types`，加校验动 `rules`，
//! 换存储形态动 `store`。全挤在一个 900 行的文件里，改哪一条都要读完全文。

mod bom;
pub(crate) mod db;
mod device_info;
mod device_view;
mod drawing;
mod extras;
mod functional;
mod groups;
mod impact;
mod junction;
mod logical_wire;
mod mates;
mod part_usage;
mod power;
mod power_calc;
mod project;
mod recycle;
mod rules;
mod schematic;
mod schematic_layout;
mod sheets;
mod snapshot;
mod snapshot_diff;
mod store;
mod tree;
mod types;
mod wires;

pub use bom::*;
pub use device_info::*;
pub use device_view::*;
pub use drawing::*;
pub use extras::*;
pub use functional::*;
pub use groups::*;
pub use impact::*;
pub use junction::*;
pub use logical_wire::*;
pub use mates::*;
pub use part_usage::*;
pub use power::*;
pub use power_calc::*;
pub use project::*;
pub use recycle::*;
pub use rules::*;
pub use schematic::*;
pub use schematic_layout::*;
pub use sheets::*;
pub use snapshot::*;
pub use snapshot_diff::*;
pub use store::*;
pub use tree::*;
pub use types::*;
pub use wires::*;

use std::path::PathBuf;

use serde_json::Value;

/// 一条线束的全部内容（`h-xxxx/meta.json`）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Harness {
    pub id: String,
    pub code: String,
    pub name: String,
    pub remark: String,
    /// 图号（一条线束可以有多个图号 —— 图纸是属性，不是容器）。
    pub drawings: Vec<String>,
    /// 图纸属性（标题栏 / 图框）：编号、版本、图幅、比例、单位、签发人。
    pub drawing_props: DrawingProps,
    /// 修订记录：按时间从旧到新。
    pub revisions: Vec<RevisionEntry>,
    pub connectors: Vec<Connector>,
    pub nodes: Vec<Node>,
    pub segments: Vec<Segment>,
    /// 固定点 / 包覆 / 手工附件（阶段 3，3.2 / 3.3 / 3.5）。老数据缺省为空表。
    pub fixed_points: Vec<FixedPoint>,
    pub protections: Vec<Protection>,
    pub attachments: Vec<Attachment>,
    /// 线组（双绞 / 屏蔽）。成员靠 `Wire.group` 反查，不存这里（§20）。
    pub groups: Vec<WireGroup>,
    /// 节点 id 的序号游标：**只增不减**。
    ///
    /// `next_id` 取的是「现存 id 的最大值 + 1」，删掉编号最大的那个节点后，下一个新点
    /// 会把这个号捡回来。目前导线还没记节点端点，所以看不出问题；一旦并接点被导线指着，
    /// 旧导线就会「指到」新节点（同一个 id，两个含义）。这里记一个水位，删了也退不回去。
    pub node_seq: u32,
    /// 分支段 id 的序号游标，同上。
    pub segment_seq: u32,
    /// 这份是从哪个目录读的（`None` = 用默认根；数据库模式下也保存虚拟目录供历史用）。
    path: Option<PathBuf>,
    /// 是否走 SQLite（生产默认）；`place_at(temp)` 的文件级测试保持 false。
    pub(super) db_backed: bool,
}

/// 一条线束的孔位表与导线表（只读批量结果）。
///
/// 器件页 / 配对索引 / 电源汇总都要一次看全束的孔位和导线；以前每个接插件
/// 各调一次 `load_pins()`，数据库模式下等于每个接插件重开一次连接。安卓的
/// 共享存储上这一步很贵，所以统一走 [`Harness::load_tables`] 一次读完。
#[derive(Debug, Clone, Default)]
pub struct HarnessTables {
    pub pins: std::collections::BTreeMap<String, PinSet>,
    pub wires: Vec<Wire>,
}

fn empty_pins(connector: &str) -> PinSet {
    PinSet {
        connector: connector.to_string(),
        configs: std::collections::BTreeMap::new(),
    }
}

impl Harness {
    pub fn new(id: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            code: code.into(),
            name: String::new(),
            remark: String::new(),
            drawings: Vec::new(),
            drawing_props: DrawingProps::default(),
            revisions: Vec::new(),
            connectors: Vec::new(),
            nodes: Vec::new(),
            segments: Vec::new(),
            fixed_points: Vec::new(),
            protections: Vec::new(),
            attachments: Vec::new(),
            groups: Vec::new(),
            node_seq: 0,
            segment_seq: 0,
            path: None,
            db_backed: false,
        }
    }

    /// 这条线束的目录。
    ///
    /// 读回来的对象自带 `path`；新建的由 [`Harness::place_at`] 在落盘前指定。
    /// 两条都没有时按 id 扫项目目录兜底 —— 那是给「手上只有引用」的地方用的，
    /// 命令层知道项目，应当走 `store::load_in` 而不是这里。
    fn dir(&self) -> PathBuf {
        match &self.path {
            Some(path) => path.clone(),
            None => harness_dir(&self.id).unwrap_or_else(|| harness_root().join(&self.id)),
        }
    }

    /// 指定这条线束落在哪个目录下（`store::create` 用具名项目目录，别处不该调）。
    pub fn place_at(&mut self, dir: PathBuf) {
        self.path = Some(dir);
    }

    /// 加一个接插件：分配 id 与编号（`<线束代号><两位序号>`，如 `EN03`）。
    ///
    /// 编号只是显示用的，重复了也不影响引用 —— 但重复会让图纸上看不出是哪一条，
    /// 所以生成时按「现有最大序号 + 1」来，改过的就随它去。
    pub fn add_connector(&mut self, mut connector: Connector) -> Connector {
        if connector.id.trim().is_empty() {
            connector.id = next_id(self.connectors.iter().map(|item| item.id.as_str()), "c-");
        }
        if connector.code.trim().is_empty() {
            connector.code = connector_code(&self.code, &self.connectors);
        }
        self.connectors.push(connector.clone());
        connector
    }

    pub fn connector(&self, id: &str) -> Option<&Connector> {
        self.connectors.iter().find(|item| item.id == id)
    }

    /// 让走向树与接插件清单保持一致：每台接插件有且只有一个走向节点。
    ///
    /// 保存时调用：清掉指向已删接插件的节点、给漏掉的接插件补节点（树已有结构时）。
    pub fn sync_connector_nodes(&mut self) {
        let (node_seq, segment_seq) = tree::sync_connector_nodes(
            &self.connectors,
            &mut self.nodes,
            &mut self.segments,
            self.node_seq,
            self.segment_seq,
        );
        self.node_seq = node_seq;
        self.segment_seq = segment_seq;
    }

    /// 读取旧数据时在内存里补齐缺的接插件节点，不删原本就有的异常节点。
    pub fn ensure_connector_nodes(&mut self) {
        let (node_seq, segment_seq) = tree::ensure_connector_nodes(
            &self.connectors,
            &mut self.nodes,
            &mut self.segments,
            self.node_seq,
            self.segment_seq,
        );
        self.node_seq = node_seq;
        self.segment_seq = segment_seq;
    }

    /// 花名册里这一行的样子（`index.json` 用）。
    pub fn head(&self) -> HarnessHead {
        HarnessHead {
            id: self.id.clone(),
            code: self.code.clone(),
            name: self.name.clone(),
            connector_count: self.connectors.len(),
            remark: self.remark.clone(),
        }
    }

    /// `meta.json` 的内容。快照也存这一份，避免两处各拼一套字段。
    pub(super) fn meta_json(&self) -> Value {
        let nodes: Vec<Value> = self
            .nodes
            .iter()
            .map(|node| {
                serde_json::json!({
                    "id": node.id, "类型": node.kind, "接插件": node.connector,
                    "名称": node.name, "备注": node.remark, "坐标": node.coord,
                })
            })
            .collect();
        let segments: Vec<Value> = self
            .segments
            .iter()
            .map(|segment| {
                serde_json::json!({
                    "id": segment.id, "起点": segment.from, "终点": segment.to,
                    "长度": segment.length_mm, "长度来源": segment.length_src,
                    "包扎方式": segment.wrap, "方向": segment.dir,
                })
            })
            .collect();
        let doc = serde_json::json!({
            "id": self.id,
            "线束号": self.code,
            "名称": self.name,
            "备注": self.remark,
            "图号": self.drawings,
            "图纸属性": self.drawing_props.to_json(),
            "修订记录": self.revisions.iter().map(RevisionEntry::to_json).collect::<Vec<_>>(),
            "接插件": self.connectors.iter().map(Connector::to_json).collect::<Vec<_>>(),
            "节点": nodes,
            "分支段": segments,
            "固定点": self.fixed_points.iter().map(FixedPoint::to_json).collect::<Vec<_>>(),
            "包覆": self.protections.iter().map(Protection::to_json).collect::<Vec<_>>(),
            "附件": self.attachments.iter().map(Attachment::to_json).collect::<Vec<_>>(),
            "线组": self
                .groups
                .iter()
                .map(WireGroup::to_json)
                .collect::<Vec<_>>(),
            // 序号游标：写进 meta.json 才管用（内存里算出来的存不住）
            "节点序号": self.node_seq,
            "段序号": self.segment_seq,
        });
        doc
    }

    /// 落盘 `meta.json`（数据库模式下写 SQLite）。
    pub fn save(&self) -> Result<(), String> {
        if self.db_backed {
            return db::save_harness_self(self);
        }
        let dir = self.dir();
        std::fs::create_dir_all(dir.join("pins")).map_err(|e| format!("线束目录建不出来：{e}"))?;
        let text = serde_json::to_string_pretty(&self.meta_json())
            .map_err(|e| format!("序列化线束失败：{e}"))?;
        crate::catalog::write_atomic(&dir.join("meta.json"), text.as_bytes())
    }

    /// 从目录读（目录名 = id）。**扫全部项目目录找它** —— 只有 id 时用这个；
    /// 知道项目的地方走 `store::load_in`，不多扫一遍。
    pub fn load(id: &str) -> Result<Self, String> {
        if let Ok(harness) = db::load_harness_any(id) {
            return Ok(harness);
        }
        match harness_dir(id) {
            Some(dir) => Self::load_at(&dir, id),
            None => Err(format!("没有线束 {id}：任何项目里都找不到它")),
        }
    }

    /// 从旧目录（`meta.json`）读线束；回收站快照与旧数据兼容走它。
    pub fn load_at(dir: &std::path::Path, id: &str) -> Result<Self, String> {
        let text = std::fs::read_to_string(dir.join("meta.json"))
            .map_err(|e| format!("读不到线束 {id}：{e}"))?;
        let doc: Value =
            serde_json::from_str(&text).map_err(|e| format!("线束 {id} 的 meta.json 坏了：{e}"))?;
        let mut harness = Self::from_meta_json(&doc, Some(dir.to_path_buf()), id)?;
        harness.ensure_connector_nodes();
        Ok(harness)
    }

    /// 从一份 meta 内容读出线束（快照对比也走这里，避免两套解析）。
    pub(super) fn from_meta_json(
        doc: &Value,
        path: Option<PathBuf>,
        id: &str,
    ) -> Result<Self, String> {
        if !doc.is_object() {
            return Err(format!("线束 {id} 的 meta.json 不是对象"));
        }
        Ok(Self {
            id: text_at(doc, "id").if_empty(id),
            code: text_at(doc, "线束号"),
            name: text_at(doc, "名称"),
            remark: text_at(doc, "备注"),
            drawings: string_list(doc.get("图号")),
            drawing_props: DrawingProps::from_json(doc.get("图纸属性")),
            revisions: list_at(doc, "修订记录")
                .iter()
                .map(RevisionEntry::from_json)
                .filter(|entry| !entry.is_blank())
                .collect(),
            connectors: list_at(doc, "接插件")
                .iter()
                .filter_map(Connector::from_json)
                .collect(),
            nodes: list_at(doc, "节点")
                .iter()
                .map(|node| Node {
                    id: text_at(node, "id"),
                    kind: text_at(node, "类型"),
                    connector: text_at(node, "接插件"),
                    name: text_at(node, "名称"),
                    remark: text_at(node, "备注"),
                    coord: text_at(node, "坐标"),
                })
                .collect(),
            segments: list_at(doc, "分支段")
                .iter()
                .map(|segment| Segment {
                    id: text_at(segment, "id"),
                    from: text_at(segment, "起点"),
                    to: text_at(segment, "终点"),
                    length_mm: number_at(segment, "长度").map(|n| n as u32),
                    length_src: text_at(segment, "长度来源"),
                    wrap: text_at(segment, "包扎方式"),
                    dir: text_at(segment, "方向"),
                })
                .collect(),
            fixed_points: list_at(doc, "固定点")
                .iter()
                .filter_map(FixedPoint::from_json)
                .collect(),
            protections: list_at(doc, "包覆")
                .iter()
                .filter_map(Protection::from_json)
                .collect(),
            attachments: list_at(doc, "附件")
                .iter()
                .filter_map(Attachment::from_json)
                .collect(),
            groups: list_at(doc, "线组")
                .iter()
                .filter_map(WireGroup::from_json)
                .collect(),
            node_seq: number_at(doc, "节点序号").map(|n| n as u32).unwrap_or(0),
            segment_seq: number_at(doc, "段序号").map(|n| n as u32).unwrap_or(0),
            path,
            db_backed: false,
        })
    }

    fn pins_path(&self, connector: &str) -> PathBuf {
        self.dir().join("pins").join(format!("{connector}.json"))
    }

    /// 读一个接插件的孔位表。没有记录 = 空表（不是错误：还没开始填）。
    pub fn load_pins(&self, connector: &str) -> PinSet {
        let empty = || empty_pins(connector);
        if self.db_backed {
            return db::load_pins_by_id(&self.id, connector).unwrap_or_else(|_| empty());
        }
        let Ok(text) = std::fs::read_to_string(self.pins_path(connector)) else {
            return empty();
        };
        let Ok(doc) = serde_json::from_str::<Value>(&text) else {
            return empty();
        };
        let mut set = PinSet::from_json(&doc);
        if set.connector.is_empty() {
            set.connector = connector.to_string();
        }
        set
    }

    /// 一次读回全部接插件的孔位表（数据库模式共用一个连接）。
    pub fn load_all_pins(&self) -> std::collections::BTreeMap<String, PinSet> {
        if self.db_backed {
            let ids: Vec<String> = self.connectors.iter().map(|item| item.id.clone()).collect();
            if let Ok(pins) = db::load_all_pins_by_id(&self.id, &ids) {
                return pins;
            }
            return self
                .connectors
                .iter()
                .map(|item| (item.id.clone(), empty_pins(&item.id)))
                .collect();
        }
        self.connectors
            .iter()
            .map(|item| (item.id.clone(), self.load_pins(&item.id)))
            .collect()
    }

    /// 按接插件顺序返回孔位表（没建过的给空表）。
    pub fn load_pin_sets_in_order(&self) -> Vec<PinSet> {
        let mut sets = self.load_all_pins();
        self.connectors
            .iter()
            .map(|item| {
                sets.remove(&item.id)
                    .unwrap_or_else(|| empty_pins(&item.id))
            })
            .collect()
    }

    /// 一次读回本条线束的孔位表与导线表。
    pub fn load_tables(&self) -> HarnessTables {
        if self.db_backed {
            let ids: Vec<String> = self.connectors.iter().map(|item| item.id.clone()).collect();
            return match db::load_tables_by_id(&self.id, &ids) {
                Ok((pins, wires)) => HarnessTables { pins, wires },
                Err(_) => HarnessTables {
                    pins: self
                        .connectors
                        .iter()
                        .map(|item| (item.id.clone(), empty_pins(&item.id)))
                        .collect(),
                    wires: Vec::new(),
                },
            };
        }
        HarnessTables {
            pins: self
                .connectors
                .iter()
                .map(|item| (item.id.clone(), self.load_pins(&item.id)))
                .collect(),
            wires: self.load_wires(),
        }
    }

    /// 写一个接插件的孔位表。
    pub fn save_pins(&self, set: &PinSet) -> Result<(), String> {
        if set.connector.trim().is_empty() {
            return Err("孔位表没有接插件 id".to_string());
        }
        if self.db_backed {
            return db::save_pins(&self.id, set);
        }
        let dir = self.dir().join("pins");
        std::fs::create_dir_all(&dir).map_err(|e| format!("孔位目录建不出来：{e}"))?;
        let text = serde_json::to_string_pretty(&set.to_json())
            .map_err(|e| format!("序列化孔位失败：{e}"))?;
        crate::catalog::write_atomic(&self.pins_path(&set.connector), text.as_bytes())
    }
}

#[cfg(test)]
#[path = "harness_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "harness/snapshot_tests.rs"]
mod snapshot_tests;

#[cfg(test)]
#[path = "harness/functional_tests.rs"]
mod functional_tests;

#[cfg(test)]
#[path = "harness/part_usage_tests.rs"]
mod part_usage_tests;
