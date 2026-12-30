//! 件号 → 接插件物料字段：**只填能确定的那几个，其余留空**。
//!
//! 规则不在 `connector` 里再写一份 —— 直接吃 [`crate::connector::parse`] 的结果
//! （`Segments` 已经按位切好、每段都带含义），这里只做「型号语义 → 接插件库字段」
//! 的翻译：`kind / series / cavities / gender / 线径`。
//!
//! ## 为什么只填这几个
//!
//! 件号里**没有**的信息：防水等级、适配覆盖、备注、护套的变形代号含义。
//! 这几项一旦被「猜」出来，人就不会再核，最后出错的是 BOM。所以猜不出的
//! 一律留空，让界面保持空白 —— 空白会提醒人补，编一个值不会。
//!
//! ## 认不出就不填
//!
//! `DJ` 之外（`ZD` 扎带 / `BX` 熔断器盒 …）或分类号不在表里时，
//! [`Guess::kind`] 是 `None`，界面据此**一个字都不改**。宁可让人手填，
//! 也不要按「看起来像」塞进去一个错的系列 —— 系列错了，整套适配都错。
//!
//! ## 线径
//!
//! 端子的「适应导线」代号（`T/A/B/C/D/E/F`）在 `connector::WIRES` 里只有一句
//! 给人看的说明（`16 号 · 1.0/1.31/1.5 mm²`），没法比较大小。这里另存一份
//! **闭区间**（`mm² × 100`），两边同源：改那张表就同步这张。

use serde::Serialize;

use crate::connector::{self, Parsed, Rule};

use super::{ConnectorPart, PartKind, PartSpec, PlugSpec, SealSpec, SheathSpec, TerminalSpec};

/// 一件「按件号猜出来的字段」。
///
/// `kind` 为 `None` = 这条件号认不出（不是插接件、或分类号不在规则表里），
/// 此时其余字段全空 —— 界面看到空 `kind` 就什么都不填。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Guess {
    /// 原样回显的件号（去首尾空白）。
    pub code: String,
    /// 类别；`None` = 认不出，别改草稿。
    pub kind: Option<PartKind>,
    /// 一句话名字：`2 孔 6.3 扁平护套（插座）` / `6.3 片形插座端子`。
    pub name: String,
    /// 系列：护套取插片宽、端子取规格（都是 `6.3` 这种）。
    pub series: String,
    /// 孔数（只有护套有）。
    pub cavities: Option<u32>,
    /// 公母：`插头` / `插座`，认不出空串。
    pub gender: String,
    /// 适应线径下限（`mm² × 100`）。
    pub wire_lo: Option<u32>,
    /// 适应线径上限（同上；`None` 且 `wire_lo` 有值 = 开口区间）。
    pub wire_hi: Option<u32>,
    /// 实际用的规则（现在只有 `dj`）。
    pub rule: String,
    /// 一句话结论（型号分段的中文读法）。
    pub title: String,
    /// 0~100。低于 60 的别拿它自动归类。
    pub confidence: u8,
    /// 为什么这么判、哪一段没对上。
    pub notes: Vec<String>,
}

impl Guess {
    /// 认出来了没有（认不出时界面一个字都不该改）。
    pub fn is_known(&self) -> bool {
        self.kind.is_some()
    }
}

/// 适应导线代号 → 线径闭区间（`mm² × 100`；上限 `None` = 开口）。
///
/// 与 `connector::WIRES` 同一份资料，那边是给人看的一句说明，这边要能比大小。
const WIRE_SPANS: &[(&str, u32, Option<u32>)] = &[
    ("T", 13, Some(33)),
    ("A", 50, Some(83)),
    ("B", 100, Some(150)),
    ("C", 200, Some(250)),
    ("D", 330, Some(400)),
    ("E", 520, Some(600)),
    ("F", 800, None),
];

