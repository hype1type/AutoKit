//! MCP / JSON-RPC 2.0 方法分发与 stdio 传输。
//!
//! 实现 MCP 基础方法：`initialize`、`ping`、`tools/list`、`tools/call`、
//! `resources/list`、`resources/read`。stdio 的 stdout 只写
//! JSON-RPC 帧（每行一条紧凑 JSON），诊断日志一律走 stderr，避免污染客户端。

use std::io::{self, BufRead, Write};

use serde_json::{json, Value};

use crate::service::ServiceError;
use crate::tools;
use crate::{Service, SERVER_NAME, SERVER_VERSION};

const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2024-11-05", "2025-03-26", "2025-06-18"];
const DEFAULT_PROTOCOL_VERSION: &str = "2025-03-26";

fn response_ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn response_err(id: Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut error = json!({ "code": code, "message": message });
    if let Some(data) = data {
        error["data"] = data;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": error })
}

fn initialize_result(params: &Value) -> Value {
    let requested = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or(DEFAULT_PROTOCOL_VERSION);
    let version = if SUPPORTED_PROTOCOL_VERSIONS.contains(&requested) {
        requested
    } else {
        DEFAULT_PROTOCOL_VERSION
    };
    json!({
        "protocolVersion": version,
        "capabilities": {
            "tools": { "listChanged": false },
            "resources": { "subscribe": false, "listChanged": false }
        },
        "serverInfo": {
            "name": SERVER_NAME,
            "version": SERVER_VERSION
        },
        "instructions": "AutoKit 汽车工具箱 MCP 服务。先用 list_projects 获取 projectId，再用 list_harnesses 获取 harnessId。默认只读；在 AutoKit 设置 → MCP 接入开启受控写入后，才会提供 plan_* / apply_change_plan / undo_change_set 等写入工具，写入需先生成计划再提交。Android 端不提供 Windows 专属的数据模板/数据页工具。"
    })
}

fn tools_list(service: &Service) -> Value {
    let tools: Vec<Value> = service
        .tools()
        .into_iter()
        .map(|tool| {
            let mutating = tools::is_mutating_tool(tool.name);
            let requires_write = tools::group_of(tool.name).is_some_and(|group| group.requires_write);
            json!({
                "name": tool.name,
                "description": tool.description,
                "inputSchema": tool.schema,
                "annotations": {
                    "readOnlyHint": !mutating,
                    "destructiveHint": mutating,
                    "idempotentHint": !requires_write,
                    "openWorldHint": false
                }
            })
        })
        .collect();
    json!({ "tools": tools })
}

fn tool_error_result(err: &ServiceError) -> Value {
    json!({
        "content": [{
            "type": "text",
            "text": format!("[{}] {}", err.code, err.message)
        }],
        "structuredContent": {
            "error": { "code": err.code, "message": err.message }
        },
        "isError": true
    })
}

fn tool_ok_result(value: Value) -> Value {
    let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": value,
        "isError": false
    })
}

fn call_tool(service: &Service, params: &Value) -> Result<Value, ServiceError> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| ServiceError::invalid("tools/call 缺少工具名 name"))?;
    let empty = json!({});
    let arguments = params.get("arguments").unwrap_or(&empty);
    if !arguments.is_object() && !arguments.is_null() {
        return Err(ServiceError::invalid("tools/call 的 arguments 必须是对象"));
    }
    service.call_tool(name, arguments)
}

fn dispatch(service: &Service, method: &str, params: &Value) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => Ok(initialize_result(params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(tools_list(service)),
        "tools/call" => match call_tool(service, params) {
            Ok(value) => Ok(tool_ok_result(value)),
            Err(err) => Ok(tool_error_result(&err)),
        },
        "resources/list" => Ok(json!({ "resources": service.list_resources() })),
        "resources/read" => {
            let uri = params
                .get("uri")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|uri| !uri.is_empty())
                .ok_or_else(|| (-32602, "resources/read 缺少 uri".to_string()))?;
            match service.read_resource(uri) {
                Ok(value) => Ok(value),
                Err(err) => Err((-32002, err.to_string())),
            }
        }
        "prompts/list" | "logging/setLevel" => Err((-32601, format!("Method not found: {method}"))),
        other => Err((-32601, format!("Method not found: {other}"))),
    }
}

