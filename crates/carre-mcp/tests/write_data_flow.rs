use std::time::{SystemTime, UNIX_EPOCH};

use carre_core::connector_library::ConnectorLibrary;
use carre_core::harness;
use carre_core::platform::{PlatformCapabilities, PlatformKind};
use carre_core::symbol_library::SymbolLibrary;
use carre_core::terminal;
use carre_mcp::{settings, Service};
use serde_json::{json, Value};

fn temp_root(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "autokit-mcp-data-{tag}-{}-{nanos}",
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
fn mcp_data_write_covers_devices_power_libraries_and_undo() {
    let root = temp_root("flow");
    assert!(carre_core::paths::init_with(&root));
    carre_core::db::init().expect("init db");
    carre_core::license::save("WLD1661267808").expect("save test license");
    let project = harness::create_project("P01", "测试项目", "MCP data write fixture").unwrap();
    let _harness = harness::create(&project.id, "HX-0101", "发动机线束").unwrap();

    settings::set_writes_enabled(true).unwrap();
    let service = Service::new(PlatformCapabilities::for_platform(PlatformKind::Windows));

    // 1) 电源：配电盒 + 保险丝 + 接地点
    let box_plan = tool(
        &service,
        "plan_save_box",
        json!({
            "projectId": project.id, "code": "IP-1", "name": "仪表板保险丝盒",
            "slotCount": 10, "feeds": [{ "code": "BAT", "upstream": "BAT" }]
        }),
    )
    .unwrap();
    assert_eq!(box_plan["status"], "planned");
    assert!(harness::load_power(&project.id).boxes.is_empty(), "预览不能落盘");
    let box_applied = apply(&service, &box_plan).unwrap();
    let box_id = box_applied["result"]["boxId"].as_str().unwrap().to_string();
    assert_eq!(harness::load_power(&project.id).boxes.len(), 1);

    let fuse_plan = tool(
        &service,
        "plan_save_fuse",
        json!({
            "projectId": project.id, "code": "F01", "ratingMa": 15000,
            "kind": "片式", "upstream": "BAT", "boxId": box_id, "feed": "BAT", "slot": "1"
        }),
    )
    .unwrap();
    let fuse_applied = apply(&service, &fuse_plan).unwrap();
    let fuse_id = fuse_applied["result"]["fuseId"].as_str().unwrap().to_string();
    let power = harness::load_power(&project.id);
    assert_eq!(power.fuses.len(), 1);
    assert_eq!(power.fuses[0].rating_ma, Some(15000));

    // 修改保险丝 + 撤销
    let fuse_update = tool(
        &service,
        "plan_save_fuse",
        json!({ "projectId": project.id, "fuseId": fuse_id, "remark": "改备注" }),
    )
    .unwrap();
    let fuse_update_applied = apply(&service, &fuse_update).unwrap();
    let update_change_id = fuse_update_applied["changeSetId"].as_str().unwrap().to_string();
    assert_eq!(harness::load_power(&project.id).fuses[0].remark, "改备注");
    // 预览后数据被再次修改，旧计划提交应判过期
    let stale_plan = tool(
        &service,
        "plan_save_fuse",
        json!({ "projectId": project.id, "fuseId": fuse_id, "place": "IP-2" }),
    )
    .unwrap();
    let second_update = tool(
        &service,
        "plan_save_fuse",
        json!({ "projectId": project.id, "fuseId": fuse_id, "remark": "第二次修改" }),
    )
    .unwrap();
    apply(&service, &second_update).unwrap();
    let stale_error = apply(&service, &stale_plan).unwrap_err();
    assert!(stale_error.contains("STALE_PLAN"), "{stale_error}");
    // 第一次修改之后又有修改，撤销第一次应冲突
    let undo_error = undo(&service, &update_change_id).unwrap_err();
    assert!(undo_error.contains("UNDO_CONFLICT"), "{undo_error}");

    let ground_plan = tool(
        &service,
        "plan_save_ground",
        json!({
            "projectId": project.id, "code": "G1", "place": "左前轮罩内螺柱",
            "kind": "车身搭铁", "mount": "螺栓搭铁"
        }),
    )
    .unwrap();
    let ground_applied = apply(&service, &ground_plan).unwrap();
    let ground_id = ground_applied["result"]["groundId"].as_str().unwrap().to_string();
    assert_eq!(harness::load_power(&project.id).grounds.len(), 1);

    // 2) 器件：绑定保险丝与接地点的器件
    let fuse_device_plan = tool(
        &service,
        "plan_create_device",
        json!({
            "projectId": project.id, "name": "主保险", "category": "电源",
            "functional": {
                "kind": "fuse", "fuseId": fuse_id,
                "ports": [{ "id": "30", "role": "in" }, { "id": "87", "role": "out" }]
            }
        }),
    )
    .unwrap();
    let fuse_device = apply(&service, &fuse_device_plan).unwrap();
    let fuse_device_id = fuse_device["result"]["deviceId"].as_str().unwrap().to_string();
    assert_eq!(harness::load_devices(&project.id).len(), 1);

    let ground_device_plan = tool(
        &service,
        "plan_create_device",
        json!({
            "projectId": project.id, "name": "车身搭铁", "category": "接地",
            "functional": {
                "kind": "ground", "groundId": ground_id,
                "ports": [{ "id": "1", "role": "ground" }]
            }
        }),
    )
    .unwrap();
    let ground_device = apply(&service, &ground_device_plan).unwrap();
    let ground_device_id = ground_device["result"]["deviceId"].as_str().unwrap().to_string();

    // 仍被器件绑定：删除保险丝 / 接地点应被拒绝
    let blocked = tool(
        &service,
        "plan_delete_fuse",
        json!({ "projectId": project.id, "fuseId": fuse_id }),
    )
    .unwrap_err();
    assert!(blocked.contains("被器件") || blocked.contains("绑定"), "{blocked}");
    let blocked = tool(
        &service,
        "plan_delete_ground",
        json!({ "projectId": project.id, "groundId": ground_id }),
    )
    .unwrap_err();
    assert!(blocked.contains("被器件") || blocked.contains("绑定"), "{blocked}");

    // 修改器件 + 撤销
    let device_update = tool(
        &service,
        "plan_update_device",
        json!({ "projectId": project.id, "deviceId": fuse_device_id, "name": "主保险丝2" }),
    )
    .unwrap();
    let device_update_applied = apply(&service, &device_update).unwrap();
    assert!(harness::load_devices(&project.id)
        .iter()
        .any(|d| d.id == fuse_device_id && d.name == "主保险丝2"));
    undo(&service, device_update_applied["changeSetId"].as_str().unwrap()).unwrap();
    assert_eq!(
        harness::load_devices(&project.id)
            .iter()
            .find(|d| d.id == fuse_device_id)
            .unwrap()
            .name,
        "主保险"
    );

    // 删除器件（两个都可以直接删）
    for id in [&fuse_device_id, &ground_device_id] {
        let plan = tool(
            &service,
            "plan_delete_device",
            json!({ "projectId": project.id, "deviceId": id }),
        )
        .unwrap();
        apply(&service, &plan).unwrap();
    }
    assert!(harness::load_devices(&project.id).is_empty());

    // 删除保险丝、接地点，再撤销删除接地点
    let plan = tool(
        &service,
        "plan_delete_fuse",
        json!({ "projectId": project.id, "fuseId": fuse_id }),
    )
    .unwrap();
    apply(&service, &plan).unwrap();
    assert!(harness::load_power(&project.id).fuses.is_empty());
    let plan = tool(
        &service,
        "plan_delete_ground",
        json!({ "projectId": project.id, "groundId": ground_id }),
    )
    .unwrap();
    let ground_deleted = apply(&service, &plan).unwrap();
    assert!(harness::load_power(&project.id).grounds.is_empty());
    undo(&service, ground_deleted["changeSetId"].as_str().unwrap()).unwrap();
    assert_eq!(harness::load_power(&project.id).grounds.len(), 1);

    // 3) 代号册：新增 / 修改 / 撤销 / 切换当前 / 删除 / 撤销
    let original_current = terminal::current_id();
    let plan = tool(
        &service,
        "plan_save_code_book",
        json!({
            "kind": "terminal", "name": "MCP 测试端子册",
            "entries": [{ "代号": "T1", "名称": "测试端子" }]
        }),
    )
    .unwrap();
    assert!(terminal::list_readonly().unwrap().iter().all(|b| b.name != "MCP 测试端子册"));
    let applied = apply(&service, &plan).unwrap();
    let book_id = applied["result"]["id"].as_str().unwrap().to_string();
    assert_eq!(applied["result"]["entryCount"], 1);
    let book_value = serde_json::to_value(terminal::load_readonly(&book_id).unwrap()).unwrap();
    assert_eq!(book_value["名称"], "MCP 测试端子册");

    let plan = tool(
        &service,
        "plan_save_code_book",
        json!({
            "kind": "terminal", "id": book_id, "name": "MCP 测试端子册2",
            "entries": [{ "代号": "T1", "名称": "测试端子" }, { "代号": "t1", "名称": "重复" }, { "代号": "T2", "名称": "二号" }]
        }),
    )
    .unwrap();
    assert_eq!(plan["validation"]["warnings"].as_array().unwrap().len(), 1);
    let applied = apply(&service, &plan).unwrap();
    assert_eq!(applied["result"]["entryCount"], 2);
    undo(&service, applied["changeSetId"].as_str().unwrap()).unwrap();
    assert_eq!(terminal::load_readonly(&book_id).unwrap().entries.len(), 1);
    assert_eq!(terminal::load_readonly(&book_id).unwrap().name, "MCP 测试端子册");

    let plan = tool(
        &service,
        "plan_set_current_code_book",
        json!({ "kind": "terminal", "id": book_id }),
    )
    .unwrap();
    let current_applied = apply(&service, &plan).unwrap();
    assert_eq!(terminal::current_id(), book_id);
    // 当前册不能删除
    let err = tool(
        &service,
        "plan_delete_code_book",
        json!({ "kind": "terminal", "id": book_id }),
    )
    .unwrap_err();
    assert!(err.contains("正在用"), "{err}");
    undo(&service, current_applied["changeSetId"].as_str().unwrap()).unwrap();
    assert_eq!(terminal::current_id(), original_current);

    let plan = tool(
        &service,
        "plan_delete_code_book",
        json!({ "kind": "terminal", "id": book_id }),
    )
    .unwrap();
    let deleted = apply(&service, &plan).unwrap();
    assert!(terminal::load_readonly(&book_id).is_err());
    undo(&service, deleted["changeSetId"].as_str().unwrap()).unwrap();
    assert_eq!(terminal::load_readonly(&book_id).unwrap().entries.len(), 1);

    // 4) 符号库：新增 / 修改 / 删除 / 撤销
    let plan = tool(
        &service,
        "plan_save_symbol",
        json!({
            "id": "mcp-test-fuse", "name": "MCP 测试保险丝",
            "elements": [{ "kind": "line", "x": 2, "y": 2, "x2": 2, "y2": 8 }],
            "pins": [{ "code": "1", "name": "IN" }]
        }),
    )
    .unwrap();
    let applied = apply(&service, &plan).unwrap();
    assert_eq!(applied["result"]["symbol"]["id"], "mcp-test-fuse");
    assert!(SymbolLibrary::load_default().get("mcp-test-fuse").is_some());

    let plan = tool(
        &service,
        "plan_save_symbol",
        json!({ "id": "mcp-test-fuse", "name": "MCP 测试保险丝2" }),
    )
    .unwrap();
    let applied = apply(&service, &plan).unwrap();
    assert_eq!(
        SymbolLibrary::load_default().get("mcp-test-fuse").unwrap().name,
        "MCP 测试保险丝2"
    );
    undo(&service, applied["changeSetId"].as_str().unwrap()).unwrap();
    assert_eq!(
        SymbolLibrary::load_default().get("mcp-test-fuse").unwrap().name,
        "MCP 测试保险丝"
    );

    let plan = tool(
        &service,
        "plan_delete_symbol",
        json!({ "id": "mcp-test-fuse" }),
    )
    .unwrap();
    let deleted = apply(&service, &plan).unwrap();
    assert!(SymbolLibrary::load_default().get("mcp-test-fuse").is_none());
    undo(&service, deleted["changeSetId"].as_str().unwrap()).unwrap();
    assert!(SymbolLibrary::load_default().get("mcp-test-fuse").is_some());

    // 5) 接插件库：新增 / 修改 / 删除 / 撤销
    let plan = tool(
        &service,
        "plan_save_housing",
        json!({
            "code": "DJ7021-6.3-21", "group": "DJ",
            "name": "2孔护套", "series": "6.3", "cavities": 2
        }),
    )
    .unwrap();
    let applied = apply(&service, &plan).unwrap();
    assert_eq!(applied["result"]["part"]["code"], "DJ7021-6.3-21");
    let part = ConnectorLibrary::load_default().get("DJ7021-6.3-21").cloned().unwrap();
    assert_eq!(part.cavities(), Some(2));

    let plan = tool(
        &service,
        "plan_save_housing",
        json!({ "code": "DJ7021-6.3-21", "name": "2孔护套B" }),
    )
    .unwrap();
    let applied = apply(&service, &plan).unwrap();
    assert_eq!(
        ConnectorLibrary::load_default().get("DJ7021-6.3-21").unwrap().name,
        "2孔护套B"
    );
    undo(&service, applied["changeSetId"].as_str().unwrap()).unwrap();
    assert_eq!(
        ConnectorLibrary::load_default().get("DJ7021-6.3-21").unwrap().name,
        "2孔护套"
    );

    // 按类别拆分的写入工具：跨类别字段直接拒绝，必填规格缺失直接拒绝
    let bad_housing = tool(
        &service,
        "plan_save_housing",
        json!({
            "code": "DJ7021-X", "group": "DJ", "series": "6.3",
            "cavities": 2, "wireMin": 35
        }),
    );
    assert!(bad_housing.is_err(), "护套不接受 wireMin");
    let err = bad_housing.unwrap_err();
    assert!(err.contains("不使用字段 wireMin"), "{err}");

    let bad_terminal = tool(
        &service,
        "plan_save_terminal",
        json!({
            "code": "DJ621-6.3", "group": "DJ",
            "name": "片形插座端子", "series": "6.3", "gender": "插座"
        }),
    );
    assert!(bad_terminal.is_err(), "端子缺线径下限应拒绝");
    let err = bad_terminal.unwrap_err();
    assert!(err.contains("线径下限"), "{err}");

    let terminal_plan = tool(
        &service,
        "plan_save_terminal",
        json!({
            "code": "DJ621-6.3", "group": "DJ",
            "name": "片形插座端子", "series": "6.3", "gender": "插座",
            "wireMin": 35, "wireMax": 150, "ratedCurrentMa": 20000,
            "fits": ["DJ7021-6.3-21"]
        }),
    )
    .unwrap();
    let terminal_applied = apply(&service, &terminal_plan).unwrap();
    assert_eq!(terminal_applied["result"]["part"]["kind"], "端子");
    // 提交成功后落跨进程通知文件：宿主据此刷新缓存并通知页面
    let notice = |action: &str, id: &Value| {
        let doc: Value =
            serde_json::from_str(&std::fs::read_to_string(settings::notice_path()).unwrap()).unwrap();
        let events = doc["events"].as_array().unwrap();
        let last = events.last().unwrap();
        assert_eq!(last["action"], action);
        assert_eq!(last["scope"], "connector_library");
        assert_eq!(last["changeSetId"], *id);
        assert_eq!(last["projectId"], "");
        doc["seq"].as_u64().unwrap()
    };
    let seq_after_apply = notice("applied", &terminal_applied["changeSetId"]);
    let terminal_part = ConnectorLibrary::load_default()
        .get("DJ621-6.3")
        .cloned()
        .unwrap();
    assert_eq!(terminal_part.kind().as_str(), "端子");
    assert_eq!(terminal_part.wire_lo(), Some(35));
    assert_eq!(terminal_part.wire_hi(), Some(150));
    assert_eq!(terminal_part.rated_current_ma(), Some(20000));
    assert_eq!(terminal_part.series, "6.3");
    assert_eq!(terminal_part.cavities(), None);

    // 用错类别工具修改已有件号要拒绝，不能用护套工具改端子
    let wrong_kind = tool(
        &service,
        "plan_save_housing",
        json!({ "code": "DJ621-6.3", "name": "误改" }),
    );
    assert!(wrong_kind.is_err(), "护套工具不能改端子");
    assert!(wrong_kind.unwrap_err().contains("不能用"));

    // 防水栓/盲堵：密封栓写线径、盲堵不接受孔数
    let seal_plan = tool(
        &service,
        "plan_save_seal",
        json!({
            "code": "DJ-SEAL-1", "group": "DJ",
            "name": "单线防水栓", "series": "6.3", "wireMin": 50, "wireMax": 75
        }),
    )
    .unwrap();
    apply(&service, &seal_plan).unwrap();
    let seal = ConnectorLibrary::load_default().get("DJ-SEAL-1").cloned().unwrap();
    assert_eq!(seal.kind().as_str(), "防水栓");
    assert_eq!(seal.wire_lo(), Some(50));
    assert_eq!(seal.cavities(), None);
    let bad_seal = tool(
        &service,
        "plan_save_seal",
        json!({ "code": "DJ-SEAL-2", "group": "DJ", "series": "6.3", "wireMin": 50, "cavities": 2 }),
    );
    assert!(bad_seal.is_err(), "防水栓不接受 cavities");

    let plug_plan = tool(
        &service,
        "plan_save_plug",
        json!({
            "code": "DJ-PLUG-1", "group": "DJ",
            "name": "盲堵", "series": "6.3", "fits": ["DJ7021-6.3-21"]
        }),
    )
    .unwrap();
    apply(&service, &plug_plan).unwrap();
    let plug = ConnectorLibrary::load_default().get("DJ-PLUG-1").cloned().unwrap();
    assert_eq!(plug.kind().as_str(), "盲堵");
    assert_eq!(plug.fits(), vec!["DJ7021-6.3-21"]);
    let bad_plug = tool(
        &service,
        "plan_save_plug",
        json!({ "code": "DJ-PLUG-2", "group": "DJ", "series": "6.3", "wireMin": 50 }),
    );
    assert!(bad_plug.is_err(), "盲堵不接受 wireMin");

    // 查询结构：公共字段 + 按类别的 spec + issues
    let page = tool(
        &service,
        "search_connector_parts",
        json!({ "query": "DJ621-6.3", "kind": "端子" }),
    )
    .unwrap();
    let rows = page["items"].as_array().unwrap();
    let row = rows.iter().find(|row| row["code"] == "DJ621-6.3").unwrap();
    assert_eq!(row["kind"], "端子");
    assert_eq!(row["spec"]["wireMin"], 35);
    assert_eq!(row["spec"]["wireMax"], 150);
    assert_eq!(row["spec"]["ratedCurrentMa"], 20000);
    assert_eq!(row["spec"]["fits"], json!(["DJ7021-6.3-21"]));
    assert!(row["issues"].as_array().unwrap().is_empty());
    assert!(row["spec"].get("cavities").is_none());
    let housing_page = tool(
        &service,
        "search_connector_parts",
        json!({ "query": "DJ7021-6.3-21", "kind": "护套" }),
    )
    .unwrap();
    let housing_row = housing_page["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["code"] == "DJ7021-6.3-21")
        .unwrap();
    assert_eq!(housing_row["spec"]["cavities"], 2);
    assert_eq!(housing_row["spec"]["series"], Value::Null, "spec 只放类别专属字段");
    assert!(housing_row["spec"].get("wireMin").is_none());

    let plan = tool(
        &service,
        "plan_delete_connector_part",
        json!({ "code": "DJ7021-6.3-21" }),
    )
    .unwrap();
    let deleted = apply(&service, &plan).unwrap();
    assert!(ConnectorLibrary::load_default().get("DJ7021-6.3-21").is_none());
    undo(&service, deleted["changeSetId"].as_str().unwrap()).unwrap();
    assert!(ConnectorLibrary::load_default().get("DJ7021-6.3-21").is_some());
    let seq_after_undo = notice("undone", &deleted["changeSetId"]);
    assert!(seq_after_undo > seq_after_apply);

    // 变更记录里包含这些对象级快照
    let sets = tool(&service, "list_change_sets", json!({ "limit": 200 })).unwrap();
    assert!(sets["total"].as_u64().unwrap() > 10);
}
