//! 接插件型号解析（纯函数：不碰界面、不碰文件、不 panic）。
//!
//! `DJ` 底下是**两套**编号，长度和字段都不一样：端子（分类 2/4/6/8）和护套
//! （分类 7/3）。两套都在这里，按「DJ 后面那一位」分派 —— 分类号不重叠，
//! 所以不用两套都跑一遍比分数。
//!
//! ## 端子
//!
//! 依据用户提供的《DJ 接插件编号规则》（源自知乎《国内连接器编号规则》整理）。完整形态：
//!
//! ```text
//! DJ 6 2 1 — E 6.3 B / B S 2 — H
//! │  │ │ │    │  │  │   │ │ │    └ 特殊标记（Z 直排 / H 横排）
//! │  │ │ │    │  │  │   │ │ └──── 表面处理（2 = 镀锡）
//! │  │ │ │    │  │  │   │ └────── 包装（S = 链式）
//! │  │ │ │    │  │  │   └──────── 材质（B = 黄铜）
//! │  │ │ │    │  │  └──────────── 适应导线（B = 16 号 / 1.0~1.5 mm²）
//! │  │ │ │    │  └─────────────── 规格（6.3 = 片宽 6.3）
//! │  │ │ │    └────────────────── 型式（E 型）
//! │  │ │ └─────────────────────── 设计序号
//! │  │ └───────────────────────── 分组（2 = 插座）
//! │  └─────────────────────────── 分类（6 = 片形）
//! └────────────────────────────── 产品代号（DJ = 插接件）
//! ```
//!
//! ## 三条约定
//!
//! 1. **按位读，不按语义猜**。`6` 是分类还是规格，只取决于它站在第几位。
//!    对不上位置就标红、写进 `notes`，不硬凑一个看起来对的字段。
//! 2. **文档里空着的表，就说空着**。包装代号表只有示例给出 `S = 链式`，
//!    单粒的代号没有 —— 这种情况下 `notes` 直说，别编一个代号。
//! 3. **认不出不算失败**。返回 `kind = "unknown"` + 低置信度 + 理由，
//!    界面照样显示分段，人一眼能看出是哪一段没对上。
//!
//! 加一套规则（AMP / 其他）= 加一个 `parse_*` 函数 + `Rule` 一个分支 +
//! 一组单测；上面的分段结构与界面都不用动。

use serde::Serialize;

/// 用哪套规则解析。`Auto` = 按顺序试（现在只有 DJ 一套）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Auto,
    Dj,
    Amp,
    Other,
}

impl Rule {
    /// 前端传来的字符串 → 规则。认不出的按 `Auto` 处理。
    pub fn from_str(text: &str) -> Rule {
        match text.trim().to_ascii_lowercase().as_str() {
            "dj" => Rule::Dj,
            "amp" => Rule::Amp,
            "other" => Rule::Other,
            _ => Rule::Auto,
        }
    }
}

/// 型号里的一段（界面上一个色块）。
///
/// `ok = false` 表示这段在规则表里找不到 —— 界面标红，但**原文照样显示**，
/// 因为人在看的时候往往正是靠这串没认出来的字符判断「这是另一家的件」。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    /// 原文这一段（`6.3`、`BS2`）。
    pub text: String,
    /// 字段名（`规格代号`）。
    pub field: String,
    /// 解出来的意思（`片宽 6.3`）。认不出时是空串。
    pub meaning: String,
    pub ok: bool,
}

impl Segment {
    fn new(text: &str, field: &str, meaning: &str, ok: bool) -> Self {
        Segment {
            text: text.to_string(),
            field: field.to_string(),
            meaning: meaning.to_string(),
            ok,
        }
    }
}

