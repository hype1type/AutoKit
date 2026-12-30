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

/// 接插件库里的一条。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorPart {
    /// 件号（键）：厂家件号，界面上可改，改了就换一个键。
    pub code: String,
    pub name: String,
    pub kind: PartKind,
    /// 分组：区分不同厂家 / 接插件体系（如 `DG`、`安普`）。
    ///
    /// 和「系列」是两回事：系列是 `2.8 / 4.8 / 6.3` 这种安装尺寸，分组是
    /// 这批件属于哪一套接插件体系。两个分组都叫 `6.3` 的端子不能互配，
    /// 所以同系列只是第一判据，还要分组相同（显式 `适配` 覆盖仍然优先）。
    pub group: String,
    /// 系列：`2.8` / `4.8` / `6.3` / `DJ621`。适配的第一判据。
    pub series: String,
    /// 孔数（护套专用）。**孔位定义的行数由它生成** —— 不给自由填孔号。
    pub cavities: Option<u32>,
    /// 公 / 母 / 无线。
    pub gender: String,
    /// 适配线径下限（`mm² × 100`，即 `35` = 0.35 mm²）。
    pub wire_lo: Option<u32>,
    /// 适配线径上限（同上）。
    pub wire_hi: Option<u32>,
    /// 额定电流（mA，端子专用）。
    ///
    /// 为什么放件上而不是放孔上：额定值是**端子件**的属性（同一个 6.3 插片，
    /// 0.5 和 0.75 的压接区额定值就不一样）。孔只声明「我要过多少」。
    /// 空 = 库里还没录，校验跳过 —— 没填不等于扛得住。
    pub rated_current_ma: Option<u32>,
    /// 防水等级（护套专用）：`IP67` 这种。
    pub sealing: String,
    /// 显式适配覆盖：**这些件号一定能配**，跨系列也认。优先于系列匹配。
    pub fits: Vec<String>,
    pub remark: String,
}

impl ConnectorPart {
    pub fn new(code: impl Into<String>, kind: PartKind) -> Self {
        Self {
            code: code.into(),
            name: String::new(),
            kind,
            group: LEGACY_GROUP.to_string(),
            series: String::new(),
            cavities: None,
            gender: String::new(),
            wire_lo: None,
            wire_hi: None,
            rated_current_ma: None,
            sealing: String::new(),
            fits: Vec::new(),
            remark: String::new(),
        }
    }

    /// 线径是否落在本件的适配范围内。没写上下限 = 不限制（老数据 / 非线径件）。
    pub fn covers_wire(&self, wire: Option<u32>) -> bool {
        let Some(wire) = wire else { return true };
        if let Some(lo) = self.wire_lo {
            if wire < lo {
                return false;
            }
        }
        if let Some(hi) = self.wire_hi {
            if wire > hi {
                return false;
            }
        }
        true
    }

    /// 适配区间的宽度（用来在多个候选里挑最贴的那个）。没写范围算无限宽。
    fn wire_span(&self) -> u32 {
        match (self.wire_lo, self.wire_hi) {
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
        map.insert("类别".into(), self.kind.as_str().into());
        if !self.series.is_empty() {
            map.insert("系列".into(), self.series.clone().into());
        }
        if let Some(n) = self.cavities {
            map.insert("孔数".into(), n.into());
        }
        if !self.gender.is_empty() {
            map.insert("公母".into(), self.gender.clone().into());
        }
        if let Some(n) = self.wire_lo {
            map.insert("线径下限".into(), n.into());
        }
        if let Some(n) = self.wire_hi {
            map.insert("线径上限".into(), n.into());
        }
        if let Some(n) = self.rated_current_ma {
            map.insert("额定电流".into(), n.into());
        }
        if !self.sealing.is_empty() {
            map.insert("防水等级".into(), self.sealing.clone().into());
        }
        if !self.fits.is_empty() {
            map.insert("适配".into(), self.fits.clone().into());
        }
        if !self.remark.is_empty() {
            map.insert("备注".into(), self.remark.clone().into());
        }
        serde_json::Value::Object(map)
    }

    /// 从一条 JSON 读；没有件号就当成畸形条目丢掉（没有键，存回去就是脏数据）。
    fn from_json(item: &serde_json::Value) -> Option<Self> {
        let obj = item.as_object()?;
        let code = text_of(obj.get("件号"));
        if code.is_empty() {
            return None;
        }
        let group = text_of(obj.get("分组"));
        Some(Self {
            code,
            name: text_of(obj.get("名称")),
            kind: PartKind::parse(&text_of(obj.get("类别"))),
            group: if group.is_empty() {
                LEGACY_GROUP.to_string()
            } else {
                group
            },
            series: text_of(obj.get("系列")),
            cavities: number_of(obj.get("孔数")).map(|n| n as u32),
            gender: text_of(obj.get("公母")),
            wire_lo: number_of(obj.get("线径下限")).map(|n| n as u32),
            wire_hi: number_of(obj.get("线径上限")).map(|n| n as u32),
            rated_current_ma: number_of(obj.get("额定电流")).map(|n| n as u32),
            sealing: text_of(obj.get("防水等级")),
            fits: list_of(obj.get("适配")),
            remark: text_of(obj.get("备注")),
        })
    }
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
            .filter(|part| part.kind == kind)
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
                    "{} {} {} {} {} {} {}",
                    part.code,
                    part.name,
                    part.group,
                    part.series,
                    part.remark,
                    part.gender,
                    part.kind.as_str()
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
            .filter(|part| part.kind == kind && !eq_code(&part.code, &host.code))
            .filter(|part| {
                if part.fits.iter().any(|code| eq_code(code, &host.code)) {
                    return true;
                }
                !host_series.is_empty()
                    && part.series.trim().to_uppercase() == host_series
                    && groups_compatible(&part.group, &host.group)
            })
            .collect();
        out.sort_by(|a, b| {
            b.fits
                .iter()
                .any(|code| eq_code(code, &host.code))
                .cmp(&a.fits.iter().any(|code| eq_code(code, &host.code)))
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
            .filter(|host| host.kind == PartKind::Sheath && !eq_code(&host.code, &part.code))
            .filter(|host| {
                if part.fits.iter().any(|code| eq_code(code, &host.code)) {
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
