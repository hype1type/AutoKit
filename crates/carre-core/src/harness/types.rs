//! 线束的数据类型（只放结构与序列化，不放目录读写）。
//!
//! 类型那一列对应现有的块类型（`docs/harness-model.md` §3），实现时不新造类型。
//! 引用一律用内部 id（`c-0001`），编号（`EN03`）只是显示用的。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::functional::{DeviceFunctional, DistributionBox};

/// 孔位三态。
///
/// **「空置」和「预留」必须分开**：「空置」= 没装端子、要装盲堵；
/// 「预留」= 留着将来用、图纸上要标但不装盲堵。合成一个「空」状态，
/// BOM 的盲堵数量就算错，图纸也没法标（§3.3.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinState {
    Used,
    Blank,
    Reserved,
}

impl PinState {
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "已用" | "used" => Self::Used,
            "预留" | "reserved" => Self::Reserved,
            _ => Self::Blank,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Used => "已用",
            Self::Blank => "空置",
            Self::Reserved => "预留",
        }
    }

    /// 这个孔要不要装盲堵（只有「空置」要）。
    pub fn needs_blind_plug(self) -> bool {
        matches!(self, Self::Blank)
    }
}

/// 走向树的节点类型（阶段 5 才用，但结构从第一天就立着 —— §8 第 1、4 条）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Connector,
    Junction,
    Grommet,
    FixPoint,
    /// 电气并接点（几根导线在这里压在一起 / 焊在一起）。
    ///
    /// 和 `Junction`（走向树的分支点）**不是一回事**：分支点是线束物理走向
    /// 分叉的地方，它不在电气上连通任何东西；并接点的全部意义就是「这几根线
    /// 是通的」。所以并接点**不参与走向树的校验**（它不在树里，见 `tree.rs`）。
    Splice,
}

impl NodeKind {
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "接插件" | "connector" => Self::Connector,
            "并接点" | "splice" => Self::Splice,
            "过孔" | "grommet" => Self::Grommet,
            "固定点" | "fixed" => Self::FixPoint,
            _ => Self::Junction,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Connector => "接插件",
            Self::Junction => "分支点",
            Self::Grommet => "过孔",
            Self::FixPoint => "固定点",
            Self::Splice => "并接点",
        }
    }
}

/// 线组的三种形态（§20）。
///
/// 「双绞屏蔽」单独一档而不是「双绞 + 屏蔽」两个布尔：两件事同时做时，
/// 屏蔽层是包在绞好的那对**外面**，顺序有意义，两个开关表达不出来。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    Twisted,
    Shielded,
    Both,
}

impl GroupKind {
    /// 认不出来就是 `None` —— 由调用方报错，**不要**默默当双绞（那会漏掉一条真错）。
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "双绞" | "twisted" => Some(Self::Twisted),
            "屏蔽" | "shielded" => Some(Self::Shielded),
            "双绞屏蔽" | "双绞+屏蔽" | "both" => Some(Self::Both),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Twisted => "双绞",
            Self::Shielded => "屏蔽",
            Self::Both => "双绞屏蔽",
        }
    }

    /// 要不要绞（至少两根）。
    pub fn twisted(self) -> bool {
        matches!(self, Self::Twisted | Self::Both)
    }

    /// 有没有屏蔽层（要写引出线 / 屏蔽方式）。
    pub fn shielded(self) -> bool {
        matches!(self, Self::Shielded | Self::Both)
    }
}

/// 线束清单里的一行（`index.json`）。列表页只读这份，不碰 meta。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessHead {
    /// 内部 id（`h-0001`），**永不改**。
    pub id: String,
    /// 线束号（`HX-0101`），显示用，可改。
    pub code: String,
    pub name: String,
    pub connector_count: usize,
    pub remark: String,
}

