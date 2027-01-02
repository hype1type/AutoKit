//! 接插件库：厂家件（护套 / 端子 / 防水栓 / 盲堵）。
//!
//! 数据文件：`carre/data/connector_library.json`（可写 —— 用户在界面上新增、修改）。
//! 读取容错与 `catalog` 一致：文件缺失 / 损坏 / 条目畸形一律退化为空库，绝不 panic。
//!
//! ## 为什么单独一个库，不并进 `standard_parts.json`
//!
//! 标准件目录是「国标/行标件，按编号前缀查」：键是 `Q910`，检索靠前缀匹配，
//! 一个编号对一张图纸。接插件物料是「厂家件，按适配关系选」：键是 `DJ7021-6.3-21`，
//! 用户问的是「这个护套能配哪些端子、每根线用哪种防水栓」。
//!
//! 两种用法混一张表会互相拖累：前缀匹配被厂家件号拖慢、类别筛选互相污染，
//! 而且改一边的结构就得迁另一边的数据。
//!
//! ## 类别不同，规格字段不同
//!
//! 四类接插件不是「同一张表里的四个标签」：护套有孔数 / 公母 / 防护等级，端子有
//! 公母 / 线径范围 / 额定电流，防水栓有按线径分型的范围，盲堵只需要系列和适配覆盖。
//! 所以领域模型按 `PartSpec` 判别联合存规格，哪些字段属于哪一类由类型直接保证；
//! 存储层（SQLite 列 / JSON 中文键 / MCP 写入快照）仍保留原来的扁平成列格式，
//! 只做「适合当前类别的字段」的读写，兼容旧数据且不丢同步/撤销能力。
//!
//! ## 适配靠「系列」，不靠件号对件号
//!
//! 现实里端子适配的是**系列 + 孔位尺寸**，不是某一个护套件号 —— 一个 6.3 系列的
//! 端子能装进所有 6.3 系列的护套。所以主查询按 `系列` 匹配、`线径范围` 过滤；
//! 一对一的例外（跨系列借用、专用件）写在条目的 `适配` 里，**覆盖优先于系列**。
//!
//! 这条也决定了库的厚度：如果按件号对件号存，N 个护套 × M 个端子就是 N×M 行；
//! 按系列存只要 N + M 行。
//!
//! ## 物料不在这里存
//!
//! 一条线束用多少护套 / 端子 / 防水栓，是**从孔位表推导**出来的（已用孔数、按线径
//! 分组、空置孔数），库里只回答「用哪一个」。存一份用量必然和孔位表不一致。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::paths;

pub(crate) mod db;

mod guess;
pub use guess::{apply_guess, guess_lines, guess_parsed, guess_part, Guess};

/// 器件类别。
///
/// 只认这四种 —— 别的都归 `Other`：真实数据里难免有「胶带」「扎带」这类东西混进来，
/// 归一类不报错，但不会被选型逻辑当成护套/端子用。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    /// 护套（胶壳、壳体）：孔位定义的宿主。
    Sheath,
    /// 端子（插针、插孔）：按系列适配护套，按线径分型号。
    Terminal,
    /// 防水栓（密封圈）：**每孔一个，按线径分型号**。
    Seal,
    /// 盲堵：堵住空置孔。
    Plug,
    /// 其它（胶带、扎带、支架…）。
    Other,
}

impl PartKind {
    /// 认字符串。别名尽量宽：不同厂家的叫法不一样，认不出就归 `Other`，不报错。
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "护套" | "壳体" | "胶壳" | "插座" | "插头" => Self::Sheath,
            "端子" | "插针" | "插孔" | "接触件" => Self::Terminal,
            "防水栓" | "密封圈" | "密封件" | "防水塞" => Self::Seal,
            "盲堵" | "堵头" | "盲塞" => Self::Plug,
            _ => Self::Other,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sheath => "护套",
            Self::Terminal => "端子",
            Self::Seal => "防水栓",
            Self::Plug => "盲堵",
            Self::Other => "其它",
        }
    }

    /// 选型器只认这三种：护套由人挑，端子/防水栓/盲堵都由护套推出来。
    pub fn is_fitting(self) -> bool {
        matches!(self, Self::Terminal | Self::Seal | Self::Plug)
    }

    /// 全部类别，顺序就是界面上的顺序。
    ///
    /// 计数徽标要能显示「盲堵 0」—— 0 也是一个答案（这库里没有），不能因为
    /// 「没数到就不返回」让那一档悄悄消失。所以这里给出的是一份**固定的全集**，
    /// 前端照着它摆按钮，不按「数到什么画什么」。
    pub const ALL: [Self; 5] = [
        Self::Sheath,
        Self::Terminal,
        Self::Seal,
        Self::Plug,
        Self::Other,
    ];
}

