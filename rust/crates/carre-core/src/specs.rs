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

// ---------------------------------------------------------------------------
// 图片旋转角度（视图里转正一次，之后就记住）
// ---------------------------------------------------------------------------
//
// 手册一页上常常横竖混排，同一张扫描件要转 90° 才好读。以前旋转只是**当次**
// 有效：切走再回来又躺平了，裁剪时还得再转一遍。这里把角度按图片文件记下来，
// `carre/data/image_rotation.json` 里一行一个文件，跟着数据走、可以手改。
//
// 键用「相对 carre/data/specs/ 的路径」（正斜杠），这样整个数据目录搬家也不会失配；
// 不在 specs 目录里的图（用户自己选的外部文件）就用绝对路径。

/// 旋转记录的键。
pub fn rotation_key(path: &Path) -> String {
    let base = paths::specs_dir();
    match path.strip_prefix(&base) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

/// 读全部记录（文件缺失 / 损坏 → 空表，绝不 panic）。
pub fn load_rotations() -> BTreeMap<String, i64> {
    let Ok(text) = std::fs::read_to_string(paths::image_rotation_file()) else {
        return BTreeMap::new();
    };
    let Ok(data) = serde_json::from_str::<Value>(&text) else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    if let Some(map) = data.get("旋转").and_then(Value::as_object) {
        for (key, value) in map {
            if let Some(deg) = value.as_i64() {
                if deg % 90 == 0 {
                    out.insert(key.clone(), deg.rem_euclid(360));
                }
            }
        }
    }
    out
}

/// 这张图记录过的角度；没记录时返回 `None`（调用方决定默认值）。
pub fn rotation_of(path: &Path) -> Option<u32> {
    load_rotations()
        .get(&rotation_key(path))
        .map(|deg| (*deg).rem_euclid(360) as u32)
}

/// 记下一个角度。
///
/// **0 也会记**：「正放」是一个明确的选择，不能被「没记录 → 用默认 90°」
/// 悄悄盖回去（标准件图默认是转 90° 的，转回正放正是要覆盖这个默认）。
pub fn set_rotation(path: &Path, degrees: u32) -> Result<(), String> {
    let key = rotation_key(path);
    let mut all = load_rotations();
    let degrees = degrees % 360;
    if degrees % 90 != 0 {
        return Err(format!("只支持 90° 的整数倍（收到 {degrees}°）"));
    }
    let previous = all.insert(key, degrees as i64);
    if previous == Some(degrees as i64) {
        return Ok(()); // 值没变：不必重写文件
    }
    let mut root = serde_json::Map::new();
    root.insert(
        "_meta".into(),
        serde_json::json!({
            "说明": "图片旋转角度：相对 carre/data/specs/ 的路径 → 角度（0/90/180/270）。\
                     在「标准件目录」里点「旋转」时自动记录，手改立即生效。"
        }),
    );
    root.insert(
        "旋转".into(),
        serde_json::to_value(&all).map_err(|e| format!("序列化旋转记录失败：{e}"))?,
    );
    let text = serde_json::to_string_pretty(&Value::Object(root))
        .map_err(|e| format!("序列化旋转记录失败：{e}"))?;
    crate::catalog::write_atomic(
        &paths::image_rotation_file(),
        format!("{text}\n").as_bytes(),
    )
}

// ---------------------------------------------------------------------------
// 图片入库
// ---------------------------------------------------------------------------

/// 把文件名里不能用的字符换掉（Windows 上 `\/:*?"<>|` 都不行）。
fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').to_string();
    if trimmed.is_empty() {
        "image".to_string()
    } else {
        trimmed
    }
}

