use std::time::{SystemTime, UNIX_EPOCH};

use carre_core::harness::{self, Node};
use carre_core::platform::{PlatformCapabilities, PlatformKind};
use carre_mcp::{handle_message, settings, Service};
use serde_json::{json, Value};

fn temp_root(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "autokit-mcp-write-{tag}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tool(service: &Service, name: &str, args: Value) -> Result<Value, String> {
    service.call_tool(name, &args).map_err(|err| err.to_string())
}

#[test]
fn write_flow_requires_opt_in_and_supports_plan_apply_undo() {
    let root = temp_root("flow");
    assert!(carre_core::paths::init_with(&root));
    carre_core::db::init().expect("init db");
    // MCP 受控写入与业务命令共用注册只读闸门：测试数据根写入万能注册码。
    carre_core::license::save("WLD1661267808").expect("save test license");
    let project = harness::create_project("P01", "测试项目", "MCP write fixture").unwrap();
    let harness = harness::create(&project.id, "HX-0101", "发动机线束").unwrap();

    // 给走向树放一个根节点（只有一个节点时连通性校验通过）
    let mut loaded = harness::load_in(&project.id, &harness.id).unwrap();
    loaded.nodes.push(Node {
        id: "n-0001".to_string(),
        kind: "分支点".to_string(),
        connector: String::new(),
        name: "根节点".to_string(),
        remark: String::new(),
        coord: String::new(),
    });
    loaded.node_seq = 1;
    harness::save(&project.id, &loaded).unwrap();

    let caps = PlatformCapabilities::for_platform(PlatformKind::Windows);
    let service = Service::new(caps);

    // 默认只读：写入工具不可见，直接调用被拒
    let info = service.server_info();
    assert_eq!(info["readOnly"], true);
    assert_eq!(info["writeEnabled"], false);
    assert_eq!(info["toolCount"], 34);
    assert!(tool(&service, "plan_update_harness", json!({
        "projectId": project.id, "harnessId": harness.id, "name": "新名称"
    }))
    .unwrap_err()
    .contains("CAPABILITY_UNAVAILABLE"));

    // 开关和变更记录必须落在数据根的 carre/config 下，才能随整库备份且不污染数据根
    assert_eq!(
        settings::settings_path(),
        root.join("carre").join("config").join("mcp").join("settings.json")
    );
    assert_eq!(
        settings::changes_path(),
        root.join("carre").join("config").join("mcp").join("changes.json")
    );
    assert!(!root.join("mcp").exists());

    // 开启受控写入
    settings::set_writes_enabled(true).unwrap();
    let info = service.server_info();
    assert_eq!(info["readOnly"], false);
    assert_eq!(info["writeEnabled"], true);
    assert_eq!(info["toolCount"], 68);
    let listed = handle_message(
        &service,
        &json!({ "jsonrpc": "2.0", "id": 99, "method": "tools/list" }),
    )
    .expect("tools/list");
    let annotations = |name: &str| {
        listed["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == name)
            .and_then(|tool| tool.get("annotations"))
            .cloned()
            .unwrap()
    };
    assert_eq!(annotations("plan_update_harness")["readOnlyHint"], true);
    assert_eq!(annotations("plan_update_harness")["destructiveHint"], false);
    assert_eq!(annotations("plan_update_harness")["idempotentHint"], false);
    assert_eq!(annotations("apply_change_plan")["readOnlyHint"], false);
    assert_eq!(annotations("apply_change_plan")["destructiveHint"], true);
    assert_eq!(annotations("undo_change_set")["destructiveHint"], true);

    // 注册失效时即使开关文件仍为 true，也立刻按只读处理
    carre_core::license::save("INVALID-CODE").unwrap();
    let invalid = service.server_info();
    assert_eq!(invalid["readOnly"], true);
    assert_eq!(invalid["writeEnabled"], false);
    assert_eq!(invalid["toolCount"], 34);
    assert!(tool(&service, "list_change_sets", json!({}))
        .unwrap_err()
        .contains("CAPABILITY_UNAVAILABLE"));
    carre_core::license::save("WLD1661267808").unwrap();
    assert_eq!(service.server_info()["toolCount"], 68);

    // 1) 修改线束信息：预览不落盘，提交后生效，重复提交幂等，撤销恢复
    let plan = tool(&service, "plan_update_harness", json!({
        "projectId": project.id, "harnessId": harness.id, "name": "改名线束", "remark": "MCP 修改", "note": "测试"
    }))
    .unwrap();
    assert_eq!(plan["status"], "planned");
    assert_eq!(harness::load_in(&project.id, &harness.id).unwrap().name, "发动机线束");
    assert_eq!(tool(&service, "list_change_sets", json!({})).unwrap()["total"], 0);

    let applied = tool(&service, "apply_change_plan", json!({ "planId": plan["planId"] })).unwrap();
    assert_eq!(applied["status"], "applied");
    let change_id = applied["changeSetId"].as_str().unwrap().to_string();
    let saved = harness::load_in(&project.id, &harness.id).unwrap();
    assert_eq!(saved.name, "改名线束");
    assert_eq!(saved.remark, "MCP 修改");

    // 同一 plan 重复提交返回同一变更集，不重复写入
    let again = tool(&service, "apply_change_plan", json!({ "planId": plan["planId"] })).unwrap();
    assert_eq!(again["changeSetId"], change_id);
    assert_eq!(tool(&service, "list_change_sets", json!({})).unwrap()["total"], 1);

    // 2) 新增节点 + 分支段（原子）
    let plan = tool(&service, "plan_add_tree_node", json!({
        "projectId": project.id, "harnessId": harness.id,
        "parentNodeId": "n-0001", "kind": "分支点", "name": "分支A",
        "lengthMm": 1200, "lengthSrc": "实测", "dir": "上"
    }))
    .unwrap();
    let applied = tool(&service, "apply_change_plan", json!({ "planId": plan["planId"] })).unwrap();
    let node_id = applied["result"]["nodeId"].as_str().unwrap().to_string();
    let segment_id = applied["result"]["segmentId"].as_str().unwrap().to_string();
    let saved = harness::load_in(&project.id, &harness.id).unwrap();
    assert!(saved.nodes.iter().any(|n| n.id == node_id && n.name == "分支A"));
    let seg = saved.segments.iter().find(|s| s.id == segment_id).unwrap();
    assert_eq!(seg.from, "n-0001");
    assert_eq!(seg.to, node_id);
    assert_eq!(seg.length_mm, Some(1200));
    assert_eq!(seg.length_src, "实测");
    assert_eq!(seg.dir, "上");

    // 3) 修改分支段长度 + 撤销
    let plan = tool(&service, "plan_update_tree_segment", json!({
        "projectId": project.id, "harnessId": harness.id,
        "segmentId": segment_id, "lengthMm": 1500, "lengthSrc": "计算"
    }))
    .unwrap();
    assert_eq!(plan["diff"]["before"]["lengthMm"], 1200);
    assert_eq!(plan["diff"]["after"]["lengthMm"], 1500);
    let applied = tool(&service, "apply_change_plan", json!({ "planId": plan["planId"] })).unwrap();
    let segment_change = applied["changeSetId"].as_str().unwrap().to_string();
    let saved = harness::load_in(&project.id, &harness.id).unwrap();
    assert_eq!(
        saved.segments.iter().find(|s| s.id == segment_id).unwrap().length_mm,
        Some(1500)
    );
    let undone = tool(&service, "undo_change_set", json!({ "changeSetId": segment_change })).unwrap();
    assert_eq!(undone["status"], "undone");
    let restored = harness::load_in(&project.id, &harness.id).unwrap();
    let seg = restored.segments.iter().find(|s| s.id == segment_id).unwrap();
    assert_eq!(seg.length_mm, Some(1200));
    assert_eq!(seg.length_src, "实测");

    // 4) 预览后数据被外部修改 -> STALE_PLAN
    let plan = tool(&service, "plan_update_tree_node", json!({
        "projectId": project.id, "harnessId": harness.id, "nodeId": node_id, "remark": "预览时的备注"
    }))
    .unwrap();
    let mut external = harness::load_in(&project.id, &harness.id).unwrap();
    external.remark = "外部改动".to_string();
    harness::save(&project.id, &external).unwrap();
    let stale = tool(&service, "apply_change_plan", json!({ "planId": plan["planId"] })).unwrap_err();
    assert!(stale.contains("STALE_PLAN"), "{stale}");

    // 5) 新建线束（自动编号）+ 撤销新建
    let plan = tool(&service, "plan_create_harness", json!({
        "projectId": project.id, "name": "新建线束", "remark": "自动编号"
    }))
    .unwrap();
    let applied = tool(&service, "apply_change_plan", json!({ "planId": plan["planId"] })).unwrap();
    let new_harness_id = applied["result"]["harnessId"].as_str().unwrap().to_string();
    assert_eq!(applied["result"]["code"], "HX-0001");
    assert_eq!(harness::load_in(&project.id, &new_harness_id).unwrap().remark, "自动编号");
    let create_change = applied["changeSetId"].as_str().unwrap().to_string();
    tool(&service, "undo_change_set", json!({ "changeSetId": create_change })).unwrap();
    assert!(harness::load_in(&project.id, &new_harness_id).is_err());

    // 6) 非法参数 / 校验失败
    let bad = tool(&service, "plan_add_tree_node", json!({
        "projectId": project.id, "harnessId": harness.id,
        "parentNodeId": "n-0001", "kind": "分支点", "lengthMm": 500
    }))
    .unwrap_err();
    assert!(bad.contains("INVALID_ARGS"), "{bad}");

    // 7) 撤销冲突：写入后又有人改了数据 -> 拒绝覆盖
    let plan = tool(&service, "plan_update_tree_node", json!({
        "projectId": project.id, "harnessId": harness.id, "nodeId": node_id, "remark": "撤销冲突测试"
    }))
    .unwrap();
    let applied = tool(&service, "apply_change_plan", json!({ "planId": plan["planId"] })).unwrap();
    let change_id = applied["changeSetId"].as_str().unwrap().to_string();
    let mut edited = harness::load_in(&project.id, &harness.id).unwrap();
    edited.nodes.iter_mut().find(|n| n.id == node_id).unwrap().remark = "外部又改了一次".to_string();
    harness::save(&project.id, &edited).unwrap();
    let conflict = tool(&service, "undo_change_set", json!({ "changeSetId": change_id })).unwrap_err();
    assert!(conflict.contains("UNDO_CONFLICT"), "{conflict}");

    // 8) 填了长度却清空来源 -> 校验失败，且不落盘
    let before = harness::load_in(&project.id, &harness.id).unwrap();
    let bad = tool(&service, "plan_update_tree_segment", json!({
        "projectId": project.id, "harnessId": harness.id,
        "segmentId": segment_id, "lengthMm": 1800, "lengthSrc": null
    }))
    .unwrap_err();
    assert!(bad.contains("VALIDATION_FAILED"), "{bad}");
    let after = harness::load_in(&project.id, &harness.id).unwrap();
    assert_eq!(before.content_fingerprint(), after.content_fingerprint());

    let _ = std::fs::remove_dir_all(&root);
}

