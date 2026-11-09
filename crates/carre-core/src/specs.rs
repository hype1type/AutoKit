//! 规格与技术条件数据的**读取**与「编号 ⇄ 规格」关联。
//!
//! 本 crate 只读，
//! 保证界面与解析器共用同一份口径。规格是**附加层**：文件缺失 / 损坏时什么都
//! 不做，绝不影响主流程。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::constants::{
    CHANGE_LETTERS, SPEC_CHECK_FIELD, SPEC_DETAIL_FIELD, SPEC_STATUS_MISSING, SPEC_STATUS_OK,
    SPEC_STATUS_SUSPECT,
};
use crate::parser::{normalize_code, ParseResult};
use crate::paths;

pub const TABLE_TECH: &str = "技术条件";
pub const TABLE_SIZE: &str = "尺寸";
pub const TABLE_LENGTH: &str = "长度系列";
pub const IMAGE_SLOTS: [&str; 3] = ["标准件", "技术条件", "规格"];
pub const SLOT_PART: &str = "标准件";
pub const SLOT_TECH: &str = "技术条件";
pub const SLOT_SPEC: &str = "规格";

/// 规格库（每个标准件一个分片文件）。
#[derive(Debug, Clone, Default)]
pub struct SpecBook {
    pub parts: BTreeMap<String, Value>,
    pub meta: Value,
}

impl SpecBook {
    pub fn get(&self, code: &str) -> Option<&Value> {
        self.parts.get(&normalize_code(code))
    }

    pub fn len(&self) -> usize {
        self.parts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    pub fn codes(&self) -> impl Iterator<Item = &String> {
        self.parts.keys()
    }

    /// 载入 `parts/` 下的全部分片；老的单文件布局仍然兼容（分片优先）。
    pub fn load_dir(dir: impl AsRef<Path>) -> Self {
        let dir = dir.as_ref();
        let mut book = SpecBook::default();

        let legacy = paths::legacy_specs_file();
        if legacy.is_file() {
            if let Some(parts) = read_parts(&legacy) {
                book.parts.extend(parts);
            }
        }

        let parts_dir = dir.join("parts");
        if let Ok(entries) = std::fs::read_dir(&parts_dir) {
            let mut paths: Vec<PathBuf> = entries
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x == "json").unwrap_or(false))
                .collect();
            paths.sort();
            for path in paths {
                if let Some(parts) = read_parts(&path) {
                    // 分片优先：同名部件覆盖老单文件里的那份。
                    book.parts.extend(parts);
                }
            }
        }
        book
    }

    pub fn load_default() -> Self {
        Self::load_dir(paths::specs_dir())
    }
}

fn read_parts(path: &Path) -> Option<BTreeMap<String, Value>> {
    let text = std::fs::read_to_string(path).ok()?;
    let data: Value = serde_json::from_str(&text).ok()?;
    let raw = data.get("部件")?.as_object()?;
    let mut out = BTreeMap::new();
    for (code, part) in raw {
        if part.is_object() {
            out.insert(normalize_code(code), part.clone());
        }
    }
    Some(out)
}

/// 进程内单例（懒加载）。
pub fn get_specs() -> &'static SpecBook {
    static BOOK: OnceLock<SpecBook> = OnceLock::new();
    BOOK.get_or_init(SpecBook::load_default)
}

// ---------------------------------------------------------------------------
// JSON 取值小工具
// ---------------------------------------------------------------------------
pub fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn as_array(value: Option<&Value>) -> &[Value] {
    value
        .and_then(|v| v.as_array())
        .map(|v| v.as_slice())
        .unwrap_or(&[])
}

fn cell(row: &Value, key: &str) -> String {
    text_of(row.get(key))
}

/// 部件的表列表。
pub fn tables(part: &Value) -> &[Value] {
    as_array(part.get("表"))
}

/// 「尺寸」表；没有就退回第一张表。
pub fn part_size_table(part: &Value) -> Option<&Value> {
    if let Some(table) = declared_size_table(part) {
        return Some(table);
    }
    tables(part).first()
}

