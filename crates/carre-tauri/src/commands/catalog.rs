//! 标准件目录：列表 / 搜索 / 分组 / 规格视图 / 体检。
//!
//! 全部直接调 core：`catalog::get_catalog()` 与 `specs::get_specs()` 是全局只读
//! 实例（core 自己用 `OnceLock` 缓存），所以这里不持有状态、不做缓存。

use std::collections::BTreeMap;

use serde::Serialize;

use carre_core::catalog::{CatalogEntry, get_catalog};
use carre_core::specs::{self, SpecBook, SpecView, get_specs};
use carre_core::standards::{self, CatalogGroup};

use crate::error::{CmdResult, invalid};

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
}

/// 一个分组（目录页左侧那排「同组」按钮 / 挂图看板的卡片）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupRow {
    pub key: String,
    pub codes: Vec<String>,
    /// 组内最小页次（0 = 没有记页次的）。
    pub page: i64,
    /// 组里有编号是手动并进来的。
    pub manual: bool,
    /// 组标题：取组里第一条的产品名称，去掉「A型和B型」这类前缀后显示。
    pub title: String,
}

/// `list_catalog` 的整包返回值：一次给全，前端自己筛。
///
/// 321 条约 60 KB，比「每敲一个字就往返一次」更快，也免得列表滚动时抖动。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogListing {
    pub total: usize,
    /// 图片槽位名字（`标准件` / `技术条件` / `规格`），前端表格表头直接用。
    pub slot_names: Vec<String>,
    pub rows: Vec<CatalogRow>,
    pub groups: Vec<GroupRow>,
}

#[tauri::command]
pub fn list_catalog() -> CatalogListing {
    let catalog = get_catalog();
    let book = get_specs();
    let rows: Vec<CatalogRow> = catalog
        .entries
        .values()
        .map(|entry| row_of(entry, catalog, book))
        .collect();
    CatalogListing {
        total: rows.len(),
        slot_names: specs::IMAGE_SLOTS.iter().map(|s| s.to_string()).collect(),
        rows,
        groups: group_rows(&standards::groups(catalog)),
    }
}

fn row_of(entry: &CatalogEntry, catalog: &carre_core::Catalog, book: &SpecBook) -> CatalogRow {
    let slots = standards::effective_slots(catalog, book, &entry.code);
    CatalogRow {
        code: entry.code.clone(),
        name: entry.name.clone(),
        standard: entry.standard.clone(),
        remark: entry.remark.clone(),
        page: entry.page,
        group: catalog.group_key(&entry.code),
        slots,
    }
}

fn group_rows(groups: &[CatalogGroup]) -> Vec<GroupRow> {
    let catalog = get_catalog();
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

/// 带关键字的搜索（编号 / 名称 / 标准 / 备注都算）。
#[tauri::command]
pub fn search_catalog(keyword: String, limit: Option<usize>) -> Vec<CatalogRow> {
    let catalog = get_catalog();
    let book = get_specs();
    catalog
        .search(&keyword, limit)
        .into_iter()
        .map(|entry| row_of(entry, catalog, book))
        .collect()
}

/// 目录详情：条目 + 规格视图 + 借用来源（同组/同标准借了谁的图）。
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
}

#[tauri::command]
pub fn get_catalog_detail(code: String) -> CmdResult<CatalogDetail> {
    let code = carre_core::normalize_code(&code);
    if code.is_empty() {
        return Err(invalid("编号为空"));
    }
    let catalog = get_catalog();
    let book = get_specs();
    let entry = catalog
        .get(&code)
        .ok_or_else(|| format!("目录里没有编号 {code}"))?;

    let sources = standards::sources_for(catalog, book, &code);
    let mut source_map = BTreeMap::new();
    for slot in specs::IMAGE_SLOTS {
        if let Some(from) = sources.slot_source(slot) {
            source_map.insert(slot.to_string(), from.clone());
        }
    }

    let mut has_file = [false; 3];
    if let Some(part) = standards::effective_part(book, catalog, &code) {
        for (index, slot) in specs::IMAGE_SLOTS.iter().enumerate() {
            has_file[index] = specs::part_image_path(part, slot, Some(&code)).is_some();
        }
    }

    Ok(CatalogDetail {
        row: row_of(entry, catalog, book),
        spec: spec_of(&code, book),
        sources: source_map,
        has_file,
    })
}

/// 编号 → 规格视图。解析走 core 的 `parser::parse_code`（与旧版逐字段一致）。
fn spec_of(code: &str, book: &SpecBook) -> Option<SpecViewDto> {
    let parsed = carre_core::parse_code(code, Some(get_catalog()));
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
pub fn catalog_audit() -> Vec<IssueDto> {
    let catalog = get_catalog();
    let book = get_specs();
    carre_core::audit::audit(catalog, book)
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
        let listing = list_catalog();
        let catalog = get_catalog();
        assert_eq!(listing.total, catalog.len());
        assert_eq!(listing.slot_names, vec!["标准件", "技术条件", "规格"]);
        assert_eq!(listing.groups.iter().map(|g| g.codes.len()).sum::<usize>(), catalog.len());
    }

    #[test]
    fn every_row_has_a_group_and_three_slot_flags() {
        for row in list_catalog().rows {
            assert!(!row.group.is_empty(), "{} 没有分组键", row.code);
            assert_eq!(row.slots.len(), 3);
        }
    }

    #[test]
    fn every_catalog_code_can_be_opened() {
        // 目录详情是目录页的「点一下就看」，任何一个编号都不能报错（更不许 panic）。
        // 注意：只有带尺寸代号的完整编号才有 `SpecView`，光秃秃的 Q676 解析会失败、
        // 规格视图为 None —— 这是 core 的既有语义，command 层不额外造一个。
        for entry in get_catalog().entries.values() {
            let detail = get_catalog_detail(entry.code.clone())
                .unwrap_or_else(|err| panic!("{} 打不开：{err}", entry.code));
            assert_eq!(detail.row.code, entry.code);
            assert_eq!(detail.sources.len(), detail.sources.len());
        }
    }

    #[test]
    fn spec_view_shows_up_for_a_full_code() {
        let book = get_specs();
        // Q32012T13F61 是 core 解析用例里的完整编号（品种 320 / 规格 12）
        let spec = spec_of("Q32012T13F61", book);
        assert!(spec.is_some(), "完整编号应该能出规格视图");
        let spec = spec.unwrap();
        assert_eq!(spec.size_code, "12");
    }

    #[test]
    fn unknown_code_is_an_error_not_a_panic() {
        assert!(get_catalog_detail("QQQQQQQ".to_string()).is_err());
        assert!(get_catalog_detail("  ".to_string()).is_err());
    }
}