impl HarnessHead {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "id": self.id,
            "线束号": self.code,
            "名称": self.name,
            "接插件数": self.connector_count,
            "备注": self.remark,
        })
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let id = text_at(value, "id");
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            code: text_at(value, "线束号"),
            name: text_at(value, "名称"),
            connector_count: number_at(value, "接插件数").unwrap_or(0) as usize,
            remark: text_at(value, "备注"),
        })
    }
}

/// 接插件。**必填「所属线束」** —— 物理上不存在不属于任何线束的接插件（§2.3）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Connector {
    pub id: String,
    /// 编号 `EN03`（线束代号 + 两位序号）：自动生成，可改。
    pub code: String,
    /// 名称：给人看的，比如「顶灯 1」「行李架总插头」。图纸上写在编号下面；空 = 显示型号。
    pub name: String,
    /// 所属器件 id。空 = 对接件 / 悬空端。
    pub device_id: String,
    /// 公 / 母 / 无线。
    pub role: String,
    /// 接插件库里的护套件号；空 = 未绑定型号的占位接插件（先按孔数建，之后再绑定）。
    ///
    /// 非空时必须能追到库里那条 —— 型号不是自由文本，否则 BOM 算不出护套。
    pub model: String,
    /// 孔数：先定孔数时可以独立填；绑定型号后以型号带出的孔数为准，仍可手工覆盖
    /// （同型号有多种孔数规格时）。
    pub cavities: u32,
    /// 配对件的引用：`<线束 id>/<接插件 id>`（`h-0002/c-0001`），空 = 没配。
    ///
    /// **必须带线束**：接插件 id 只在一条线束里唯一（每条都从 `c-0001` 开始），
    /// 只写 `c-0001` 到底指哪条线束的，得靠猜。
    pub mate: String,
    /// 孔号映射：非 1-1 才填，`1-2,2-1`。
    pub pin_map: String,
    /// 画在哪几张图上：`图号/页次`（`HX-0101-00/2`），页次可省（= 整张图）。
    ///
    /// 标在**接插件**上而不是导线：导线几百根，一根根标图页必然和实际对不上；
    /// 接插件几十个，标完导线就自动继承了（`sheets::wire_sheets`）。
    pub sheets: Vec<String>,
    pub remark: String,
    /// 图纸视角：`插合面`（默认，从插头正面看）/ `接线面`（从压线侧看，左右镜像）。
    /// 空 = 未填，图上不猜。
    pub view_side: String,
    /// 孔号起始角：`左上` / `右上` / `左下` / `右下`；空 = 默认从左上一路排。
    pub pin_start: String,
    /// 锁扣位置：`上` / `下` / `左` / `右` / `无`；空 = 未填。
    pub latch: String,
}

impl Connector {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "id": self.id,
            "编号": self.code,
            "名称": self.name,
            "器件": self.device_id,
            "角色": self.role,
            "型号": self.model,
            "孔数": self.cavities,
            "配对件": self.mate,
            "孔号映射": self.pin_map,
            "所在图页": self.sheets,
            "备注": self.remark,
            "视角": self.view_side,
            "孔号起始": self.pin_start,
            "锁扣": self.latch,
        })
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let id = text_at(value, "id");
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            code: text_at(value, "编号"),
            name: text_at(value, "名称"),
            device_id: text_at(value, "器件"),
            role: text_at(value, "角色"),
            model: text_at(value, "型号"),
            cavities: number_at(value, "孔数").unwrap_or(0) as u32,
            mate: text_at(value, "配对件"),
            pin_map: text_at(value, "孔号映射"),
            sheets: string_list(value.get("所在图页")),
            remark: text_at(value, "备注"),
            view_side: text_at(value, "视角"),
            pin_start: text_at(value, "孔号起始"),
            latch: text_at(value, "锁扣"),
        })
    }
}