/// 真的叫「尺寸」的那张表（告警判断专用，不退回第一张）。
pub fn declared_size_table(part: &Value) -> Option<&Value> {
    tables(part)
        .iter()
        .find(|t| text_of(t.get("键")) == TABLE_SIZE)
}

/// 表里的列定义（键, 表头文本）。
pub fn columns(table: &Value) -> Vec<(String, String)> {
    as_array(table.get("列"))
        .iter()
        .map(|c| {
            let key = text_of(c.get("键"));
            let header = as_array(c.get("表头"))
                .iter()
                .map(|h| text_of(Some(h)))
                .filter(|h| !h.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let header = if header.is_empty() {
                key.clone()
            } else {
                header
            };
            (key, header)
        })
        .collect()
}

fn fallback_key_column(table: &Value) -> Option<String> {
    as_array(table.get("列"))
        .first()
        .map(|c| text_of(c.get("键")))
        .filter(|k| !k.is_empty())
}

/// 行键列（表没记时退回第一列）。
pub fn key_column(table: &Value) -> Option<String> {
    let declared = text_of(table.get("行键列"));
    if !declared.is_empty() {
        return Some(declared);
    }
    fallback_key_column(table)
}

/// 按「行键列」定位规格行：先精确，再最长前缀。
pub fn match_row<'a>(table: &'a Value, size_code: &str) -> Option<&'a Value> {
    let key = key_column(table)?;
    let text = size_code.trim();
    if text.is_empty() {
        return None;
    }
    let mut best: Option<(usize, &Value)> = None;
    for row in as_array(table.get("行")) {
        let value = cell(row, &key);
        if value.is_empty() {
            continue;
        }
        if value == text {
            return Some(row);
        }
        if text.starts_with(&value) {
            match best {
                Some((len, _)) if len >= value.len() => {}
                _ => best = Some((value.len(), row)),
            }
        }
    }
    best.map(|(_, row)| row)
}

/// 按「尺寸代号构成」把尺寸段拆成 `{段: 值}`。
pub fn split_size_code(part: &Value, size_code: &str) -> BTreeMap<String, String> {
    let layout = as_array(part.get("尺寸代号构成"));
    let text = size_code.trim();
    let mut out = BTreeMap::new();
    if layout.is_empty() || text.is_empty() {
        return out;
    }
    let total: usize = layout
        .iter()
        .map(|item| text_of(item.get("位数")).parse::<usize>().unwrap_or(0))
        .sum();
    if total != text.chars().count() {
        return out;
    }
    let chars: Vec<char> = text.chars().collect();
    let mut pos = 0usize;
    for item in layout {
        let digits = text_of(item.get("位数")).parse::<usize>().unwrap_or(0);
        let name = text_of(item.get("段"));
        if digits == 0 || name.is_empty() || pos + digits > chars.len() {
            return BTreeMap::new();
        }
        let chunk: String = chars[pos..pos + digits].iter().collect();
        pos += digits;
        let strip_zero = item
            .get("去前导零")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let value = if strip_zero {
            let trimmed = chunk.trim_start_matches('0').to_string();
            if trimmed.is_empty() {
                "0".to_string()
            } else {
                trimmed
            }
        } else {
            chunk
        };
        out.insert(name, value);
    }
    out
}

/// 从拆出来的各段里取公称长度。
pub fn length_value(part: &Value, segments: &BTreeMap<String, String>) -> Option<String> {
    for name in ["L", "l", "长度", "公称长度"] {
        if let Some(v) = segments.get(name) {
            if !v.is_empty() {
                return Some(v.clone());
            }
        }
    }
    let layout = as_array(part.get("尺寸代号构成"));
    if layout.len() >= 2 {
        let last = text_of(layout[layout.len() - 1].get("段"));
        return segments.get(&last).cloned();
    }
    None
}

// ---- 长度范围判断 ----
fn to_number(value: &str) -> Option<f64> {
    let text = value.trim_matches(|c: char| "()（）[]【】 ".contains(c));
    if text.is_empty() {
        return None;
    }
    if !text.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    if text.matches('.').count() > 1 {
        return None;
    }
    text.parse::<f64>().ok()
}

