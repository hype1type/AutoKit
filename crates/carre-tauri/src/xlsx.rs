//! 极简 XLSX 写出（Excel 能打开的那种）。
//!
//! 为什么在 command 层自己写：`carre-core` 只**读** xlsx（calamine），没有写能力，
//! 而文档 §2.1 把「导出 CSV / XLSX」列在需求里。往 core 里加东西违反迁移铁律，
//! 所以就写一个够用的最小实现：一个工作表、表头加粗、纯内联字符串 + 数字。
//!
//! 结构就是 OOXML 的最小闭包（5 个 XML + zip 打包）：
//!
//! ```text
//! [Content_Types].xml
//! _rels/.rels
//! xl/workbook.xml
//! xl/_rels/workbook.xml.rels
//! xl/styles.xml
//! xl/worksheets/sheet1.xml
//! ```

use std::io::Write;
use std::path::Path;

use zip::write::SimpleFileOptions;

use crate::error::{context, CmdResult};

/// 把一张表写进 xlsx。
///
/// - `headers` 是表头（第一行，加粗、冻结）；
/// - 含数字的单元格写成数字（Excel 里能排序、能求和），其余是文本。
pub fn write(path: &Path, sheet: &str, headers: &[String], rows: &[Vec<String>]) -> CmdResult<()> {
    let file = std::fs::File::create(path)
        .map_err(|e| context(&format!("创建 {} 失败", path.display()), e))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let entries: [(&str, String); 6] = [
        ("[Content_Types].xml", content_types()),
        ("_rels/.rels", rels()),
        ("xl/workbook.xml", workbook(sheet)),
        ("xl/_rels/workbook.xml.rels", workbook_rels()),
        ("xl/styles.xml", styles()),
        ("xl/worksheets/sheet1.xml", worksheet(headers, rows)),
    ];

    for (name, body) in entries {
        zip.start_file(name, opts)
            .map_err(|e| context("写 xlsx 结构失败", e))?;
        zip.write_all(body.as_bytes())
            .map_err(|e| context("写 xlsx 内容失败", e))?;
    }
    zip.finish().map_err(|e| context("打包 xlsx 失败", e))?;
    crate::log_info!(
        "导出 XLSX：{} 行 × {} 列 → {}",
        rows.len(),
        headers.len(),
        path.display()
    );
    Ok(())
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // XML 1.0 不接受这些控制字符，Excel 会判定文件损坏
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' && c != '\r' => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

/// 列号（0-based）→ A / B / … / AA
fn column_name(mut index: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, (b'A' + (index % 26) as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name
}

fn cell(row: usize, col: usize, value: &str) -> String {
    let reference = format!("{}{}", column_name(col), row + 1);
    let text = value.trim();
    // 只有「来回无损」的数字才写成数字单元格：
    // `12` / `1.4` / `-3` 是数字；`0.50`、`00650`、`Q320` 是**代号**，必须留成文本
    // —— 尺寸代号丢掉尾零就变成另一个意思了，Excel 里还能排序也不值得。
    let numeric = !text.is_empty()
        && text.len() <= 15
        && text
            .parse::<f64>()
            .map(|value| value.to_string() == text)
            .unwrap_or(false);
    if numeric {
        format!(r#"<c r="{reference}"><v>{text}</v></c>"#)
    } else if text.is_empty() {
        String::new()
    } else {
        format!(
            r#"<c r="{reference}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
            escape(value)
        )
    }
}

fn row_xml(index: usize, cells: &[String], style: Option<u32>) -> String {
    let style = style.map(|id| format!(r#" s="{id}""#)).unwrap_or_default();
    let body: String = cells
        .iter()
        .enumerate()
        .map(|(col, value)| {
            if value.is_empty() && style.is_empty() {
                String::new()
            } else {
                cell(index, col, value)
            }
        })
        .collect();
    format!(r#"<row r="{}"{style}>{body}</row>"#, index + 1)
}

fn worksheet(headers: &[String], rows: &[Vec<String>]) -> String {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews>
<sheetFormatPr defaultRowHeight="15"/>
<sheetData>"#,
    );
    let header_cells: Vec<String> = headers.to_vec();
    xml.push_str(&row_xml(0, &header_cells, Some(1)));
    for (index, row) in rows.iter().enumerate() {
        xml.push_str(&row_xml(index + 1, row, None));
    }
    xml.push_str("</sheetData></worksheet>");
    xml
}

fn content_types() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
</Types>"#
        .to_string()
}

fn rels() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#
        .to_string()
}

fn workbook(sheet: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
<sheets><sheet name="{}" sheetId="1" r:id="rId1"/></sheets>
</workbook>"#,
        escape(
            &sheet
                .replace(['[', ']', ':', '*', '?', '/', '\\'], " ")
                .chars()
                .take(31)
                .collect::<String>()
        )
    )
}

fn workbook_rels() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#
        .to_string()
}

/// 两个样式：0 = 普通，1 = 表头（加粗）。
fn styles() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts>
<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>
<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/></cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>
</styleSheet>"#
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_names_roll_over() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(27), "AB");
    }

    #[test]
    fn escape_handles_xml_specials() {
        assert_eq!(escape("a<b>&\"c\""), "a&lt;b&gt;&amp;&quot;c&quot;");
    }

    #[test]
    fn numbers_become_numeric_cells() {
        let numeric = cell(0, 0, "12.5");
        assert!(numeric.contains("<v>12.5</v>"), "{numeric}");
        // 编号是字符串（前导 0 或含字母）
        let text = cell(0, 1, "Q320");
        assert!(text.contains("inlineStr"), "{text}");
        let zero_padded = cell(0, 2, "00650");
        assert!(zero_padded.contains("inlineStr"), "{zero_padded}");
    }
}
