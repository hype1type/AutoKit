//! 汽车标准件编号解析（纯函数）。
//!
//! 编号结构（以 HGQ32012T13F61 为例）：
//!
//! ```text
//!   HG        Q      32012          T13         F61
//!   │         │      └─品种代号─┘    │           │
//!   企业代号   特征代号  类别/分组/序号  机械性能/材料  表面处理
//! ```
//!
//! 前缀规则：开头连续字母串的**最后一个字母**是特征代号，其余是企业代号。
//! 因此 `Q` / `YQ` / `HGQ` / `ZLQ` 都能解析，不需要维护企业清单。

use std::collections::BTreeMap;

use crate::catalog::{Catalog, CatalogEntry};
use crate::constants::*;

/// 基础品种代号长度（类别 / 分组号 / 组内序号各一位）。
pub const VARIETY_LEN: usize = 3;
/// 允许目录编号的最长长度（含变更代号）。
pub const MAX_CATALOG_CODE: usize = 6;
/// 目录命中后剩余部分至少要留这么长，否则认为匹配过贪。
pub const MIN_REMAINDER: usize = 2;

/// 编号的标准写法：去首尾空白、转大写、去掉内部空格。
///
/// 全程序唯一口径（解析、批次查重、历史库、录入标记都用它）。
pub fn normalize_code(code: &str) -> String {
    code.trim().to_uppercase().replace(' ', "")
}

/// 从编号开头切出 (企业代号, 特征代号)。
pub fn split_prefix(code: &str) -> Result<(String, String), String> {
    let code = code.trim().to_uppercase();
    let letters: String = code
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    if letters.is_empty() {
        return Err(format!(
            "编号必须以特征代号开头（如 {}）",
            FEATURE_CODE_HINTS
        ));
    }
    let mut chars: Vec<char> = letters.chars().collect();
    let feature = chars.pop().unwrap().to_string();
    let company: String = chars.into_iter().collect();
    if !FEATURE_CODES.contains(&feature.as_str()) {
        return Err(format!(
            "不支持的特征代号 {}（编号需以 {} 等特征代号结尾，其前的字母视为企业代号）",
            feature, FEATURE_CODE_HINTS
        ));
    }
    Ok((company, feature))
}

/// 特征代号的展示文案。
pub fn feature_label(feature: &str) -> String {
    format!(
        "{} - {}",
        feature,
        feature_name(feature).unwrap_or("未知特征")
    )
}

/// 从「特征代号之后的部分」切出 (基础品种代号, 剩余字符串)。
pub fn extract_variety(rest: &str, catalog: Option<&Catalog>) -> (Option<String>, String) {
    if let Some(catalog) = catalog {
        if !catalog.is_empty() {
            let probe = format!("Q{}", rest);
            let (entry, remaining): (Option<&CatalogEntry>, String) =
                catalog.match_prefix(&probe, VARIETY_LEN + 1, MAX_CATALOG_CODE);
            if let Some(entry) = entry {
                if remaining.chars().count() >= MIN_REMAINDER {
                    let variety = entry.code.chars().skip(1).collect();
                    return (Some(variety), remaining);
                }
            }
        }
    }
    let chars: Vec<char> = rest.chars().collect();
    if chars.len() < VARIETY_LEN {
        return (None, rest.to_string());
    }
    (
        Some(chars[..VARIETY_LEN].iter().collect()),
        chars[VARIETY_LEN..].iter().collect(),
    )
}

/// 把分型代号拆解为 (字符, 含义) 列表。
pub fn split_fenxing(s: &str) -> Vec<(char, String)> {
    s.chars()
        .map(|ch| {
            if let Some(meaning) = fenxing_name(&ch.to_string()) {
                (ch, meaning.to_string())
            } else if ch.is_alphabetic() && !matches!(ch, 'F' | 'T' | 'Q' | 'S' | 'M' | 'Z' | 'K') {
                (ch, format!("型式代号 {}", ch))
            } else {
                (ch, "未知分型代号".to_string())
            }
        })
        .collect()
}

/// 一次解析的结果。
#[derive(Debug, Clone, Default)]
pub struct ParseResult {
    /// 解析失败的原因（成功时为空）。
    pub error: Option<String>,
    /// 数据质量告警（可能为空串）。
    pub warning: String,
    /// 字段名 -> 值（顺序无关，渲染时按 PARSED_FIELDS 取）。
    pub fields: BTreeMap<String, String>,
}

