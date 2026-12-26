//! 标准件目录：列表 / 搜索 / 分组 / 规格视图 / 体检。
//!
//! 数据来自 [`AppState`](crate::state::AppState) 里的只读快照（不是 core 的
//! `get_catalog()`）：挂图、改分组之后要能重读，见 state.rs 的说明。
//!
//! 每个 `#[tauri::command]` 都只是「取 State → 调同名内部函数」的两行壳，
//! 内部函数吃 `&AppState`，这样单元测试不用构造 Tauri 的 `State`。

use std::collections::BTreeMap;

use serde::Serialize;
use tauri::State;

use carre_core::catalog::{Catalog, CatalogEntry};
use carre_core::specs::{self, SpecBook, SpecView};
use carre_core::standards::{self, CatalogGroup};

use crate::error::{invalid, CmdResult};
use crate::state::AppState;

/// 目录里的一条 + 它在界面列表里要显示的分组与挂图状态。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogRow {
    /// 编号（Q676B）。
    pub code: String,
    /// 产品名称。
    pub name: String,
    /// 采用标准。
    pub standard: String,
    /// 备注。
    pub remark: String,
    /// 页次（0 = 没记）。
    pub page: i64,
    /// 分组键（`P29` 这种；手动并组后是 `P29-2`）。
    pub group: String,
    /// 三个图片槽位是否有效（自己或同组借用），顺序同 `specs::IMAGE_SLOTS`。
    pub slots: [bool; 3],
    /// 类别：编号第 2 个字符（`Q110` → `1`）。旧版目录页那一排「Q1 / Q2 …」筛选就是它。
    pub category: String,
}

/// 一个分组（目录页的「同组」/ 挂图看板的卡片）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupRow {
    pub key: String,
    pub codes: Vec<String>,
    /// 组内最小页次（0 = 没有记页次的）。
    pub page: i64,
    /// 组里有编号是手动并进来的。
    pub manual: bool,
    /// 组标题：取组里第一条的产品名称。
    pub title: String,
}

/// `list_catalog` 的整包返回值：一次给全，前端自己筛。
///
/// 321 条约 60 KB，比「每敲一个字就往返一次」更快，也免得列表滚动时抖动。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogListing {
    pub total: usize,
    /// 图片槽位名字（`标准件` / `技术条件` / `规格`），前端表头直接用。
    pub slot_names: Vec<String>,
    pub rows: Vec<CatalogRow>,
    pub groups: Vec<GroupRow>,
}

#[tauri::command]
pub fn list_catalog(state: State<'_, AppState>) -> CatalogListing {
    listing(&state)
}

pub fn listing(state: &AppState) -> CatalogListing {
    let catalog = state.catalog();
    let book = state.specs();
    // 一次算完所有条目的槽位：逐条 `effective_slots` 会为每条编号各扫一遍全目录
    // （同组 + 同标准两趟、三个槽位各一次），和资料进度看板是同一种 O(N²) 热点。
    let codes: Vec<String> = catalog.entries.keys().cloned().collect();
    let slots = standards::effective_slots_batch(&catalog, &book, &codes);
    let rows: Vec<CatalogRow> = codes
        .iter()
        .zip(slots.iter())
        .filter_map(|(code, slot)| {
            catalog
                .entries
                .get(code)
                .map(|entry| row_of_with_slots(entry, &catalog, *slot))
        })
        .collect();
    CatalogListing {
        total: rows.len(),
        slot_names: specs::IMAGE_SLOTS.iter().map(|s| s.to_string()).collect(),
        rows,
        groups: group_rows(&catalog, &standards::groups(&catalog)),
    }
}

/// 类别 = 编号第 2 个字符（与旧版 `category_of` 一致；`Q` 后面那一位）。
fn category_of(code: &str) -> String {
    code.chars()
        .nth(1)
        .map(|ch| ch.to_string())
        .unwrap_or_else(|| "?".to_string())
}

fn row_of_with_slots(entry: &CatalogEntry, catalog: &Catalog, slots: [bool; 3]) -> CatalogRow {
    CatalogRow {
        category: category_of(&entry.code),
        code: entry.code.clone(),
        name: entry.name.clone(),
        standard: entry.standard.clone(),
        remark: entry.remark.clone(),
        page: entry.page,
        group: catalog.group_key(&entry.code),
        slots,
    }
}

