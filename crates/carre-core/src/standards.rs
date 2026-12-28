//! 分组借用：同一组 = 同一个规格，组内共用一套表与图
//!
//!
//! 对照表里 321 个编号只对应 270 个采用标准 —— 有 41 个标准被多个编号共用
//! （`QC/T 870—2011` 覆盖 Q120 / Q121 / Q123 / Q124 / Q125 / Q121B / Q123B）。
//! 它们用的是同一张表、同一张图，所以数据只录一遍，**自己优先、没有才借**。
//!
//! 两套分组不能混用：
//! - **组**（`groups` / `group_members_of`）：默认「手册同一页 = 同一个规格」，
//!   用户可以手动合并/拆开，覆盖存在 `page_groups.json`。界面上的「同页 N 个」、
//!   挂图进度看板的卡片、表格与图片的借用，全部走这个口径。
//! - **同标准**（`group_members`）：同一个采用标准的全部编号，只做借用兜底。
//!   一条标准可能横跨好几页（`QC/T 870—2011` 占 P29/P32/P35），按它凑组会把
//!   不同页的编号也算进来，所以**不能**用来做界面上的分组计数。
//!
//! 组内「到底用谁那一套」由 `page_groups.json` 的 `组共用` 指定（见
//! `source_for_image` / `source_for_tables`）：指定之后整组都读它的，
//! 自己另外存的那份不再压在上面 —— 这才是真的借用。

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::Value;

use crate::catalog::Catalog;
use crate::specs::{part_image_decl, tables, Coverage, SpecBook, IMAGE_SLOTS};

/// 标准号归一化：统一全角括号与破折号、去掉空白、转大写。
pub fn normalize_standard(text: &str) -> String {
    let replaced = text
        .replace('（', "(")
        .replace('）', ")")
        .replace('　', " ");
    let replaced = replaced.replace(['—', '–', '－', '‐', '−'], "-");
    replaced
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase()
}

/// 某个编号的「同标准」分组键。
pub fn group_key(catalog: &Catalog, code: &str) -> String {
    catalog
        .get(code)
        .map(|e| normalize_standard(&e.standard))
        .unwrap_or_default()
}

/// 同标准的全部编号（含自己）；自己没有组时返回只含自己的列表。
pub fn group_members(catalog: &Catalog, code: &str) -> Vec<String> {
    if code.trim().is_empty() {
        return Vec::new();
    }
    let key = group_key(catalog, code);
    if key.is_empty() {
        return vec![code.to_string()];
    }
    let mut members: Vec<String> = catalog
        .entries
        .values()
        .filter(|e| normalize_standard(&e.standard) == key)
        .map(|e| e.code.clone())
        .collect();
    if !members.iter().any(|m| m == code) {
        members.push(code.to_string());
    }
    let mut seen = HashSet::new();
    members.retain(|m| seen.insert(m.clone()));
    // 短编号在前（基础编号通常是录了数据的那一个），长度相同按字典序。
    members.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
    members
}

fn has_tables(part: Option<&Value>) -> bool {
    part.map(|p| !tables(p).is_empty()).unwrap_or(false)
}

fn has_image(part: Option<&Value>, slot: &str) -> bool {
    part.and_then(|p| part_image_decl(p, slot)).is_some()
}

/// 某个编号在手册里的页次（对照表里的「页次」；没有记时为 0）。
pub fn page_of(catalog: &Catalog, code: &str) -> i64 {
    catalog.get(code).map(|e| e.page).unwrap_or(0)
}

