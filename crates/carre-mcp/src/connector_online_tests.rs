use super::*;
use serde_json::json;

#[test]
fn dj_encrypt_matches_known_vector() {
    // 用 openssl enc -aes-128-cbc -K <xxianshuzhongguo hex> -iv <同左> 对 DJ7021-6.3-21 的结果。
    assert_eq!(dj_encrypt_code("DJ7021-6.3-21"), "qm2DBCb5TGhOrvjZ7mwpfA==");
    assert_eq!(
        percent_encode("qm2DBCb5TGhOrvjZ7mwpfA=="),
        "qm2DBCb5TGhOrvjZ7mwpfA%3D%3D"
    );
}

#[test]
fn dj_housing_maps_existing_fields_and_puts_rest_in_remark() {
    let raw = json!({
        "标准型号": "DJ7021-6.3-21",
        "品牌": "正耀",
        "类型": "连接器",
        "片宽": "6.3",
        "材质": "PA66/21SPC",
        "公母": "母",
        "孔数": 2,
        "防水": "否",
        "适配个数": 6,
        "替代个数": 0,
        "规格书": "2021/example.gif",
        "img_url": "/api/MenuConnector/download?path=abc",
        "view_type": 1
    });
    let item = normalize_dj(&raw).expect("应能解析");
    assert_eq!(item["code"], "DJ7021-6.3-21");
    assert_eq!(item["kind"], "护套");
    assert_eq!(item["group"], "正耀");
    assert_eq!(item["series"], "6.3");
    assert_eq!(item["name"], "2 孔 6.3 连接器（插座）");
    assert_eq!(item["spec"]["cavities"], 2);
    assert_eq!(item["spec"]["gender"], "插座");
    assert_eq!(item["spec"]["sealing"], "非防水");
    assert_eq!(item["suggestedTool"], "plan_save_housing");
    assert_eq!(item["planArgs"]["cavities"], 2);
    assert_eq!(item["planArgs"]["group"], "正耀");
    assert_eq!(item["issues"], json!([]));
    let remark = item["remark"].as_str().unwrap_or_default();
    assert!(remark.contains("详情页: https://www.xianshu.cn/ProductsDetails?xinghao="));
    assert!(remark.contains("图片链接: https://www.xianshu.cn/api/MenuConnector/download?path=abc"));
    assert!(remark.contains("材质: PA66/21SPC"));
    assert!(remark.contains("适配个数: 6"));
    assert!(remark.contains("规格书: 2021/example.gif"));
    assert!(!remark.contains("标准型号"));
    assert!(!remark.contains("view_type"));
}

#[test]
fn dj_terminal_is_classified_and_reports_missing_wire_range() {
    let raw = json!({
        "标准型号": "DJ621-E6.3B",
        "品牌": "正耀",
        "类型": "端子",
        "片宽": "6.3",
        "材质": "H65Y",
        "公母": "母",
        "孔数": null,
        "防水": "",
        "view_type": 1
    });
    let item = normalize_dj(&raw).expect("应能解析");
    assert_eq!(item["kind"], "端子");
    assert_eq!(item["series"], "6.3");
    assert_eq!(item["spec"]["gender"], "插座");
    assert_eq!(item["suggestedTool"], "plan_save_terminal");
    assert!(item["planArgs"].get("wireMin").is_none());
    let issues = item["issues"].as_array().unwrap();
    assert!(issues
        .iter()
        .any(|issue| issue.as_str().unwrap_or_default().contains("线径下限")));
}

#[test]
fn dj_kind_aliases_map_to_expected_part_kind() {
    assert_eq!(kind_from_text("连接器"), Some(PartKind::Sheath));
    assert_eq!(kind_from_text("端子"), Some(PartKind::Terminal));
    assert_eq!(kind_from_text("防水栓"), Some(PartKind::Seal));
    assert_eq!(kind_from_text("盲堵"), Some(PartKind::Plug));
    assert_eq!(kind_from_text("Receptacle Housing"), Some(PartKind::Sheath));
    assert_eq!(kind_from_text("Crimp Terminal"), Some(PartKind::Terminal));
    assert_eq!(kind_from_text("Wire Seal"), Some(PartKind::Seal));
    assert_eq!(kind_from_text("Cavity Plug"), Some(PartKind::Plug));
}