/// 一条型号的解析结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parsed {
    /// 原样（只去首尾空白）：回显给用户看的应该就是他录进去的那串字。
    pub input: String,
    /// 归一化后的写法（全角转半角、去空格、统一连字符、转大写）。
    pub normalized: String,
    /// 实际用的规则：`dj` / `amp` / `other`；认不出是空串。
    pub rule: String,
    /// `term`（端子）/ `housing`（护套），两者都能当物料；`unknown` = 等人工归类。
    pub kind: String,
    /// 一句话结论：`插接件 · 片形插座 · E 型 · 6.3 · 黄铜`。
    pub title: String,
    pub segments: Vec<Segment>,
    /// 去重键：**相同 = 同一规格**（材质 / 包装 / 镀层 / 特殊标记不参与）。
    /// 规格段缺失时为空 —— 空的不许拿去合并。
    pub spec_key: String,
    /// 0~100。低于 60 别拿它自动归类。
    pub confidence: u8,
    /// 为什么这么判、哪一段没对上。
    pub notes: Vec<String>,
}

impl Parsed {
    fn empty(normalized: &str, rule: &str) -> Self {
        Parsed {
            input: normalized.to_string(),
            normalized: normalized.to_string(),
            rule: rule.to_string(),
            kind: "unknown".to_string(),
            title: String::new(),
            segments: Vec::new(),
            spec_key: String::new(),
            confidence: 0,
            notes: Vec::new(),
        }
    }

    /// 认不出：整串当一个红块，写清理由。
    fn fail(mut self, notes: Vec<String>) -> Self {
        if self.segments.is_empty() || self.segments.iter().all(|s| !s.ok) {
            self.segments = vec![Segment::new(&self.normalized.clone(), "未识别", "", false)];
        }
        self.kind = "unknown".to_string();
        self.confidence = 20;
        self.notes.extend(notes);
        self
    }
}

/// 解析一条型号。
pub fn parse(raw: &str, rule: Rule) -> Parsed {
    let normalized = normalize(raw);
    let mut out = match rule {
        Rule::Auto => auto(&normalized),
        Rule::Dj => parse_dj(&normalized),
        Rule::Amp => Parsed::empty(&normalized, "amp").fail(vec![
            "AMP / TE 的规则还没做：料号本身不带语义，得逐段查厂商图纸".to_string(),
        ]),
        Rule::Other => Parsed::empty(&normalized, "other").fail(vec![
            "「其他」规则还没做：先把型号原样存着，等确定是哪一家再补".to_string(),
        ]),
    };
    out.input = raw.trim().to_string();
    out
}

/// 一段多行文本 → 若干条结果。空行跳过，每行只认第一列（Excel 粘过来带名称也吃）。
pub fn parse_lines(text: &str, rule: Rule) -> Vec<Parsed> {
    text.lines()
        .map(crate::partcode::split_part_line)
        .map(|(model, _name)| model)
        .filter(|model| !model.is_empty())
        .map(|model| parse(&model, rule))
        .collect()
}

/// `Auto`：按顺序试，能认出来的就用它。**只有 DJ 一套时也走这里** ——
/// 以后加 AMP 不用改调用方。
///
/// 认不出来时**不往 `notes` 里写「自动只试了 DJ 一套规则」**：那是规则集的说明，
/// 每条认不出的型号都挂一遍就是纯噪音（界面上同一句话重复 8 次）。这套说明属于
/// 规则选择器，前端在工具栏说一次就够 —— 这里只留这条型号自己的失败原因。
fn auto(normalized: &str) -> Parsed {
    parse_dj(normalized)
}