/// 一个孔。**孔号由孔数生成，不许自由填**（消掉「孔号写错」这一类错）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pin {
    pub no: String,
    pub state: String,
    /// 信号名（`KL30` / `CAN_H`）：**这是键**，不是显示名（§5.3）。
    ///
    /// 存的是**用户写的原文**，不做归一化回写 —— 图纸上的字要和这里一致，
    /// 悄悄改掉别人写的 `CAN-H` 是更坏的事。比对时用 `code`（§24）。
    pub signal: String,
    /// 规范代号（`30` / `CAN_H`）：由信号规则解析出来的**归一键**，查重与规则匹配用。
    /// 空 = 还没归到任何规则（老数据、或用户写了个规则表里没有的名字）。
    pub code: String,
    /// 功能描述：给人看的，随便改。
    pub desc: String,
    /// 描述是从哪来的：`规则` / `手动` / `沿用`，空 = 老数据。
    ///
    /// **手动改过的不再自动覆盖**（§24）：规则只填「空着 / 规则填的」那些，
    /// 谁手写过一句，系统就再也不动它。
    pub desc_src: String,
    pub kind: String,
    pub dir: String,
    /// 额定电流，mA 存（§6）。
    pub current_ma: Option<u32>,
    /// 线径要求，`mm² × 100` 存。
    pub wire: Option<u32>,
    /// 端子系列（2.8 / 4.8 / 6.3）：**选型器靠它约束**，缺了就没法筛。
    pub terminal: String,
    /// 供电来源：保险丝 id（`f-0001`），空 = 没指定。**只有「电源」孔用**（§21）。
    ///
    /// 存在孔上而不是另建一张「分配表」：一个孔只有一个供电来源，两处写必然对不上。
    pub fuse: String,
    /// 保险丝的虚拟端子：`IN` / `OUT`，空 = 老数据按 `OUT`（保险丝下游负载孔）算。
    ///
    /// 保险丝没有真实接插件孔位，所以 `IN` / `OUT` 只是逻辑端子：同一个保险丝
    /// 的 IN 和 OUT 必须是两个网络，否则进线和出线在电气模型里会被并成一点。
    pub fuse_terminal: String,
    /// 接地点 id（`gp-0001`），空 = 没指定。**只有「接地」孔用**（§21）。
    pub ground: String,
    /// 绑定的器件 id（`d-0001`）：说明「这个孔接在哪个器件的功能端口上」。
    pub device_id: String,
    /// 器件的功能端口 id（继电器 86 / 30 / 87，开关 1 / 2）。
    pub device_port: String,
    pub remark: String,
}

impl Pin {
    /// 保险丝虚拟端子的规范写法：`IN` / `OUT`，空串表示老数据（按 `OUT` 处理）。
    /// 兼容常见中文输入；认不出的值一律当空，不把脏字写进模型。
    pub fn normalize_fuse_terminal(raw: &str) -> String {
        match raw.trim().to_ascii_uppercase().as_str() {
            "IN" | "输入" => "IN".to_string(),
            "OUT" | "输出" => "OUT".to_string(),
            _ => String::new(),
        }
    }

    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "孔号": self.no,
            "状态": self.state,
            "信号名": self.signal,
            "代号": self.code,
            "功能": self.desc,
            "描述来源": self.desc_src,
            "类型": self.kind,
            "方向": self.dir,
            "额定电流": self.current_ma,
            "线径": self.wire,
            "端子系列": self.terminal,
            "保险丝": self.fuse,
            "保险丝端子": self.fuse_terminal,
            "接地点": self.ground,
            "器件": self.device_id,
            "功能端口": self.device_port,
            "备注": self.remark,
        })
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let no = text_at(value, "孔号");
        if no.is_empty() {
            return None;
        }
        Some(Self {
            no,
            state: {
                let raw = text_at(value, "状态");
                PinState::parse(&raw).as_str().to_string()
            },
            signal: text_at(value, "信号名"),
            code: text_at(value, "代号"),
            desc: text_at(value, "功能"),
            desc_src: text_at(value, "描述来源"),
            kind: text_at(value, "类型"),
            dir: text_at(value, "方向"),
            current_ma: number_at(value, "额定电流").map(|n| n as u32),
            wire: number_at(value, "线径").map(|n| n as u32),
            terminal: text_at(value, "端子系列"),
            fuse: text_at(value, "保险丝"),
            fuse_terminal: Self::normalize_fuse_terminal(&text_at(value, "保险丝端子")),
            ground: text_at(value, "接地点"),
            device_id: text_at(value, "器件"),
            device_port: text_at(value, "功能端口"),
            remark: text_at(value, "备注"),
        })
    }

    /// 已用的孔必须有信号名 —— 这是录入约束里最便宜、最有效的一条。
    pub fn is_complete(&self) -> bool {
        match PinState::parse(&self.state) {
            PinState::Used => !self.signal.trim().is_empty(),
            _ => true,
        }
    }
}