impl ParseResult {
    pub fn is_error(&self) -> bool {
        self.error.is_some()
    }

    pub fn get(&self, field: &str) -> String {
        self.fields.get(field).cloned().unwrap_or_default()
    }

    fn fail(message: impl Into<String>) -> Self {
        Self {
            error: Some(message.into()),
            warning: String::new(),
            fields: BTreeMap::new(),
        }
    }
}

/// 解析一条汽车标准件编号。
///
/// `catalog` 传 `None` 时不使用对照表（退回「类别+分组」粗分），
/// 界面层请传 `Some(get_catalog())`。
///
/// 三段式：先把企业代号和品种代号切出来并对目录（[`split_head`]），
/// 再把品种之后那串代号按位切完（[`split_tail`]），最后才拼成字段表
/// （[`code_fields`]）。任何一步查不出东西都退回 `ParseResult::fail`。
pub fn parse_code(code: &str, catalog: Option<&Catalog>) -> ParseResult {
    let code = normalize_code(code);
    if code.is_empty() {
        return ParseResult::fail("空编号");
    }

    let head = match split_head(&code, catalog) {
        Ok(head) => head,
        Err(message) => return ParseResult::fail(message),
    };
    let tail = match split_tail(&head.rest) {
        Ok(tail) => tail,
        Err(message) => return ParseResult::fail(message),
    };

    ParseResult {
        error: None,
        warning: head.warnings.join("；"),
        fields: code_fields(&code, &head, &tail),
    }
}

/// 编号前半段：企业代号 → 品种代号 → 拿目录对一遍。
struct CodeHead {
    company: String,
    variety_code: String,
    group: String,
    seq: String,
    /// `类别 - 类别名`，没收录时就是 `类别 - 未知类别`。
    category_display: String,
    variety_name: String,
    standard: String,
    catalog_remark: String,
    /// 数据质量告警：类别 / 品种 / 整条编号在目录里查不到时各来一条。
    warnings: Vec<String>,
    /// 品种代号之后还没拆的那一截。
    rest: String,
}

/// 后半段各代号，任何一个都可能是空串（省略即基本型）。
struct CodeTail {
    change_code: String,
    size_code: String,
    material_code: String,
    surface_code: String,
    fenxing_code: String,
}

/// 切前半段：企业代号、品种代号，以及按品种代号去目录里对出来的名称 / 标准 / 备注。
fn split_head(code: &str, catalog: Option<&Catalog>) -> Result<CodeHead, String> {
    let (company, _feature) = split_prefix(code)?;

    let prefix_chars = company.chars().count() + 1;
    let rest: String = code.chars().skip(prefix_chars).collect();
    if rest.chars().count() < VARIETY_LEN {
        return Err("编号长度不足，缺少品种代号".to_string());
    }

    let (variety_opt, rest) = extract_variety(&rest, catalog);
    let Some(variety_code) = variety_opt else {
        return Err("编号长度不足，缺少品种代号".to_string());
    };
    if variety_code.chars().count() < VARIETY_LEN {
        return Err("编号长度不足，缺少品种代号".to_string());
    }

    let vchars: Vec<char> = variety_code.chars().collect();
    let category = vchars[0].to_string();
    let group = vchars[1].to_string();
    let seq = vchars[2].to_string();

    let category_display = format!(
        "{} - {}",
        category,
        category_name(&category).unwrap_or("未知类别")
    );
    let first_two: String = vchars[..2].iter().collect();
    let mut variety_name = variety_name_(&first_two).unwrap_or("未知品种").to_string();

    // 先用完整品种代号查，查不到再退回「类别+分组」两位
    let entry = catalog
        .and_then(|c| c.get(&format!("Q{}", variety_code)))
        .or_else(|| {
            catalog.and_then(|c| {
                c.get(&format!(
                    "Q{}",
                    vchars[..VARIETY_LEN.min(vchars.len())]
                        .iter()
                        .collect::<String>()
                ))
            })
        });

    let standard = entry.map(|e| e.standard.clone()).unwrap_or_default();
    let catalog_remark = entry.map(|e| e.remark.clone()).unwrap_or_default();
    if let Some(e) = entry {
        if !e.name.is_empty() {
            variety_name = e.name.clone();
        }
    }

    let mut warnings: Vec<String> = Vec::new();
    if category_name(&category).is_none() {
        warnings.push(format!("类别代号 {} 未收录", category));
    }
    if entry.is_none() && variety_name_(&first_two).is_none() {
        warnings.push(format!("品种代号 {} 未收录", first_two));
    }
    if entry.is_none() && catalog.map(|c| !c.is_empty()).unwrap_or(false) {
        warnings.push(format!("编号 {} 不在标准件目录中", variety_code));
    }

    Ok(CodeHead {
        company,
        variety_code,
        group,
        seq,
        category_display,
        variety_name,
        standard,
        catalog_remark,
        warnings,
        rest,
    })
}

