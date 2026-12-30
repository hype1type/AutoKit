use std::time::{SystemTime, UNIX_EPOCH};

use carre_core::harness;
use carre_core::platform::{PlatformCapabilities, PlatformKind};
use carre_mcp::{settings, Service};
use serde_json::{json, Value};

fn temp_root(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "autokit-mcp-identity-{tag}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tool(service: &Service, name: &str, args: Value) -> Result<Value, String> {
    service.call_tool(name, &args).map_err(|err| err.to_string())
}

fn apply(service: &Service, plan: &Value) -> Value {
    tool(
        service,
        "apply_change_plan",
        json!({ "planId": plan["planId"] }),
    )
    .unwrap()
}

#[test]
fn renaming_does_not_turn_existing_problems_into_new_ones() {
    let root = temp_root("rename");
    assert!(carre_core::paths::init_with(&root));
    carre_core::db::init().expect("init db");
    carre_core::license::save("WLD1661267808").expect("save test license");
    let project = harness::create_project("P01", "测试项目", "MCP problem identity fixture").unwrap();
    let harness = harness::create(&project.id, "HX-0101", "发动机线束").unwrap();
    settings::set_writes_enabled(true).unwrap();
    let service = Service::new(PlatformCapabilities::for_platform(PlatformKind::Windows));

    // 建一个 2 孔接插件 X01
    let plan = tool(
        &service,
        "plan_create_connector",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "code": "X01", "name": "电源插头", "cavities": 2
        }),
    )
    .unwrap();
    let created = apply(&service, &plan);
    let connector_id = created["result"]["id"].as_str().unwrap().to_string();

    // 直接写一条历史问题：1 号孔「已用」但引用了不存在的保险丝
    let loaded = harness::load_in(&project.id, &harness.id).unwrap();
    let mut pins = loaded.load_pins(&connector_id);
    let config = pins.active_config();
    {
        let pin = pins
            .configs
            .get_mut(&config)
            .unwrap()
            .iter_mut()
            .find(|pin| pin.no == "1")
            .unwrap();
        pin.state = "已用".to_string();
        pin.signal = "BAT".to_string();
        pin.fuse = "f-9999".to_string();
    }
    loaded.save_pins(&pins).unwrap();

    // 改接插件编号：旧问题的 id / 孔号 / 原因没变，不应被当作新增问题拦截
    let plan = tool(
        &service,
        "plan_update_connector",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "connectorId": connector_id, "code": "X02"
        }),
    )
    .unwrap();
    let applied = apply(&service, &plan);
    assert_eq!(applied["result"]["code"], "X02");
    let check = tool(
        &service,
        "check_harness",
        json!({ "projectId": project.id, "harnessId": harness.id }),
    )
    .unwrap();
    assert!(
        check["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|issue| issue["message"].as_str().unwrap().contains("f-9999")),
        "原有问题应继续保留并显示新编号：{check}"
    );

    // 正常新增问题仍然要拦：2 号孔引用另一个不存在的保险丝
    let bad = tool(
        &service,
        "plan_update_pin",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "connectorId": connector_id, "pin": "2",
            "state": "已用", "signal": "负载", "fuse": "f-8888"
        }),
    )
    .unwrap_err();
    assert!(bad.contains("VALIDATION_FAILED"), "{bad}");
    assert!(bad.contains("f-8888"), "{bad}");

    // 把 2 号孔设为正常的已用孔，再建一根有效导线
    let plan = tool(
        &service,
        "plan_update_pin",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "connectorId": connector_id, "pin": "2",
            "state": "已用", "signal": "负载"
        }),
    )
    .unwrap();
    apply(&service, &plan);
    let plan = tool(
        &service,
        "plan_create_wire",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "fromConnectorId": connector_id, "fromPin": "1",
            "toConnectorId": connector_id, "toPin": "2"
        }),
    )
    .unwrap();
    let created = apply(&service, &plan);
    let wire_id = created["result"]["id"].as_str().unwrap().to_string();
    assert_eq!(created["result"]["wireNo"], "W0001");

    // 直接改坏导线终点，制造一条历史问题
    let loaded = harness::load_in(&project.id, &harness.id).unwrap();
    let mut wires = loaded.load_wires();
    {
        let wire = wires.iter_mut().find(|wire| wire.id == wire_id).unwrap();
        wire.to_connector.clear();
        wire.to_pin.clear();
    }
    loaded.save_wires(&wires).unwrap();

    // 只改线号，不应被当作新增问题拦截
    let plan = tool(
        &service,
        "plan_update_wire",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "wireId": wire_id, "wireNo": "W0002"
        }),
    )
    .unwrap();
    let applied = apply(&service, &plan);
    assert_eq!(applied["result"]["wireNo"], "W0002");

    // 确实新增导线问题仍然要拦
    let bad = tool(
        &service,
        "plan_update_wire",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "wireId": wire_id, "segments": ["s-9999"]
        }),
    )
    .unwrap_err();
    assert!(bad.contains("VALIDATION_FAILED"), "{bad}");
    assert!(bad.contains("s-9999"), "{bad}");

    let _ = std::fs::remove_dir_all(&root);
}