/// 处理一条 JSON-RPC 消息；通知（没有 `id`）返回 `None`（不写响应）。
pub fn handle_message(service: &Service, message: &Value) -> Option<Value> {
    let Some(object) = message.as_object() else {
        return Some(response_err(
            Value::Null,
            -32600,
            "Invalid Request: message must be a JSON object",
            None,
        ));
    };
    let id = object.get("id").cloned();
    let Some(method) = object.get("method").and_then(Value::as_str) else {
        if id.is_none() {
            return None;
        }
        return Some(response_err(
            id.unwrap_or(Value::Null),
            -32600,
            "Invalid Request: missing method",
            None,
        ));
    };
    let params = object.get("params").cloned().unwrap_or_else(|| json!({}));
    if id.is_none() {
        // notifications/initialized / cancelled 等通知一律静默处理。
        return None;
    }
    let id = id.unwrap_or(Value::Null);
    match dispatch(service, method, &params) {
        Ok(result) => Some(response_ok(id, result)),
        Err((code, message)) => Some(response_err(id, code, &message, None)),
    }
}

/// 逐行读取 stdio 的 JSON-RPC 消息，写回一行一条响应。
pub fn serve_stdio<R: BufRead, W: Write>(
    service: &Service,
    mut reader: R,
    mut writer: W,
) -> io::Result<()> {
    let mut line = String::new();
    loop {
        line.clear();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(trimmed) {
            Ok(message) => handle_message(service, &message),
            Err(err) => Some(response_err(
                Value::Null,
                -32700,
                &format!("Parse error: {err}"),
                None,
            )),
        };
        if let Some(response) = response {
            serde_json::to_writer(&mut writer, &response)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use carre_core::platform::{PlatformCapabilities, PlatformKind};

    fn test_service() -> Service {
        Service::new(PlatformCapabilities::for_platform(PlatformKind::Windows))
    }

    #[test]
    fn initialize_negotiates_protocol_version() {
        let service = test_service();
        let response = handle_message(
            &service,
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } }),
        )
        .expect("response");
        assert_eq!(response["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(response["result"]["serverInfo"]["name"], SERVER_NAME);
        assert_eq!(response["result"]["capabilities"]["tools"]["listChanged"], false);
    }

    #[test]
    fn notifications_get_no_response() {
        let service = test_service();
        assert!(handle_message(
            &service,
            &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
        )
        .is_none());
    }

    #[test]
    fn android_tool_call_for_windows_only_tool_is_capability_error() {
        let service = Service::new(PlatformCapabilities::for_platform(PlatformKind::Android));
        let response = handle_message(
            &service,
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "list_templates", "arguments": {} } }),
        )
        .expect("response");
        assert_eq!(response["result"]["isError"], true);
        assert_eq!(
            response["result"]["structuredContent"]["error"]["code"],
            "CAPABILITY_UNAVAILABLE"
        );
    }

    #[test]
    fn tools_list_filters_by_platform() {
        let windows = tools_list(&test_service());
        let android = tools_list(&Service::new(PlatformCapabilities::for_platform(
            PlatformKind::Android,
        )));
        let names = |value: &Value| -> Vec<String> {
            value["tools"]
                .as_array()
                .unwrap()
                .iter()
                .map(|tool| tool["name"].as_str().unwrap().to_string())
                .collect()
        };
        assert!(names(&windows).contains(&"list_templates".to_string()));
        assert!(!names(&android).contains(&"list_templates".to_string()));
        assert!(names(&android).contains(&"search_standard_parts".to_string()));
    }

    #[test]
    fn stdio_emits_one_json_line_per_request_and_ignores_notifications() {
        let service = test_service();
        let input = concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n",
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n"
        );
        let mut output = Vec::new();
        serve_stdio(&service, input.as_bytes(), &mut output).expect("serve");
        let text = String::from_utf8(output).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("\"id\":1"));
        assert!(lines[1].contains("\"id\":2"));
    }
}
