use std::time::{SystemTime, UNIX_EPOCH};

use carre_core::harness::{self, Connector, Node};
use carre_core::platform::{PlatformCapabilities, PlatformKind};
use carre_mcp::{settings, Service};
use serde_json::{json, Value};

fn temp_root(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "autokit-mcp-design-{tag}-{}-{nanos}",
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
fn mcp_write_flow_covers_connector_pins_wires_and_logs_calls() {
    let root = temp_root("flow");
    assert!(carre_core::paths::init_with(&root));
    carre_core::db::init().expect("init db");
    carre_core::license::save("WLD1661267808").expect("save test license");
    let project = harness::create_project("P01", "测试项目", "MCP design write fixture").unwrap();
    let harness = harness::create(&project.id, "HX-0101", "发动机线束").unwrap();

    // 放一个并接点，后面把导线终点切到节点用
    let mut loaded = harness::load_in(&project.id, &harness.id).unwrap();
    loaded.nodes.push(Node {
        id: "n-0001".to_string(),
        kind: "并接点".to_string(),
        connector: String::new(),
        name: "J1".to_string(),
        remark: String::new(),
        coord: String::new(),
    });
    harness::save(&project.id, &loaded).unwrap();

    settings::set_writes_enabled(true).unwrap();
    let service = Service::new(PlatformCapabilities::for_platform(PlatformKind::Windows));

    // 1) 新增接插件：预览不落盘，提交后接插件 + 2 个空置孔一起落盘
    let before_fp = harness::load_in(&project.id, &harness.id)
        .unwrap()
        .content_fingerprint();
    let plan = tool(
        &service,
        "plan_create_connector",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "name": "电源插头", "role": "插头", "model": "DT04-2P", "cavities": 2,
            "remark": "MCP 新增", "sheets": ["HX-0101-00/1"]
        }),
    )
    .unwrap();
    assert_eq!(plan["status"], "planned");
    assert_eq!(
        harness::load_in(&project.id, &harness.id).unwrap().connectors.len(),
        0,
        "预览不能落盘"
    );
    assert_eq!(
        harness::load_in(&project.id, &harness.id)
            .unwrap()
            .content_fingerprint(),
        before_fp
    );
    let applied = apply(&service, &plan);
    let connector_a = applied["result"]["id"].as_str().unwrap().to_string();
    assert_eq!(applied["result"]["code"], "HX-010101");
    assert_eq!(applied["result"]["cavities"], 2);
    let saved = harness::load_in(&project.id, &harness.id).unwrap();
    let conn = saved.connector(&connector_a).unwrap().clone();
    assert_eq!(conn.name, "电源插头");
    assert_eq!(conn.role, "插头");
    let pins = saved.load_pins(&connector_a);
    let config = pins.active_config();
    assert_eq!(pins.pins(&config).len(), 2);
    assert!(pins.pins(&config).iter().all(|p| p.state == "空置"));

    // 第二个接插件用于导线终点
    let plan = tool(
        &service,
        "plan_create_connector",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "name": "负载插座", "role": "插座", "cavities": 2
        }),
    )
    .unwrap();
    let connector_b = apply(&service, &plan)["result"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        harness::load_in(&project.id, &harness.id).unwrap().connector(&connector_b).unwrap().code,
        "HX-010102"
    );

    // 2) 修改接插件（改名 / 备注），编号重复被拦
    let plan = tool(
        &service,
        "plan_update_connector",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "connectorId": connector_a, "name": "主电源插头", "remark": "改过"
        }),
    )
    .unwrap();
    let applied = apply(&service, &plan);
    assert_eq!(applied["result"]["name"], "主电源插头");
    let dup = tool(
        &service,
        "plan_update_connector",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "connectorId": connector_b, "code": "HX-010101"
        }),
    )
    .unwrap_err();
    assert!(dup.contains("VALIDATION_FAILED"), "{dup}");

    // 3) 修改孔位：已用 / 信号 / 描述来源 / 线径；非法状态和中悬空保险丝被拦
    let bad_state = tool(
        &service,
        "plan_update_pin",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "connectorId": connector_a, "pin": "1", "state": "used"
        }),
    )
    .unwrap_err();
    assert!(bad_state.contains("INVALID_ARGS"), "{bad_state}");

    let plan = tool(
        &service,
        "plan_update_pin",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "connectorId": connector_a, "pin": "1",
            "state": "已用", "signal": "KL30", "desc": "蓄电池常电", "wireMm2": 0.75
        }),
    )
    .unwrap();
    assert_eq!(plan["result"]["pin"]["state"], "已用");
    assert_eq!(plan["result"]["pin"]["wireGauge"], 75);
    assert_eq!(plan["result"]["pin"]["descSource"], "手动");
    let applied = apply(&service, &plan);
    assert_eq!(applied["result"]["pin"]["signal"], "KL30");
    let saved = harness::load_in(&project.id, &harness.id).unwrap();
    let pins = saved.load_pins(&connector_a);
    let pin1 = pins.pins(&pins.active_config())[0].clone();
    assert_eq!(pin1.state, "已用");
    assert_eq!(pin1.signal, "KL30");
    assert_eq!(pin1.desc, "蓄电池常电");
    assert_eq!(pin1.desc_src, "手动");
    assert_eq!(pin1.wire, Some(75));

    let bad_fuse = tool(
        &service,
        "plan_update_pin",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "connectorId": connector_a, "pin": "1", "fuse": "f-9999"
        }),
    )
    .unwrap_err();
    assert!(bad_fuse.contains("VALIDATION_FAILED"), "{bad_fuse}");
    assert!(bad_fuse.contains("f-9999"), "{bad_fuse}");

    // 孔 2 也标为已用，第二接插件两个孔标已用，便于接导线
    for (cid, pin, signal) in [
        (&connector_a, "2", "GND"),
        (&connector_b, "1", "LOAD1"),
        (&connector_b, "2", "LOAD2"),
    ] {
        let plan = tool(
            &service,
            "plan_update_pin",
            json!({
                "projectId": project.id, "harnessId": harness.id,
                "connectorId": cid, "pin": pin, "state": "已用", "signal": signal
            }),
        )
        .unwrap();
        apply(&service, &plan);
    }

    // 4) 缩孔裁到已用孔 -> 拒绝
    let shrink = tool(
        &service,
        "plan_update_connector",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "connectorId": connector_a, "cavities": 1
        }),
    )
    .unwrap_err();
    assert!(shrink.contains("VALIDATION_FAILED"), "{shrink}");
    assert!(shrink.contains("不能随缩孔裁掉"), "{shrink}");

    // 5) 新增孔位：已有孔位表的接插件不能重复新增；没有孔位表的接插件会初始化后写入
    let dup_pin = tool(
        &service,
        "plan_add_pin",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "connectorId": connector_a, "pin": "1", "state": "已用", "signal": "X"
        }),
    )
    .unwrap_err();
    assert!(dup_pin.contains("VALIDATION_FAILED"), "{dup_pin}");

    let mut raw = harness::load_in(&project.id, &harness.id).unwrap();
    let connector_c = raw
        .add_connector(Connector {
            name: "无孔位表接插件".into(),
            cavities: 2,
            role: "插头".into(),
            ..Default::default()
        })
        .id;
    harness::save(&project.id, &raw).unwrap();
    let plan = tool(
        &service,
        "plan_add_pin",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "connectorId": connector_c, "pin": "2",
            "state": "已用", "signal": "IGN"
        }),
    )
    .unwrap();
    assert_eq!(plan["diff"]["initializedTable"], true);
    apply(&service, &plan);
    let saved = harness::load_in(&project.id, &harness.id).unwrap();
    let pins_c = saved.load_pins(&connector_c);
    let table_c = pins_c.pins(&pins_c.active_config());
    assert_eq!(table_c.len(), 2);
    assert_eq!(table_c[0].state, "空置");
    assert_eq!(table_c[1].signal, "IGN");

    // 6) 新增导线：自动线号 / 线径 / 长度来源；重复线号与长度无来源被拦
    let plan = tool(
        &service,
        "plan_create_wire",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "fromConnectorId": connector_a, "fromPin": "1",
            "toConnectorId": connector_b, "toPin": "1",
            "wireMm2": 0.35, "color": "红", "lengthMm": 1200, "lengthSource": "计算",
            "remark": "MCP 新建"
        }),
    )
    .unwrap();
    assert_eq!(plan["result"]["wireNo"], "W0001");
    assert_eq!(plan["result"]["wireGauge"], 35);
    let applied = apply(&service, &plan);
    let create_wire_change = applied["changeSetId"].as_str().unwrap().to_string();
    let wire_id = applied["result"]["id"].as_str().unwrap().to_string();
    assert_eq!(wire_id, "w-0001");
    assert_eq!(applied["result"]["from"]["connectorId"], connector_a);
    assert_eq!(applied["result"]["to"]["pin"], "1");

    let dup_wire = tool(
        &service,
        "plan_create_wire",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "wireNo": "W0001",
            "fromConnectorId": connector_a, "fromPin": "1",
            "toConnectorId": connector_b, "toPin": "2"
        }),
    )
    .unwrap_err();
    assert!(dup_wire.contains("VALIDATION_FAILED"), "{dup_wire}");
    assert!(dup_wire.contains("W0001"), "{dup_wire}");

    let no_source = tool(
        &service,
        "plan_create_wire",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "fromConnectorId": connector_a, "fromPin": "1",
            "toConnectorId": connector_b, "toPin": "2",
            "lengthMm": 300
        }),
    )
    .unwrap_err();
    assert!(no_source.contains("INVALID_ARGS"), "{no_source}");

    // 7) 修改导线：先改终点到并接点（清掉接插件字段），再清空长度
    let bad_seg = tool(
        &service,
        "plan_update_wire",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "wireId": wire_id, "segments": ["s-9999"]
        }),
    )
    .unwrap_err();
    assert!(bad_seg.contains("VALIDATION_FAILED"), "{bad_seg}");
    assert!(bad_seg.contains("s-9999"), "{bad_seg}");

    let conflict = tool(
        &service,
        "plan_update_wire",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "wireId": wire_id, "toNode": "n-0001"
        }),
    )
    .unwrap_err();
    assert!(conflict.contains("VALIDATION_FAILED"), "{conflict}");
    assert!(conflict.contains("同时指了节点和接插件孔"), "{conflict}");

    let plan = tool(
        &service,
        "plan_update_wire",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "wireId": wire_id, "toConnectorId": null, "toPin": null, "toNode": "n-0001"
        }),
    )
    .unwrap();
    assert_eq!(plan["diff"]["before"]["to"]["connectorId"], connector_b);
    assert_eq!(plan["diff"]["after"]["to"]["node"], "n-0001");
    let applied = apply(&service, &plan);
    let move_change = applied["changeSetId"].as_str().unwrap().to_string();
    assert_eq!(applied["result"]["to"]["isNodeEndpoint"], true);

    let plan = tool(
        &service,
        "plan_update_wire",
        json!({
            "projectId": project.id, "harnessId": harness.id,
            "wireId": wire_id, "lengthMm": null
        }),
    )
    .unwrap();
    assert_eq!(plan["result"]["lengthMm"], Value::Null);
    assert_eq!(plan["result"]["lengthSource"], "");
    let applied = apply(&service, &plan);
    assert_eq!(applied["result"]["lengthMm"], Value::Null);
    let clear_change = applied["changeSetId"].as_str().unwrap().to_string();

    // 8) 变更记录带修改结果与 diff；应用日志能查到 MCP 调用和写入结果
    let changes = tool(&service, "list_change_sets", json!({ "harnessId": harness.id })).unwrap();
    let latest = &changes["items"][0];
    assert_eq!(latest["summary"], "修改导线 W0001：lengthMm / lengthSource");
    assert_eq!(latest["result"]["wireNo"], "W0001");
    assert_eq!(latest["diff"]["after"]["lengthMm"], Value::Null);
    assert!(latest["result"].is_object());
    assert!(latest["diff"].is_object());

    let log_dir = root.join("carre").join("logs");
    let log_text = std::fs::read_dir(&log_dir)
        .unwrap()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with("app-") && name.ends_with(".log"))
        })
        .map(|entry| std::fs::read_to_string(entry.path()).unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(log_text.contains("[MCP] tool=plan_create_connector ok=true"), "缺少规划日志");
    assert!(log_text.contains("[MCP] tool=apply_change_plan ok=true"), "缺少提交日志");
    assert!(log_text.contains("changeSetId"), "日志应记录变更集结果");
    assert!(log_text.contains("outcome={"), "日志应记录写入结果/差异");
    assert!(log_text.contains("[MCP] tool=plan_update_pin ok=false"), "失败调用也要留痕");

    // 带敏感字段的未知参数不落原文
    tool(&service, "list_projects", json!({ "accessToken": "secret-token-123" })).unwrap();
    let log_text = std::fs::read_to_string(
        log_dir.join(format!(
            "app-{}.log",
            chrono::Local::now().format("%Y-%m-%d")
        )),
    )
    .unwrap();
    assert!(log_text.contains("\"accessToken\":\"***\""));
    assert!(!log_text.contains("secret-token-123"));

    // 9) 撤销必须按栈顺序：先撤最新一次长度清空，再撤终点修改；跨变更撤销被拒绝
    let conflict_undo =
        tool(&service, "undo_change_set", json!({ "changeSetId": move_change })).unwrap_err();
    assert!(conflict_undo.contains("UNDO_CONFLICT"), "{conflict_undo}");
    let undone = tool(&service, "undo_change_set", json!({ "changeSetId": clear_change })).unwrap();
    assert_eq!(undone["status"], "undone");
    let after_clear_undo = harness::load_in(&project.id, &harness.id).unwrap();
    let wire = after_clear_undo
        .load_wires()
        .into_iter()
        .find(|w| w.id == wire_id)
        .unwrap();
    assert_eq!(wire.length_mm, Some(1200));
    assert_eq!(wire.length_src, "计算");
    assert_eq!(wire.to_node, "n-0001");

    let undone = tool(&service, "undo_change_set", json!({ "changeSetId": move_change })).unwrap();
    assert_eq!(undone["status"], "undone");
    assert_eq!(undone["changeSet"]["diff"]["after"]["to"]["node"], "n-0001");
    let restored = harness::load_in(&project.id, &harness.id).unwrap();
    let wire = restored.load_wires().into_iter().find(|w| w.id == wire_id).unwrap();
    assert_eq!(wire.to_connector, connector_b);
    assert_eq!(wire.to_node, "");

    // 撤销新增导线（按栈回到新增前），导线表清空
    let undone = tool(
        &service,
        "undo_change_set",
        json!({ "changeSetId": create_wire_change }),
    )
    .unwrap();
    assert_eq!(undone["status"], "undone");
    assert!(harness::load_in(&project.id, &harness.id).unwrap().load_wires().is_empty());

    // 10) 另一个线束验证缩孔 / 撤销缩孔 / 撤销新建接插件：接插件和孔位一起消失
    let harness2 = harness::create(&project.id, "HX-0201", "撤销线束").unwrap();
    let plan = tool(
        &service,
        "plan_create_connector",
        json!({
            "projectId": project.id, "harnessId": harness2.id,
            "name": "临时插头", "cavities": 3
        }),
    )
    .unwrap();
    let applied = apply(&service, &plan);
    let temp_id = applied["result"]["id"].as_str().unwrap().to_string();
    let create_change = applied["changeSetId"].as_str().unwrap().to_string();
    assert_eq!(
        harness::load_in(&project.id, &harness2.id)
            .unwrap()
            .connectors
            .len(),
        1
    );
    let shrink_plan = tool(
        &service,
        "plan_update_connector",
        json!({
            "projectId": project.id, "harnessId": harness2.id,
            "connectorId": temp_id, "cavities": 2
        }),
    )
    .unwrap();
    let shrink_applied = apply(&service, &shrink_plan);
    let shrink_change = shrink_applied["changeSetId"].as_str().unwrap().to_string();
    let shrunk = harness::load_in(&project.id, &harness2.id).unwrap();
    assert_eq!(shrunk.connector(&temp_id).unwrap().cavities, 2);
    assert_eq!(
        shrunk.load_pins(&temp_id).pins(&"标准".to_string()).len(),
        2
    );
    // 先撤缩孔、再撤新建
    tool(&service, "undo_change_set", json!({ "changeSetId": shrink_change })).unwrap();
    let regrown = harness::load_in(&project.id, &harness2.id).unwrap();
    assert_eq!(regrown.load_pins(&temp_id).pins(&"标准".to_string()).len(), 3);
    tool(&service, "undo_change_set", json!({ "changeSetId": create_change })).unwrap();
    let restored2 = harness::load_in(&project.id, &harness2.id).unwrap();
    assert!(restored2.connectors.is_empty());
    assert!(restored2.load_pins(&temp_id).pins(&harness::PinSet::DEFAULT_CONFIG.to_string()).is_empty());

    // 11) 设备引用 / 图页格式校验
    let bad_sheet = tool(
        &service,
        "plan_create_connector",
        json!({
            "projectId": project.id, "harnessId": harness2.id,
            "name": "图页错", "cavities": 1, "sheets": ["/1"]
        }),
    )
    .unwrap_err();
    assert!(bad_sheet.contains("VALIDATION_FAILED"), "{bad_sheet}");
    let bad_device = tool(
        &service,
        "plan_create_connector",
        json!({
            "projectId": project.id, "harnessId": harness2.id,
            "name": "器件错", "cavities": 1, "deviceId": "d-9999"
        }),
    )
    .unwrap_err();
    assert!(bad_device.contains("VALIDATION_FAILED"), "{bad_device}");

    let final_log = std::fs::read_to_string(
        log_dir.join(format!(
            "app-{}.log",
            chrono::Local::now().format("%Y-%m-%d")
        )),
    )
    .unwrap();
    assert!(final_log.contains("[MCP] tool=undo_change_set ok=true"), "撤销调用也要留痕");
    assert!(final_log.contains("\"changeSet\""), "撤销日志应包含恢复后的变更集结果");

    let _ = std::fs::remove_dir_all(&root);
}