impl Default for PartKind {
    fn default() -> Self {
        Self::Other
    }
}

impl Serialize for PartKind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for PartKind {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        let kind = PartKind::parse(&raw);
        if kind.as_str() == "其它" && raw.trim() != "其它" {
            return Err(serde::de::Error::custom(format!("不认识的接插件类别：{raw}")));
        }
        Ok(kind)
    }
}

/// 老库没有「分组」字段：当前接插件库只有 DG 一套，读进来按 DG 归档。
///
/// 以后新增「安普 / 其他」分组时由录入时显式填写；这里只负责把历史数据
/// 平滑迁过来，避免老条目全变成「未分组」而被分组筛选藏掉。
pub const LEGACY_GROUP: &str = "DG";

/// 护套的专属参数。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SheathSpec {
    /// 孔数。**孔位定义的行数由它生成** —— 不给自由填孔号。
    pub cavities: Option<u32>,
    /// 插头 / 插座 / 无线。
    pub gender: String,
    /// 防水等级：`IP67` 这种。
    pub sealing: String,
}

/// 端子的专属参数。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TerminalSpec {
    /// 公 / 母。
    pub gender: String,
    /// 适配线径下限（`mm² × 100`，即 `35` = 0.35 mm²）。
    pub wire_lo: Option<u32>,
    /// 适配线径上限（同上）。
    pub wire_hi: Option<u32>,
    /// 额定电流（mA）。
    ///
    /// 为什么放件上而不是放孔上：额定值是**端子件**的属性（同一个 6.3 插片，
    /// 0.5 和 0.75 的压接区额定值就不一样）。孔只声明「我要过多少」。
    /// 空 = 库里还没录，校验跳过 —— 没填不等于扛得住。
    pub rated_current_ma: Option<u32>,
    /// 显式适配覆盖：**这些件号一定能配**，跨系列也认。优先于系列匹配。
    pub fits: Vec<String>,
}

/// 防水栓的专属参数：每孔一个，按线径分型号。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SealSpec {
    pub wire_lo: Option<u32>,
    pub wire_hi: Option<u32>,
    /// 显式适配覆盖（点名护套件号）。
    pub fits: Vec<String>,
}

/// 盲堵的专属参数：按分组 + 系列适配护套，必要时点名覆盖。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlugSpec {
    pub fits: Vec<String>,
}

/// 按类别分开的规格参数（判别联合）。
///
/// 不是所有类别共用一张字段表：例如端子根本不存在 `cavities`，护套也不会带
/// `rated_current_ma`。这样保存、清单、MCP 写入都不可能混入无意义字段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartSpec {
    Sheath(SheathSpec),
    Terminal(TerminalSpec),
    Seal(SealSpec),
    Plug(PlugSpec),
    Other,
}

impl PartSpec {
    pub fn kind(&self) -> PartKind {
        match self {
            Self::Sheath(_) => PartKind::Sheath,
            Self::Terminal(_) => PartKind::Terminal,
            Self::Seal(_) => PartKind::Seal,
            Self::Plug(_) => PartKind::Plug,
            Self::Other => PartKind::Other,
        }
    }

    pub fn empty(kind: PartKind) -> Self {
        match kind {
            PartKind::Sheath => Self::Sheath(SheathSpec::default()),
            PartKind::Terminal => Self::Terminal(TerminalSpec::default()),
            PartKind::Seal => Self::Seal(SealSpec::default()),
            PartKind::Plug => Self::Plug(PlugSpec::default()),
            PartKind::Other => Self::Other,
        }
    }
}

/// 接插件库里的一条。
///
/// 公共信息（件号 / 名称 / 分组 / 系列 / 备注）放外层，类别专属规格放 `spec`。
/// 序列化仍输出旧的扁平 camelCase 字段（见下方 `Serialize` 实现），这样 MCP
/// 变更记录里的旧快照、同步文件和撤销流程不用整体改格式。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectorPart {
    /// 件号（键）：厂家件号，界面上可改，改了就换一个键。
    pub code: String,
    pub name: String,
    /// 分组：区分不同厂家 / 接插件体系（如 `DG`、`安普`）。
    ///
    /// 和「系列」是两回事：系列是 `2.8 / 4.8 / 6.3` 这种安装尺寸，分组是
    /// 这批件属于哪一套接插件体系。两个分组都叫 `6.3` 的端子不能互配，
    /// 所以同系列只是第一判据，还要分组相同（显式 `适配` 覆盖仍然优先）。
    pub group: String,
    /// 系列：`2.8` / `4.8` / `6.3` / `DJ621`。适配的第一判据。
    pub series: String,
    pub remark: String,
    pub spec: PartSpec,
}