/// 一个接插件的孔位定义：**按配置整份复制**，不存差异（§7.4）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PinSet {
    pub connector: String,
    /// 配置名 → 孔位表。v1 只有一份（`标准`），结构上先留这一层。
    pub configs: BTreeMap<String, Vec<Pin>>,
}

impl PinSet {
    /// 默认配置名。v1 只支持它。
    pub const DEFAULT_CONFIG: &'static str = "标准";

    /// 取某个配置的孔位；没有就返回空表（不 panic）。
    pub fn pins(&self, config: &str) -> &[Pin] {
        self.configs.get(config).map(Vec::as_slice).unwrap_or(&[])
    }

    /// 当前用的配置（有「标准」就用它，否则第一个，再没有就是「标准」）。
    pub fn active_config(&self) -> String {
        if self.configs.contains_key(Self::DEFAULT_CONFIG) {
            return Self::DEFAULT_CONFIG.to_string();
        }
        self.configs
            .keys()
            .next()
            .cloned()
            .unwrap_or_else(|| Self::DEFAULT_CONFIG.to_string())
    }

    /// 按孔数铺一张空表（孔号 1..n，状态全「空置」）。
    ///
    /// 铺之前会保留已有的同号孔，人填过的功能不会因为改孔数被抹掉。
    pub fn ensure_pins(&mut self, config: &str, cavities: u32) {
        let table = self.configs.entry(config.to_string()).or_default();
        let existing: BTreeMap<String, Pin> =
            table.drain(..).map(|pin| (pin.no.clone(), pin)).collect();
        *table = crate::harness::pin_numbers(cavities)
            .into_iter()
            .map(|no| {
                existing.get(&no).cloned().unwrap_or(Pin {
                    no,
                    state: PinState::Blank.as_str().to_string(),
                    ..Pin::default()
                })
            })
            .collect();
    }

    pub(super) fn to_json(&self) -> Value {
        let configs: serde_json::Map<String, Value> = self
            .configs
            .iter()
            .map(|(name, pins)| {
                (
                    name.clone(),
                    Value::Array(pins.iter().map(Pin::to_json).collect()),
                )
            })
            .collect();
        serde_json::json!({ "接插件": self.connector, "配置": Value::Object(configs) })
    }

    pub(super) fn from_json(value: &Value) -> Self {
        let mut configs = BTreeMap::new();
        if let Some(Value::Object(map)) = value.get("配置") {
            for (name, list) in map {
                let pins = match list {
                    Value::Array(items) => items.iter().filter_map(Pin::from_json).collect(),
                    _ => Vec::new(),
                };
                configs.insert(name.clone(), pins);
            }
        }
        Self {
            connector: text_at(value, "接插件"),
            configs,
        }
    }
}

