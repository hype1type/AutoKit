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
        "autokit-mcp-data-audit-{tag}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tool(service: &Service, name: &str, args: Value) -> Result<Value, String> {
    service.call_tool(name, &args).map_err(|err| err.to_string())
}

fn apply(service: &Service, plan: &Value) -> Result<Value, String> {
    tool(
        service,
        "apply_change_plan",
        json!({ "planId": plan["planId"] }),
    )
}

fn undo(service: &Service, change_set_id: &str) -> Result<Value, String> {
    tool(
        service,
        "undo_change_set",
        json!({ "changeSetId": change_set_id }),
    )
}

#[test]
fn audit_references_order_identity_and_delete_warnings() {
    let root = temp_root("audit");
    assert!(carre_core::paths::init_with(&root));
    carre_core::db::init().expect("init db");
    carre_core::license::save("WLD1661267808").expect("save test license");
    let project = harness::create_project("P01", "测试项目", "MCP data audit fixture").unwrap();
    let harness = harness::create(&project.id, "HX-0101", "发动机线束").unwrap();
    settings::set_writes_enabled(true).unwrap();
    let service = Service::new(PlatformCapabilities::for_platform(PlatformKind::Windows));

    // 一个接地点
    let plan = tool(
        &service,
        "plan_save_ground",
        json!({
            "projectId": project.id, "code": "G1", "place": "左前轮罩内螺柱",
            "kind": "车身搭铁", "mount": "螺栓搭铁"
        }),
    )
    .unwrap();
    let applied = apply(&service, &plan).unwrap();
    let ground_id = applied["result"]["groundId"].as_str().unwrap().to_string();

    // 三条保险丝，用来验证更新 / 删除撤销都不打乱数组顺序
    let mut fuse_ids = Vec::new();
    for (index, code) in ["F01", "F02", "F03"].iter().enumerate() {
        let plan = tool(
            &service,
            "plan_save_fuse",
            json!({
                "projectId": project.id, "code": code, "ratingMa": 10000,
                "kind": "片式", "upstream": "BAT", "slot": (index + 1).to_string()
            }),
        )
        .unwrap();
        let applied = apply(&service, &plan).unwrap();
        fuse_ids.push(applied["result"]["fuseId"].as_str().unwrap().to_string());
    }
    assert_eq!(
        harness::load_power(&project.id)
            .fuses
            .iter()
            .map(|f| f.id.clone())
            .collect::<Vec<_>>(),
        fuse_ids
    );

    // 一个带功能端口的器件
    let plan = tool(
        &service,
        "plan_create_device",
        json!({
            "projectId": project.id, "name": "测试传感器", "category": "传感器",
            "functional": {
                "kind": "sensor",
                "ports": [{ "id": "30", "role": "supply" }, { "id": "87", "role": "out" }]
            }
        }),
    )
    .unwrap();
    let applied = apply(&service, &plan).unwrap();
    let device_id = applied["result"]["deviceId"].as_str().unwrap().to_string();

    // 物理导线引用器件端口 + 接地点
    let wire_plan = tool(
        &service,
        "plan_create_wire",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "fromNode": format!("port:{device_id}:30"),
            "toNode": format!("gnd:{ground_id}")
        }),
    )
    .unwrap();
    apply(&service, &wire_plan).unwrap();

    // 删除仍被导线端口引用的功能端口 -> 应拦
    let bad = tool(
        &service,
        "plan_update_device",
        json!({
            "projectId": project.id, "deviceId": device_id,
            "functional": {
                "kind": "sensor",
                "ports": [{ "id": "87", "role": "out" }]
            }
        }),
    )
    .unwrap_err();
    assert!(bad.contains("VALIDATION_FAILED"), "{bad}");
    assert!(bad.contains("端口 30") || bad.contains("port"), "{bad}");

    // 删除被物理导线 port: 端点引用的器件 -> 应拦
    let blocked = tool(
        &service,
        "plan_delete_device",
        json!({ "projectId": project.id, "deviceId": device_id }),
    )
    .unwrap_err();
    assert!(blocked.contains("仍被引用"), "{blocked}");

    // 第二条物理导线引用保险丝端子 + 接地点
    let wire2_plan = tool(
        &service,
        "plan_create_wire",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "fromNode": format!("fuse:{}:OUT", fuse_ids[0]),
            "toNode": format!("gnd:{ground_id}")
        }),
    )
    .unwrap();
    apply(&service, &wire2_plan).unwrap();

    // 删除仍被物理导线端点引用的保险丝 / 接地点 -> 应拦
    let blocked = tool(
        &service,
        "plan_delete_fuse",
        json!({ "projectId": project.id, "fuseId": fuse_ids[0] }),
    )
    .unwrap_err();
    assert!(blocked.contains("物理导线端点引用"), "{blocked}");
    assert!(blocked.contains("保险丝 F01"), "{blocked}");
    let blocked = tool(
        &service,
        "plan_delete_ground",
        json!({ "projectId": project.id, "groundId": ground_id }),
    )
    .unwrap_err();
    assert!(blocked.contains("物理导线端点引用"), "{blocked}");
    assert!(blocked.contains("接地点 G1"), "{blocked}");

    // 更新中间那条保险丝：顺序保持不变
    let plan = tool(
        &service,
        "plan_save_fuse",
        json!({ "projectId": project.id, "fuseId": fuse_ids[1], "remark": "中间条" }),
    )
    .unwrap();
    apply(&service, &plan).unwrap();
    assert_eq!(
        harness::load_power(&project.id)
            .fuses
            .iter()
            .map(|f| f.id.clone())
            .collect::<Vec<_>>(),
        fuse_ids,
        "更新保险丝后不应把它挪到列表末尾"
    );
    // 删除中间那条再撤销：恢复到原位置，不能挪到末尾
    let plan = tool(
        &service,
        "plan_delete_fuse",
        json!({ "projectId": project.id, "fuseId": fuse_ids[1] }),
    )
    .unwrap();
    let deleted = apply(&service, &plan).unwrap();
    assert_eq!(
        harness::load_power(&project.id)
            .fuses
            .iter()
            .map(|f| f.id.clone())
            .collect::<Vec<_>>(),
        vec![fuse_ids[0].clone(), fuse_ids[2].clone()]
    );
    undo(&service, deleted["changeSetId"].as_str().unwrap()).unwrap();
    assert_eq!(
        harness::load_power(&project.id)
            .fuses
            .iter()
            .map(|f| f.id.clone())
            .collect::<Vec<_>>(),
        fuse_ids,
        "撤销删除后应回到原来的列表位置"
    );

    // 已有绑定问题的器件：只改位号不应把旧问题当新增问题
    let mut all = harness::load_devices(&project.id);
    let stale_device: harness::Device = serde_json::from_value(json!({
        "id": "d-9001", "tag": "OLD", "name": "坏绑定",
        "functional": {
            "kind": "fuse", "fuseId": "f-missing-9001",
            "ports": [{ "id": "30", "role": "in" }, { "id": "87", "role": "out" }]
        }
    }))
    .unwrap();
    all.push(stale_device);
    harness::save_devices(&project.id, &mut all).unwrap();
    let plan = tool(
        &service,
        "plan_update_device",
        json!({ "projectId": project.id, "deviceId": "d-9001", "tag": "NEW" }),
    )
    .unwrap();
    let applied = apply(&service, &plan).unwrap();
    assert_eq!(applied["result"]["tag"], "NEW");
    assert_eq!(
        harness::load_devices(&project.id)
            .iter()
            .find(|d| d.id == "d-9001")
            .unwrap()
            .tag,
        "NEW"
    );

    // 已有电源问题（保险丝指向不存在的配电盒）时，只改编号不应把旧问题当新增问题
    let mut power = harness::load_power(&project.id);
    let stale_fuse: harness::Fuse = serde_json::from_value(json!({
        "id": "f-9001", "code": "FOLD", "boxId": "box-missing-9001"
    }))
    .unwrap();
    power.fuses.push(stale_fuse);
    harness::save_power(&project.id, &mut power).unwrap();
    let plan = tool(
        &service,
        "plan_save_fuse",
        json!({ "projectId": project.id, "fuseId": "f-9001", "code": "FNEW" }),
    )
    .unwrap();
    let applied = apply(&service, &plan).unwrap();
    assert_eq!(applied["result"]["fuse"]["code"], "FNEW");

    // 接插件物料删除：被接插件型号引用时应在 warnings 里提示
    let plan = tool(
        &service,
        "plan_create_connector",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "code": "X01", "name": "测试插头", "cavities": 2, "model": "DJ-TEST-01"
        }),
    )
    .unwrap();
    apply(&service, &plan).unwrap();
    let plan = tool(
        &service,
        "plan_save_connector_part",
        json!({
            "code": "DJ-TEST-01", "kind": "护套", "group": "DJ", "name": "测试护套", "cavities": 2
        }),
    )
    .unwrap();
    apply(&service, &plan).unwrap();
    let plan = tool(
        &service,
        "plan_delete_connector_part",
        json!({ "code": "DJ-TEST-01" }),
    )
    .unwrap();
    let warnings = plan["validation"]["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|item| item.as_str().unwrap_or("").contains("引用")),
        "删除被接插件引用的接插件物料应给出 warning：{plan}"
    );

    // 自定义符号被器件引用时，删除预演也应提示
    let plan = tool(
        &service,
        "plan_save_symbol",
        json!({
            "id": "mcp-audit-symbol", "name": "审计符号",
            "elements": [{ "kind": "line", "x": 2, "y": 2, "x2": 2, "y2": 8 }]
        }),
    )
    .unwrap();
    apply(&service, &plan).unwrap();
    let plan = tool(
        &service,
        "plan_update_device",
        json!({ "projectId": project.id, "deviceId": device_id, "symbolId": "mcp-audit-symbol" }),
    )
    .unwrap();
    apply(&service, &plan).unwrap();
    let plan = tool(
        &service,
        "plan_delete_symbol",
        json!({ "id": "mcp-audit-symbol" }),
    )
    .unwrap();
    let warnings = plan["validation"]["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|item| item.as_str().unwrap_or("").contains("器件")),
        "删除被器件引用的符号应给出 warning：{plan}"
    );

    let _ = std::fs::remove_dir_all(&root);
}