/// 默认图片名：`<编号>.<后缀>`（标准件）或 `<编号>-<槽位>.<后缀>`。
///
/// 名字里带编号与槽位，是为了让人在 `images/` 里一眼看出哪张图属于谁、是哪一张。
pub fn default_image_name(code: &str, slot: &str, source: &Path) -> String {
    // 按文件头认格式：图库里有些 `*_thumbnail.png` 实际是 WebP，
    // 照扩展名落库的话，挂进 `images/<编号>/` 以后别人打开就是「坏图」。
    let suffix = crate::imaging::actual_extension(source)
        .map(str::to_string)
        .or_else(|| {
            source
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .filter(|e| !e.is_empty())
        })
        .unwrap_or_else(|| "png".to_string());
    let mut parts = vec![sanitize_filename(&normalize_code(code))];
    if !slot.trim().is_empty() && slot != SLOT_PART {
        parts.push(sanitize_filename(slot));
    }
    format!("{}.{}", parts.join("-"), suffix)
}

/// 某个编号的分片文件路径（`parts/<编号>.json`）。
pub fn shard_path(code: &str) -> PathBuf {
    paths::specs_dir()
        .join("parts")
        .join(format!("{}.json", normalize_code(code)))
}

/// 挂图结果：写进分片的文件名 + 最终落盘路径。
#[derive(Debug, Clone)]
pub struct AttachedImage {
    pub name: String,
    pub path: PathBuf,
    pub created_part: bool,
}

/// 把一张图片挂到某个标准件的某个槽位上：拷进 `images/<编号>/` + 写「图」+ 存盘。
///
/// 刻意保留那几条「防手滑」规则：
///
/// - **只有图、没有规格数据也能挂**：没有分片就现建一个（`part_name` 作产品名）；
/// - 分片存在但**读不出来/结构不对**时拒绝写入 —— 绝不能用「只有图的新分片」
///   把原有数据整份盖掉（那是最难发现的一种损失）；
/// - 先拷到临时名 → 写数据 → 顶替，中途失败不会留下半截图片或被引用的孤儿文件。
///
/// 流程按上面三条规则切成六步，每一步失败都直接返回、不留半成品：
/// [`check_attachment`] → [`resolve_file_name`] → [`load_shard`] →
/// [`write_image_decl`] → [`stage_image`] → [`save_shard`]。
pub fn attach_image(
    code: &str,
    slot: &str,
    source: &Path,
    name: Option<&str>,
    page: Option<i64>,
    note: Option<&str>,
    part_name: Option<&str>,
) -> Result<AttachedImage, String> {
    let code = normalize_code(code);
    check_attachment(&code, slot, source)?;

    let directory = paths::images_dir().join(&code);
    let file_name = resolve_file_name(&code, slot, source, &directory, name)?;

    let shard = shard_path(&code);
    let mut root = load_shard(&code, &shard)?;

    // 部件：有就沿用（哪怕是残缺的），没有才建骨架
    let created_part = root.get("部件").and_then(|p| p.get(&code)).is_none();
    let mut part = root
        .get("部件")
        .and_then(|p| p.get(&code))
        .cloned()
        .filter(Value::is_object)
        .unwrap_or_else(|| part_skeleton(&code, part_name));

    write_image_decl(&mut part, slot, &file_name, page, note);
    fill_part_skeleton(&mut part, &code);

    let final_path = directory.join(&file_name);
    let staged = stage_image(source, &directory, &file_name)?;

    if let Some(obj) = root.get_mut("部件").and_then(Value::as_object_mut) {
        obj.insert(code.clone(), part);
    }
    let text =
        serde_json::to_string_pretty(&root).map_err(|e| format!("规格数据序列化失败：{e}"))?;
    if let Err(err) = save_shard(&shard, &text) {
        // 分片没写成，临时图也别留下
        if let Some(tmp) = &staged {
            let _ = std::fs::remove_file(tmp);
        }
        return Err(format!("规格数据存盘失败：{err}"));
    }
    if let Some(tmp) = staged {
        std::fs::rename(&tmp, &final_path).map_err(|e| format!("图片就位失败：{e}"))?;
    }

    Ok(AttachedImage {
        name: file_name,
        path: final_path,
        created_part,
    })
}