fn number_at(text: &str, start: usize) -> Option<(f64, usize)> {
    let bytes: Vec<char> = text.chars().collect();
    let mut i = start;
    while i < bytes.len() && bytes[i] == ' ' {
        i += 1;
    }
    let begin = i;
    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == '.') {
        i += 1;
    }
    if begin == i {
        return None;
    }
    let s: String = bytes[begin..i].iter().collect();
    s.parse::<f64>().ok().map(|n| (n, i))
}

fn find_range(text: &str) -> Option<(f64, f64)> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            if let Some((low, mut j)) = number_at(text, i) {
                // 跳空白
                while j < chars.len() && chars[j] == ' ' {
                    j += 1;
                }
                // 分隔符：~ ～ — – 至 到 -
                let mut sep_len = 0usize;
                if j < chars.len() {
                    match chars[j] {
                        '~' | '～' | '—' | '–' | '-' => sep_len = 1,
                        '至' | '到' => sep_len = 1,
                        _ => {}
                    }
                }
                if sep_len > 0 {
                    if let Some((high, _)) = number_at(text, j + sep_len) {
                        return Some((low, high));
                    }
                }
                i = j.max(i + 1);
                continue;
            }
        }
        i += 1;
    }
    None
}

fn find_bound(text: &str, prefixes: &[&str]) -> Option<f64> {
    for prefix in prefixes {
        if let Some(pos) = text.find(prefix) {
            let byte_pos = pos + prefix.len();
            let rest = &text[byte_pos..];
            if let Some((n, _)) = number_at(rest, 0) {
                return Some(n);
            }
        }
    }
    None
}

/// 判断长度是否在规格描述范围内。
///
/// 返回 `Some(true)` / `Some(false)` / `None`（说不清，不下结论）。
pub fn check_length(spec_text: &str, value: &str) -> Option<bool> {
    let number = to_number(value)?;
    let text = spec_text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some((mut low, mut high)) = find_range(text) {
        if low > high {
            std::mem::swap(&mut low, &mut high);
        }
        return Some(low <= number && number <= high);
    }
    if let Some(bound) = find_bound(text, &["≥", ">=", "≧", "不小于", "最小"]) {
        return Some(number >= bound);
    }
    if let Some(bound) = find_bound(text, &["≤", "<=", "≦", "不大于", "最大"]) {
        return Some(number <= bound);
    }

    let items: Vec<&str> = text
        .split(|c: char| ",，、;；/".contains(c))
        .filter(|s| !s.trim().is_empty())
        .collect();
    if items.len() > 1 {
        let numbers: Vec<f64> = items.iter().filter_map(|s| to_number(s)).collect();
        return if numbers.contains(&number) {
            Some(true)
        } else {
            None
        };
    }
    if let Some(single) = to_number(text) {
        return if number == single { Some(true) } else { None };
    }
    None
}

fn length_verdict(part: &Value, size_code: &str, length: &str) -> (Option<bool>, String) {
    for table in tables(part) {
        if text_of(table.get("键")) != TABLE_LENGTH {
            continue;
        }
        let Some(row) = match_row(table, size_code) else {
            continue;
        };
        let key = key_column(table).unwrap_or_default();
        for (column, _) in columns(table) {
            if column == key {
                continue;
            }
            let text = cell(row, &column);
            if let Some(verdict) = check_length(&text, length) {
                return (Some(verdict), text);
            }
        }
    }
    (None, String::new())
}