/// 扁平字段视图：用于界面行 / MCP 写入参数与强类型模型之间转换。
///
/// 转换时只保留当前类别适用的字段，其余字段一律丢弃（旧数据里的跨类别脏值
/// 会在下次保存时随之清掉）。
#[derive(Debug, Clone, Default)]
pub struct PartFields {
    pub code: String,
    pub name: String,
    pub kind: PartKind,
    pub group: String,
    pub series: String,
    pub cavities: Option<u32>,
    pub gender: String,
    pub wire_lo: Option<u32>,
    pub wire_hi: Option<u32>,
    pub rated_current_ma: Option<u32>,
    pub sealing: String,
    pub fits: Vec<String>,
    pub remark: String,
}

impl ConnectorPart {
    /// 新建一条空白物料（规格字段取该类别默认值）。
    pub fn new(code: impl Into<String>, kind: PartKind) -> Self {
        Self {
            code: code.into(),
            name: String::new(),
            group: LEGACY_GROUP.to_string(),
            series: String::new(),
            remark: String::new(),
            spec: PartSpec::empty(kind),
        }
    }

    pub fn kind(&self) -> PartKind {
        self.spec.kind()
    }

    /// 换类别：旧类别的专属规格整体丢弃，公共信息保留。
    pub fn set_kind(&mut self, kind: PartKind) {
        if self.kind() != kind {
            self.spec = PartSpec::empty(kind);
        }
    }

    pub fn cavities(&self) -> Option<u32> {
        match &self.spec {
            PartSpec::Sheath(spec) => spec.cavities,
            _ => None,
        }
    }

    pub fn gender(&self) -> &str {
        match &self.spec {
            PartSpec::Sheath(spec) => &spec.gender,
            PartSpec::Terminal(spec) => &spec.gender,
            _ => "",
        }
    }

    pub fn wire_lo(&self) -> Option<u32> {
        match &self.spec {
            PartSpec::Terminal(spec) => spec.wire_lo,
            PartSpec::Seal(spec) => spec.wire_lo,
            _ => None,
        }
    }

    pub fn wire_hi(&self) -> Option<u32> {
        match &self.spec {
            PartSpec::Terminal(spec) => spec.wire_hi,
            PartSpec::Seal(spec) => spec.wire_hi,
            _ => None,
        }
    }

    pub fn rated_current_ma(&self) -> Option<u32> {
        match &self.spec {
            PartSpec::Terminal(spec) => spec.rated_current_ma,
            _ => None,
        }
    }

    pub fn sealing(&self) -> &str {
        match &self.spec {
            PartSpec::Sheath(spec) => &spec.sealing,
            _ => "",
        }
    }

    pub fn fits(&self) -> &[String] {
        match &self.spec {
            PartSpec::Terminal(spec) => &spec.fits,
            PartSpec::Seal(spec) => &spec.fits,
            PartSpec::Plug(spec) => &spec.fits,
            _ => &[],
        }
    }

    /// 展开成扁平的字段视图（不适用字段为空 / null）。
    pub fn to_fields(&self) -> PartFields {
        PartFields {
            code: self.code.clone(),
            name: self.name.clone(),
            kind: self.kind(),
            group: self.group.clone(),
            series: self.series.clone(),
            cavities: self.cavities(),
            gender: self.gender().to_string(),
            wire_lo: self.wire_lo(),
            wire_hi: self.wire_hi(),
            rated_current_ma: self.rated_current_ma(),
            sealing: self.sealing().to_string(),
            fits: self.fits().to_vec(),
            remark: self.remark.clone(),
        }
    }