/// 全表按「组」归类（**同一组 = 同一个规格，共用一套图与表**）。
///
/// 组键默认按页次自动生成（`P29`），也可以由用户在界面上手动合并/拆开，
/// 覆盖项存在 `carre/data/page_groups.json`（见 `Catalog::group_key`）。
/// 这是分组计数的**唯一口径**：目录页那一排同组按钮、挂图进度看板的卡片、
/// 借用来源都从这里取，免得一处按页次、一处按行业标准，数出来的个数对不上。
#[derive(Debug, Clone)]
pub struct CatalogGroup {
    /// 组键（自动是 `P29`；手动合并后是 `P29-2` 之类；单拆出去的是编号本身）
    pub key: String,
    /// 组内全部编号（短编号在前、同长按字典序）
    pub codes: Vec<String>,
    /// 组内最小页次（0 = 组里没有记页次的编号）
    pub page: i64,
    /// 组里至少有一个编号是手动指定的
    pub manual: bool,
}

/// 全表的组列表（按页次升序，「无页次」排最后）。
pub fn groups(catalog: &Catalog) -> Vec<CatalogGroup> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for code in catalog.entries.keys() {
        map.entry(catalog.group_key(code))
            .or_default()
            .push(code.clone());
    }
    let mut out: Vec<CatalogGroup> = map
        .into_iter()
        .map(|(key, mut codes)| {
            codes.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
            let page = codes
                .iter()
                .map(|c| page_of(catalog, c))
                .filter(|p| *p > 0)
                .min()
                .unwrap_or(0);
            let manual = codes.iter().any(|c| catalog.is_manual_group(c));
            CatalogGroup {
                key,
                codes,
                page,
                manual,
            }
        })
        .collect();
    // 有页次的按页次排在前；「无页次」整组沉到最后
    out.sort_by(|a, b| (a.page == 0, a.page, &a.key).cmp(&(b.page == 0, b.page, &b.key)));
    out
}

/// **同一组**的全部编号（含自己）。
///
/// 手册一页常常排 2~3 个编号（`Q120 / Q121 / Q121B` 同在 P29），扫描件本来就是
/// 同一张图 —— 它们共用一套图片与表格。页次没记（0）时不跟别人凑组，
/// 除非用户手动把它们并进同一个组。
pub fn group_members_of(catalog: &Catalog, code: &str) -> Vec<String> {
    if code.trim().is_empty() {
        return Vec::new();
    }
    let key = catalog.group_key(code);
    let mut members: Vec<String> = catalog
        .entries
        .keys()
        .filter(|c| catalog.group_key(c) == key)
        .cloned()
        .collect();
    if members.is_empty() {
        members.push(code.to_string());
    }
    members.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
    members
}

/// 借用来源的候选顺序：自己 → 同组 → 同标准。
///
/// 同组比同标准更硬：一条标准可能横跨好几页、每页图都不一样，而同一个组里的
/// 那几个编号用的是**同一张扫描件、同一张表**。
fn borrow_candidates(catalog: &Catalog, code: &str, page_first: bool) -> Vec<String> {
    let page = group_members_of(catalog, code);
    let standard = group_members(catalog, code);
    let mut out: Vec<String> = Vec::new();
    let mut push_all = |list: Vec<String>| {
        for item in list {
            if item != code && !out.contains(&item) {
                out.push(item);
            }
        }
    };
    if page_first {
        push_all(page);
        push_all(standard);
    } else {
        push_all(standard);
        push_all(page);
    }
    out
}

/// 表格该用谁的：**组内指定的共用来源**优先，其次自己，再其次同组（最后同标准）。
///
/// 同一组就是同一个规格：组里任意一个编号录了尺寸表，整组都用它。
pub fn source_for_tables(catalog: &Catalog, book: &SpecBook, code: &str) -> Option<String> {
    if code.is_empty() {
        return None;
    }
    if let Some(source) = shared_source(catalog, book, code, SHARE_TABLE, has_tables) {
        return Some(source);
    }
    if has_tables(book.get(code)) {
        return Some(code.to_string());
    }
    borrow_candidates(catalog, code, true)
        .into_iter()
        .find(|member| has_tables(book.get(member)))
}

/// 「组共用」里代表表格的用途名。
pub const SHARE_TABLE: &str = "表";