/// 挂图前的三道闸：编号非空、槽位认识、源文件确实存在。
fn check_attachment(code: &str, slot: &str, source: &Path) -> Result<(), String> {
    if code.is_empty() {
        return Err("编号是空的".to_string());
    }
    if !IMAGE_SLOTS.contains(&slot) {
        return Err(format!(
            "没有「{}」这种图片（可选 {}）",
            slot,
            IMAGE_SLOTS.join("/")
        ));
    }
    if !source.is_file() {
        return Err(format!("找不到图片文件：{}", source.display()));
    }
    Ok(())
}

/// 定下落到 `images/<编号>/` 里的文件名。
///
/// 已经在该编号自己的图片目录里的图**按原名用**，否则每次重挂都会多一份拷贝。
fn resolve_file_name(
    code: &str,
    slot: &str,
    source: &Path,
    directory: &Path,
    name: Option<&str>,
) -> Result<String, String> {
    let inside = source.parent().map(|dir| dir == directory).unwrap_or(false);

    match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(given) => {
            if given.contains('/') || given.contains('\\') {
                return Err(format!("图片名不能带目录：{given}"));
            }
            Ok(sanitize_filename(given))
        }
        None if inside => Ok(source
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| default_image_name(code, slot, source))),
        None => Ok(default_image_name(code, slot, source)),
    }
}

/// 读分片：不存在就新建一份空骨架；存在但读不出来 / 结构不对就**拒绝**。
///
/// 这条拒绝是刻意的：宁可挂不上图，也不能用「只有图的新分片」把原有数据盖掉。
fn load_shard(code: &str, shard: &Path) -> Result<Value, String> {
    if !shard.is_file() {
        return Ok(serde_json::json!({
            "_meta": {"名称": "CarRe 标准件规格", "说明": "由界面「导入图片」或命令行工具生成"},
            "部件": {}
        }));
    }

    let text =
        std::fs::read_to_string(shard).map_err(|e| format!("{} 的数据读不出来：{e}", code))?;
    let value: Value = serde_json::from_str(&text).map_err(|e| {
        format!("{code} 的数据不是合法 JSON（{e}）：先把它修好再挂图，否则会把原有数据覆盖掉")
    })?;
    if !value.is_object() || !value.get("部件").map(Value::is_object).unwrap_or(false) {
        return Err(format!(
            "{code} 的数据缺少「部件」段：先把它修好再挂图，否则会把原有数据覆盖掉"
        ));
    }
    Ok(value)
}

/// 新部件的骨架（只在分片里还没有这个编号时用）。
fn part_skeleton(code: &str, part_name: Option<&str>) -> Value {
    serde_json::json!({
        "编号": code,
        "产品名称": part_name.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(code),
        "单位": "mm",
        "表": []
    })
}

/// 写「图」段里的这个槽位，**保留同槽位已有的其它键**（比如原来的「说明」没给就留着）。
fn write_image_decl(
    part: &mut Value,
    slot: &str,
    file_name: &str,
    page: Option<i64>,
    note: Option<&str>,
) {
    let mut decl = part
        .get("图")
        .and_then(|i| i.get(slot))
        .cloned()
        .filter(Value::is_object)
        .unwrap_or_else(|| Value::Object(Default::default()));

    if let Some(obj) = decl.as_object_mut() {
        obj.insert("文件".to_string(), Value::String(file_name.to_string()));
        if let Some(p) = page.filter(|p| *p > 0) {
            obj.insert("页次".to_string(), Value::from(p));
        }
        if let Some(text) = note.map(str::trim).filter(|s| !s.is_empty()) {
            obj.insert("说明".to_string(), Value::String(text.to_string()));
        }
    }

    if !part.get("图").map(Value::is_object).unwrap_or(false) {
        part["图"] = Value::Object(Default::default());
    }
    if let Some(images) = part.get_mut("图").and_then(Value::as_object_mut) {
        images.insert(slot.to_string(), decl);
    }
}

/// 骨架字段补齐（新建分片时才有意义，已有数据不动）。
fn fill_part_skeleton(part: &mut Value, code: &str) {
    if part.get("编号").is_none() {
        part["编号"] = Value::String(code.to_string());
    }
    if part
        .get("产品名称")
        .and_then(Value::as_str)
        .unwrap_or("")
        .is_empty()
    {
        part["产品名称"] = Value::String(code.to_string());
    }
}