/// 器件（全局，跨线束）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Device {
    pub id: String,
    /// 位号（`A1` / `K3` / `M12`），显示用，可改。
    pub tag: String,
    pub name: String,
    pub category: String,
    pub system_tag: String,
    pub location: String,
    /// 3D 坐标（预留，由 CATIA 宏回填）。
    pub coord: String,
    /// 功能定义（2.2）：继电器 / 开关 / 保险丝 / 负载 / 电源 / 控制器 / 传感器 / 二极管等对外端口与行为。
    pub functional: DeviceFunctional,
    /// 符号库引用（`SymbolDef.id`）。空 = 按功能 / 类别自动匹配原理图符号。
    ///
    /// 只存 id、不把矢量图抄进器件：符号库是跨项目共享的，改一次图形所有器件跟着更新；
    /// 删掉 / 停用后由前端回退自动分类并提示，不阻塞器件打开。
    pub symbol_id: String,
    pub remark: String,
}

impl Device {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "id": self.id,
            "位号": self.tag,
            "名称": self.name,
            "类别": self.category,
            "系统": self.system_tag,
            "位置": self.location,
            "坐标": self.coord,
            "功能定义": serde_json::to_value(&self.functional).unwrap_or(Value::Null),
            "符号": self.symbol_id,
            "备注": self.remark,
        })
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let id = text_at(value, "id");
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            tag: text_at(value, "位号"),
            name: text_at(value, "名称"),
            category: text_at(value, "类别"),
            system_tag: text_at(value, "系统"),
            location: text_at(value, "位置"),
            coord: text_at(value, "坐标"),
            functional: value
                .get("功能定义")
                .cloned()
                .and_then(|raw| serde_json::from_value(raw).ok())
                .unwrap_or_default(),
            symbol_id: text_at(value, "符号"),
            remark: text_at(value, "备注"),
        })
    }
}

/// 长度来源。**有长度就必须有来源**：实测 / 计算 / 估算的可信度差一个量级，
/// 不分来源，用的人没法判断这条长度能不能拿去下料（§3.4.1）。
pub const LENGTH_SOURCES: [&str; 3] = ["实测", "计算", "估算"];

/// 保险丝（**全局**，`power.json`）。
///
/// 为什么是全局而不是属线束：保险丝盒是整车的一个零件，一条保险丝下面挂的孔
/// 通常跨好几条线束。挂在线束里，同一条 `F02` 会被各束各写一份，额定电流改一次
/// 要改五处，而且「这条保险丝上到底挂了谁」永远答不出来（§21）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Fuse {
    /// 内部 id（`f-0001`），**永不改** —— 孔引用的是它。
    pub id: String,
    /// 编号（`F01`）：保险丝盒上印的就是这个，可改。
    pub code: String,
    /// 额定电流，mA 存（与孔的额定电流同一套单位，§6）。`None` = 没填，**不是 0**。
    pub rating_ma: Option<u32>,
    /// 型式：片式 / 方体 / MEGA / 主保险。自由文本，候选由界面给。
    pub kind: String,
    /// 上游：`BAT`（常电）/ `IG`（点火）/ `ACC`（附件），或上游保险丝 id。
    ///
    /// 不建一棵单独的「电源树」实体：上游就是这个字段，链路是顺着它走出来的
    /// （`fuse_chain`）。树和边表两处存，必然有一处先过期。
    pub upstream: String,
    /// 结构化上游端口引用（`器件id:端口id`，如电源的 `B+` 端口）。
    ///
    /// 填了它时优先于 `upstream` 标签：原理图上直接画「器件端口 → 保险丝 IN」的边；
    /// 空 = 沿用 `upstream` 常量 / 上游保险丝 / 同网 supply 端口兜底。
    pub upstream_port: String,
    /// 装在哪个保险丝盒（`IP-1` / `发动机舱 R/B`）。自由文本。
    pub place: String,
    /// 所属配电盒 id（`box-0001`）；空 = 未挂到结构化盒体，沿用 `place`。
    pub box_id: String,
    /// 所属盒内馈电 / 母线代号（`BAT` / `IG` / `ACC`）；空 = 按上游自动匹配。
    pub feed: String,
    /// 盒内槽位号（`12` / `A3`）。
    pub slot: String,
    pub remark: String,
}