#[test]
fn amp_result_maps_main_product_pairs_english_and_lists_similar() {
    let zh_doc = json!({
        "results": {
            "products": [
                {
                    "tcpn": "TEST-1",
                    "friendlyDescription": "2 Position Receptacle Housing",
                    "brand": "AMP",
                    "status": "Active",
                    "crumbTrail": [{"label": "Connectors"}, {"label": "Automotive"}],
                    "images": [{"imageUrl": "/content/dam/test.png"}],
                    "documents": [{
                        "url": "https://www.te.com/doc.pdf",
                        "format": "PDF",
                        "filename": "drawing.pdf",
                        "type": "Drawing",
                        "revision": "A"
                    }],
                    "rohsCompliance": "Compliant",
                    "elvCompliance": "Compliant",
                    "featureGroups": [{
                        "groupName": "基本参数",
                        "features": [
                            {"featureName": "位数", "featureValue": "2"},
                            {"featureName": "连接器类型", "featureValue": "插座"},
                            {"featureName": "防护等级", "featureValue": "IP67"},
                            {"featureName": "片宽", "featureValue": "6.3", "featureUnit": "mm"},
                            {"featureName": "材质", "featureValue": "PA66"}
                        ]
                    }]
                },
                {
                    "tcpn": "TEST-2",
                    "description": "6.3mm Tab Contact",
                    "brand": "AMP",
                    "featureGroups": [{
                        "features": [
                            {"name": "Wire Size", "value": "0.5-1.5 mm²"},
                            {"name": "Rated Current", "value": "13", "unit": "A"},
                            {"name": "Gender", "value": "Female"},
                            {"name": "Series", "value": "6.3"}
                        ]
                    }]
                },
                {
                    "tcpn": "TEST-3",
                    "description": "6.3mm Tab Contact",
                    "brand": "AMP"
                }
            ]
        }
    });
    let en_doc = json!({
        "results": {
            "products": [{
                "tcpn": "TEST-1",
                "featureGroups": [{
                    "features": [
                        {"featureName": "Number of Positions", "featureValue": "2"},
                        {"featureName": "Connector Type", "featureValue": "Receptacle"},
                        {"featureName": "Ingress Protection", "featureValue": "IP67"},
                        {"featureName": "Tab Width", "featureValue": "6.3", "featureUnit": "mm"},
                        {"featureName": "Material", "featureValue": "PA66"}
                    ]
                }]
            }]
        }
    });

    let result = build_amp_result("TEST-1", &zh_doc, Some(&en_doc), "");
    let item = &result["item"];
    assert_eq!(item["code"], "TEST-1");
    assert_eq!(item["kind"], "护套");
    assert_eq!(item["group"], "AMP");
    assert_eq!(item["name"], "2 Position Receptacle Housing");
    assert_eq!(item["spec"]["cavities"], 2);
    assert_eq!(item["spec"]["gender"], "插座");
    assert_eq!(item["spec"]["sealing"], "IP67");
    assert_eq!(item["series"], "6.3");
    assert_eq!(item["suggestedTool"], "plan_save_housing");
    assert_eq!(
        item["detailUrl"],
        "https://www.te.com.cn/chn-zh/product-TEST-1.html"
    );
    assert_eq!(item["imageUrl"], "https://www.te.com/content/dam/test.png");
    assert_eq!(item["documents"][0]["filename"], "drawing.pdf");
    let remark = item["remark"].as_str().unwrap_or_default();
    assert!(remark.contains("状态: Active"));
    assert!(remark.contains("RoHS=Compliant / ELV=Compliant"));
    assert!(remark.contains("分类: Connectors > Automotive"));
    assert!(remark.contains("文档: drawing.pdf [Drawing/PDF] https://www.te.com/doc.pdf"));
    assert!(remark.contains("参数·基本参数 / 材质: PA66"));
    assert!(!remark.contains("Number of Positions"));
    assert!(result["note"]
        .as_str()
        .unwrap_or_default()
        .contains("related-products"));

    let similar = result["similar"].as_array().unwrap();
    assert_eq!(similar.len(), 2);
    let terminal = &similar[0];
    assert_eq!(terminal["code"], "TEST-2");
    assert_eq!(terminal["kind"], "端子");
    assert_eq!(terminal["spec"]["wireMin"], 50);
    assert_eq!(terminal["spec"]["wireMax"], 150);
    assert_eq!(terminal["spec"]["ratedCurrentMa"], 13000);
    assert_eq!(terminal["spec"]["gender"], "插座");
    assert_eq!(terminal["series"], "6.3");
    assert_eq!(terminal["match"], "similar");
}

#[test]
fn amp_ignores_english_failure_note_and_handles_empty_products() {
    let result = build_amp_result(
        "NOPE",
        &json!({"results": {"products": []}}),
        None,
        "英文参数请求失败",
    );
    assert!(result["item"].is_null());
    assert_eq!(result["similar"], json!([]));
    let note = result["note"].as_str().unwrap_or_default();
    assert!(note.contains("英文参数请求失败"));
    assert!(note.contains("没有返回产品"));
}