/// 把图拷到 `<名字>.importing`，返回临时路径；源文件就是目标文件时不拷。
///
/// 先拷后顶替，是为了让「图片拷一半就失败」不会留下一个被声明引用的坏文件。
fn stage_image(
    source: &Path,
    directory: &Path,
    file_name: &str,
) -> Result<Option<PathBuf>, String> {
    let final_path = directory.join(file_name);
    if source == final_path.as_path() {
        return Ok(None);
    }
    std::fs::create_dir_all(directory).map_err(|e| format!("图片目录建不出来：{e}"))?;
    let tmp = directory.join(format!("{file_name}.importing"));
    std::fs::copy(source, &tmp).map_err(|e| format!("图片拷不过来：{e}"))?;
    Ok(Some(tmp))
}

/// 写分片：先写 `.json.tmp` 再改名，避免写到一半被读到半截 JSON。
fn save_shard(shard: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = shard.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = shard.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{text}\n"))?;
    std::fs::rename(&tmp, shard)
}

/// 某个编号的图片目录（`images/<编号>/`，目录可能还不存在）。
pub fn image_dir_of(code: &str) -> PathBuf {
    paths::images_dir().join(normalize_code(code))
}

/// 回收站目录：`carre/data/specs/.trash/`（「移除」的图都放这儿，不真删）。
pub fn trash_dir() -> PathBuf {
    paths::specs_dir().join(".trash")
}

/// 把一张图**挪进回收站**，返回它在回收站里的路径。
///
/// 挂图是人工一张张挂的，扫错、切错都在所难免；直接删掉意味着那张图只能
/// 重新去手册里找。所以「移除」只摘声明 + 把文件挪到 `.trash/`，
/// 文件名前加时间戳，重复移除同一个槽位也不会互相覆盖。
pub fn move_to_trash(path: &Path, code: &str, slot: &str) -> Result<PathBuf, String> {
    let dir = trash_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("回收站目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let stem = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "image".to_string());
    let mut target = dir.join(format!("{stamp}-{}-{slot}-{stem}", normalize_code(code)));
    // 同一秒里移除同一个槽位两次：加序号，别把前一份盖掉
    let mut n = 2;
    while target.exists() {
        target = dir.join(format!(
            "{stamp}-{}-{slot}-{n}-{stem}",
            normalize_code(code)
        ));
        n += 1;
    }
    std::fs::rename(path, &target).map_err(|e| format!("图片挪进回收站失败：{e}"))?;
    // 顺手做张缩略图：回收站列表里要一眼看出是哪张图（原图 2.7MB，现解太慢）
    crate::thumb::ensure_thumb(&target);
    // 记一笔「它原来是谁的、哪个槽位」：文件名里的时间戳会盖掉这些信息，
    // 光靠文件名回推既不牢靠（编号里也有 '-'）也不好看。
    let mut items = read_trash_index();
    items.insert(
        0,
        TrashItem {
            file: target
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            code: normalize_code(code),
            slot: slot.to_string(),
            time: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            original: stem.clone(),
            size: std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0),
        },
    );
    // 索引写不进去不影响「图已经安全挪走了」这件事
    let _ = write_trash_index(&items);
    Ok(target)
}

// ---------------------------------------------------------------------------
// 回收站（浏览 / 挂回去）
// ---------------------------------------------------------------------------

/// 回收站里的一条：文件还在 `.trash/`，但已经从某个槽位摘下来了。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TrashItem {
    /// `.trash/` 里的文件名（带时间戳，可能重名加了序号）
    #[serde(rename = "文件", default)]
    pub file: String,
    #[serde(rename = "编号", default)]
    pub code: String,
    #[serde(rename = "槽位", default)]
    pub slot: String,
    #[serde(rename = "时间", default)]
    pub time: String,
    /// 挪进回收站之前的原文件名（挂回去时用回这个名字）
    #[serde(rename = "原名", default)]
    pub original: String,
    #[serde(rename = "大小", default)]
    pub size: u64,
}