/// 组里显式指定的共用来源；指定的那一份**真的存在**时才算数。
///
/// 这是「借用要真借」的关键：以前只有「自己优先、没有才借」，
/// 于是每个编号各自挂的图（同页扫描件被导入工具复制了好几份）永远压着共用那份，
/// 给 Q126 裁一张图，Q127 一点变化都没有。现在只要指定了共用来源，
/// 整组都读它的 —— 在谁身上挂图，全组立刻跟着变。
fn shared_source(
    catalog: &Catalog,
    book: &SpecBook,
    code: &str,
    purpose: &str,
    has: impl Fn(Option<&Value>) -> bool,
) -> Option<String> {
    let source = catalog.group_share(code, purpose)?.clone();
    if source == code {
        return None; // 自己就是来源：走下面的常规判断
    }
    has(book.get(&source)).then_some(source)
}

/// 某个槽位的图该用谁的：共用来源 → 自己 → 同组 → 同标准。
pub fn source_for_image(
    catalog: &Catalog,
    book: &SpecBook,
    code: &str,
    slot: &str,
) -> Option<String> {
    if code.is_empty() {
        return None;
    }
    if let Some(source) = shared_source(catalog, book, code, slot, |part| has_image(part, slot)) {
        return Some(source);
    }
    if has_image(book.get(code), slot) {
        return Some(code.to_string());
    }
    borrow_candidates(catalog, code, true)
        .into_iter()
        .find(|member| has_image(book.get(member), slot))
}

/// 表与三张图分别来自谁（界面写说明用）。
#[derive(Debug, Clone, Default)]
pub struct Sources {
    pub table: Option<String>,
    pub slots: Vec<(String, Option<String>)>,
}

impl Sources {
    pub fn slot_source(&self, slot: &str) -> Option<&String> {
        self.slots
            .iter()
            .find(|(name, _)| name == slot)
            .and_then(|(_, src)| src.as_ref())
    }
}

pub fn sources_for(catalog: &Catalog, book: &SpecBook, code: &str) -> Sources {
    let mut sources = Sources {
        table: source_for_tables(catalog, book, code),
        slots: Vec::new(),
    };
    for slot in IMAGE_SLOTS {
        sources.slots.push((
            slot.to_string(),
            source_for_image(catalog, book, code, slot),
        ));
    }
    sources
}

/// 真正借来的来源（去重、保持顺序）。
pub fn borrowed_from(sources: &Sources, code: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |src: &Option<String>| {
        if let Some(src) = src {
            if src != code && !out.contains(src) {
                out.push(src.clone());
            }
        }
    };
    push(&sources.table);
    for (_, src) in &sources.slots {
        push(src);
    }
    out
}

/// 借用视图：自己没有表时用组里那份（界面与解析共用）。
pub fn effective_part<'a>(book: &'a SpecBook, catalog: &Catalog, code: &str) -> Option<&'a Value> {
    let own = book.get(code);
    if has_tables(own) {
        return own;
    }
    match source_for_tables(catalog, book, code) {
        Some(source) if source != code => book.get(&source),
        _ => own,
    }
}

/// 三个槽位**实际能看到图**的情况（自己没挂、但同组/同标准的兄弟挂了，也算有）。
///
/// 挂图进度看板要的就是这个口径：一个组只挂一套图，组内每个编号都该显示「有」。
pub fn effective_slots(catalog: &Catalog, book: &SpecBook, code: &str) -> [bool; 3] {
    let sources = sources_for(catalog, book, code);
    effective_slots_of_sources(book, &sources)
}

/// 已知 `sources_for` 的结果时直接换算槽位，别再重算一遍借用来源。
pub fn effective_slots_of_sources(book: &SpecBook, sources: &Sources) -> [bool; 3] {
    let mut out = [false; 3];
    for (i, slot) in IMAGE_SLOTS.iter().enumerate() {
        out[i] = sources
            .slot_source(slot)
            .and_then(|src| book.get(src))
            .and_then(|part| part_image_decl(part, slot))
            .and_then(|decl| decl.get("文件"))
            .and_then(Value::as_str)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
    }
    out
}

