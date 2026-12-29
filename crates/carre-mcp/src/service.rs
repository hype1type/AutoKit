//! 只读 MCP 服务核心：平台能力过滤、工具分发、资源读取与服务器信息。

use std::fmt;

use carre_core::platform::PlatformCapabilities;
use serde_json::{json, Value};

use crate::tools::{self, GROUPS};
use crate::{harness_tools, library_tools, page_tools, READ_ONLY, SERVER_NAME, SERVER_VERSION};

#[derive(Debug, Clone)]
pub struct ServiceError {
    pub code: &'static str,
    pub message: String,
}

impl ServiceError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("INVALID_ARGS", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("NOT_FOUND", message)
    }

    pub fn capability(message: impl Into<String>) -> Self {
        Self::new("CAPABILITY_UNAVAILABLE", message)
    }

    pub fn data_not_ready(message: impl Into<String>) -> Self {
        Self::new("DATA_NOT_READY", message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new("INTERNAL_ERROR", message)
    }
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

pub struct Service {
    caps: PlatformCapabilities,
}

impl Service {
    pub fn new(caps: PlatformCapabilities) -> Self {
        Self { caps }
    }

    pub fn caps(&self) -> &PlatformCapabilities {
        &self.caps
    }

    pub fn tools(&self) -> Vec<tools::ToolDef> {
        tools::visible_tools(&self.caps)
    }

    pub fn ensure_db(&self) -> Result<(), ServiceError> {
        carre_core::db::check_ready_readonly().map_err(ServiceError::data_not_ready)
    }

    pub fn server_info(&self) -> Value {
        let db_check = carre_core::db::check_ready_readonly();
        let visible = self.tools();
        let groups: Vec<Value> = GROUPS
            .iter()
            .map(|group| {
                let names: Vec<&str> = visible
                    .iter()
                    .filter(|tool| tool.group == group.id)
                    .map(|tool| tool.name)
                    .collect();
                let available = if group.requires_data_tools {
                    self.caps.data_tools
                } else {
                    true
                };
                json!({
                    "id": group.id,
                    "label": group.label,
                    "available": available,
                    "requiresDataTools": group.requires_data_tools,
                    "tools": names,
                })
            })
            .collect();
        let platform = serde_json::to_value(self.caps.platform).unwrap_or(Value::Null);
        json!({
            "name": SERVER_NAME,
            "version": SERVER_VERSION,
            "readOnly": READ_ONLY,
            "platform": platform,
            "capabilities": self.caps,
            "dataRoot": carre_core::paths::base_dir().display().to_string(),
            "database": {
                "path": carre_core::db::db_file().display().to_string(),
                "schemaVersion": carre_core::db::SCHEMA_VERSION,
                "readyForReadOnly": db_check.is_ok(),
                "message": db_check.err().unwrap_or_default(),
            },
            "toolCount": visible.len(),
            "groups": groups,
        })
    }

    pub fn call_tool(&self, name: &str, args: &Value) -> Result<Value, ServiceError> {
        if !tools::tool_allowed(&self.caps, name) {
            let known = tools::all_tools().iter().any(|tool| tool.name == name);
            if known {
                return Err(ServiceError::capability(format!(
                    "当前平台不提供工具 {name}（仅 Windows 数据工具能力可用）"
                )));
            }
            return Err(ServiceError::new("TOOL_NOT_FOUND", format!("未知工具：{name}")));
        }
        if name == "get_server_info" {
            return Ok(self.server_info());
        }
        if matches!(
            name,
            "list_templates"
                | "get_template"
                | "list_pages"
                | "get_page"
                | "list_page_entries"
                | "get_page_entry"
        ) {
            return page_tools::call(name, args);
        }
        self.ensure_db()?;
        if name.starts_with("search_") || name.starts_with("list_code_books") || name.starts_with("get_code_book") {
            return library_tools::call(name, args);
        }
        harness_tools::call(name, args)
    }

    pub fn list_resources(&self) -> Vec<Value> {
        let mut out = vec![json!({
            "uri": "autokit://server/info",
            "name": "AutoKit MCP 服务信息",
            "description": "平台、只读状态、数据根、schema 版本与能力分组。",
            "mimeType": "application/json",
        })];
        if self.ensure_db().is_err() {
            return out;
        }
        out.push(json!({
            "uri": "autokit://projects",
            "name": "线束项目列表",
            "description": "所有线束项目（id、代号、名称、备注、建立日期）。",
            "mimeType": "application/json",
        }));
        if let Ok(value) = harness_tools::call("list_projects", &json!({})) {
            if let Some(items) = value.get("items").and_then(Value::as_array) {
                for item in items {
                    let Some(id) = item.get("id").and_then(Value::as_str) else {
                        continue;
                    };
                    let label = item
                        .get("label")
                        .and_then(Value::as_str)
                        .unwrap_or(id);
                    out.push(json!({
                        "uri": format!("autokit://projects/{id}/summary"),
                        "name": format!("项目概览：{label}"),
                        "description": "单项目线束、器件、电源与完成度概览。",
                        "mimeType": "application/json",
                    }));
                }
            }
        }
        out
    }

    pub fn read_resource(&self, uri: &str) -> Result<Value, ServiceError> {
        let trimmed = uri.trim().trim_end_matches('/');
        let value = if trimmed == "autokit://server/info" {
            self.server_info()
        } else if trimmed == "autokit://projects" {
            self.call_tool("list_projects", &json!({}))?
        } else if let Some(rest) = trimmed.strip_prefix("autokit://projects/") {
            let Some(id) = rest.strip_suffix("/summary") else {
                return Err(ServiceError::not_found(format!("未知资源：{uri}")));
            };
            if id.is_empty() || id.contains('/') {
                return Err(ServiceError::not_found(format!("未知资源：{uri}")));
            }
            self.call_tool("get_project_summary", &json!({ "projectId": id }))?
        } else {
            return Err(ServiceError::not_found(format!("未知资源：{uri}")));
        };
        let text = serde_json::to_string_pretty(&value)
            .map_err(|e| ServiceError::internal(format!("资源序列化失败：{e}")))?;
        Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "application/json",
                "text": text,
            }]
        }))
    }
}