impl TrashItem {
    pub fn path(&self) -> PathBuf {
        trash_dir().join(&self.file)
    }

    /// 能不能一键挂回去（不知道编号 / 槽位就只能手动放）。
    pub fn can_restore(&self) -> bool {
        !self.code.is_empty() && IMAGE_SLOTS.contains(&self.slot.as_str())
    }

    pub fn size_text(&self) -> String {
        let kb = self.size as f64 / 1024.0;
        if kb < 1024.0 {
            format!("{kb:.0} KB")
        } else {
            format!("{:.1} MB", kb / 1024.0)
        }
    }
}

fn trash_index_path() -> PathBuf {
    trash_dir().join("index.json")
}

fn read_trash_index() -> Vec<TrashItem> {
    let Ok(text) = std::fs::read_to_string(trash_index_path()) else {
        return Vec::new();
    };
    let Ok(root) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    root.get("条目")
        .cloned()
        .and_then(|list| serde_json::from_value::<Vec<TrashItem>>(list).ok())
        .unwrap_or_default()
}

fn write_trash_index(items: &[TrashItem]) -> Result<(), String> {
    let dir = trash_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("回收站目录建不出来：{e}"))?;
    let root = serde_json::json!({
        "_meta": {
            "说明": "回收站索引：「移除」「去重」挪走的图都记在这里，界面上的「回收站」读它\
                     显示原编号 / 槽位。「挂回去」成功后会从这里删掉一条。删掉这个文件不影响\
                     还原——界面会退回按文件名猜。"
        },
        "条目": items,
    });
    let text =
        serde_json::to_string_pretty(&root).map_err(|e| format!("回收站索引序列化失败：{e}"))?;
    let path = trash_index_path();
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{text}\n")).map_err(|e| format!("回收站索引写不进去：{e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("回收站索引写不进去：{e}"))
}

/// 回收站里的全部条目（最新的在前）。
///
/// 索引里没有的文件（早期版本挪进去的、或者用户自己丢进来的）按文件名尽力解析，
/// 解析不出来也照样列出来 —— 至少能看见、能手动处理。
pub fn trash_items() -> Vec<TrashItem> {
    let mut items = read_trash_index();
    let mut known: std::collections::BTreeSet<String> =
        items.iter().map(|it| it.file.clone()).collect();
    items.retain(|item| item.path().is_file());

    if let Ok(entries) = std::fs::read_dir(trash_dir()) {
        let mut extra: Vec<TrashItem> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".thumb.png") || name.ends_with(".json") || name.ends_with(".tmp") {
                continue;
            }
            if known.contains(&name) {
                continue;
            }
            if let Some(mut item) = parse_trash_name(&name) {
                item.size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                extra.push(item);
                known.insert(name);
            }
        }
        items.extend(extra);
    }

    items.sort_by(|a, b| b.time.cmp(&a.time));
    items
}

/// 从文件名反推「谁 · 哪个槽位」：`20261021-211824-Q126-规格-Q126-规格.png`。
///
/// 只在索引缺失时兜底 —— 编号本身可能带 `-`，所以先按已知槽位名切开，
/// 槽位左边是编号、右边是原文件名（可能带去重序号）。
fn parse_trash_name(name: &str) -> Option<TrashItem> {
    let bytes = name.as_bytes();
    if name.len() < 18 || bytes.get(8) != Some(&b'-') || bytes.get(15) != Some(&b'-') {
        return None;
    }
    let stamp = &name[..15];
    let time = format!(
        "{}-{}-{} {}:{}:{}",
        &stamp[0..4],
        &stamp[4..6],
        &stamp[6..8],
        &stamp[9..11],
        &stamp[11..13],
        &stamp[13..15]
    );
    let rest = &name[16..];
    // 找最先出现的槽位名（`标准件` / `技术条件` / `规格`）
    let mut best: Option<(usize, &str)> = None;
    for slot in IMAGE_SLOTS {
        if let Some(pos) = rest.find(&format!("-{slot}")) {
            if best.map(|(at, _)| pos < at).unwrap_or(true) {
                best = Some((pos, slot));
            }
        }
    }
    let (pos, slot) = best?;
    let code = rest[..pos].trim_matches('-').to_string();
    let mut tail = &rest[pos + 1 + slot.len()..];
    tail = tail.trim_start_matches('-');
    // 同一秒里重复挪同一个槽位会加序号：`2-Q126-规格.png`
    if let Some(dash) = tail.find('-') {
        let head = &tail[..dash];
        if !head.is_empty() && head.chars().all(|c| c.is_ascii_digit()) {
            let after = &tail[dash + 1..];
            if !after.is_empty() {
                tail = after;
            }
        }
    }
    Some(TrashItem {
        file: name.to_string(),
        code: normalize_code(&code),
        slot: slot.to_string(),
        time,
        original: tail.to_string(),
        size: 0,
    })
}