    /// 从扁平字段视图构造；只保留当前类别适用的字段。
    pub fn from_fields(fields: PartFields) -> Self {
        let PartFields {
            code,
            name,
            kind,
            group,
            series,
            cavities,
            gender,
            wire_lo,
            wire_hi,
            rated_current_ma,
            sealing,
            fits,
            remark,
        } = fields;
        let clean_fits: Vec<String> = fits
            .into_iter()
            .map(|item| item.trim().to_string())
            .filter(|item| !item.is_empty())
            .collect();
        let spec = match kind {
            PartKind::Sheath => PartSpec::Sheath(SheathSpec {
                cavities,
                gender: gender.trim().to_string(),
                sealing: sealing.trim().to_string(),
            }),
            PartKind::Terminal => PartSpec::Terminal(TerminalSpec {
                gender: gender.trim().to_string(),
                wire_lo,
                wire_hi,
                rated_current_ma,
                fits: clean_fits,
            }),
            PartKind::Seal => PartSpec::Seal(SealSpec {
                wire_lo,
                wire_hi,
                fits: clean_fits,
            }),
            PartKind::Plug => PartSpec::Plug(PlugSpec { fits: clean_fits }),
            PartKind::Other => PartSpec::Other,
        };
        Self {
            code: code.trim().to_string(),
            name: name.trim().to_string(),
            group: group.trim().to_string(),
            series: series.trim().to_string(),
            remark: remark.trim().to_string(),
            spec,
        }
    }

    /// 线径是否落在本件的适配范围内。
    ///
    /// 只有端子和防水栓按线径分型；护套 / 盲堵 / 其它不受线径限制。
    /// 端子或防水栓没写上下限 = 不限制（老数据容错）。
    pub fn covers_wire(&self, wire: Option<u32>) -> bool {
        let Some(wire) = wire else { return true };
        if !matches!(self.kind(), PartKind::Terminal | PartKind::Seal) {
            return true;
        }
        if let Some(lo) = self.wire_lo() {
            if wire < lo {
                return false;
            }
        }
        if let Some(hi) = self.wire_hi() {
            if wire > hi {
                return false;
            }
        }
        true
    }

    /// 适配区间的宽度（用来在多个候选里挑最贴的那个）。没写范围算无限宽。
    fn wire_span(&self) -> u32 {
        match (self.wire_lo(), self.wire_hi()) {
            (Some(lo), Some(hi)) => hi.saturating_sub(lo),
            _ => u32::MAX,
        }
    }

    fn to_json(&self) -> serde_json::Value {
        let mut map = serde_json::Map::new();
        map.insert("件号".into(), self.code.clone().into());
        if !self.name.is_empty() {
            map.insert("名称".into(), self.name.clone().into());
        }
        if !self.group.is_empty() {
            map.insert("分组".into(), self.group.clone().into());
        }
        map.insert("类别".into(), self.kind().as_str().into());
        if !self.series.is_empty() {
            map.insert("系列".into(), self.series.clone().into());
        }
        match &self.spec {
            PartSpec::Sheath(spec) => {
                if let Some(n) = spec.cavities {
                    map.insert("孔数".into(), n.into());
                }
                if !spec.gender.is_empty() {
                    map.insert("公母".into(), spec.gender.clone().into());
                }
                if !spec.sealing.is_empty() {
                    map.insert("防水等级".into(), spec.sealing.clone().into());
                }
            }
            PartSpec::Terminal(spec) => {
                if !spec.gender.is_empty() {
                    map.insert("公母".into(), spec.gender.clone().into());
                }
                if let Some(n) = spec.wire_lo {
                    map.insert("线径下限".into(), n.into());
                }
                if let Some(n) = spec.wire_hi {
                    map.insert("线径上限".into(), n.into());
                }
                if let Some(n) = spec.rated_current_ma {
                    map.insert("额定电流".into(), n.into());
                }
                if !spec.fits.is_empty() {
                    map.insert("适配".into(), spec.fits.clone().into());
                }
            }
            PartSpec::Seal(spec) => {
                if let Some(n) = spec.wire_lo {
                    map.insert("线径下限".into(), n.into());
                }
                if let Some(n) = spec.wire_hi {
                    map.insert("线径上限".into(), n.into());
                }
                if !spec.fits.is_empty() {
                    map.insert("适配".into(), spec.fits.clone().into());
                }
            }
            PartSpec::Plug(spec) => {
                if !spec.fits.is_empty() {
                    map.insert("适配".into(), spec.fits.clone().into());
                }
            }
            PartSpec::Other => {}
        }
        if !self.remark.is_empty() {
            map.insert("备注".into(), self.remark.clone().into());
        }
        serde_json::Value::Object(map)
    }