/// 一件件号 → 能确定的字段。
///
/// 内部走 `Rule::Auto`：现在只挂着 DJ 一套，以后加 AMP 不用改这里的调用方。
pub fn guess_part(code: &str) -> Guess {
    guess_parsed(&connector::parse(code, Rule::Auto))
}

/// 一段多行文本 → 若干条结果（批量导入用）。
///
/// 每行只认第一列：从 Excel 粘过来常常带名称，`partcode::split_part_line` 已经
/// 处理过这个约定，别在这里再切一次。
pub fn guess_lines(text: &str) -> Vec<Guess> {
    connector::parse_lines(text, Rule::Auto)
        .iter()
        .map(guess_parsed)
        .collect()
}

/// 已经解析过的型号 → 能确定的字段（批量导入用的就是这条）。
pub fn guess_parsed(parsed: &Parsed) -> Guess {
    let mut out = Guess {
        code: parsed.input.clone(),
        rule: parsed.rule.clone(),
        title: parsed.title.clone(),
        confidence: parsed.confidence,
        notes: parsed.notes.clone(),
        ..Guess::default()
    };
    match parsed.kind.as_str() {
        "housing" => fill_housing(parsed, &mut out),
        "term" => fill_terminal(parsed, &mut out),
        _ => {
            // 认不出：`kind` 留 `None`。把理由带上，界面照原话说给人听；
            // 这里不追加「请手填」之类的废话 —— 界面自己会说。
            if out.notes.is_empty() {
                out.notes.push(
                    "这条件号不在 DJ 规则表里：DJ 以外的件（扎带 / 熔断器盒 …）暂不解析"
                        .to_string(),
                );
            }
        }
    }
    out
}

fn fill_housing(parsed: &Parsed, out: &mut Guess) {
    out.kind = Some(PartKind::Sheath);
    out.cavities = text_of(parsed, "孔数")
        .parse::<u32>()
        .ok()
        .filter(|n| *n > 0);
    out.series = text_of(parsed, "规格");
    // 配用代号① 1 = 插头 / 2 = 插座；② 是本体/附件，跟公母无关
    out.gender = match meaning_of(parsed, "配用代号①").as_str() {
        "插头" => "插头".to_string(),
        "插座" => "插座".to_string(),
        _ => String::new(),
    };

    let mut bits: Vec<String> = Vec::new();
    if let Some(n) = out.cavities {
        bits.push(format!("{n} 孔"));
    }
    if !out.series.is_empty() {
        bits.push(out.series.clone());
    }
    let category = meaning_of(parsed, "分类号");
    if !category.is_empty() {
        bits.push(category);
    }
    if bits.is_empty() {
        return;
    }
    let mut name = bits.join(" ");
    if !out.gender.is_empty() {
        name.push_str(&format!("（{}）", out.gender));
    }
    out.name = name;
}

fn fill_terminal(parsed: &Parsed, out: &mut Guess) {
    out.kind = Some(PartKind::Terminal);
    out.series = text_of(parsed, "规格代号");
    // 分类 6 + 分组 2 → 「片形插座」；分组表里只有 插头/插座 能当公母
    let category = meaning_of(parsed, "分类号");
    let group = meaning_of(parsed, "分组号");
    match group.as_str() {
        "插头" | "插座" => out.gender = group.clone(),
        _ => {}
    }

    // 适应导线代号 → 线径区间。代号认不出就不填（别拿 0 当「不限」）
    let wire = text_of(parsed, "适应导线");
    if let Some((_, lo, hi)) = WIRE_SPANS.iter().find(|(key, _, _)| *key == wire) {
        out.wire_lo = Some(*lo);
        out.wire_hi = *hi;
    }

    let mut bits: Vec<String> = Vec::new();
    if !out.series.is_empty() {
        bits.push(out.series.clone());
    }
    let head = format!("{category}{group}");
    let mut name = bits.join(" ");
    if !head.is_empty() {
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(&head);
    }
    if name.is_empty() {
        return;
    }
    out.name = format!("{name}端子");
}