/// 把回收站里的一张图挂回它原来的编号 / 槽位。
pub fn restore_from_trash(item: &TrashItem) -> Result<String, String> {
    let path = item.path();
    if !path.is_file() {
        return Err(format!("{} 已经不在了", item.file));
    }
    if !item.can_restore() {
        return Err("这条不知道原来挂在哪个编号 / 槽位，只能手动把文件放回去".to_string());
    }
    let name = item.original.trim();
    let name = if name.is_empty() { None } else { Some(name) };
    let done = attach_image(
        &item.code,
        &item.slot,
        &path,
        name,
        None,
        Some("从回收站挂回"),
        None,
    )?;
    // attach_image 是复制进去的：回收站里这份可以删了
    let _ = std::fs::remove_file(&path);
    crate::thumb::remove_thumb(&path);
    let mut items = read_trash_index();
    items.retain(|it| it.file != item.file);
    let _ = write_trash_index(&items);
    Ok(format!(
        "{} · {} ← {}（从回收站挂回）",
        normalize_code(&item.code),
        item.slot,
        done.name
    ))
}

/// 永久删除回收站里的一张图（不可恢复，界面先确认）。
///
/// 顺手删缩略图、把索引里那条划掉 —— 留着的话下次列表会指向一个不存在的文件。
pub fn purge_trash_item(item: &TrashItem) -> Result<(), String> {
    let path = item.path();
    if path.is_file() {
        std::fs::remove_file(&path).map_err(|e| format!("删不掉 {}：{e}", path.display()))?;
    }
    crate::thumb::remove_thumb(&path);
    let mut items = read_trash_index();
    items.retain(|it| it.file != item.file);
    let _ = write_trash_index(&items);
    Ok(())
}