/// 一批命中条目统一转成行：槽位用一次批量计算，别逐条扫全目录。
fn rows_of<'a>(
    entries: impl IntoIterator<Item = &'a CatalogEntry>,
    catalog: &Catalog,
    book: &SpecBook,
) -> Vec<CatalogRow> {
    let entries: Vec<&CatalogEntry> = entries.into_iter().collect();
    let codes: Vec<String> = entries.iter().map(|entry| entry.code.clone()).collect();
    let slots = standards::effective_slots_batch(catalog, book, &codes);
    entries
        .into_iter()
        .zip(slots)
        .map(|(entry, slot)| row_of_with_slots(entry, catalog, slot))
        .collect()
}

fn group_rows(catalog: &Catalog, groups: &[CatalogGroup]) -> Vec<GroupRow> {
    groups
        .iter()
        .map(|group| {
            let title = group
                .codes
                .iter()
                .filter_map(|code| catalog.get(code))
                .map(|entry| entry.name.clone())
                .find(|name| !name.is_empty())
                .unwrap_or_else(|| group.key.clone());
            GroupRow {
                key: group.key.clone(),
                codes: group.codes.clone(),
                page: group.page,
                manual: group.manual,
                title,
            }
        })
        .collect()
}

/// 目录里出现过的类别（编号第 2 个字符，升序），带中文名与条数。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryRow {
    /// `1` / `2` … `A`（编号第 2 个字符）。
    pub key: String,
    /// 旧版按钮上的字：`Q1`。
    pub label: String,
    /// core 里的类别名（「螺栓」「螺母」…），没有就空。
    pub name: String,
    pub count: usize,
}

#[tauri::command]
pub fn catalog_categories(state: State<'_, AppState>) -> Vec<CategoryRow> {
    let catalog = state.catalog();
    let mut map: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for entry in catalog.entries.values() {
        *map.entry(category_of(&entry.code)).or_insert(0) += 1;
    }
    map.into_iter()
        .map(|(key, count)| CategoryRow {
            label: format!("Q{key}"),
            name: carre_core::constants::category_name(&key)
                .unwrap_or("")
                .to_string(),
            key,
            count,
        })
        .collect()
}

/// 带关键字的搜索（编号 / 名称 / 标准 / 备注都算）。
///
/// 语法见 [`crate::query`]：**空格 = 且，中文逗号 = 或**。每组交给 core 的
/// `Catalog::search`（它按空格做 AND），这里负责把各组的命中按顺序合并去重。
#[tauri::command]
pub fn search_catalog(
    state: State<'_, AppState>,
    keyword: String,
    limit: Option<usize>,
) -> Vec<CatalogRow> {
    search(&state, &keyword, limit)
}

pub fn search(state: &AppState, keyword: &str, limit: Option<usize>) -> Vec<CatalogRow> {
    let catalog = state.catalog();
    let book = state.specs();
    let query = crate::query::parse(keyword);
    if query.is_empty() {
        // 空关键字 = 全部（沿用 core 的语义，前端清空搜索框时会用到）
        return rows_of(catalog.search("", limit), &catalog, &book);
    }
    let cap = limit.unwrap_or(usize::MAX);
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut hits: Vec<&CatalogEntry> = Vec::new();
    'groups: for terms in query.group_terms() {
        // core 的 `Catalog::search` 把标准号、备注、页次也算进匹配；
        // 需求是「只搜产品名称和编号」，所以拿全量再按 code + name 过滤一遍。
        for entry in catalog.search(&terms, None) {
            if hits.len() >= cap {
                break 'groups;
            }
            let hay = format!(
                "{} {}",
                entry.code.to_lowercase(),
                entry.name.to_lowercase()
            );
            let hit = terms
                .split_whitespace()
                .all(|term| hay.contains(&term.to_lowercase()));
            if !hit {
                continue;
            }
            if !seen.insert(entry.code.clone()) {
                continue;
            }
            hits.push(entry);
        }
    }
    rows_of(hits, &catalog, &book)
}