/// 归一化：全角转半角、统一破折号、去空白、转大写。
///
/// 转大写只为去重与比对，`input` 里仍保留原样。
pub fn normalize(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        let c = half_width(c);
        let c = match c {
            '—' | '–' | '‐' | '−' | '﹣' => '-',
            _ => c,
        };
        if c.is_whitespace() {
            continue;
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

/// 全角 ASCII（U+FF01..U+FF5E）转半角，全角空格转半角空格。
fn half_width(c: char) -> char {
    match c as u32 {
        0xFF01..=0xFF5E => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
        0x3000 => ' ',
        _ => c,
    }
}

// ─────────────────────────── 规则表 ───────────────────────────
//
// 全部照抄《DJ 接插件编号规则》。改动这里 = 改规则，不需要动解析逻辑。

/// 产品代号（长前缀在前，否则 `ZDG` 会被 `ZD` 截走）。
const PRODUCTS: &[(&str, &str)] = &[
    ("JCHB", "夹持护板"),
    ("JDQZ", "继电器座"),
    ("JDQH", "继电器盒"),
    ("ZDG", "固定扎带"),
    ("DWJ", "定位夹"),
    ("JKQ", "集控器"),
    ("DJ", "插接件（护套 / 端子）"),
    ("ZD", "扎带"),
    ("BX", "熔断器盒"),
    ("KD", "卡钉"),
    ("JK", "接扣"),
    ("XJ", "线夹"),
];

/// 分类代号（端子）。
const CATEGORIES: &[(&str, &str)] = &[
    ("2", "圆柱形"),
    ("4", "电线接头"),
    ("6", "片形"),
    ("8", "接线板"),
];

/// 分组代号。
const GROUPS: &[(&str, &str)] = &[
    ("1", "插头"),
    ("2", "插座"),
    ("3", "孔式"),
    ("4", "叉式"),
    ("5", "U型"),
    ("6", "方形"),
    ("7", "旗形"),
];

/// 用途代号（护套）：普通护套不写，只在特定位置时才加。
const APPLICATIONS: &[(&str, &str)] = &[
    ("Y", "仪表"),
    ("J", "继电器"),
    ("D", "灯"),
    ("B", "保险"),
    ("K", "开关"),
    ("F", "发电机"),
];

/// 分类代号（护套）。
///
/// 与端子那张表**不重叠**（端子是 2/4/6/8），所以「DJ 后面第一位」就能定下
/// 走哪套文法：3 / 7 是护套，2 / 4 / 6 / 8 是端子。
const HOUSING_CATEGORIES: &[(&str, &str)] = &[("7", "扁平护套"), ("3", "圆柱形护套")];

/// 配用代号第一位（护套）：插头 / 插座。
const ALLOC1: &[(&str, &str)] = &[("1", "插头"), ("2", "插座")];

/// 配用代号第二位（护套）。
///
/// 这张表两份资料**对不上**：2 / 4 / 5 在这里是「端子锁 / 密封塞 / 盖」，
/// 另一份写的是「密封塞 / 盖 / 夹片」。按更全的这份读，命中冲突位时
/// 把两种说法都写进 `notes` —— 别替用户选一个，抄错一位就是一整批货。
const ALLOC2: &[(&str, &str)] = &[
    ("0", "组件"),
    ("1", "护套"),
    ("2", "端子锁"),
    ("3", "密封圈"),
    ("4", "密封塞"),
    ("5", "盖"),
    ("6", "受限件"),
    ("7", "侧板"),
    ("8", "支架"),
];

/// 上面那张表的第二种说法（只列对不上的位）。
const ALLOC2_ALT: &[(&str, &str)] = &[("2", "密封塞"), ("4", "盖"), ("5", "夹片")];

/// 规格代号（护套）= 插片宽度，括号里是系列号（`060` 系列就是 1.50 mm）。
const TAB_WIDTHS: &[(&str, f64)] = &[
    ("025", 0.64),
    ("030", 0.80),
    ("040", 1.00),
    ("050", 1.20),
    ("060", 1.50),
    ("070", 1.80),
    ("090", 2.20),
    ("110", 2.80),
    ("118", 3.00),
    ("187", 4.70),
    ("205", 5.00),
    ("250", 6.00),
    ("312", 7.80),
    ("375", 9.50),
];

/// 插片宽度（mm）→ 系列号。差 0.005 mm 以内算同一个（`1.5` 与 `1.50`）。
fn tab_series(mm: f64) -> Option<&'static str> {
    TAB_WIDTHS
        .iter()
        .find(|(_, width)| (width - mm).abs() < 0.005)
        .map(|(code, _)| *code)
}

/// 材质代号。
const MATERIALS: &[(&str, &str)] = &[
    ("A", "铝"),
    ("B", "黄铜"),
    ("P", "磷青铜"),
    ("C", "纯铜"),
    ("K", "铜合金"),
    ("F", "铁"),
    ("S", "钢材"),
    ("Z", "锌合金"),
    ("Q", "铅合金"),
    ("G", "钢丝"),
];

/// 表面处理代号。
const PLATINGS: &[(&str, &str)] = &[
    ("0", "素材"),
    ("1", "酸洗"),
    ("2", "镀锡"),
    ("3", "镀银"),
    ("4", "镀镍"),
    ("5", "镀金"),
    ("6", "镀锌"),
    ("7", "发黑"),
];

/// 适应导线代号 → 线号 / 截面积。
const WIRES: &[(&str, &str)] = &[
    ("T", "26/24/22 号 · 0.13/0.24/0.33 mm²"),
    ("A", "20/18 号 · 0.5/0.52/0.75/0.83 mm²"),
    ("B", "16 号 · 1.0/1.31/1.5 mm²"),
    ("C", "14 号 · 2/2.5 mm²"),
    ("D", "12 号 · 3.3/4.0 mm²"),
    ("E", "10 号 · 5.2/6.0 mm²"),
    ("F", "> 8 mm²"),
];

/// 包装代号。**文档里这张表是空的**，只有示例给出 `S = 链式`；
/// 单粒的代号没写（注 1 说「黄铜、单粒、酸洗者 / 后面可不写」，
/// 也就是省略 = 单粒）。别自己编一个。
const PACKAGES: &[(&str, &str)] = &[("S", "链式")];

/// 特殊标记。
const MARKS: &[(&str, &str)] = &[("Z", "直排"), ("H", "横排")];

/// 表里查一个代号。
fn lookup<'a>(table: &[(&'a str, &'a str)], code: &str) -> Option<&'a str> {
    table
        .iter()
        .find(|(key, _)| *key == code)
        .map(|(_, name)| *name)
}

// ──────────────────── DJ：端子 / 护套两套文法 ────────────────────
//
// `DJ` 底下其实压着两套编号，长度和字段都不一样：
//
// ```text
// 端子： DJ 6 21 — E6.3B / BS2 — H      分类1位 + 分组1位 + 设计序号
// 护套： DJ 7 01 1 — 6.3 — 21           分类1位 + 孔数2位 + 设计序号
// ```
//
// 好在**分类号不重叠**（端子 2/4/6/8，护套 3/7），所以看 DJ 后面那一位就能
// 分派，不用两套都试一遍再比分数。

fn parse_dj(model: &str) -> Parsed {
    let mut out = Parsed::empty(model, "dj");

    // ── 产品代号（两套共用） ──
    let Some((product, product_name)) = PRODUCTS
        .iter()
        .find(|(prefix, _)| model.starts_with(prefix))
        .map(|(prefix, name)| (*prefix, *name))
    else {
        return out.fail(vec![
            "开头不是已知的产品代号（DJ / DWJ / ZD / BX / KD / JK / XJ / ZDG / JDQZ / JDQH / JKQ / JCHB）"
                .to_string(),
        ]);
    };
    out.segments
        .push(Segment::new(product, "产品代号", product_name, true));

    if product != "DJ" {
        return out.fail(vec![format!(
            "{product}（{product_name}）是另一类件（定位夹 / 扎带 / 熔断器盒 …），编号规则跟插接件不同，暂不解析"
        )]);
    }

    let rest = &model[product.len()..];
    match rest.chars().next() {
        // 护套可以带一位用途代号（`DJD704…`），所以字母开头一律走护套
        Some(c) if c.is_ascii_alphabetic() => parse_housing(out, rest),
        Some('3') | Some('7') => parse_housing(out, rest),
        _ => parse_terminal(out, rest),
    }
}

// ─────────────────────────── 端子 ───────────────────────────

fn parse_terminal(mut out: Parsed, rest: &str) -> Parsed {
    // ── 2. 用 `-` 切成「头 / 主体 / 特殊标记」，最多三段 ──
    let mut pieces = rest.splitn(3, '-');
    let head = pieces.next().unwrap_or("");
    let body = pieces.next();
    let mark = pieces.next();

    // ── 3. 头：分类 + 分组 + 设计序号（按位） ──
    let chars: Vec<char> = head.chars().collect();
    if chars.len() < 2 {
        out.segments
            .push(Segment::new(head, "分类+分组", "", false));
        return out.fail(vec![
            "「DJ」后面至少要有分类号、分组号两位（例：DJ621…）".to_string()
        ]);
    }

    let category = chars[0].to_string();
    let Some(category_name) = lookup(CATEGORIES, &category) else {
        out.segments
            .push(Segment::new(&category, "分类号", "", false));
        return out.fail(vec![format!(
            "分类号 {category} 既不是端子的 2 圆柱形 / 4 电线接头 / 6 片形 / 8 接线板，也不是护套的 7 扁平 / 3 圆柱形 —— 这一位就认不出，后面全不敢猜"
        )]);
    };
    out.segments
        .push(Segment::new(&category, "分类号", category_name, true));

    let group = chars[1].to_string();
    let group_name = lookup(GROUPS, &group);
    out.segments.push(Segment::new(
        &group,
        "分组号",
        group_name.unwrap_or(""),
        group_name.is_some(),
    ));
    if group_name.is_none() {
        out.notes.push(format!(
            "分组号 {group} 不在表里（1 插头 … 7 旗形），下面按「分类 + 未知分组」继续"
        ));
    }

    let serial: String = chars[2..].iter().collect();
    if serial.is_empty() {
        out.notes
            .push("缺设计序号：正常写法是 DJ + 分类 + 分组 + 设计序号".to_string());
    } else if serial.chars().all(|c| c.is_ascii_digit()) {
        out.segments
            .push(Segment::new(&serial, "设计序号", "", true));
    } else {
        out.segments
            .push(Segment::new(&serial, "设计序号", "", false));
        out.notes.push(format!(
            "设计序号「{serial}」里混了非数字，可能切分位置不对"
        ));
    }

    // ── 4. 主体：型式 + 规格 + 导线 / 材质 + 包装 + 表面处理 ──
    let mut has_body = false;
    // 注 1：黄铜 / 单粒 / 酸洗可以不写「/」后面那截。这是**合法省略**，
    // 但毕竟少了三个字段，置信度要低一档，别和写全的一样高。
    let mut omitted_material = false;
    match body {
        Some(body) if !body.is_empty() => {
            has_body = true;
            match body.split_once('/') {
                Some((front, back)) => {
                    parse_front(&mut out, front);
                    parse_back(&mut out, back);
                }
                None => {
                    omitted_material = true;
                    parse_front(&mut out, body);
                    out.notes.push(
                        "没有「/」后面的材质/包装/表面处理段 —— 按注 1，省略即原型件（黄铜 · 单粒 · 酸洗）".to_string(),
                    );
                }
            }
        }
        _ => {
            out.notes.push(
                "只写到设计序号：没有型式 / 规格 / 导线，也没有材质段，这条只能看出系列"
                    .to_string(),
            );
        }
    }

    // ── 5. 特殊标记 ──
    match mark {
        Some(mark) if !mark.is_empty() => {
            let name = lookup(MARKS, mark);
            out.segments.push(Segment::new(
                mark,
                "特殊标记",
                name.unwrap_or(""),
                name.is_some(),
            ));
            if name.is_none() {
                out.notes
                    .push(format!("特殊标记「{mark}」不在表里（Z 直排 / H 横排）"));
            }
        }
        _ => {}
    }

    // ── 6. 结论 ──
    let bad = out.segments.iter().filter(|segment| !segment.ok).count();
    out.confidence = match (has_body, omitted_material, bad) {
        (true, false, 0) => 90,
        // 注 1 的省略是合法的，但少了三个字段：80
        (true, true, 0) => 80,
        (false, _, 0) => 80,
        (true, _, _) => 60,
        (false, _, _) => 55,
    };
    out.kind = if bad == 0 {
        "term".to_string()
    } else {
        "unknown".to_string()
    };
    out.title = title_of(&out);
    out.spec_key = spec_key(&out);
    out
}

// ─────────────────────────── 护套 ───────────────────────────
//
// 护套是另一套文法（分类 3 / 7），拆段逻辑在 `connector/housing.rs`；
// 这里只留两样东西：模块声明、以及两边都要用的 `text_of`。
mod housing;
use housing::parse_housing;

fn text_of(parsed: &Parsed, field: &str) -> String {
    parsed
        .segments
        .iter()
        .find(|segment| segment.field == field)
        .map(|segment| segment.text.clone())
        .unwrap_or_default()
}
/// 主体前半段：`E6.3B` = 型式 `E` + 规格 `6.3` + 导线 `B`。
///
/// 位置的判断不靠猜：**数字前面的是型式，数字后面的是导线**。数字本身还可能
/// 带小数点（`6.3`、`1.5`），所以先剥两头的字母，剩下的就是规格。
fn parse_front(out: &mut Parsed, text: &str) {
    let chars: Vec<char> = text.chars().collect();
    let lead: String = chars
        .iter()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    let tail: String = chars
        .iter()
        .rev()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    // 全字母（`E` 后没有数字）时 lead 会吃掉整串，tail 要清空，别重复算
    let tail = if lead.len() + tail.len() > chars.len() {
        String::new()
    } else {
        tail
    };
    let middle: String = chars[lead.len()..chars.len() - tail.len()].iter().collect();

    if !lead.is_empty() {
        out.segments
            .push(Segment::new(&lead, "型式代号", &format!("{lead} 型"), true));
    }
    if middle.is_empty() {
        out.segments.push(Segment::new(text, "规格代号", "", false));
        out.notes
            .push("型式代号和导线代号之间没找到规格（例：E6.3B 的 6.3）".to_string());
    } else if middle.parse::<f64>().is_ok() {
        // 不加长句解释：单位随分类变（片形是片宽、圆柱形是直径），
        // 硬写一句会把色块撑开，也容易说过头。要看单位的去查分类那张表。
        out.segments
            .push(Segment::new(&middle, "规格代号", "", true));
    } else {
        out.segments
            .push(Segment::new(&middle, "规格代号", "", false));
        out.notes
            .push(format!("规格「{middle}」不是数字，可能切分位置不对"));
    }
    if !tail.is_empty() {
        let name = lookup(WIRES, &tail);
        out.segments.push(Segment::new(
            &tail,
            "适应导线",
            name.unwrap_or(""),
            name.is_some(),
        ));
        if name.is_none() {
            out.notes
                .push(format!("适应导线代号「{tail}」不在表里（T/A/B/C/D/E/F）"));
        }
    }
}

/// 主体后半段：`BS2` = 材质 `B` + 包装 `S` + 表面处理 `2`。
///
/// 末位是 0~7 的数字就当表面处理（那张表是完整的一位数表），前面按
/// 「材质 + 包装」顺序读。包装表文档里是空的，所以 `S` 之外一律标未识别。
fn parse_back(out: &mut Parsed, text: &str) {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        out.notes
            .push("「/」后面是空的：按注 1，省略即原型件（黄铜 · 单粒 · 酸洗）".to_string());
        return;
    }

    let (head, plate) = match chars.last() {
        Some(c) if c.is_ascii_digit() && ('0'..='7').contains(c) => {
            (&chars[..chars.len() - 1], Some(c.to_string()))
        }
        _ => (&chars[..], None),
    };

    if let Some(code) = plate {
        let name = lookup(PLATINGS, &code);
        out.segments.push(Segment::new(
            &code,
            "表面处理",
            name.unwrap_or(""),
            name.is_some(),
        ));
    } else {
        out.notes
            .push("末位不是表面处理代号（0~7）：这张表缺了，没法判断加工状态".to_string());
    }

    match head.len() {
        0 => {}
        1 => {
            let code = head[0].to_string();
            match lookup(MATERIALS, &code) {
                Some(name) => out.segments.push(Segment::new(&code, "材质", name, true)),
                None => {
                    let name = lookup(PACKAGES, &code);
                    out.segments.push(Segment::new(
                        &code,
                        "包装",
                        name.unwrap_or(""),
                        name.is_some(),
                    ));
                }
            }
        }
        _ => {
            let code = head[0].to_string();
            let name = lookup(MATERIALS, &code);
            out.segments.push(Segment::new(
                &code,
                "材质",
                name.unwrap_or(""),
                name.is_some(),
            ));
            if name.is_none() {
                out.notes
                    .push(format!("材质代号「{code}」不在表里（A/B/P/C/K/F/S/Z/Q/G）"));
            }
            let pack: String = head[1..].iter().collect();
            let pack_name = lookup(PACKAGES, &pack);
            out.segments.push(Segment::new(
                &pack,
                "包装",
                pack_name.unwrap_or(""),
                pack_name.is_some(),
            ));
            if pack_name.is_none() {
                out.notes.push(format!(
                    "包装代号「{pack}」不在表里（文档只给了 S = 链式，单粒的代号没写）"
                ));
            }
        }
    }
}

