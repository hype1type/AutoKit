//! 表格文件导入 / 导出。
//!
//! CSV 零依赖（依次尝试 utf-8-sig / GBK / utf-8）；XLSX 走 calamine。
//! 导入自动识别「编号列」与「备注列」，列顺序随意、允许无表头。

use std::path::Path;

use crate::parser::split_prefix;

pub const MARK_COLUMN: &str = "录入状态";

const CODE_CONTAINS: &[&str] = &[
    "编号",
    "零件号",
    "件号",
    "图号",
    "物料",
    "code",
    "part",
    "item",
];
const CODE_EXACT: &[&str] = &[
    "no",
    "no.",
    "pn",
    "p/n",
    "partno",
    "part_no",
    "partnumber",
    "number",
];
const REMARK_CONTAINS: &[&str] = &["备注", "说明", "描述", "remark", "note", "comment", "desc"];

/// 粗判单元格是否像标准件编号（字母开头 + 含数字）。
pub fn looks_like_part_code(value: &str) -> bool {
    let text = value.trim();
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    text.chars().any(|c| c.is_ascii_digit())
}

/// 编号是否可被解析器接受（特征代号受支持）。
pub fn is_part_code(value: &str) -> bool {
    let text = value.trim().to_uppercase();
    if text.is_empty() {
        return false;
    }
    split_prefix(&text).is_ok()
}

fn norm(value: &str) -> String {
    value.trim().to_lowercase()
}

fn matches_header(text: &str, contains: &[&str], exact: &[&str]) -> bool {
    if text.is_empty() {
        return false;
    }
    if exact.contains(&text) {
        return true;
    }
    contains.iter().any(|hint| text.contains(hint))
}

/// 读取 CSV，依次尝试常见编码。
fn read_csv(path: &Path) -> Result<Vec<Vec<String>>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("无法读取文件：{}", e))?;

    let text = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(&bytes[3..]).into_owned()
    } else if let Ok(text) = String::from_utf8(bytes.clone()) {
        text
    } else {
        let (cow, _, had_errors) = encoding_rs::GBK.decode(&bytes);
        if had_errors {
            return Err("无法识别文件编码（已尝试 utf-8-sig、gbk、utf-8）".to_string());
        }
        cow.into_owned()
    };

    let mut rows = Vec::new();
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    for result in reader.records() {
        let record = result.map_err(|e| format!("CSV 解析失败：{}", e))?;
        rows.push(record.iter().map(|s| s.to_string()).collect());
    }
    Ok(rows)
}

fn read_xlsx(path: &Path) -> Result<Vec<Vec<String>>, String> {
    use calamine::{open_workbook_auto, Reader};
    let mut workbook =
        open_workbook_auto(path).map_err(|e| format!("无法打开 Excel 文件：{}", e))?;
    let range = workbook
        .worksheet_range_at(0)
        .ok_or_else(|| "Excel 文件里没有工作表".to_string())?
        .map_err(|e| format!("无法读取工作表：{}", e))?;
    let mut rows = Vec::new();
    for row in range.rows() {
        rows.push(
            row.iter()
                .map(|c| c.to_string().trim().to_string())
                .collect(),
        );
    }
    Ok(rows)
}

/// 判定首行是否为表头。
pub fn split_header(rows: Vec<Vec<String>>) -> (Option<Vec<String>>, Vec<Vec<String>>) {
    if rows.is_empty() {
        return (None, Vec::new());
    }
    let first = rows[0].clone();
    let non_empty: Vec<&String> = first.iter().filter(|c| !c.trim().is_empty()).collect();
    if non_empty.is_empty() {
        return (None, rows[1..].to_vec());
    }

    let mut is_header = first.iter().any(|c| {
        let t = norm(c);
        matches_header(&t, CODE_CONTAINS, CODE_EXACT) || matches_header(&t, REMARK_CONTAINS, &[])
    });
    if !is_header && rows.len() > 1 && !non_empty.iter().any(|c| looks_like_part_code(c)) {
        is_header = true;
    }

    if is_header {
        (Some(first), rows[1..].to_vec())
    } else {
        (None, rows)
    }
}