/// 目录详情：条目 + 规格视图 + 借用来源 + 每栏有没有文件。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogDetail {
    pub row: CatalogRow,
    /// 规格视图（`specs::spec_view`）；编号解析不出规格时为 None。
    pub spec: Option<SpecViewDto>,
    /// 每个槽位「实际读的是谁的图」：`标准件` → `Q676`。
    pub sources: BTreeMap<String, String>,
    /// 三个槽位各自是否真有图片文件（不看声明，看磁盘）。
    pub has_file: [bool; 3],
    /// 表 / 图是从哪些编号借来的（旧版信息区那行「借用来源」）。
    pub borrowed: Vec<String>,
    /// 这一条用的规格表实际来自哪个编号（旧版「表/图借自」里的表那一半）。
    pub table_source: Option<String>,
}

#[tauri::command]
pub fn get_catalog_detail(state: State<'_, AppState>, code: String) -> CmdResult<CatalogDetail> {
    detail(&state, &code)
}

pub fn detail(state: &AppState, code: &str) -> CmdResult<CatalogDetail> {
    let code = carre_core::normalize_code(code);
    if code.is_empty() {
        return Err(invalid("编号为空"));
    }
    let catalog = state.catalog();
    let book = state.specs();
    let entry = catalog
        .get(&code)
        .ok_or_else(|| format!("目录里没有编号 {code}"))?;

    let sources = standards::sources_for(&catalog, &book, &code);
    let mut source_map = BTreeMap::new();
    for slot in specs::IMAGE_SLOTS {
        if let Some(from) = sources.slot_source(slot) {
            source_map.insert(slot.to_string(), from.clone());
        }
    }

    let mut has_file = [false; 3];
    for (index, slot) in specs::IMAGE_SLOTS.iter().enumerate() {
        // 和 `slot_images` 同一个口径：读「提供这一栏数据的那份分片」，按来源编号找文件。
        // 组共用时若还拿自己的分片，会拿别人的文件名到自己的目录里找 → 误报缺图。
        let owner = sources
            .slot_source(slot)
            .cloned()
            .unwrap_or_else(|| code.clone());
        has_file[index] = book
            .get(&owner)
            .and_then(|part| specs::part_image_path(part, slot, Some(&owner)))
            .is_some();
    }

    Ok(CatalogDetail {
        row: row_of_with_slots(
            entry,
            &catalog,
            standards::effective_slots_of_sources(&book, &sources),
        ),
        spec: spec_of(&code, &catalog, &book),
        sources: source_map,
        has_file,
        // 旧版信息区那行「借用来源：表/图借自 X、Y」
        borrowed: standards::borrowed_from(&sources, &code),
        table_source: sources.table.clone(),
    })
}

/// 单个目录条目（「编辑目录条目」弹窗用；与 `CatalogEntry` 同形，直接序列化）。
#[tauri::command]
pub fn catalog_entry(state: State<'_, AppState>, code: String) -> CmdResult<CatalogEntry> {
    let code = carre_core::normalize_code(&code);
    state
        .catalog()
        .get(&code)
        .cloned()
        .ok_or_else(|| format!("目录里没有编号 {code}"))
}

/// 编号 → 规格视图。解析走 core 的 `parser::parse_code`（与旧版逐字段一致：
/// 传 `Some(catalog)`，品种名称/采用标准才查得出来）。
fn spec_of(code: &str, catalog: &Catalog, book: &SpecBook) -> Option<SpecViewDto> {
    let parsed = carre_core::parser::parse_code(code, Some(catalog));
    if parsed.is_error() {
        return None;
    }
    specs::spec_view(book, &parsed).map(|view| SpecViewDto::from(&view))
}

/// `SpecView` 的序列化形态（core 的结构体没有 derive Serialize，这里做一层薄 DTO）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecViewDto {
    pub part_key: String,
    pub size_code: String,
    /// 尺寸代号拆出来的段（直径 / 长度 …），顺序由 core 的 BTreeMap 决定。
    pub segments: BTreeMap<String, String>,
    pub summary: String,
    pub check_status: String,
    pub check_text: String,
    pub found: bool,
    pub empty: bool,
}

impl From<&SpecView> for SpecViewDto {
    fn from(view: &SpecView) -> Self {
        Self {
            part_key: view.part_key.clone(),
            size_code: view.size_code.clone(),
            segments: view.segments.clone(),
            summary: view.summary.clone(),
            check_status: view.check_status.clone(),
            check_text: view.check_text.clone(),
            found: view.found,
            empty: view.is_empty(),
        }
    }
}