fn summary_text(table: &Value, row: &Value, length: Option<&str>) -> String {
    let Some(key) = key_column(table) else {
        return String::new();
    };
    let size_code = cell(row, &key);

    let mut label = String::new();
    let mut label_column = String::new();
    for (column, _) in columns(table) {
        if column == key {
            continue;
        }
        let value = cell(row, &column);
        if value.chars().any(|c| c.is_ascii_alphabetic()) {
            label = value;
            label_column = column;
            break;
        }
    }

    let length = length.unwrap_or("");
    let head = if !label.is_empty() && !length.is_empty() {
        if !size_code.is_empty() {
            format!("{}（{}×{}）", size_code, label, length)
        } else {
            format!("{}×{}", label, length)
        }
    } else if !label.is_empty() {
        if !size_code.is_empty() {
            format!("{}（{}）", size_code, label)
        } else {
            label.clone()
        }
    } else if !length.is_empty() && !size_code.is_empty() {
        format!("{}（长度 {}）", size_code, length)
    } else {
        size_code.clone()
    };

    let mut items: Vec<String> = Vec::new();
    for (column, header) in columns(table) {
        if column == key || column == label_column {
            continue;
        }
        let value = cell(row, &column);
        if value.is_empty() {
            continue;
        }
        items.push(format!("{} {}", header, value));
    }

    let mut parts: Vec<String> = Vec::new();
    if !head.is_empty() {
        parts.push(head);
    }
    if !items.is_empty() {
        parts.push(items.join(" / "));
    }
    parts.join("  ")
}

/// 一个编号对应的规格视图（纯数据）。
#[derive(Debug, Clone)]
pub struct SpecView {
    pub part_key: String,
    pub size_code: String,
    pub segments: BTreeMap<String, String>,
    pub summary: String,
    pub check_status: String,
    pub check_text: String,
    pub found: bool,
}

impl SpecView {
    pub fn is_empty(&self) -> bool {
        self.summary.is_empty() && self.check_text.is_empty()
    }
}

/// 编号解析结果 → 规格部件的候选键（最具体的排前面）。
pub fn part_keys(parsed: &ParseResult) -> Vec<String> {
    let variety = parsed.get("品种代号");
    if variety.is_empty() {
        return Vec::new();
    }
    let mut keys = Vec::new();
    let change = parsed.get("变更代号");
    let change_chars: Vec<char> = change.chars().collect();
    if change_chars.len() == 1 && CHANGE_LETTERS.contains(change_chars[0]) {
        keys.push(format!("Q{}{}", variety, change));
    }
    keys.push(format!("Q{}", variety));
    let base: String = format!("Q{}", variety).chars().take(4).collect();
    if !keys.contains(&base) {
        keys.push(base);
    }
    keys
}

/// 找该编号对应的规格部件。
pub fn find_part<'a>(
    book: &'a SpecBook,
    parsed: &ParseResult,
) -> (Option<String>, Option<&'a Value>) {
    for key in part_keys(parsed) {
        if let Some(part) = book.get(&key) {
            return (Some(key), Some(part));
        }
    }
    (None, None)
}

fn check_status(
    part: &Value,
    size_code: &str,
    found: bool,
    length: Option<&str>,
) -> (String, String) {
    if declared_size_table(part).is_some() && !found && !size_code.is_empty() {
        return (
            SPEC_STATUS_MISSING.to_string(),
            format!("{}：尺寸段 {}", SPEC_STATUS_MISSING, size_code),
        );
    }
    let Some(length) = length else {
        return (String::new(), String::new());
    };
    if !found {
        return (String::new(), String::new());
    }
    let (verdict, criterion) = length_verdict(part, size_code, length);
    match verdict {
        None => (String::new(), String::new()),
        Some(true) => (
            SPEC_STATUS_OK.to_string(),
            format!("{}：长度 {}（允许 {}）", SPEC_STATUS_OK, length, criterion),
        ),
        Some(false) => (
            SPEC_STATUS_SUSPECT.to_string(),
            format!(
                "{}：长度 {}（允许 {}）",
                SPEC_STATUS_SUSPECT, length, criterion
            ),
        ),
    }
}

/// 编号解析结果 → 规格视图；没有对应数据时返回 None。
pub fn spec_view(book: &SpecBook, parsed: &ParseResult) -> Option<SpecView> {
    if book.is_empty() || parsed.is_error() {
        return None;
    }
    let (part_key, part) = find_part(book, parsed);
    let part = part?;
    let part_key = part_key.unwrap_or_default();

    let size_code = parsed.get("尺寸规格代号");
    let segments = split_size_code(part, &size_code);
    let table = part_size_table(part);
    let row = table.and_then(|t| match_row(t, &size_code));
    let length = length_value(part, &segments);
    let (status, check_text) = check_status(part, &size_code, row.is_some(), length.as_deref());

    Some(SpecView {
        part_key,
        size_code,
        segments,
        summary: table
            .zip(row)
            .map(|(t, r)| summary_text(t, r, length.as_deref()))
            .unwrap_or_default(),
        check_status: status,
        check_text,
        found: row.is_some(),
    })
}