/// 一句话结论：`插接件 · 片形插座 · E 型 · 6.3 · 黄铜`。
fn title_of(parsed: &Parsed) -> String {
    let ground = |field: &str| {
        parsed
            .segments
            .iter()
            .find(|segment| segment.field == field)
            .map(|segment| segment.meaning.clone())
            .unwrap_or_default()
    };
    let raw = |field: &str| {
        parsed
            .segments
            .iter()
            .find(|segment| segment.field == field)
            .map(|segment| segment.text.clone())
            .unwrap_or_default()
    };

    // 「片形」+「插座」拼成「片形插座」，读起来就是一句话
    let mut parts: Vec<String> = Vec::new();
    let head = format!("{}{}", ground("分类号"), ground("分组号"));
    if !head.is_empty() {
        parts.push(head);
    }
    // 顺序按「越具体越靠后」：片形插座 · E 型 · 6.3 · 黄铜
    let kind = ground("型式代号");
    if !kind.is_empty() {
        parts.push(kind);
    }
    // 规格段没有解释文字（单位随分类变），结论里直接用原文 `6.3`
    let size = raw("规格代号");
    if !size.is_empty() {
        parts.push(size);
    }
    let material = ground("材质");
    if !material.is_empty() {
        parts.push(material);
    }
    if parts.is_empty() {
        return String::new();
    }
    parts.join(" · ")
}

/// 去重键：同一规格的不同「变体」（材质 / 包装 / 镀层 / 特殊标记）算同一条。
///
/// 这四样**故意不进键**：铜的、镀锡的、链装的，在现场是可以互换的采购形态，
/// 但规格（什么形状、多大、接什么线）没变。装配 BOM 上是同一条。
fn spec_key(parsed: &Parsed) -> String {
    let model = format!(
        "{}{}",
        text_of(parsed, "型式代号"),
        text_of(parsed, "规格代号")
    );
    if model.is_empty() {
        // 连规格都没解析出来，不许拿去合并
        return String::new();
    }
    let head = format!("{}{}", text_of(parsed, "分类号"), text_of(parsed, "分组号"));
    // 设计序号是「同分类同规格下的另一种结构」（键位、锁扣不同），合并不了
    let parts: Vec<String> = vec![
        head,
        text_of(parsed, "设计序号"),
        model,
        text_of(parsed, "适应导线"),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect();
    format!("DJ-{}", parts.join("-"))
}

#[cfg(test)]
#[path = "connector_tests.rs"]
mod tests;