// ---------------------------------------------------------------------------
// 选型夹：给一个编号填 规格 / 机械性能 / 表面处理（旧版 pick.rs 的三格代号）
// ---------------------------------------------------------------------------

/// 下拉里的一个候选：代号 + 中文说明。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickOption {
    pub value: String,
    pub note: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickOptions {
    /// 规格代号：这一件规格表「行键列」那一列里印着的一档档尺寸。
    pub sizes: Vec<PickOption>,
    /// 机械性能/材料代号（core 的 `MATERIAL_MAP`）。
    pub materials: Vec<PickOption>,
    /// 表面处理代号（core 的 `SURFACE_MAP`）。
    pub surfaces: Vec<PickOption>,
}

/// 选型夹一格能填什么（旧版 pick_options）。
#[tauri::command]
pub fn pick_options(state: State<'_, AppState>, code: String) -> PickOptions {
    let catalog = state.catalog();
    let book = state.specs();
    let code = carre_core::normalize_code(&code);

    // 规格：部件尺寸表的行键列（与旧版 size_options_of 同一个口径）
    let mut sizes: Vec<PickOption> = Vec::new();
    if let Some(part) = standards::effective_part(&book, &catalog, &code) {
        if let Some(table) = specs::part_size_table(part) {
            if let Some(key) = specs::key_column(table) {
                if let Some(rows) = table.get("行").and_then(|v| v.as_array()) {
                    for row in rows {
                        let value = specs::text_of(row.get(&key));
                        let value = value.trim().to_string();
                        if value.is_empty() || sizes.iter().any(|item| item.value == value) {
                            continue;
                        }
                        sizes.push(PickOption {
                            value,
                            note: String::new(),
                        });
                    }
                }
            }
        }
    }

    let materials = carre_core::constants::MATERIAL_MAP
        .iter()
        .map(|(value, note)| PickOption {
            value: value.to_string(),
            note: note.to_string(),
        })
        .collect();
    let surfaces = carre_core::constants::SURFACE_MAP
        .iter()
        .map(|(value, note)| PickOption {
            value: value.to_string(),
            note: note.to_string(),
        })
        .collect();

    PickOptions {
        sizes,
        materials,
        surfaces,
    }
}

/// 全量体检（体检面板）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueDto {
    pub code: String,
    pub title: String,
    pub detail: String,
    /// 修复按钮上的字；None = 这条只能手工处理。
    pub fix: Option<String>,
}

#[tauri::command]
pub fn catalog_audit(state: State<'_, AppState>) -> Vec<IssueDto> {
    audit(&state)
}

