//! 三维线束：CATIA Electrical Harness Design 的三维线束结构树与长度汇总。
//!
//! 层级是 CATIA 自己定死的，不是按普通产品树自由递归：
//!
//! ```text
//! 几何线束（Geometrical Bundle）
//!   └─ 多分支（Multi-Branchable）
//!        └─ 分支（Branchable）
//!             └─ 束段（Bundle Segment）
//! ```
//!
//! 只有**束段**带电气属性（直径 / 创造模式 / 弯曲半径 / 长度 / 灵活度）；
//! 分支、多分支、几何线束只做长度汇总 —— 多个束段相加 = 分支长度，多个分支
//! 相加 = 多分支长度，再往上就是几何线束长度。父级不继承直径、弯曲半径这些
//! 单段属性，免得界面上看起来像「整个多分支只有一根 8mm 的管子」。
//!
//! 读取侧交来 [`RawNode`]（一节点一个实例 + 从 CATIA 读到的属性），这里只做
//! 纯逻辑：收窄层级、汇总长度、清理不该出现在父级上的字段。这样能单测，
//! 不连 CATIA 也能钉住「长度到底怎么加」。

/// 三维线束的固定四层。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// 几何线束
    GeometricalBundle,
    /// 多分支（Multi-Branchable）
    MultiBranch,
    /// 分支（Branchable）
    Branch,
    /// 束段（Bundle Segment）
    Segment,
}

impl Level {
    pub const ALL: [Level; 4] = [
        Level::GeometricalBundle,
        Level::MultiBranch,
        Level::Branch,
        Level::Segment,
    ];

    /// 界面上显示的中文层级名。
    pub fn label(self) -> &'static str {
        match self {
            Level::GeometricalBundle => "几何线束",
            Level::MultiBranch => "多分支",
            Level::Branch => "分支",
            Level::Segment => "束段",
        }
    }

    /// 父级应该装哪一层；最顶层（几何线束）返回 `None`。
    pub fn parent(self) -> Option<Level> {
        match self {
            Level::GeometricalBundle => None,
            Level::MultiBranch => Some(Level::GeometricalBundle),
            Level::Branch => Some(Level::MultiBranch),
            Level::Segment => Some(Level::Branch),
        }
    }

    /// 根据 CATIA 树里的名字 / 零件号认这是哪一层。
    ///
    /// 名字可能来自不同 CATIA 版本和语言：`Multi-Branchable1` / `MultiBranchable1`、
    /// `Bundle Segment1.1` / `BundleSegment1`、中文「多分支」「束段」都要认。
    /// 认不出返回 `None` —— 连接器、支架这些产品件会被过滤掉。
    pub fn classify(raw: &str) -> Option<Level> {
        let text: String = raw
            .trim()
            .to_lowercase()
            .chars()
            .filter(|ch| !matches!(ch, ' ' | '-' | '_' | '\t' | '.'))
            .collect();
        if text.is_empty() {
            return None;
        }
        // 中文 CATIA 的电气属性叫法：几何束 / 多段 / 分支 / 束段。
        // 产品名可以被用户改掉，所以这些词既用于名称兜底，也用于电气属性 Type。
        // 注意顺序：CATIA 默认给多分支起名「几何束2-多分支2」，同时含「几何束」和
        // 「多分支」两个词，必须先判多分支，否则会被误判成几何线束而漏掉整棵子树。
        if text.contains("multibranchable")
            || text.contains("multibranch")
            || text.contains("多分支")
            || text.contains("多段")
        {
            return Some(Level::MultiBranch);
        }
        if text.contains("geometricalbundle") || text.contains("几何线束") || text.contains("几何束")
        {
            return Some(Level::GeometricalBundle);
        }
        if text.contains("branchable") || text.contains("branch") || text.contains("分支") {
            return Some(Level::Branch);
        }
        if text.contains("bundlesegment")
            || (text.contains("bundle") && text.contains("segment"))
            || text.contains("束段")
            || text.contains("线束段")
        {
            return Some(Level::Segment);
        }
        None
    }
}

/// 读取侧交来的原始节点：一个 CATIA 树节点 + 读到的属性。
///
/// 长度统一是 **mm**（读取侧把 CATIA 的米制数值 ×1000 后再交过来）；读不到就是
/// `None`，不能拿 0 冒充 —— 0mm 的束段和「没读到长度」在汇总时要区分。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawNode {
    pub level: Level,
    /// 示例名称：CATIA 树里那一行（`Branchable1` / `Bundle Segment1.1`）。
    pub name: String,
    /// 零件号（读不到可为空；分支 / 束段为空时界面退回名称）。
    pub part_number: String,
    pub diameter_mm: Option<f64>,
    pub creation_mode: Option<String>,
    pub bend_radius_mm: Option<f64>,
    pub length_mm: Option<f64>,
    pub flexibility: Option<String>,
    pub children: Vec<RawNode>,
}

impl Default for Level {
    fn default() -> Self {
        Level::GeometricalBundle
    }
}

impl RawNode {
    pub fn new(level: Level, name: impl Into<String>, part_number: impl Into<String>) -> Self {
        Self {
            level,
            name: name.into(),
            part_number: part_number.into(),
            ..Self::default()
        }
    }

    pub fn with_length(mut self, mm: Option<f64>) -> Self {
        self.length_mm = mm;
        self
    }

    pub fn with_children(mut self, children: Vec<RawNode>) -> Self {
        self.children = children;
        self
    }
}

