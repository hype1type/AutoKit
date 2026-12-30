use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use carre_core::harness::{
    self, Connector, Fuse, GroundPoint, Pin, PinSet, PowerSet, Wire,
};
use carre_core::platform::{PlatformCapabilities, PlatformKind};
use carre_mcp::Service;
use serde_json::{json, Value};

fn temp_root(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "autokit-mcp-query-{tag}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn pin(no: &str, state: &str, signal: &str, kind: &str, current_ma: Option<u32>) -> Pin {
    Pin {
        no: no.to_string(),
        state: state.to_string(),
        signal: signal.to_string(),
        desc: signal.to_string(),
        kind: kind.to_string(),
        current_ma,
        ..Pin::default()
    }
}

#[test]
fn query_coverage_for_standard_parts_symbols_power_wire() {
    let root = temp_root("coverage");
    assert!(carre_core::paths::init_with(&root));
    carre_core::db::init().expect("init db");
    let project = harness::create_project("P01", "测试项目", "MCP query fixture").unwrap();
    let head = harness::create(&project.id, "HX-0101", "发动机线束").unwrap();
    let mut loaded = harness::load_in(&project.id, &head.id).unwrap();
    loaded.connectors.push(Connector {
        id: "c-0001".into(),
        code: "C01".into(),
        name: "主插头".into(),
        model: "MH-3".into(),
        cavities: 3,
        ..Connector::default()
    });
    loaded.connectors.push(Connector {
        id: "c-0002".into(),
        code: "C02".into(),
        name: "副插头".into(),
        model: "MH-2".into(),
        cavities: 2,
        ..Connector::default()
    });
    harness::save(&project.id, &loaded).unwrap();

    let mut pins1 = vec![
        pin("1", "已用", "KL30", "电源", Some(5000)),
        pin("2", "已用", "GND", "接地", None),
        pin("3", "已用", "CAN_H", "信号", None),
    ];
    pins1[0].fuse = "f-0001".into();
    pins1[0].fuse_terminal = "OUT".into();
    pins1[0].device_id = "d-0001".into();
    pins1[0].device_port = "B+".into();
    pins1[1].ground = "gp-0001".into();
    let mut configs1 = BTreeMap::new();
    configs1.insert(PinSet::DEFAULT_CONFIG.to_string(), pins1);
    loaded
        .save_pins(&PinSet {
            connector: "c-0001".into(),
            configs: configs1,
        })
        .unwrap();

    let mut pins2 = vec![pin("1", "已用", "CAN_H", "信号", None), pin("2", "已用", "KL30", "电源", Some(3000))];
    pins2[1].fuse = "f-0001".into();
    pins2[1].fuse_terminal = "OUT".into();
    let mut configs2 = BTreeMap::new();
    configs2.insert(PinSet::DEFAULT_CONFIG.to_string(), pins2);
    loaded
        .save_pins(&PinSet {
            connector: "c-0002".into(),
            configs: configs2,
        })
        .unwrap();

    let mut wire1 = Wire {
        id: "w-0001".into(),
        no: "W0001".into(),
        from_connector: "c-0001".into(),
        from_pin: "3".into(),
        to_connector: "c-0002".into(),
        to_pin: "1".into(),
        wire: Some(50),
        color: "红".into(),
        length_mm: Some(1200),
        length_src: "计算".into(),
        ..Wire::default()
    };
    wire1.remark = "CAN 主线".into();
    let wire2 = Wire {
        id: "w-0002".into(),
        no: "W0002".into(),
        from_connector: "c-0001".into(),
        from_pin: "2".into(),
        to_node: "gnd:gp-0001".into(),
        color: "黑".into(),
        length_mm: Some(800),
        length_src: "估算".into(),
        ..Wire::default()
    };
    let wire3 = Wire {
        id: "w-0003".into(),
        no: "W0003".into(),
        from_connector: "c-0001".into(),
        from_pin: "1".into(),
        to_node: "fuse:f-0001:OUT".into(),
        color: "红".into(),
        length_mm: None,
        length_src: String::new(),
        ..Wire::default()
    };
    loaded.save_wires(&[wire1, wire2, wire3]).unwrap();

    let mut power = PowerSet {
        fuses: vec![Fuse {
            id: "f-0001".into(),
            code: "F01".into(),
            rating_ma: Some(10000),
            upstream: "BAT".into(),
            ..Fuse::default()
        }],
        grounds: vec![GroundPoint {
            id: "gp-0001".into(),
            code: "G1".into(),
            mount: "螺栓搭铁".into(),
            ..GroundPoint::default()
        }],
        boxes: Vec::new(),
    };
    harness::save_power(&project.id, &mut power).unwrap();

    let service = Service::new(PlatformCapabilities::for_platform(PlatformKind::Android));
    let call = |name: &str, args: Value| -> Value {
        service
            .call_tool(name, &args)
            .unwrap_or_else(|err| panic!("{name} failed: {err}"))
    };

    // 1) 标准件编号查询 / 搜索附带解析
    let lookup = call("lookup_standard_part", json!({ "code": "Q2580825F61" }));
    assert_eq!(lookup["normalizedCode"], "Q2580825F61");
    assert!(lookup.get("parse").is_some());
    assert!(lookup["parse"].get("fields").is_some());
    let search = call("search_standard_parts", json!({ "query": "Q2580825F61" }));
    assert_eq!(search["query"], "Q2580825F61");
    assert_eq!(search["lookup"]["normalizedCode"], "Q2580825F61");

    // 2) 标准符号库：内置 + 自定义查询、详情
    let symbols = call("list_symbols", json!({ "query": "保险丝" }));
    assert!(symbols["total"].as_u64().unwrap() >= 1);
    assert!(symbols["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["id"] == "fuse"));
    let fuse_symbol = call("get_symbol", json!({ "id": "fuse" }));
    assert_eq!(fuse_symbol["name"], "保险丝");
    assert_eq!(fuse_symbol["source"], "内置");
    assert!(fuse_symbol["pins"].as_array().unwrap().len() >= 2);
    assert!(fuse_symbol["graphics"]["svg"].as_str().unwrap().contains("<rect"));
    let missing = service.call_tool("get_symbol", &json!({ "id": "no-such-symbol" }));
    assert!(missing.is_err());

    // 3) 电源分配 / 接地分配
    let power_doc = call("get_power_allocation", json!({ "projectId": project.id }));
    assert_eq!(power_doc["totalFuses"], 1);
    let fuse = &power_doc["fuses"][0];
    assert_eq!(fuse["code"], "F01");
    assert_eq!(fuse["memberCount"], 2);
    assert_eq!(fuse["loadMa"], 8000);
    assert_eq!(fuse["overload"], false);
    assert_eq!(fuse["status"], "ok");
    assert!(fuse["members"]
        .as_array()
        .unwrap()
        .iter()
        .all(|member| member["title"].as_str().is_some()));
    let filtered = call(
        "get_power_allocation",
        json!({ "projectId": project.id, "fuse": "F01" }),
    );
    assert_eq!(filtered["returnedFuses"], 1);

    let ground_doc = call("get_ground_allocation", json!({ "projectId": project.id }));
    assert_eq!(ground_doc["totalGrounds"], 1);
    assert_eq!(ground_doc["grounds"][0]["code"], "G1");
    assert_eq!(ground_doc["grounds"][0]["memberCount"], 1);
    assert_eq!(ground_doc["grounds"][0]["capacity"], 6);
    assert_eq!(ground_doc["grounds"][0]["crowded"], false);

    // 4) 导线查询增强 + 单根详情
    let base = json!({ "projectId": project.id, "harnessId": head.id });
    let by_signal = call(
        "list_wires",
        json!({ "projectId": project.id, "harnessId": head.id, "signal": "can_h" }),
    );
    assert_eq!(by_signal["total"], 1);
    assert_eq!(by_signal["items"][0]["code"], "W0001");
    let by_color = call(
        "list_wires",
        json!({ "projectId": project.id, "harnessId": head.id, "color": "黑" }),
    );
    assert_eq!(by_color["total"], 1);
    assert_eq!(by_color["items"][0]["code"], "W0002");
    let by_source = call(
        "list_wires",
        json!({ "projectId": project.id, "harnessId": head.id, "lengthSource": "未填" }),
    );
    assert_eq!(by_source["total"], 1);
    assert_eq!(by_source["items"][0]["code"], "W0003");
    let by_keyword = call(
        "list_wires",
        json!({ "projectId": project.id, "harnessId": head.id, "keyword": "主插头" }),
    );
    assert_eq!(by_keyword["total"], 3);
    let by_node = call(
        "list_wires",
        json!({ "projectId": project.id, "harnessId": head.id, "nodeId": "gnd:gp-0001" }),
    );
    assert_eq!(by_node["total"], 1);
    assert_eq!(by_node["items"][0]["code"], "W0002");

    let detail = call(
        "get_wire_detail",
        json!({ "projectId": project.id, "harnessId": head.id, "wireNo": "w0001" }),
    );
    assert_eq!(detail["wire"]["code"], "W0001");
    assert_eq!(detail["endpoints"]["from"]["kind"], "connector");
    assert_eq!(detail["endpoints"]["from"]["label"], "C01-3");
    assert_eq!(detail["endpoints"]["from"]["pinDetail"]["signal"], "CAN_H");
    assert_eq!(detail["endpoints"]["to"]["connectorCode"], "C02");
    let ground_detail = call(
        "get_wire_detail",
        json!({ "projectId": project.id, "harnessId": head.id, "wireId": "w-0002" }),
    );
    assert_eq!(ground_detail["endpoints"]["to"]["kind"], "external");
    assert_eq!(ground_detail["endpoints"]["to"]["related"]["ground"]["code"], "G1");
    let _ = base;
    let _ = std::fs::remove_dir_all(&root);
}