/// 批量统计覆盖度时用的借用索引。
///
/// 单条 `group_members_of` / `group_members` 每次都要扫全目录并重复做
/// `group_key`（大写化 + 查页次）与 `normalize_standard`（多重字符串分配）。
/// 看板一次要算三百多个编号、每个编号三个槽位，逐条走就会变成
/// 「编号数 × 编号数 × 槽位」的重复扫描 —— Android debug 包上能卡好几秒。
/// 先把「组 → 成员」「标准 → 成员」各建一次表，之后每条编号都只是查表。
struct BorrowIndex {
    page: HashMap<String, Vec<String>>,
    standard: HashMap<String, Vec<String>>,
}

impl BorrowIndex {
    fn new(catalog: &Catalog) -> Self {
        let sort_members =
            |members: &mut Vec<String>| members.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));

        let mut page: HashMap<String, Vec<String>> = HashMap::new();
        for code in catalog.entries.keys() {
            page.entry(catalog.group_key(code))
                .or_default()
                .push(code.clone());
        }
        for members in page.values_mut() {
            sort_members(members);
        }

        let mut standard: HashMap<String, Vec<String>> = HashMap::new();
        for entry in catalog.entries.values() {
            let key = normalize_standard(&entry.standard);
            if key.is_empty() {
                continue;
            }
            standard.entry(key).or_default().push(entry.code.clone());
        }
        for members in standard.values_mut() {
            sort_members(members);
        }

        Self { page, standard }
    }

    /// 与 `borrow_candidates(catalog, code, true)` 等价，只是查预建索引。
    fn candidates(&self, catalog: &Catalog, code: &str) -> Vec<String> {
        let page = self
            .page
            .get(&catalog.group_key(code))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let standard_key = catalog
            .get(code)
            .map(|entry| normalize_standard(&entry.standard))
            .unwrap_or_default();
        let standard = if standard_key.is_empty() {
            &[][..]
        } else {
            self.standard
                .get(&standard_key)
                .map(Vec::as_slice)
                .unwrap_or(&[])
        };
        let mut out: Vec<String> = Vec::new();
        for item in page.iter().chain(standard.iter()) {
            if item != code && !out.contains(item) {
                out.push(item.clone());
            }
        }
        out
    }
}

fn effective_slots_indexed(
    catalog: &Catalog,
    book: &SpecBook,
    index: &BorrowIndex,
    code: &str,
) -> [bool; 3] {
    let mut out = [false; 3];
    if code.is_empty() {
        return out;
    }
    let candidates = index.candidates(catalog, code);
    for (i, slot) in IMAGE_SLOTS.iter().enumerate() {
        let source = shared_source(catalog, book, code, slot, |part| has_image(part, slot))
            .or_else(|| has_image(book.get(code), slot).then(|| code.to_string()))
            .or_else(|| {
                candidates
                    .iter()
                    .find(|member| has_image(book.get(member), slot))
                    .cloned()
            });
        out[i] = source
            .as_deref()
            .and_then(|src| book.get(src))
            .and_then(|part| part_image_decl(part, slot))
            .and_then(|decl| decl.get("文件"))
            .and_then(Value::as_str)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
    }
    out
}

/// 一批编号各自三个槽位的有效挂图情况（顺序与 `codes` 一致）。
///
/// 看板一次统计全目录时用它：借用索引只建一次，避免逐条编号扫全表。
pub fn effective_slots_batch(catalog: &Catalog, book: &SpecBook, codes: &[String]) -> Vec<[bool; 3]> {
    let index = BorrowIndex::new(catalog);
    codes
        .iter()
        .map(|code| effective_slots_indexed(catalog, book, &index, code))
        .collect()
}