    /// 从一条 JSON 读；没有件号就当成畸形条目丢掉（没有键，存回去就是脏数据）。
    ///
    /// 旧数据里跨类别的字段（例如端子上的孔数）在这里按当前类别忽略，不报错。
    fn from_json(item: &serde_json::Value) -> Option<Self> {
        let obj = item.as_object()?;
        let code = text_of(obj.get("件号"));
        if code.is_empty() {
            return None;
        }
        let kind = PartKind::parse(&text_of(obj.get("类别")));
        let group = text_of(obj.get("分组"));
        let fields = PartFields {
            code,
            name: text_of(obj.get("名称")),
            kind,
            group: if group.is_empty() {
                LEGACY_GROUP.to_string()
            } else {
                group
            },
            series: text_of(obj.get("系列")),
            cavities: u32_of(obj.get("孔数")),
            gender: text_of(obj.get("公母")),
            wire_lo: u32_of(obj.get("线径下限")),
            wire_hi: u32_of(obj.get("线径上限")),
            rated_current_ma: u32_of(obj.get("额定电流")),
            sealing: text_of(obj.get("防水等级")),
            fits: list_of(obj.get("适配")),
            remark: text_of(obj.get("备注")),
        };
        Some(Self::from_fields(fields))
    }
}

impl Serialize for ConnectorPart {
    /// 保持旧的扁平 camelCase 结构（用于 MCP 变更快照 / 撤销记录）。
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(13))?;
        map.serialize_entry("code", &self.code)?;
        map.serialize_entry("name", &self.name)?;
        map.serialize_entry("kind", &self.kind())?;
        map.serialize_entry("group", &self.group)?;
        map.serialize_entry("series", &self.series)?;
        map.serialize_entry("cavities", &self.cavities())?;
        map.serialize_entry("gender", &self.gender())?;
        map.serialize_entry("wireLo", &self.wire_lo())?;
        map.serialize_entry("wireHi", &self.wire_hi())?;
        map.serialize_entry("ratedCurrentMa", &self.rated_current_ma())?;
        map.serialize_entry("sealing", &self.sealing())?;
        map.serialize_entry("fits", &self.fits())?;
        map.serialize_entry("remark", &self.remark)?;
        map.end()
    }
}

impl<'de> Deserialize<'de> for ConnectorPart {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct FlatPart {
            #[serde(default)]
            code: String,
            #[serde(default)]
            name: String,
            #[serde(default)]
            kind: PartKind,
            #[serde(default)]
            group: String,
            #[serde(default)]
            series: String,
            #[serde(default)]
            cavities: Option<u32>,
            #[serde(default)]
            gender: String,
            #[serde(default)]
            wire_lo: Option<u32>,
            #[serde(default)]
            wire_hi: Option<u32>,
            #[serde(default)]
            rated_current_ma: Option<u32>,
            #[serde(default)]
            sealing: String,
            #[serde(default)]
            fits: Vec<String>,
            #[serde(default)]
            remark: String,
        }
        let flat = FlatPart::deserialize(deserializer)?;
        Ok(ConnectorPart::from_fields(PartFields {
            code: flat.code,
            name: flat.name,
            kind: flat.kind,
            group: flat.group,
            series: flat.series,
            cavities: flat.cavities,
            gender: flat.gender,
            wire_lo: flat.wire_lo,
            wire_hi: flat.wire_hi,
            rated_current_ma: flat.rated_current_ma,
            sealing: flat.sealing,
            fits: flat.fits,
            remark: flat.remark,
        }))
    }
}

/// 按类别校验一条接插件物料（所有写入入口唯一底线）。
///
/// 规则与界面 `connectorLibraryForm.ts::validatePart` 保持一致：
/// - 公共：件号、分组必填；护套 / 端子 / 防水栓 / 盲堵必须填系列（适配按分组 + 系列匹配）。
/// - 护套：孔数必填且 > 0。
/// - 端子：线径下限必填且 > 0；有上限时下限不能大于上限；额定电流可选。
/// - 防水栓：线径下限必填且 > 0；有上限时下限不能大于上限。
/// - 盲堵：只要求公共信息；其它：只要求件号与分组。
pub fn validate_part(part: &ConnectorPart) -> Result<(), String> {
    if part.code.trim().is_empty() {
        return Err("件号不能为空".to_string());
    }
    if part.group.trim().is_empty() {
        return Err("分组不能为空：用来区分 DG / 安普等接插件体系".to_string());
    }
    let kind = part.kind();
    if kind != PartKind::Other && part.series.trim().is_empty() {
        return Err(format!(
            "{}必须填系列：适配按分组 + 系列匹配，缺了配不上件",
            kind.as_str()
        ));
    }
    match &part.spec {
        PartSpec::Sheath(spec) => {
            if spec.cavities.unwrap_or(0) == 0 {
                return Err("护套必须填孔数（孔位定义按它生成，不能空）".to_string());
            }
        }
        PartSpec::Terminal(spec) => {
            if spec.wire_lo.is_none() {
                return Err("端子必须填线径下限（物料清单按线径选型，不能空）".to_string());
            }
            check_wire_range(spec.wire_lo, spec.wire_hi, "端子")?;
        }
        PartSpec::Seal(spec) => {
            if spec.wire_lo.is_none() {
                return Err("防水栓必须填线径下限（按线径分型号，不能空）".to_string());
            }
            check_wire_range(spec.wire_lo, spec.wire_hi, "防水栓")?;
        }
        PartSpec::Plug(_) | PartSpec::Other => {}
    }
    Ok(())
}