pub fn audit(state: &AppState) -> Vec<IssueDto> {
    let catalog = state.catalog();
    let book = state.specs();
    carre_core::audit::audit(&catalog, &book)
        .into_iter()
        .map(|issue| IssueDto {
            code: issue.code,
            title: issue.title,
            detail: issue.detail,
            fix: issue.fix.as_ref().map(|f| f.label().to_string()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 目录本身由 core 提供，这里只验证「薄包装」没把字段搞丢。
    #[test]
    fn listing_carries_every_entry_and_keeps_slot_names() {
        let state = crate::test_support::state();
        let listing = listing(&state);
        assert_eq!(listing.total, state.catalog().len());
        assert_eq!(listing.slot_names, vec!["标准件", "技术条件", "规格"]);
        assert_eq!(
            listing.groups.iter().map(|g| g.codes.len()).sum::<usize>(),
            state.catalog().len()
        );
    }

    #[test]
    fn every_row_has_a_group_and_three_slot_flags() {
        let state = crate::test_support::state();
        for row in listing(&state).rows {
            assert!(!row.group.is_empty(), "{} 没有分组键", row.code);
            assert_eq!(row.slots.len(), 3);
        }
    }

    #[test]
    fn listing_slots_match_single_code_path() {
        let state = crate::test_support::state();
        let catalog = state.catalog();
        let book = state.specs();
        for row in listing(&state).rows {
            assert_eq!(
                row.slots,
                standards::effective_slots(&catalog, &book, &row.code),
                "{} 的目录行槽位与单条计算不一致",
                row.code
            );
        }
    }

    #[test]
    fn every_catalog_code_can_be_opened() {
        // 目录详情是目录页的「点一下就看」，任何一个编号都不能报错（更不许 panic）。
        // 注意：只有带尺寸代号的完整编号才有 `SpecView`，光秃秃的 Q676 解析会失败、
        // 规格视图为 None —— 这是 core 的既有语义，command 层不额外造一个。
        let state = crate::test_support::state();
        for entry in state.catalog().entries.values() {
            let opened = detail(&state, &entry.code)
                .unwrap_or_else(|err| panic!("{} 打不开：{err}", entry.code));
            assert_eq!(opened.row.code, entry.code);
        }
    }

    #[test]
    fn spec_view_shows_up_for_a_full_code() {
        let state = crate::test_support::state();
        // Q32012T13F61 是 core 解析用例里的完整编号（品种 320 / 规格 12）
        let spec = spec_of("Q32012T13F61", &state.catalog(), &state.specs());
        assert!(spec.is_some(), "完整编号应该能出规格视图");
        assert_eq!(spec.unwrap().size_code, "12");
    }

    #[test]
    fn search_finds_by_code_and_by_name() {
        let state = crate::test_support::state();
        let by_code = search(&state, "Q320", Some(20));
        assert!(!by_code.is_empty(), "按编号前缀应该搜得到");
        assert!(by_code.iter().all(|row| row.code.starts_with("Q320")));
        // 空关键字 = 全部（core 的语义），不是一个都不给
        assert_eq!(search(&state, "", None).len(), state.catalog().len());
    }

    #[test]
    fn search_or_with_chinese_comma() {
        let state = crate::test_support::state();
        // 两个不相关的编号用中文逗号连起来：两个都要出现（或）
        let rows = search(&state, "Q110，Q114", None);
        let codes: Vec<&str> = rows.iter().map(|row| row.code.as_str()).collect();
        assert!(codes.contains(&"Q110"), "应该含 Q110：{codes:?}");
        assert!(codes.contains(&"Q114"), "应该含 Q114：{codes:?}");
        // 只有逗号里提到的两类，不会把整个目录都端出来
        assert!(rows.len() < state.catalog().len());
    }

    #[test]
    fn search_space_is_still_and() {
        let state = crate::test_support::state();
        // Q110 是「焊接螺柱」：带上「螺柱」还能命中，带「螺钉」就不行
        assert!(!search(&state, "Q110 螺柱", None).is_empty());
        assert!(search(&state, "Q110 螺钉", None).is_empty());
    }

    #[test]
    fn search_mixes_and_or() {
        let state = crate::test_support::state();
        // （含 Q110 且含螺柱）或（含 Q114）
        let rows = search(&state, "Q110 螺柱，Q114", None);
        let codes: Vec<&str> = rows.iter().map(|row| row.code.as_str()).collect();
        assert!(codes.contains(&"Q110"));
        assert!(codes.contains(&"Q114"));
        // 结果只来自这两组，不会把不相干的编号也带出来
        assert!(
            codes
                .iter()
                .all(|code| code.starts_with("Q110") || code.starts_with("Q114")),
            "多出来的编号：{codes:?}"
        );
    }

    #[test]
    fn unknown_code_is_an_error_not_a_panic() {
        let state = crate::test_support::state();
        assert!(detail(&state, "QQQQQQQ").is_err());
        assert!(detail(&state, "  ").is_err());
    }
}

#[cfg(test)]
mod name_only_search_tests {
    /// 只搜「编号 + 产品名称」：标准号 / 备注 / 页次 不该把条目带出来。
    ///
    /// 这里不建真目录，只钉住过滤判据本身（和 `search` 里那段同构）。
    fn hit(code: &str, name: &str, terms: &str) -> bool {
        let hay = format!("{} {}", code.to_lowercase(), name.to_lowercase());
        terms
            .split_whitespace()
            .all(|term| hay.contains(&term.to_lowercase()))
    }

    #[test]
    fn matches_code_or_name_only() {
        assert!(hit("Q120", "双头螺柱 ba=1.25d", "螺柱"));
        assert!(hit("Q120", "双头螺柱 ba=1.25d", "q120 螺柱"));
        assert!(!hit("Q120", "双头螺柱 ba=1.25d", "GB/T 870"));
        assert!(!hit("Q120", "双头螺柱 ba=1.25d", "两端粗牙"));
    }
}