/// 汇总后的节点。
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub level: Level,
    pub part_number: String,
    pub name: String,
    pub diameter_mm: Option<f64>,
    pub creation_mode: Option<String>,
    pub bend_radius_mm: Option<f64>,
    pub length_mm: Option<f64>,
    pub flexibility: Option<String>,
    pub children: Vec<Node>,
}

impl Node {
    /// 这一行在界面上显示的名字：
    /// * 有零件号：`零件号 名称`（名称和零件号相同则只写一次）；
    /// * 没有零件号：示例名称。
    pub fn title(&self) -> String {
        let part_number = self.part_number.trim();
        let name = self.name.trim();
        match (part_number.is_empty(), name.is_empty()) {
            (false, false) if part_number.eq_ignore_ascii_case(name) => part_number.to_string(),
            (false, false) => format!("{part_number} {name}"),
            (false, true) => part_number.to_string(),
            (true, _) => name.to_string(),
        }
    }
}

/// 原始树 → 固定四层的树 + 汇总后的长度。
///
/// 任何一层出现「不属于下一层」的子节点都不静默吞掉：会被跳过并出一条警告，
/// 因为那通常意味着读取侧认错了 CATIA 对象，或者模型根本不是线束。
pub fn build(raw: &[RawNode]) -> (Vec<Node>, Vec<String>) {
    let mut warnings = Vec::new();
    let mut out = Vec::new();
    for item in raw {
        match item.level {
            Level::GeometricalBundle => out.push(build_geo(item, &mut warnings)),
            other => warnings.push(format!(
                "顶层出现了一个「{}」（{}），它不是几何线束，已忽略",
                item.name.trim(),
                other.label()
            )),
        }
    }
    (out, warnings)
}

fn build_geo(raw: &RawNode, warnings: &mut Vec<String>) -> Node {
    let mut children = Vec::new();
    for child in &raw.children {
        match child.level {
            Level::MultiBranch => children.push(build_multi(child, warnings)),
            other => misplaced(warnings, raw, other),
        }
    }
    let length_mm = sum_lengths(children.iter().map(|child| child.length_mm));
    Node {
        level: Level::GeometricalBundle,
        part_number: raw.part_number.trim().to_string(),
        name: raw.name.trim().to_string(),
        diameter_mm: None,
        creation_mode: None,
        bend_radius_mm: None,
        length_mm,
        flexibility: None,
        children,
    }
}

fn build_multi(raw: &RawNode, warnings: &mut Vec<String>) -> Node {
    let mut children = Vec::new();
    for child in &raw.children {
        match child.level {
            Level::Branch => children.push(build_branch(child, warnings)),
            other => misplaced(warnings, raw, other),
        }
    }
    let length_mm = sum_lengths(children.iter().map(|child| child.length_mm));
    Node {
        level: Level::MultiBranch,
        part_number: raw.part_number.trim().to_string(),
        name: raw.name.trim().to_string(),
        diameter_mm: None,
        creation_mode: None,
        bend_radius_mm: None,
        length_mm,
        flexibility: None,
        children,
    }
}

fn build_branch(raw: &RawNode, warnings: &mut Vec<String>) -> Node {
    let mut children = Vec::new();
    for child in &raw.children {
        match child.level {
            Level::Segment => children.push(build_segment(child, warnings)),
            other => misplaced(warnings, raw, other),
        }
    }
    let length_mm = sum_lengths(children.iter().map(|child| child.length_mm));
    Node {
        level: Level::Branch,
        part_number: raw.part_number.trim().to_string(),
        name: raw.name.trim().to_string(),
        diameter_mm: None,
        creation_mode: None,
        bend_radius_mm: None,
        length_mm,
        flexibility: None,
        children,
    }
}

fn build_segment(raw: &RawNode, warnings: &mut Vec<String>) -> Node {
    if !raw.children.is_empty() {
        warnings.push(format!(
            "束段「{}」下面还有 {} 个子节点，已忽略（束段是最底层）",
            raw.name.trim(),
            raw.children.len()
        ));
    }
    Node {
        level: Level::Segment,
        part_number: raw.part_number.trim().to_string(),
        name: raw.name.trim().to_string(),
        diameter_mm: clean_num(raw.diameter_mm),
        creation_mode: raw
            .creation_mode
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string),
        bend_radius_mm: clean_num(raw.bend_radius_mm),
        length_mm: clean_num(raw.length_mm),
        flexibility: raw
            .flexibility
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string),
        children: Vec::new(),
    }
}

fn misplaced(warnings: &mut Vec<String>, parent: &RawNode, child: Level) {
    warnings.push(format!(
        "「{}」（{}）下面出现了「{}」，不属于下一层，已忽略",
        parent.name.trim(),
        parent.level.label(),
        child.label()
    ));
}

/// 有效数值：NaN / 无穷大不当数据用；保留一位小数（mm 下足够，也躲开浮点尾差）。
fn clean_num(value: Option<f64>) -> Option<f64> {
    value
        .filter(|number| number.is_finite())
        .map(|number| (number * 10.0).round() / 10.0)
}

/// 一组子节点长度求和：**至少一个子节点有长度**才给结果；全都没有就是 `None`。
///
/// 注意不是把缺的当 0：`None` 表示「这一级长度读不出来」，界面显示「—」，
/// 和真的算出 0mm 不是一回事。
fn sum_lengths(values: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    let mut any = false;
    let mut sum = 0.0;
    for value in values {
        if let Some(number) = value.filter(|number| number.is_finite()) {
            any = true;
            sum += number;
        }
    }
    if any {
        clean_num(Some(sum))
    } else {
        None
    }
}

#[cfg(test)]
#[path = "harness3d_tests.rs"]
mod tests;