fn check_wire_range(lo: Option<u32>, hi: Option<u32>, kind: &str) -> Result<(), String> {
    if let Some(lo) = lo {
        if lo == 0 {
            return Err(format!("线径下限必须大于 0（{kind}按线径选型）"));
        }
    }
    if let (Some(lo), Some(hi)) = (lo, hi) {
        if lo > hi {
            return Err("线径下限不能大于上限".to_string());
        }
    }
    Ok(())
}

/// 一个接插件物料的「适配关系」：库里所有条目 + 内存索引。
#[derive(Debug, Clone, Default)]
pub struct ConnectorLibrary {
    pub path: PathBuf,
    parts: BTreeMap<String, ConnectorPart>,
    /// 文件里的 `_meta`（写回时原样带上，别把用户的手写说明弄丢）。
    meta: serde_json::Value,
    pub(super) db_backed: bool,
}

impl ConnectorLibrary {
    pub fn empty() -> Self {
        Self {
            path: PathBuf::new(),
            parts: BTreeMap::new(),
            meta: serde_json::Value::Null,
            db_backed: false,
        }
    }

    /// 从指定文件加载；任何问题都退化为空库（和 `Catalog::load` 同一套容错原则）。
    pub fn load(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        let mut connector_library = Self {
            path: path.clone(),
            parts: BTreeMap::new(),
            meta: serde_json::Value::Null,
            db_backed: false,
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return connector_library;
        };
        let Ok(data) = serde_json::from_str::<serde_json::Value>(&text) else {
            return connector_library;
        };
        if let Some(meta) = data.get("_meta") {
            connector_library.meta = meta.clone();
        }
        if let Some(items) = data.get("条目").and_then(|v| v.as_array()) {
            for item in items {
                if let Some(part) = ConnectorPart::from_json(item) {
                    connector_library.parts.insert(norm_key(&part.code), part);
                }
            }
        }
        connector_library
    }

    pub fn load_default() -> Self {
        db::load_default()
    }