/// 把猜出来的字段写进一条接插件物料，返回**实际改动了哪几项**（中文名）。
///
/// 两条规矩（与界面上「解析」按钮一致，因为两边走的是同一个函数）：
///
/// 1. **只动件号直读的那几项**：类别 / 名称 / 系列 / 孔数 / 公母 / 线径。
///    防护等级、适配覆盖、备注是人的判断 —— 件号里没写，一个字符都不碰。
/// 2. **每次调用都重算**，包括「这次读不出来就把这项清空」。不做「只填空着的」：
///    改完件号再解析却留着上一个件号的系列，看着有值、适配全错，还没人会去核。
///
/// 认不出（`guess.kind` 为空）时**一个字都不改**，返回空表 —— 空白会提醒人补。
pub fn apply_guess(part: &mut ConnectorPart, guess: &Guess) -> Vec<String> {
    let mut changed: Vec<String> = Vec::new();
    let Some(kind) = guess.kind else {
        return changed;
    };

    let old_kind = part.kind();
    let old_gender = part.gender().to_string();
    let old_cavities = part.cavities();
    let old_wire_lo = part.wire_lo();
    let old_wire_hi = part.wire_hi();
    let old_rated = part.rated_current_ma();
    let old_sealing = part.sealing().to_string();
    let old_fits = part.fits().to_vec();

    if old_kind != kind {
        changed.push("类别".to_string());
    }
    if part.name != guess.name {
        part.name = guess.name.clone();
        if !guess.name.is_empty() {
            changed.push("名称".to_string());
        }
    }
    if part.series != guess.series {
        part.series = guess.series.clone();
        if !guess.series.is_empty() {
            changed.push("系列".to_string());
        }
    }

    // 只保留目标类别适用的字段：人的判断（防护等级 / 适配覆盖 / 备注）不碰，
    // 但类别切换后不再适用于新类别的旧字段必须丢掉，不能让它变成跨类别脏数据。
    let cavities = if kind == PartKind::Sheath {
        guess.cavities
    } else {
        None
    };
    if old_cavities != cavities && cavities.is_some() {
        changed.push("孔数".to_string());
    }
    let gender = if matches!(kind, PartKind::Sheath | PartKind::Terminal) {
        guess.gender.clone()
    } else {
        String::new()
    };
    if old_gender != gender && !gender.is_empty() {
        changed.push("公母".to_string());
    }
    let (wire_lo, wire_hi) = if matches!(kind, PartKind::Terminal | PartKind::Seal) {
        (guess.wire_lo, guess.wire_hi)
    } else {
        (None, None)
    };
    if old_wire_lo != wire_lo && wire_lo.is_some() {
        changed.push("线径下限".to_string());
    }
    if old_wire_hi != wire_hi && wire_hi.is_some() {
        changed.push("线径上限".to_string());
    }

    part.spec = match kind {
        PartKind::Sheath => PartSpec::Sheath(SheathSpec {
            cavities,
            gender,
            sealing: old_sealing,
        }),
        PartKind::Terminal => PartSpec::Terminal(TerminalSpec {
            gender,
            wire_lo,
            wire_hi,
            rated_current_ma: old_rated,
            fits: old_fits,
        }),
        PartKind::Seal => PartSpec::Seal(SealSpec {
            wire_lo,
            wire_hi,
            fits: old_fits,
        }),
        PartKind::Plug => PartSpec::Plug(PlugSpec { fits: old_fits }),
        PartKind::Other => PartSpec::Other,
    };
    changed
}

fn text_of(parsed: &Parsed, field: &str) -> String {
    parsed
        .segments
        .iter()
        .find(|segment| segment.field == field)
        .map(|segment| segment.text.clone())
        .unwrap_or_default()
}

fn meaning_of(parsed: &Parsed, field: &str) -> String {
    parsed
        .segments
        .iter()
        .find(|segment| segment.field == field)
        .map(|segment| segment.meaning.clone())
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "guess_tests.rs"]
mod tests;
