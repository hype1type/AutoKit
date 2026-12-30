use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

fn temp_root(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "autokit-mcp-{tag}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn doctor_fails_then_reads_initialized_project() {
    let root = temp_root("init");
    let doctor = Command::new(env!("CARGO_BIN_EXE_autokit-mcp"))
        .args(["--doctor", "--data-root"])
        .arg(&root)
        .output()
        .unwrap();
    assert_eq!(doctor.status.code(), Some(1));
    let info: Value = serde_json::from_slice(&doctor.stdout).unwrap();
    assert_eq!(info["ok"], false);
    assert_eq!(info["readOnly"], true);

    assert!(carre_core::paths::init_with(&root));
    carre_core::db::init().expect("init db");
    let project = carre_core::harness::create_project("P01", "测试项目", "MCP fixture").unwrap();
    let harness = carre_core::harness::create(&project.id, "HX-0101", "发动机线束").unwrap();

    let doctor = Command::new(env!("CARGO_BIN_EXE_autokit-mcp"))
        .args(["--doctor", "--data-root"])
        .arg(&root)
        .output()
        .unwrap();
    assert_eq!(doctor.status.code(), Some(0));
    let info: Value = serde_json::from_slice(&doctor.stdout).unwrap();
    assert_eq!(info["ok"], true);
    assert_eq!(info["readOnly"], true);
    let project_group = info["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["id"] == "project")
        .unwrap();
    assert_eq!(project_group["toolLabels"]["get_server_info"], "服务信息");

    let mut child = Command::new(env!("CARGO_BIN_EXE_autokit-mcp"))
        .arg("--data-root")
        .arg(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"list_projects","arguments":{{}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"list_harnesses","arguments":{{"projectId":"{}"}}}}}}"#,
            project.id
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"list_nodes","arguments":{{"projectId":"{}","harnessId":"{}"}}}}}}"#,
            project.id, harness.id
        )
        .unwrap();
        for id in [4, 5] {
            writeln!(
                stdin,
                r#"{{"jsonrpc":"2.0","id":{},"method":"tools/call","params":{{"name":"list_code_books","arguments":{{"kind":"terminal"}}}}}}"#,
                id
            )
            .unwrap();
        }
        let sweep = [
            ("get_server_info", "{}"),
            ("get_project_summary", &format!(r#"{{"projectId":"{}"}}"#, project.id)),
            ("get_harness_overview", &format!(r#"{{"projectId":"{}","harnessId":"{}"}}"#, project.id, harness.id)),
            ("check_harness", &format!(r#"{{"projectId":"{}","harnessId":"{}"}}"#, project.id, harness.id)),
            ("list_connectors", &format!(r#"{{"projectId":"{}","harnessId":"{}"}}"#, project.id, harness.id)),
            ("list_pins", &format!(r#"{{"projectId":"{}","harnessId":"{}"}}"#, project.id, harness.id)),
            ("list_wires", &format!(r#"{{"projectId":"{}","harnessId":"{}"}}"#, project.id, harness.id)),
            ("get_wire_bom", &format!(r#"{{"projectId":"{}","harnessId":"{}"}}"#, project.id, harness.id)),
            ("list_devices", &format!(r#"{{"projectId":"{}"}}"#, project.id)),
            ("list_logical_wires", &format!(r#"{{"projectId":"{}"}}"#, project.id)),
            ("get_power_summary", &format!(r#"{{"projectId":"{}"}}"#, project.id)),
            ("search_standard_parts", r#"{"query":"x"}"#),
            ("search_connector_parts", r#"{"query":""}"#),
            ("list_pages", "{}"),
            ("list_templates", "{}"),
        ];
        for (index, (name, args)) in sweep.into_iter().enumerate() {
            writeln!(
                stdin,
                r#"{{"jsonrpc":"2.0","id":{},"method":"tools/call","params":{{"name":"{}","arguments":{}}}}}"#,
                100 + index,
                name,
                args
            )
            .unwrap();
        }
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":200,"method":"resources/read","params":{{"uri":"autokit://projects"}}}}"#
        )
        .unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let lines: Vec<Value> = BufReader::new(output.stdout.as_slice())
        .lines()
        .map(|line| serde_json::from_str(&line.unwrap()).unwrap())
        .collect();
    assert_eq!(lines.len(), 21);
    let projects = &lines[0]["result"]["structuredContent"];
    assert_eq!(projects["total"], 1);
    assert_eq!(projects["items"][0]["code"], "P01");
    let harnesses = &lines[1]["result"]["structuredContent"];
    assert_eq!(harnesses["total"], 1);
    assert_eq!(harnesses["items"][0]["code"], "HX-0101");
    let nodes = &lines[2]["result"]["structuredContent"];
    assert_eq!(nodes["harnessId"], harness.id);
    assert_eq!(nodes["nodes"].as_array().unwrap().len(), 0);
    // 两次只读列代号册都必须为空：如果只读入口触发了 ensure_seeded，第二次会出现内置两册。
    assert_eq!(lines[3]["result"]["structuredContent"]["total"], 0);
    assert_eq!(lines[4]["result"]["structuredContent"]["total"], 0);
    for (index, line) in lines.iter().enumerate().skip(5).take(15) {
        assert_eq!(
            line["result"]["isError"],
            false,
            "sweep request {} failed: {}",
            index,
            line
        );
    }
    assert!(lines[20]["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains("P01"));
    let _ = std::fs::remove_dir_all(&root);
}
