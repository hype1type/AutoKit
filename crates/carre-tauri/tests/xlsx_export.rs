//! XLSX 导出的端到端测试：写出来 → 用 core 的 calamine **读回来**逐格比对。
//!
//! 为什么要读回来：手写 OOXML 最容易出的问题是「Excel 说文件损坏」——
//! 结构缺一个 rels 或转义没做，肉眼看不出来。让 core 自带的 xlsx 读取器
//! （calamine）把文件解一遍，就能把这类问题挡在测试里。

use std::path::PathBuf;

use carre_tauri_lib::xlsx;

fn temp_file(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("carre-xlsx-{tag}-{}.xlsx", std::process::id()))
}

#[test]
fn written_xlsx_can_be_read_back() {
    let path = temp_file("round-trip");
    let headers = vec![
        "原始编号".to_string(),
        "品种名称".to_string(),
        "尺寸规格代号".to_string(),
        "录入状态".to_string(),
    ];
    let rows = vec![
        vec![
            "Q32012T13F61".to_string(),
            "六角法兰面螺母".to_string(),
            "12".to_string(),
            "已录入".to_string(),
        ],
        vec![
            "Q150B0650".to_string(),
            "六角头螺栓".to_string(),
            "0.50".to_string(),
            "未录入".to_string(),
        ],
    ];

    xlsx::write(&path, "解析结果", &headers, &rows).expect("写 xlsx 失败");
    assert!(path.is_file(), "文件应该建出来了");

    // 用 calamine（core 的 xlsx 读取器）读回来
    use calamine::{open_workbook_auto, Reader};
    let mut book = open_workbook_auto(&path).expect("calamine 打不开这个 xlsx");
    let names = book.sheet_names().to_vec();
    assert_eq!(
        names.first().map(|s| s.as_str()),
        Some("解析结果"),
        "工作表名不对"
    );

    let range = book.worksheet_range("解析结果").expect("读不出工作表");
    let (rows_count, cols_count) = range.get_size();
    assert_eq!(rows_count, 3, "表头 + 2 行数据");
    assert_eq!(cols_count, 4);

    for (col, want) in headers.iter().enumerate() {
        let got = range.get_value((0, col as u32)).map(|v| v.to_string());
        assert_eq!(got.as_deref(), Some(want.as_str()), "表头第 {col} 列不对");
    }
    for (row, expect) in rows.iter().enumerate() {
        for (col, want) in expect.iter().enumerate() {
            let got = range
                .get_value((row as u32 + 1, col as u32))
                .map(|v| v.to_string());
            assert_eq!(
                got.as_deref(),
                Some(want.as_str()),
                "第 {} 行第 {col} 列不对",
                row + 2
            );
        }
    }

    // `12` 这类纯整数是数字单元格（Excel 里能排序/求和）
    assert!(matches!(
        range.get_value((1, 2)),
        Some(calamine::Data::Float(_)) | Some(calamine::Data::Int(_))
    ));
    // `0.50` 是尺寸代号：必须原样留成文本，不能变成 0.5
    assert_eq!(
        range.get_value((2, 2)).map(|v| v.to_string()).as_deref(),
        Some("0.50")
    );

    let _ = std::fs::remove_file(&path);
}

#[test]
fn special_characters_survive_the_round_trip() {
    let path = temp_file("escape");
    let headers = vec!["备注".to_string()];
    let rows = vec![
        vec!["粗牙 <普通> & \"螺纹\"".to_string()],
        vec!["换行\n与制表\t符".to_string()],
    ];
    xlsx::write(&path, "测试", &headers, &rows).expect("写 xlsx 失败");

    use calamine::{open_workbook_auto, Reader};
    let mut book = open_workbook_auto(&path).expect("打不开");
    let range = book.worksheet_range("测试").expect("读不出");
    assert_eq!(
        range.get_value((1, 0)).map(|v| v.to_string()).as_deref(),
        Some("粗牙 <普通> & \"螺纹\"")
    );
    assert!(range
        .get_value((2, 0))
        .map(|v| v.to_string().contains("换行"))
        .unwrap_or(false));

    let _ = std::fs::remove_file(&path);
}