/// 定位「编号列」与「备注列」。
pub fn locate_columns(headers: Option<&Vec<String>>) -> (usize, Option<usize>) {
    let Some(headers) = headers else {
        return (0, None);
    };
    let mut code_idx = None;
    let mut remark_idx = None;
    for (i, header) in headers.iter().enumerate() {
        let text = norm(header);
        if code_idx.is_none() && matches_header(&text, CODE_CONTAINS, CODE_EXACT) {
            code_idx = Some(i);
        } else if remark_idx.is_none() && matches_header(&text, REMARK_CONTAINS, &[]) {
            remark_idx = Some(i);
        }
    }
    (code_idx.unwrap_or(0), remark_idx)
}

/// 把表格行转成 [(编号, 备注)]，跳过空行与空编号行。
pub fn extract_entries(
    headers: Option<&Vec<String>>,
    rows: &[Vec<String>],
) -> Vec<(String, String)> {
    let (code_idx, remark_idx) = locate_columns(headers);
    let mut out = Vec::new();
    for row in rows {
        if row.is_empty() {
            continue;
        }
        let code = row
            .get(code_idx)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if code.is_empty() {
            continue;
        }
        let remark = remark_idx
            .and_then(|i| row.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        out.push((code, remark));
    }
    out
}

/// 一步完成导入：读文件 -> 判定表头 -> 提取条目。
pub fn load_entries(path: impl AsRef<Path>) -> Result<Vec<(String, String)>, String> {
    let path = path.as_ref();
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let raw = match ext.as_str() {
        "xlsx" | "xlsm" => read_xlsx(path)?,
        "xls" => return Err("不支持旧版 .xls 格式，请另存为 .xlsx 或 .csv 后重试".into()),
        _ => read_csv(path)?,
    };
    let (headers, rows) = split_header(raw);
    Ok(extract_entries(headers.as_ref(), &rows))
}

/// 写入带表头的 CSV（utf-8-sig，Excel 打开不乱码）。
pub fn write_csv(
    path: impl AsRef<Path>,
    headers: &[String],
    rows: &[Vec<String>],
) -> Result<(), String> {
    let mut buf: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
    {
        let mut writer = csv::WriterBuilder::new()
            .has_headers(false)
            .from_writer(&mut buf);
        writer
            .write_record(headers)
            .map_err(|e| format!("写入失败：{}", e))?;
        for row in rows {
            writer
                .write_record(row)
                .map_err(|e| format!("写入失败：{}", e))?;
        }
        writer.flush().map_err(|e| format!("写入失败：{}", e))?;
    }
    std::fs::write(path.as_ref(), buf).map_err(|e| format!("写入失败：{}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_detection_and_columns() {
        let rows = vec![
            vec!["编号".into(), "备注".into()],
            vec!["Q32012".into(), "a".into()],
        ];
        let (headers, data) = split_header(rows);
        assert!(headers.is_some());
        assert_eq!(data.len(), 1);
        let entries = extract_entries(headers.as_ref(), &data);
        assert_eq!(entries[0], ("Q32012".to_string(), "a".to_string()));
    }

    #[test]
    fn no_header_takes_first_column() {
        let rows = vec![
            vec!["Q32012".into(), "x".into()],
            vec!["Q32006".into(), "".into()],
        ];
        let (headers, data) = split_header(rows);
        assert!(headers.is_none());
        assert_eq!(extract_entries(None, &data).len(), 2);
    }

    #[test]
    fn csv_roundtrip_with_bom() {
        let dir = std::env::temp_dir().join("carre_core_test_csv");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("out.csv");
        write_csv(
            &path,
            &["编号".to_string(), "备注".to_string()],
            &[vec!["Q32012".into(), "备注值".into()]],
        )
        .unwrap();
        let entries = load_entries(&path).unwrap();
        assert_eq!(entries[0].0, "Q32012");
        assert_eq!(entries[0].1, "备注值");
    }
}