impl Fuse {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "id": self.id,
            "编号": self.code,
            "额定电流": self.rating_ma,
            "型式": self.kind,
            "上游": self.upstream,
            "上游端口": self.upstream_port,
            "位置": self.place,
            "配电盒": self.box_id,
            "馈电": self.feed,
            "槽位": self.slot,
            "备注": self.remark,
        })
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let id = text_at(value, "id");
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            code: text_at(value, "编号"),
            rating_ma: number_at(value, "额定电流").map(|n| n as u32),
            kind: text_at(value, "型式"),
            upstream: text_at(value, "上游"),
            upstream_port: text_at(value, "上游端口"),
            place: text_at(value, "位置"),
            box_id: text_at(value, "配电盒"),
            feed: text_at(value, "馈电"),
            slot: text_at(value, "槽位"),
            remark: text_at(value, "备注"),
        })
    }
}

/// 接地点（**全局**，`power.json`）。
///
/// 和保险丝同理：一个搭铁螺柱被好几条线束共用，接地线凑在一个螺柱上是常态。
/// 挂在线束里就答不出「这个螺柱上压了几根线」—— 而这正是接地点要算的东西。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GroundPoint {
    /// 内部 id（`gp-0001`），**永不改** —— 孔引用的是它。
    pub id: String,
    /// 编号（`G1`）：图纸与车身标签上的记号，可改。
    pub code: String,
    /// 在车上的位置：「左前轮罩内螺柱」。
    pub place: String,
    /// 型式：车身搭铁 / 发动机搭铁 / 蓄电池负极 / 模块内部。自由文本。
    ///
    /// 回答的是「**这块地属于哪个部位**」，不是「怎么把它固定上去」—— 后者是
    /// `mount`（§49）。两个问题都得答，混在一列里就答不清。
    pub kind: String,
    /// 固定形式：螺栓搭铁 / 螺纹孔搭铁 / 穿孔螺栓搭铁 / 快插搭铁 / 接地夹 / 编织带。
    ///
    /// 自由文本，但**认得出来的才有专属的拥挤上限**（见前端 `groundCapacity`）：
    /// 快插搭铁端子只有 1~2 个孔位，按螺栓的 6 根去判永远报不出问题，
    /// 反过来把螺栓按 1 根判又天天假报警。
    pub mount: String,
    pub remark: String,
}

impl GroundPoint {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "id": self.id,
            "编号": self.code,
            "位置": self.place,
            "型式": self.kind,
            "固定形式": self.mount,
            "备注": self.remark,
        })
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let id = text_at(value, "id");
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            code: text_at(value, "编号"),
            place: text_at(value, "位置"),
            kind: text_at(value, "型式"),
            mount: text_at(value, "固定形式"),
            remark: text_at(value, "备注"),
        })
    }
}

/// `power.json` 的整份内容：保险丝 + 接地点。
///
/// 两者放一个文件里是因为它们总是一起用：孔位表上一格指保险丝、一格指接地点，
/// 打开「电源分配 / 接地」页两样都要。分成两个文件只会多一次读写。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PowerSet {
    pub fuses: Vec<Fuse>,
    pub grounds: Vec<GroundPoint>,
    /// 配电盒 / 保险丝盒（2.2）：盒体、上游进线；保险丝通过 `box_id` / `slot` 落槽。
    pub boxes: Vec<DistributionBox>,
}