/// 切后半段：变更代号 → 尺寸规格代号 → 材料 → 表面处理 → 剩下的是分型。
fn split_tail(rest: &str) -> Result<CodeTail, String> {
    let mut rest: Vec<char> = rest.chars().collect();

    // 变更代号（可选，只有一位）
    let mut change_code = String::new();
    if let Some(first) = rest.first() {
        if CHANGE_LETTERS.contains(*first) {
            change_code = first.to_string();
            rest.remove(0);
        }
    }

    // 尺寸规格代号（连续数字，必须有）
    let digits: String = rest.iter().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return Err("缺少尺寸规格代号（数字部分）".to_string());
    }
    rest.drain(..digits.chars().count());
    let size_code = digits;

    let rest_str: String = rest.iter().collect();
    let (material_code, tail) = take_key(&rest_str, material_keys());
    let (surface_code, after_surface) = take_key(tail, surface_keys());

    Ok(CodeTail {
        change_code,
        size_code,
        material_code,
        surface_code,
        fenxing_code: after_surface.to_string(),
    })
}

/// 在 `text` 开头认一个代号，返回（认到的键，剩下的部分）。
///
/// 键表本身已按长度降序排好，所以这里「先到先认」就等于「长键优先」。
fn take_key<'a>(text: &'a str, keys: &[&'static str]) -> (String, &'a str) {
    for key in keys {
        if let Some(stripped) = text.strip_prefix(key) {
            return ((*key).to_string(), stripped);
        }
    }
    (String::new(), text)
}

/// 把三段结果拼成字段表（顺序由 `BTreeMap` 键序决定，渲染时另按 `PARSED_FIELDS` 取）。
///
/// 空格各段的占位文案是给人看的，别改成空串 —— 界面上要靠它区分
/// 「这类代号这段本来就没有」和「解析漏了」。
fn code_fields(code: &str, head: &CodeHead, tail: &CodeTail) -> BTreeMap<String, String> {
    let mut fields: BTreeMap<String, String> = BTreeMap::new();
    let company_display = if head.company.is_empty() {
        "（无）".to_string()
    } else {
        head.company.clone()
    };

    fields.insert("原始编号".into(), code.to_string());
    fields.insert("企业代号".into(), company_display);
    fields.insert(
        "特征代号".into(),
        feature_label(
            code.chars()
                .nth(head.company.chars().count())
                .map(|c| c.to_string())
                .unwrap_or_default()
                .as_str(),
        ),
    );
    fields.insert("品种代号".into(), head.variety_code.clone());
    fields.insert("类别".into(), head.category_display.clone());
    fields.insert("分组号".into(), head.group.clone());
    fields.insert("组内序号".into(), head.seq.clone());
    fields.insert("品种名称".into(), head.variety_name.clone());
    fields.insert(
        "采用标准".into(),
        if head.standard.is_empty() {
            "（目录未收录）".to_string()
        } else {
            head.standard.clone()
        },
    );
    fields.insert(
        "变更代号".into(),
        if tail.change_code.is_empty() {
            "（省略）".to_string()
        } else {
            tail.change_code.clone()
        },
    );
    fields.insert("尺寸规格代号".into(), tail.size_code.clone());
    fields.insert(
        "机械性能/材料代号".into(),
        if tail.material_code.is_empty() {
            "（省略）".to_string()
        } else {
            format!(
                "{} - {}",
                tail.material_code,
                material_name(&tail.material_code).unwrap_or("未知")
            )
        },
    );
    fields.insert(
        "表面处理代号".into(),
        if tail.surface_code.is_empty() {
            "（省略）".to_string()
        } else {
            format!(
                "{} - {}",
                tail.surface_code,
                surface_name(&tail.surface_code).unwrap_or("未知")
            )
        },
    );
    fields.insert(
        "分型代号".into(),
        if tail.fenxing_code.is_empty() {
            "（省略，基本型）".to_string()
        } else {
            tail.fenxing_code.clone()
        },
    );
    fields.insert(
        "分型含义".into(),
        if tail.fenxing_code.is_empty() {
            String::new()
        } else {
            split_fenxing(&tail.fenxing_code)
                .into_iter()
                .map(|(ch, m)| format!("{}={}", ch, m))
                .collect::<Vec<_>>()
                .join("；")
        },
    );
    fields.insert("目录备注".into(), head.catalog_remark.clone());
    fields
}

