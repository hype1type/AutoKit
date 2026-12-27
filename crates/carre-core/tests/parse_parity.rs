//! 解析结果的**逐字段**基准对照（`tests/parse_expected.json`）。
//!
//! 基准数据由早期的实现导出一份、固化在仓库里，覆盖：
//! 企业代号前缀、目录整段匹配（Q184B/Q218B/Q27A/Q2A0）、变更代号、
//! 缺尺寸、错特征代号、大小写空格归一化等边界。

use std::collections::BTreeMap;

use carre_core::catalog::Catalog;
use carre_core::parser::parse_code;

#[test]
fn parse_matches_baseline() {
    // 对照表用仓库里的 fixture（`testdata/carre/data/library/standard_parts.json`），
    // 不再依赖本机是否装了运行期数据 —— 以前这条测试在干净机器上必红。
    // 只读不写，直接指到仓库目录，不用拷临时目录。
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata");
    let _ = carre_core::paths::init_with(&fixture);

    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parse_expected.json");
    let text = std::fs::read_to_string(path).expect("读取基准数据");
    let expected: BTreeMap<String, BTreeMap<String, serde_json::Value>> =
        serde_json::from_str(&text).expect("解析基准数据");

    // 直接读 fixture 文件：不要走 load_default，避免在仓库 fixture 里建 autokit.db。
    let catalog = Catalog::load(fixture.join("carre/data/library/standard_parts.json"));
    assert!(
        catalog.len() >= 300,
        "对照表应加载到 321 条，实际 {}",
        catalog.len()
    );

    let mut checked = 0usize;
    for (code, fields) in &expected {
        let parsed = parse_code(code, Some(&catalog));
        for (key, value) in fields {
            match key.as_str() {
                "错误" => {
                    let want = value.as_str().unwrap_or_default();
                    assert_eq!(
                        parsed.error.as_deref().unwrap_or_default(),
                        want,
                        "编号 {code:?} 的错误信息不一致"
                    );
                }
                "告警" => {
                    let want = value.as_str().unwrap_or_default();
                    assert_eq!(parsed.warning, want, "编号 {code:?} 的告警不一致");
                }
                other => {
                    let want = value.as_str().unwrap_or_default();
                    let got = parsed.get(other);
                    // 材料 / 表面处理这两格的值是「代号 - 说明」：代号是解析结果，
                    // 说明是给人看的（会随手册补充写得更细，比如 T13 后面缀上
                    // 「（螺母）」）。对照只认代号那一段，别让文案改动把测试拖红。
                    if matches!(other, "机械性能/材料代号" | "表面处理代号") {
                        assert_eq!(
                            code_part(&got),
                            code_part(want),
                            "编号 {code:?} 字段「{other}」的代号不一致（全文：{got:?} vs {want:?}）"
                        );
                    } else {
                        assert_eq!(got, want, "编号 {code:?} 字段「{other}」不一致");
                    }
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 300, "对照字段数量过少：{checked}");
}

/// 取「代号 - 说明」里的代号那一段（没有分隔符就整串）。
fn code_part(text: &str) -> &str {
    text.split(" - ").next().unwrap_or(text).trim()
}

#[test]
fn normalize_is_shared_key() {
    use carre_core::parser::normalize_code;
    assert_eq!(normalize_code("  q32012 t13f61 "), "Q32012T13F61");
    assert_eq!(normalize_code("Q32012T13F61"), "Q32012T13F61");
}