/// 把若干条「三个槽位的有效挂图情况」汇总成 `Coverage`。
pub fn coverage_of_slots<'a>(slots: impl IntoIterator<Item = &'a [bool; 3]>) -> Coverage {
    let mut out = Coverage::default();
    for s in slots {
        out.total += 1;
        if s[0] {
            out.part += 1;
        }
        if s[1] {
            out.tech += 1;
        }
        if s[2] {
            out.spec += 1;
        }
        if s.iter().any(|v| *v) {
            out.any += 1;
        }
    }
    out
}

/// 按「有效覆盖」统计一组编号（同组/同标准借用算自己也有）。
pub fn coverage_of_effective(catalog: &Catalog, book: &SpecBook, codes: &[String]) -> Coverage {
    let slots = effective_slots_batch(catalog, book, codes);
    coverage_of_slots(slots.iter())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::CatalogEntry;

    /// 固定的小型对照表：不读全局数据库 / 数据目录，避免与项目库单测抢占同一个
    /// SQLite 文件（Windows 上并行删除会被打开中的句柄挡住，导致串库失败）。
    fn fixture_catalog() -> Catalog {
        let mut catalog = Catalog::empty();
        for (code, page) in [("Q120", 29), ("Q121", 29), ("Q121B", 29), ("Q186", 94)] {
            catalog.entries.insert(
                code.to_string(),
                CatalogEntry {
                    code: code.to_string(),
                    name: format!("测试件 {code}"),
                    standard: "QC/T 870-2011".to_string(),
                    remark: String::new(),
                    page,
                },
            );
        }
        catalog
    }

    #[test]
    fn standard_normalization() {
        assert_eq!(
            normalize_standard("GB/T 9074.16—1988"),
            normalize_standard("GB/T9074.16-1988")
        );
        assert_eq!(normalize_standard("QC/T 870—2011"), "QC/T870-2011");
    }

    /// 看板用的批量索引必须和逐条路径给出完全一样的槽位：性能优化不能改口径。
    #[test]
    fn batch_effective_slots_matches_single_code_path() {
        let catalog = fixture_catalog();
        if catalog.is_empty() {
            return;
        }
        let book = SpecBook::default();
        let codes: Vec<String> = catalog.entries.keys().cloned().collect();
        let batch = effective_slots_batch(&catalog, &book, &codes);
        assert_eq!(batch.len(), codes.len());
        for (code, got) in codes.iter().zip(batch.iter()) {
            assert_eq!(
                got,
                &effective_slots(&catalog, &book, code),
                "{code} 的批量槽位与单条路径不一致"
            );
        }
        assert_eq!(
            coverage_of_slots(batch.iter()),
            coverage_of_effective(&catalog, &book, &codes),
            "批量覆盖统计与逐条统计不一致"
        );
    }

    /// 同一页的几个编号要能互相借用图片（P29：Q120 / Q121 / Q121B）。
    #[test]
    fn page_group_shares_images() {
        let catalog = fixture_catalog();
        if catalog.get("Q120").is_none() || catalog.get("Q121").is_none() {
            return; // 没有数据目录就跳过
        }
        let page = page_of(&catalog, "Q120");
        if page <= 0 {
            return;
        }
        let members = group_members_of(&catalog, "Q120");
        assert!(members.contains(&"Q120".to_string()));
        assert!(members.iter().all(|m| page_of(&catalog, m) == page));

        // Q120 挂了图、Q121 没挂：Q121 的有效槽位应当跟着有
        let book = SpecBook::default();
        let mut probe = book.clone();
        let part = probe
            .parts
            .entry("Q120".to_string())
            .or_insert_with(|| serde_json::json!({"编号": "Q120", "表": [], "图": {}}));
        part["图"] = serde_json::json!({"规格": {"文件": "Q120-规格.png"}});
        if let Some(other) = group_members_of(&catalog, "Q120")
            .into_iter()
            .find(|m| m != "Q120")
        {
            assert!(
                effective_slots(&catalog, &probe, &other)[2],
                "{other} 与 Q120 同组，规格图应当算「有」"
            );
        }
    }

    /// 表格也按「同组」借：同页兄弟录了尺寸表，自己没录也能拿到同一份数据。
    #[test]
    fn page_group_shares_tables() {
        let catalog = fixture_catalog();
        if catalog.get("Q120").is_none() || catalog.get("Q121").is_none() {
            return;
        }
        let mut probe = SpecBook::default();
        probe.parts.insert(
            "Q120".to_string(),
            serde_json::json!({"编号": "Q120", "表": [{"名称": "尺寸", "行": []}], "图": {}}),
        );
        probe.parts.insert(
            "Q121".to_string(),
            serde_json::json!({"编号": "Q121", "表": [], "图": {}}),
        );
        assert_eq!(
            source_for_tables(&catalog, &probe, "Q121").as_deref(),
            Some("Q120"),
            "同页的 Q121 没录表，应当借 Q120 的"
        );
        assert!(
            effective_part(&probe, &catalog, "Q121").is_some(),
            "借用视图要能拿到整份数据"
        );
    }

    /// 分组只有一个口径：目录页那一排按钮（`group_members_of`）与看板卡片
    /// （`groups`）必须给出**同一批编号**。
    #[test]
    fn page_members_agree_with_board_groups() {
        let catalog = fixture_catalog();
        if catalog.is_empty() {
            return; // 没有数据目录就跳过
        }
        let all = groups(&catalog);
        let mut checked = 0;
        for group in &all {
            for code in &group.codes {
                assert_eq!(
                    &group_members_of(&catalog, code),
                    &group.codes,
                    "{code} 的组员与看板卡片不一致"
                );
                checked += 1;
            }
        }
        assert!(checked > 0, "一条组都没检查到");
        assert_eq!(checked, catalog.len(), "每个编号都该落在一个组里");
    }

    /// 手动分组覆盖：并组能跨页、拆开能各成一组、删掉覆盖能恢复按页次。
    #[test]
    fn manual_grouping_overrides_page_groups() {
        let catalog = fixture_catalog();
        if catalog.get("Q120").is_none() || catalog.get("Q186").is_none() {
            return;
        }
        let mut catalog = catalog;
        // P29 的 Q120 与 P94 的 Q186 原本不同组
        let before = group_members_of(&catalog, "Q120");
        assert!(!before.contains(&"Q186".to_string()));

        catalog.merge_into_new_group(&["Q120".to_string(), "Q186".to_string()]);
        let merged = group_members_of(&catalog, "Q186");
        assert!(
            merged.contains(&"Q120".to_string()),
            "手动并组后应当同组：{merged:?}"
        );
        assert!(catalog.is_manual_group("Q186"));

        // 拆开：各自一份
        catalog.split_into_singletons(&["Q120".to_string(), "Q186".to_string()]);
        assert_eq!(group_members_of(&catalog, "Q120"), vec!["Q120".to_string()]);
        assert_eq!(group_members_of(&catalog, "Q186"), vec!["Q186".to_string()]);

        // 恢复自动：回到按页次
        catalog.clear_group_override(&["Q120".to_string(), "Q186".to_string()]);
        assert_eq!(group_members_of(&catalog, "Q120"), before);
        assert!(!catalog.is_manual_group("Q186"));
    }

    /// 组共用：指定来源之后，**整组都读它那份**，哪怕组员自己也有图。
    ///
    /// 这正是「借用了却没变化」的根因：同页扫描件被导入成好几份，
    /// 「自己优先」永远压着共用那份，于是在 Q126 上裁的图，Q127 一点反应没有。
    #[test]
    fn shared_source_wins_over_own_image() {
        let mut catalog = fixture_catalog();
        let Some(group) = group_members_of(&catalog, "Q120")
            .into_iter()
            .find(|code| code != "Q120")
        else {
            return; // 没数据目录就跳过
        };
        // 真实数据里这一组可能已经指定过共用（用户自己配的）。这条测试断言的是
        // 「没指定时自己优先」，所以先把这条记下来、临时清掉，测完再放回去 ——
        // 不然它会被用户自己的配置顶掉，测的就不是这段逻辑了。
        let before = catalog.group_share(&group, "规格").cloned();
        catalog.clear_group_share(&group, Some("规格"));
        let mut probe = SpecBook::default();
        probe.parts.insert(
            "Q120".to_string(),
            serde_json::json!({"编号": "Q120", "表": [], "图": {"规格": {"文件": "Q120-规格.png"}}}),
        );
        probe.parts.insert(
            group.clone(),
            serde_json::json!({"编号": group, "表": [], "图": {"规格": {"文件": "self-规格.png"}}}),
        );
        // 没指定共用：自己优先（老行为）
        assert_eq!(
            source_for_image(&catalog, &probe, &group, "规格").as_deref(),
            Some(group.as_str())
        );
        // 指定 Q120 为整组的共用来源：组员也得读 Q120 那份
        catalog.set_group_share("Q120", "规格");
        assert_eq!(
            source_for_image(&catalog, &probe, &group, "规格").as_deref(),
            Some("Q120"),
            "指定共用之后不能再被自己的副本压住"
        );
        assert!(effective_slots(&catalog, &probe, &group)[2]);
        // 来源被清掉 → 回到自己优先
        catalog.clear_group_share("Q120", Some("规格"));
        assert_eq!(
            source_for_image(&catalog, &probe, &group, "规格").as_deref(),
            Some(group.as_str())
        );
        // 收尾：把用户原来那条共用放回去（只在内存里，没写盘）
        if let Some(source) = before {
            catalog.set_group_share(&source, "规格");
        }
    }

    /// 共用的来源必须还在同一个组里：并组 / 拆组之后旧记录不能乱指。
    ///
    /// 不写死 Q120 / Q186：真实数据的分组会变（手动并组后两个编号可能同组，
    /// 那条断言就没意义了）。改成从当前数据里找一对「确实不在同一组、且组里
    /// 都还没指定共用」的编号；找不到就跳过。
    #[test]
    fn shared_source_is_ignored_when_it_left_the_group() {
        let mut catalog = fixture_catalog();
        let mut pair: Option<(String, String)> = None;
        for a in catalog.codes() {
            if catalog.group_share(a, "规格").is_some() {
                continue;
            }
            for b in catalog.codes() {
                if a == b || catalog.group_share(b, "规格").is_some() {
                    continue;
                }
                if catalog.group_key(a) != catalog.group_key(b) {
                    pair = Some((a.clone(), b.clone()));
                    break;
                }
            }
            if pair.is_some() {
                break;
            }
        }
        let Some((a, b)) = pair else {
            return;
        };
        catalog.set_group_share(&a, "规格");
        assert!(
            catalog.group_share(&b, "规格").is_none(),
            "不同组不该共用（{a} / {b}）"
        );
        // 把 b 并进 a 的组：共用立刻对一个新组员生效
        catalog.merge_into_new_group(&[a.clone(), b.clone()]);
        // 并组后组键变了，旧记录自然失效
        assert!(catalog.group_share(&a, "规格").is_none());
        catalog.set_group_share(&a, "规格");
        assert_eq!(
            catalog.group_share(&b, "规格").map(String::as_str),
            Some(a.as_str())
        );
        // 把 b 拆出去：它就不该再借 a 的
        catalog.split_into_singletons(std::slice::from_ref(&b));
        assert!(catalog.group_share(&b, "规格").is_none());
    }
}