/// 一根导线（属线束）。
///
/// 端点是**两段引用**：接插件 id + 孔号。用 id 不用编号 —— 编号会改（§5.1）。
/// 孔号是字符串（v1 是纯数字，但结构上不假设），它只在所属接插件内唯一。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wire {
    /// 内部 id（`w-0001`），**永不改**。
    pub id: String,
    /// 线号（`W0001`）：显示用，也是人找线的那把钥匙，可改。
    pub no: String,
    pub from_connector: String,
    pub from_pin: String,
    /// 起点是一个**并接点**时，这里是节点 id（`n-0007`），此时 `from_connector` /
    /// `from_pin` 必须为空（一个端点只有一个落点，§23）。
    pub from_node: String,
    pub to_connector: String,
    pub to_pin: String,
    /// 终点是并接点时的节点 id，同上。
    pub to_node: String,
    /// 线径，`mm² × 100`（§6）。
    pub wire: Option<u32>,
    /// 主色代号（国标 11 色，存代号不存 RGB —— 颜色是图纸语言，§5.4）。
    pub color: String,
    /// 条色（日系双色）：空的表示单色。
    pub color2: String,
    /// mm，整数。
    pub length_mm: Option<u32>,
    /// 实测 / 计算 / 估算；有长度时不许空。
    pub length_src: String,
    /// 线组（双绞 / 屏蔽束）：v1 只留字段，不校验。
    pub group: String,
    /// 经过的分支段 id（阶段 5 用，v1 留空）。
    pub segments: Vec<String>,
    pub remark: String,
}

impl Wire {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "id": self.id,
            "线号": self.no,
            "起点接插件": self.from_connector,
            "起点孔": self.from_pin,
            "起点节点": self.from_node,
            "终点接插件": self.to_connector,
            "终点孔": self.to_pin,
            "终点节点": self.to_node,
            "线径": self.wire,
            "颜色": self.color,
            "条色": self.color2,
            "长度": self.length_mm,
            "长度来源": self.length_src,
            "线组": self.group,
            "经过分支": self.segments,
            "备注": self.remark,
        })
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let no = text_at(value, "线号");
        let id = text_at(value, "id");
        // 线号与 id 都没有的行是垃圾（手改坏了文件），跳过而不是 panic
        if no.is_empty() && id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            no,
            from_connector: text_at(value, "起点接插件"),
            from_pin: text_at(value, "起点孔"),
            from_node: text_at(value, "起点节点"),
            to_connector: text_at(value, "终点接插件"),
            to_pin: text_at(value, "终点孔"),
            to_node: text_at(value, "终点节点"),
            wire: number_at(value, "线径").map(|n| n as u32),
            color: text_at(value, "颜色"),
            color2: text_at(value, "条色"),
            length_mm: number_at(value, "长度").map(|n| n as u32),
            length_src: text_at(value, "长度来源"),
            group: text_at(value, "线组"),
            segments: string_list(value.get("经过分支")),
            remark: text_at(value, "备注"),
        })
    }

    /// 起点与终点是不是同一个落点。自连一定是录错了。
    ///
    /// 并接点也要判：`J1 → J1` 一根线压在自己身上，图上是零长度的圈。
    pub fn is_self_loop(&self) -> bool {
        if !self.from_node.trim().is_empty() {
            return self.from_node.trim() == self.to_node.trim();
        }
        !self.from_connector.is_empty()
            && self.from_connector == self.to_connector
            && self.from_pin == self.to_pin
    }
}

/// 线组：双绞的一对、屏蔽的一束（§20）。
///
/// **成员不存在这里**，靠 `Wire.group` 反查。存一份成员清单就必然和导线表
/// 对不上（和 BOM 不落盘是同一个理由），而「哪几根线被绞在一起」在导线表里
/// 本来就有一格写着。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WireGroup {
    /// 内部 id（`g-0001`），**永不改** —— 导线引用的是它。
    pub id: String,
    /// 组号（`P1` / `S1`）：图纸上标的就是这个，可改。
    pub code: String,
    pub name: String,
    /// 双绞 / 屏蔽 / 双绞屏蔽（[`GroupKind`]）。
    pub kind: String,
    /// 节距，mm（双绞才有；公差写备注 —— 图纸上「20±5」不是数值）。
    pub pitch_mm: Option<u32>,
    /// 屏蔽方式：编织 / 铝箔 / 缠绕。自由文本，候选由界面给。
    pub shield: String,
    /// 屏蔽引出线接哪儿：`<接插件 id>/<孔号>`，空 = 靠屏蔽夹接车身。
    ///
    /// **不强制填**：两端悬空接外壳是常规做法，逼人填一个孔会逼出假数据。
    /// 但填了就必须指到本束真有的孔上 —— 指错了等于屏蔽没接地。
    pub drain: String,
    pub remark: String,
}