/// 清空图片回收站：返回（张数, 字节）。
///
/// 只删 `trash_items()` 能列出来的图（索引里的 + 能按文件名认出来的），
/// 索引文件本身留着。
pub fn purge_trash() -> Result<(usize, u64), String> {
    let items = trash_items();
    let mut count = 0;
    let mut bytes = 0;
    let mut first_err: Option<String> = None;
    for item in &items {
        match purge_trash_item(item) {
            Ok(()) => {
                count += 1;
                bytes += item.size;
            }
            Err(err) => {
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }
    }
    match first_err {
        Some(err) if count == 0 => Err(err),
        Some(err) => Err(format!("删掉 {count} 张，还有删不掉的：{err}")),
        None => Ok((count, bytes)),
    }
}

/// 回收站占用：(条目数, 总字节)。
pub fn trash_usage() -> (usize, u64) {
    let items = trash_items();
    (items.len(), items.iter().map(|item| item.size).sum())
}

/// 移除某个槽位挂的图：先摘掉规格数据里的声明，再把图片文件**挪进回收站**。
///
/// 只动 `images/<编号>/` 里的文件 —— 声明里写的是外部绝对路径时不碰用户的原图。
/// 返回回收站里的路径；本来就没挂图时返回 `None`。
pub fn detach_image(code: &str, slot: &str) -> Result<Option<PathBuf>, String> {
    let code = normalize_code(code);
    if code.is_empty() {
        return Err("编号是空的".to_string());
    }
    if !IMAGE_SLOTS.contains(&slot) {
        return Err(format!(
            "没有「{}」这种图片（可选 {}）",
            slot,
            IMAGE_SLOTS.join("/")
        ));
    }
    let shard = shard_path(&code);
    if !shard.is_file() {
        return Ok(None);
    }
    let text =
        std::fs::read_to_string(&shard).map_err(|e| format!("{} 的数据读不出来：{e}", code))?;
    let mut root: Value =
        serde_json::from_str(&text).map_err(|e| format!("{code} 的数据不是合法 JSON（{e}）"))?;
    let Some(part) = root
        .get_mut("部件")
        .and_then(Value::as_object_mut)
        .and_then(|p| p.get_mut(&code))
        .and_then(Value::as_object_mut)
    else {
        return Ok(None);
    };
    let name = part
        .get("图")
        .and_then(|i| i.get(slot))
        .and_then(|d| d.get("文件"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let Some(name) = name.filter(|n| !n.trim().is_empty()) else {
        return Ok(None);
    };

    // ---- 先改数据，再删文件：数据没写成就不动磁盘上的图 ----
    let mut removed_slot = false;
    if let Some(images) = part.get_mut("图").and_then(Value::as_object_mut) {
        removed_slot = images.remove(slot).is_some();
        if images.is_empty() {
            part.remove("图");
        }
    }
    if !removed_slot {
        return Ok(None);
    }
    let text =
        serde_json::to_string_pretty(&root).map_err(|e| format!("规格数据序列化失败：{e}"))?;
    let tmp = shard.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{text}\n")).map_err(|e| format!("规格数据存盘失败：{e}"))?;
    std::fs::rename(&tmp, &shard).map_err(|e| format!("规格数据存盘失败：{e}"))?;

    let path = image_dir_of(&code).join(&name);
    if path.is_file() {
        let trashed = move_to_trash(&path, &code, slot)?;
        Ok(Some(trashed))
    } else {
        Ok(None)
    }
}

/// 对调两个槽位的图片（`技术条件` ⇄ `规格`）。
///
/// 手册里这两张图常常挨着排版，导入时标反是高频错误。图片文件本身不动
/// （文件名只是标签），只把「图」段里两个槽位的**声明整体互换** ——
/// 页次、说明这些跟着声明一起走，等于交换了两张图的身份。
///
/// 返回 (是否真的换了, 互换后的情况说明)。
pub fn swap_slots(code: &str, a: &str, b: &str) -> Result<bool, String> {
    let code = normalize_code(code);
    if code.is_empty() {
        return Err("编号是空的".to_string());
    }
    if a == b {
        return Err("两个槽位是同一个".to_string());
    }
    for slot in [a, b] {
        if !IMAGE_SLOTS.contains(&slot) {
            return Err(format!(
                "没有「{}」这种图片（可选 {}）",
                slot,
                IMAGE_SLOTS.join("/")
            ));
        }
    }
    let shard = shard_path(&code);
    if !shard.is_file() {
        return Err(format!("{code} 还没有任何规格数据"));
    }
    let text =
        std::fs::read_to_string(&shard).map_err(|e| format!("{} 的数据读不出来：{e}", code))?;
    let mut root: Value =
        serde_json::from_str(&text).map_err(|e| format!("{code} 的数据不是合法 JSON（{e}）"))?;
    let Some(part) = root
        .get_mut("部件")
        .and_then(Value::as_object_mut)
        .and_then(|p| p.get_mut(&code))
    else {
        return Err(format!("{code} 的数据里没有这个编号"));
    };
    let images = part
        .get_mut("图")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("{code} 还没有挂过图"))?;
    let decl_a = images.get(a).cloned();
    let decl_b = images.get(b).cloned();
    if decl_a.is_none() && decl_b.is_none() {
        return Ok(false);
    }
    match decl_b {
        Some(decl) => images.insert(a.to_string(), decl),
        None => images.remove(a),
    };
    match decl_a {
        Some(decl) => images.insert(b.to_string(), decl),
        None => images.remove(b),
    };
    let text =
        serde_json::to_string_pretty(&root).map_err(|e| format!("规格数据序列化失败：{e}"))?;
    let tmp = shard.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{text}\n")).map_err(|e| format!("规格数据存盘失败：{e}"))?;
    std::fs::rename(&tmp, &shard).map_err(|e| format!("规格数据存盘失败：{e}"))?;
    Ok(true)
}

/// 挂图覆盖度（看板用）：目录里一共多少条、三个槽位各挂了多少、哪些还没挂。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Coverage {
    /// 参与统计的条目数
    pub total: usize,
    /// 挂了「标准件」图的条数
    pub part: usize,
    /// 挂了「规格」图的条数
    pub spec: usize,
    /// 挂了「技术条件」图的条数
    pub tech: usize,
    /// 三个槽位里至少一个有图的条数
    pub any: usize,
}

impl Coverage {
    /// 缺图清单：按「一个都没有」→「还差一两个」排序，多的在前。
    pub fn missing(&self) -> usize {
        self.total.saturating_sub(self.any)
    }

    /// 完成度（0.0 ~ 1.0）：三个槽位全挂满算 1，按槽位计。
    pub fn ratio(&self) -> f32 {
        let slots = self.total * 3;
        if slots == 0 {
            return 0.0;
        }
        (self.part + self.spec + self.tech) as f32 / slots as f32
    }
}

/// 某个编号三个槽位各自的挂图情况（顺序与 `IMAGE_SLOTS` 一致）。
pub fn slots_of(code: &str) -> [bool; 3] {
    let book = get_specs();
    let part = book.get(code);
    let mut out = [false; 3];
    for (i, slot) in IMAGE_SLOTS.iter().enumerate() {
        out[i] = part
            .and_then(|p| part_image_decl(p, slot))
            .and_then(|d| d.get("文件"))
            .and_then(Value::as_str)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
    }
    out
}

/// 统计一组编号的挂图覆盖度。
pub fn coverage_of(codes: &[String]) -> Coverage {
    let mut out = Coverage {
        total: codes.len(),
        ..Coverage::default()
    };
    for code in codes {
        let s = slots_of(code);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_checks_are_conservative() {
        assert_eq!(check_length("20 ~ 50", "30"), Some(true));
        assert_eq!(check_length("20 ~ 50", "60"), Some(false));
        assert_eq!(check_length("≥20", "20"), Some(true));
        assert_eq!(check_length("≤50", "80"), Some(false));
        assert_eq!(check_length("10,12,16", "12"), Some(true));
        assert_eq!(check_length("10,12,16", "14"), None);
        assert_eq!(check_length("20", "20"), Some(true));
        assert_eq!(check_length("20", "21"), None);
        assert_eq!(check_length("由工艺控制", "20"), None);
    }

    #[test]
    fn coverage_counts_slots() {
        let c = Coverage {
            total: 10,
            part: 8,
            spec: 5,
            tech: 2,
            any: 9,
        };
        assert_eq!(c.missing(), 1);
        // 三槽位共 30 个「格子」，填了 15 个
        assert!((c.ratio() - 0.5).abs() < 1e-6);
        assert_eq!(Coverage::default().ratio(), 0.0);
    }

    #[test]
    fn size_code_splits_by_layout() {
        let part = serde_json::json!({
            "尺寸代号构成": [{"段": "d", "位数": 2}, {"段": "L", "位数": 2}]
        });
        let seg = split_size_code(&part, "0616");
        assert_eq!(seg.get("d").map(|s| s.as_str()), Some("6"));
        assert_eq!(seg.get("L").map(|s| s.as_str()), Some("16"));
        assert!(split_size_code(&part, "06").is_empty());
    }

    #[test]
    fn row_match_prefers_longest_prefix() {
        let table = serde_json::json!({
            "行键列": "规格代号",
            "列": [{"键": "规格代号", "表头": ["规格"]}],
            "行": [{"规格代号": "0"}, {"规格代号": "06"}]
        });
        let row = match_row(&table, "0616").unwrap();
        assert_eq!(cell(row, "规格代号"), "06");
    }
}