/// 把「规格明细」「规格核对」挂进解析结果（就地修改）。
///
/// **不碰告警**：规格核对是线索不是判决，混进告警会让卡片变色、
/// 被「告警」筛选捞出来。
pub fn attach_to(parsed: &mut ParseResult, book: &SpecBook) {
    let Some(view) = spec_view(book, parsed) else {
        return;
    };
    if !view.summary.is_empty() {
        parsed
            .fields
            .insert(SPEC_DETAIL_FIELD.to_string(), view.summary.clone());
    }
    if !view.check_text.is_empty() {
        parsed
            .fields
            .insert(SPEC_CHECK_FIELD.to_string(), view.check_text.clone());
    }
}

/// 两个文件是不是**逐字节一样**（长度不同直接判否；长度相同再比内容）。
///
/// 「组内去重」只认这个判据：同页扫描件常被导入工具按编号各复制一份，
/// 内容一模一样才敢挪走；内容不同的（同一页的不同区域）绝不碰。
pub fn same_file_content(a: &Path, b: &Path) -> bool {
    let (Ok(meta_a), Ok(meta_b)) = (std::fs::metadata(a), std::fs::metadata(b)) else {
        return false;
    };
    if !meta_a.is_file() || !meta_b.is_file() || meta_a.len() != meta_b.len() {
        return false;
    }
    match (std::fs::read(a), std::fs::read(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// 某个槽位的图片声明（`{"文件": "...", ...}`）。
pub fn part_image_decl<'a>(part: &'a Value, slot: &str) -> Option<&'a Value> {
    part.get("图")?.get(slot)
}

/// 某个槽位那张图的文件名（声明里写的相对/绝对路径）。
pub fn part_image_name(part: &Value, slot: &str) -> Option<String> {
    let decl = part_image_decl(part, slot)?;
    let name = text_of(decl.get("文件"));
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

/// 把图片声明解析成真实文件路径（`images/<编号>/` 优先，其次 `images/`、规格目录）。
pub fn part_image_path(part: &Value, slot: &str, code: Option<&str>) -> Option<PathBuf> {
    let name = part_image_name(part, slot)?;
    let path = Path::new(&name);
    if path.is_absolute() {
        return if path.is_file() {
            Some(path.to_path_buf())
        } else {
            None
        };
    }
    let base = paths::specs_dir();
    let owner = code.map(|c| c.to_string()).or_else(|| {
        let own = text_of(part.get("编号"));
        if own.is_empty() {
            None
        } else {
            Some(own)
        }
    });
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(owner) = &owner {
        candidates.push(base.join("images").join(normalize_code(owner)).join(&name));
    }
    candidates.push(base.join("images").join(&name));
    candidates.push(base.join(&name));
    candidates.into_iter().find(|p| p.is_file())
}

/// 部件归属的编号（用于图片目录）。
pub fn part_owner(part: &Value) -> String {
    text_of(part.get("编号"))
}

// ---- 拆出来的几块（同一份数据的写侧）----
//
// 读侧在本文件；写侧按用途分在下面几个子模块里，`pub use` 出去以后
// 外面照旧写 `specs::xxx`，调用方一行都不用改。
mod coverage;
mod image_rotation;
mod image_store;
mod image_trash;

pub use coverage::{coverage_of, slots_of, Coverage};
pub use image_rotation::{load_rotations, rotation_key, rotation_of, set_rotation};
pub use image_store::{
    attach_image, default_image_name, image_dir_of, shard_path, AttachedImage,
};
pub use image_trash::*;

#[cfg(test)]
#[path = "specs_tests.rs"]
mod tests;