fn variety_name_(key: &str) -> Option<&'static str> {
    crate::constants::variety_name(key)
}

/// 便利函数：使用全局目录解析。
pub fn parse(code: &str) -> ParseResult {
    parse_code(code, Some(crate::catalog::get_catalog()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::CatalogEntry;

    /// 只放一条品号，用来验证「目录优先」：整段命中后名称/标准取目录里的。
    fn catalog_with_q320() -> Catalog {
        let mut catalog = Catalog::empty();
        catalog.entries.insert(
            "Q320".to_string(),
            CatalogEntry {
                code: "Q320".to_string(),
                name: "六角法兰面螺母".to_string(),
                standard: "GB/T 6177.1—2000".to_string(),
                remark: "测试备注".to_string(),
                page: 29,
            },
        );
        catalog
    }

    fn field(result: &ParseResult, name: &str) -> String {
        result.get(name)
    }

    #[test]
    fn full_code_takes_name_and_standard_from_catalog() {
        let catalog = catalog_with_q320();
        let r = parse_code("Q32012T13F61", Some(&catalog));
        assert!(!r.is_error(), "{:?}", r.error);

        assert_eq!(field(&r, "原始编号"), "Q32012T13F61");
        assert_eq!(field(&r, "企业代号"), "（无）");
        assert_eq!(field(&r, "特征代号"), "Q - 汽车标准件");
        assert_eq!(field(&r, "品种代号"), "320");
        assert_eq!(field(&r, "类别"), "3 - 螺母");
        assert_eq!(field(&r, "分组号"), "2");
        assert_eq!(field(&r, "组内序号"), "0");
        assert_eq!(field(&r, "品种名称"), "六角法兰面螺母");
        assert_eq!(field(&r, "采用标准"), "GB/T 6177.1—2000");
        assert_eq!(field(&r, "变更代号"), "（省略）");
        assert_eq!(field(&r, "尺寸规格代号"), "12");
        assert_eq!(field(&r, "机械性能/材料代号"), "T13 - 钢 10（螺母）");
        assert_eq!(field(&r, "表面处理代号"), "F61 - 锌铝涂层 银灰色");
        assert_eq!(field(&r, "分型代号"), "（省略，基本型）");
        assert_eq!(field(&r, "分型含义"), "");
        assert_eq!(field(&r, "目录备注"), "测试备注");
        assert_eq!(r.warning, "");
    }

    #[test]
    fn without_catalog_the_split_is_the_same_but_names_fall_back() {
        let r = parse_code("Q32012T13F61", None);
        assert!(!r.is_error(), "{:?}", r.error);

        // 切分结果与有目录时一致
        assert_eq!(field(&r, "品种代号"), "320");
        assert_eq!(field(&r, "尺寸规格代号"), "12");
        assert_eq!(field(&r, "机械性能/材料代号"), "T13 - 钢 10（螺母）");
        assert_eq!(field(&r, "表面处理代号"), "F61 - 锌铝涂层 银灰色");
        // 目录相关的两项退回字典 / 占位
        assert_eq!(field(&r, "采用标准"), "（目录未收录）");
        assert!(!field(&r, "品种名称").is_empty());
    }

    #[test]
    fn company_prefix_can_be_empty_one_or_two_letters() {
        let base = parse_code("Q32012T13F61", None);
        for (code, company) in [
            ("Q32012T13F61", ""),
            ("YQ32012T13F61", "Y"),
            ("HGQ32012T13F61", "HG"),
        ] {
            let r = parse_code(code, None);
            assert!(!r.is_error(), "{code}: {:?}", r.error);
            let want = if company.is_empty() {
                "（无）"
            } else {
                company
            };
            assert_eq!(field(&r, "企业代号"), want, "{code}");
            // 企业代号长度不影响后面的切分
            assert_eq!(field(&r, "品种代号"), field(&base, "品种代号"), "{code}");
            assert_eq!(field(&r, "尺寸规格代号"), "12", "{code}");
            assert_eq!(
                field(&r, "机械性能/材料代号"),
                "T13 - 钢 10（螺母）",
                "{code}"
            );
        }
    }

    #[test]
    fn change_letter_sits_between_variety_and_size() {
        // 不带目录时字母后缀才归到「变更代号」（带目录会被当成品号的一部分）
        let r = parse_code("Q655C06655", None);
        assert!(!r.is_error(), "{:?}", r.error);
        assert_eq!(field(&r, "品种代号"), "655");
        assert_eq!(field(&r, "变更代号"), "C");
        assert_eq!(field(&r, "尺寸规格代号"), "06655");
        assert_eq!(field(&r, "机械性能/材料代号"), "（省略）");
        assert_eq!(field(&r, "表面处理代号"), "（省略）");
    }

    #[test]
    fn material_key_prefers_the_longest_match() {
        assert_eq!(
            field(&parse_code("Q32012T13", None), "机械性能/材料代号"),
            "T13 - 钢 10（螺母）"
        );
        assert_eq!(
            field(&parse_code("Q32012T1", None), "机械性能/材料代号"),
            "T1 - 钢 8.8（螺柱、螺栓、螺钉）"
        );
        assert!(field(&parse_code("Q32012T", None), "机械性能/材料代号").starts_with("T - "));
    }

    #[test]
    fn surface_key_prefers_the_longest_match() {
        assert_eq!(
            field(&parse_code("Q32012F30", None), "表面处理代号"),
            "F30 - 镀锌 橄榄绿色钝化"
        );
        assert_eq!(
            field(&parse_code("Q32012F3", None), "表面处理代号"),
            "F3 - 镀锌 彩虹色钝化"
        );
        assert_eq!(
            field(&parse_code("Q32012F", None), "表面处理代号"),
            "F - 不处理，钢质件涂油防锈"
        );
    }

    #[test]
    fn leftover_is_treated_as_fenxing_code() {
        let r = parse_code("Q32012T13F61Q", None);
        assert_eq!(field(&r, "分型代号"), "Q");
        assert_eq!(field(&r, "分型含义"), "Q=全螺纹");

        // 目录认识的字母不能被当成变更代号
        let r = parse_code("HGQ32012T13F61Q", None);
        assert_eq!(field(&r, "企业代号"), "HG");
        assert_eq!(field(&r, "分型代号"), "Q");

        // 没有固定含义的字母按「型式代号」解释
        let r = parse_code("Q32012A", None);
        assert_eq!(field(&r, "分型代号"), "A");
        assert_eq!(field(&r, "分型含义"), "A=型式代号 A");
    }

    #[test]
    fn bad_input_comes_back_as_error_not_panic() {
        assert_eq!(parse_code("", None).error.as_deref(), Some("空编号"));
        assert_eq!(parse_code("   ", None).error.as_deref(), Some("空编号"));

        // 必须以特征代号开头
        let r = parse_code("32012", None);
        assert!(r.is_error());
        assert!(r.error.unwrap().contains("特征代号"));

        // 品种代号不够长
        assert_eq!(
            parse_code("Q3", None).error.as_deref(),
            Some("编号长度不足，缺少品种代号")
        );

        // 尺寸规格代号是必须的
        assert_eq!(
            parse_code("Q320T13", None).error.as_deref(),
            Some("缺少尺寸规格代号（数字部分）")
        );
    }

    #[test]
    fn unknown_variety_still_parses_but_warns() {
        let r = parse_code("YQ1B212", None);
        assert!(!r.is_error(), "{:?}", r.error);
        assert_eq!(field(&r, "企业代号"), "Y");
        assert!(r.warning.contains("品种代号 1B 未收录"), "{}", r.warning);
    }
}