    pub fn len(&self) -> usize {
        self.parts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    pub fn get(&self, code: &str) -> Option<&ConnectorPart> {
        self.parts.get(&norm_key(code))
    }

    pub fn iter(&self) -> impl Iterator<Item = &ConnectorPart> {
        self.parts.values()
    }

    /// 某一类的全部条目（按件号序，界面列表直接能用）。
    pub fn of_kind(&self, kind: PartKind) -> Vec<&ConnectorPart> {
        self.parts
            .values()
            .filter(|part| part.kind() == kind)
            .collect()
    }

    /// 库里出现过的分组（给下拉 / 筛选胶囊用，去重后按字典序）。
    pub fn group_list(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .iter()
            .map(|part| part.group.trim().to_string())
            .filter(|group| !group.is_empty())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// 库里出现过的系列（给下拉用，去重后按自然序）。
    pub fn series_list(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .iter()
            .map(|part| part.series.trim().to_string())
            .filter(|series| !series.is_empty())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// 搜索：空格分隔多个词，全部命中才算匹配（与 `Catalog::search` 同一套规则，
    /// 操作习惯要一致 —— 在标准件页怎么搜，在接插件库页还是怎么搜）。
    pub fn search(&self, keyword: &str) -> Vec<&ConnectorPart> {
        let terms: Vec<String> = keyword
            .split_whitespace()
            .map(|term| term.to_uppercase())
            .collect();
        self.iter()
            .filter(|part| {
                if terms.is_empty() {
                    return true;
                }
                let haystack = format!(
                    "{} {} {} {} {} {} {} {}",
                    part.code,
                    part.name,
                    part.group,
                    part.series,
                    part.remark,
                    part.gender(),
                    part.sealing(),
                    part.kind().as_str()
                )
                .to_uppercase();
                terms.iter().all(|term| haystack.contains(term))
            })
            .collect()
    }

    /// 给一个宿主（通常是一个护套）找能配的 `kind` 类件。
    ///
    /// 判据两条，**覆盖优先**：
    /// 1. 该件的 `适配` 里点名了这个宿主 → 一定算（跨系列 / 跨分组借用就走这条）；
    /// 2. 否则看分组 + 系列是否都相同（系列都为空时不算 —— 空系列对空系列会把
    ///    整个库都配上；分组未填时按可兼容处理，留给老数据平滑过渡）。
    pub fn mates(&self, host: &ConnectorPart, kind: PartKind) -> Vec<&ConnectorPart> {
        let host_series = host.series.trim().to_uppercase();
        let mut out: Vec<&ConnectorPart> = self
            .iter()
            .filter(|part| part.kind() == kind && !eq_code(&part.code, &host.code))
            .filter(|part| {
                if part
                    .fits()
                    .iter()
                    .any(|code| eq_code(code, &host.code))
                {
                    return true;
                }
                !host_series.is_empty()
                    && part.series.trim().to_uppercase() == host_series
                    && groups_compatible(&part.group, &host.group)
            })
            .collect();
        out.sort_by(|a, b| {
            b.fits()
                .iter()
                .any(|code| eq_code(code, &host.code))
                .cmp(&a.fits().iter().any(|code| eq_code(code, &host.code)))
                .then_with(|| a.code.cmp(&b.code))
        });
        out
    }

    /// 从候选里挑**唯一**一个：线径范围覆盖它、且区间最窄的那个（最贴的才最不容易错）。
    ///
    /// 防水栓和盲堵的日常用法就是「给一个孔，告诉我用哪个型号」，
    /// 所以除了 `mates`（列候选给人挑）之外还要有这一条（直接给结论）。
    pub fn pick(
        &self,
        host: &ConnectorPart,
        kind: PartKind,
        wire: Option<u32>,
    ) -> Option<&ConnectorPart> {
        self.pick_series(host, kind, wire, "")
    }

    /// 同 [`Self::pick`]，但按「系列提示」先收窄一轮（孔位定义里填了端子系列时用它）。
    ///
    /// 提示只是**收窄**，不是硬约束：带提示找不到就退回只按线径挑。理由是
    /// 孔位上那个系列是手填的，写错（`6.3` 写成 `63`）不该让整条 BOM 空掉 ——
    /// 宁可给一个结论并在界面标出来，也不要让人对着一行空白猜。
    pub fn pick_series(
        &self,
        host: &ConnectorPart,
        kind: PartKind,
        wire: Option<u32>,
        series: &str,
    ) -> Option<&ConnectorPart> {
        let hint = series.trim().to_uppercase();
        let candidates: Vec<&ConnectorPart> = self
            .mates(host, kind)
            .into_iter()
            .filter(|part| part.covers_wire(wire))
            .collect();
        if !hint.is_empty() {
            let narrowed: Vec<&ConnectorPart> = candidates
                .iter()
                .copied()
                .filter(|part| series_match(&part.series, &hint))
                .collect();
            if let Some(found) = narrowest(narrowed) {
                return Some(found);
            }
        }
        narrowest(candidates)
    }

    /// 反向：这个件能装进哪些护套（「这个端子在哪些护套上用过」）。
    pub fn hosts_of(&self, part: &ConnectorPart) -> Vec<&ConnectorPart> {
        let series = part.series.trim().to_uppercase();
        self.iter()
            .filter(|host| host.kind() == PartKind::Sheath && !eq_code(&host.code, &part.code))
            .filter(|host| {
                if part
                    .fits()
                    .iter()
                    .any(|code| eq_code(code, &host.code))
                {
                    return true;
                }
                !series.is_empty()
                    && host.series.trim().to_uppercase() == series
                    && groups_compatible(&part.group, &host.group)
            })
            .collect()
    }

    /// 新增或覆盖一条（键是件号）。
    pub fn upsert(&mut self, part: ConnectorPart) {
        self.parts.insert(norm_key(&part.code), part);
    }

    /// 删一条。库里没有这条也算成功（幂等，界面重复点不会报错）。
    ///
    /// 注意：这里删的是**库条目**，不是用户文件 —— 不涉及 AGENTS §0 的回收站红线。
    pub fn remove(&mut self, code: &str) -> bool {
        self.parts.remove(&norm_key(code)).is_some()
    }

    /// 删一条并先把这一条快照进记录回收站（界面删除用；MCP 控制写入保留自身变更日志 / 撤销，不走这里）。
    ///
    /// 快照写不出来就不删 —— 宁可报错也不能让用户的数据无处可找回。
    /// 保存失败时回滚内存并从回收目录撤掉刚写的快照（尚未对外暴露过）。
    pub fn remove_to_trash(&mut self, code: &str) -> Result<bool, String> {
        let key = norm_key(code);
        let Some(part) = self.parts.get(&key).cloned() else {
            return Ok(false);
        };
        let kind = part.kind().as_str();
        let note = if part.name.trim().is_empty() {
            kind.to_string()
        } else {
            format!("{kind} · {}", part.name.trim())
        };
        let payload = serde_json::to_value(&part).map_err(|e| format!("接插件物料序列化失败：{e}"))?;
        let snapshot = crate::record_trash::push(
            "connector_part",
            &part.code,
            &part.code,
            &note,
            payload,
        )?;
        self.parts.remove(&key);
        if let Err(err) = self.save() {
            self.parts.insert(key, part);
            let _ = crate::record_trash::discard(&snapshot);
            return Err(err);
        }
        Ok(true)
    }

    /// 落盘。走 `catalog::write_atomic`：AGENTS §4.2 要求所有 JSON 落盘都走它，
    /// 直接 `fs::write` 会在断电/崩溃时留下半份文件。
    pub fn save(&self) -> Result<(), String> {
        if self.db_backed {
            return db::save_default(self);
        }
        let target = if self.path.as_os_str().is_empty() {
            paths::connector_library_file()
        } else {
            self.path.clone()
        };
        let mut doc = serde_json::Map::new();
        if !self.meta.is_null() {
            doc.insert("_meta".into(), self.meta.clone());
        }
        let items: Vec<serde_json::Value> =
            self.parts.values().map(|part| part.to_json()).collect();
        doc.insert("条目".into(), serde_json::Value::Array(items));
        let text = serde_json::to_string_pretty(&serde_json::Value::Object(doc))
            .map_err(|e| format!("序列化接插件库失败：{e}"))?;
        crate::catalog::write_atomic(&target, text.as_bytes())
    }
}

/// 件号比较：忽略大小写与首尾空格（`dj7021` 和 `DJ7021` 是同一个件）。
fn eq_code(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// 分组不同就不算自然适配；任一方未填（老数据 / 直接构造）视为兼容，避免升级
/// 后已有适配关系整批消失。显式 `适配` 覆盖不走这里。
fn groups_compatible(a: &str, b: &str) -> bool {
    let left = a.trim();
    let right = b.trim();
    left.is_empty() || right.is_empty() || left.eq_ignore_ascii_case(right)
}

/// 从候选里挑「最贴的」：适配区间最窄优先，同宽按件号 —— 结论必须可复现。
///
/// 挑窄的不挑宽的：一个 `1.0~1.5` 的防水栓比 `0.5~6.0` 的通用件更可能是图纸上
/// 那一颗，宽区间的通用件应该由人选，不该被自动选上。
fn narrowest(list: Vec<&ConnectorPart>) -> Option<&ConnectorPart> {
    list.into_iter().min_by(|a, b| {
        a.wire_span()
            .cmp(&b.wire_span())
            .then_with(|| a.code.cmp(&b.code))
    })
}

/// 系列提示与候选系列**互相包含**就算匹配（`6.3` 对 `DJ621-6.3`）。
///
/// 不要求逐字相等：厂家写法不统一，`2.8` / `2.8系列` / `DJ621-2.8` 都是同一个系列。
fn series_match(candidate: &str, hint: &str) -> bool {
    let candidate = candidate.trim().to_uppercase();
    if candidate.is_empty() {
        return false;
    }
    candidate.contains(hint) || hint.contains(&candidate)
}

fn norm_key(code: &str) -> String {
    code.trim().to_uppercase()
}

fn text_of(value: Option<&serde_json::Value>) -> String {
    match value {
        Some(serde_json::Value::String(s)) => s.trim().to_string(),
        Some(serde_json::Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

fn number_of(value: Option<&serde_json::Value>) -> Option<i64> {
    let value = value?;
    if let Some(n) = value.as_i64() {
        return Some(n);
    }
    // 手工填的 JSON 里常写成 "6" 或 6.0，都认
    value.as_f64().map(|n| n as i64)
}

fn u32_of(value: Option<&serde_json::Value>) -> Option<u32> {
    number_of(value).and_then(|n| u32::try_from(n).ok())
}

fn list_of(value: Option<&serde_json::Value>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    match value {
        serde_json::Value::Array(items) => items
            .iter()
            .map(|v| text_of(Some(v)))
            .filter(|s| !s.is_empty())
            .collect(),
        serde_json::Value::String(text) => text
            .split(['、', ',', '，', ' ', '\n'])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
#[path = "connector_library_tests.rs"]
mod tests;