impl WireGroup {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "id": self.id,
            "组号": self.code,
            "名称": self.name,
            "类型": self.kind,
            "节距": self.pitch_mm,
            "屏蔽方式": self.shield,
            "引出线": self.drain,
            "备注": self.remark,
        })
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let id = text_at(value, "id");
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            code: text_at(value, "组号"),
            name: text_at(value, "名称"),
            kind: text_at(value, "类型"),
            pitch_mm: number_at(value, "节距").map(|n| n as u32),
            shield: text_at(value, "屏蔽方式"),
            drain: text_at(value, "引出线"),
            remark: text_at(value, "备注"),
        })
    }
}

/// 保存前的一份快照（`wires/.history/`）。
///
/// **整份存，不存 diff**：一条线束的分片总共才几百 KB，完整快照比对行改增删
/// 简单得多，也不会出现「回放到一半对不上」。只留最近若干份（见 `wires`）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WireSnapshot {
    /// 时间戳串（也是文件名），`20261208-211530-123`。
    pub stamp: String,
    /// 便于界面显示的时间。
    pub at: String,
    pub wires: Vec<Wire>,
}

/// 走向树的一个节点（阶段 5 的界面才用；现在只存不画）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Node {
    pub id: String,
    pub kind: String,
    /// 接插件 id（只有「接插件」类节点才有）。
    pub connector: String,
    pub name: String,
    /// 备注：给人看的补充说明（分支点上会画到线束图里，带避让）。
    pub remark: String,
    pub coord: String,
}

/// 走向树的一条边。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Segment {
    pub id: String,
    pub from: String,
    pub to: String,
    /// mm，整数（§6）。
    pub length_mm: Option<u32>,
    pub length_src: String,
    pub wrap: String,
    /// 这一段从上级往哪个方向走：`上` / `下` / `右`，空 = 自动。
    ///
    /// **方向不是坐标**（§8 第 3、5 条）：它只说「朝哪边走」，走多远由 `length_mm`
    /// 定，具体几个像素仍由布局函数算。所以它进数据不违规，反而是「分支往哪拐」
    /// 这个信息的唯一正确存法 —— 存成像素的话换画布就得重排。
    ///
    /// `左` 暂不支持：单主干的图上向左必然压回已画区域，两张图都没法自洽。
    pub dir: String,
}

// ───────────────────────────── json 小工具 ─────────────────────────────

pub(super) fn text_at(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

pub(super) fn number_at(value: &Value, key: &str) -> Option<u64> {
    match value.get(key) {
        Some(Value::Number(number)) => number.as_u64(),
        Some(Value::String(text)) => text.trim().parse::<u64>().ok(),
        _ => None,
    }
}

pub(super) fn list_at<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    match value.get(key) {
        Some(Value::Array(items)) => items,
        _ => &[],
    }
}

pub(super) fn string_list(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.as_str().map(|text| text.trim().to_string()))
            .filter(|text| !text.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) trait IfEmpty {
    fn if_empty(self, fallback: &str) -> String;
}

impl IfEmpty for String {
    fn if_empty(self, fallback: &str) -> String {
        if self.trim().is_empty() {
            fallback.to_string()
        } else {
            self
        }
    }
}
