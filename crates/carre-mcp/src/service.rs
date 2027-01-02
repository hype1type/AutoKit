//! MCP 服务核心：平台能力过滤、工具分发、资源读取与服务器信息。
//! 默认只读；用户开启受控写入后才暴露 `write` 分组工具。

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

use carre_core::platform::PlatformCapabilities;
use serde_json::{json, Value};

use crate::tools::{self, GROUPS};
use crate::{
    connector_online, harness_tools, library_tools, page_tools, power_tools, settings, write_tools,
    SERVER_NAME, SERVER_VERSION,
};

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

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new("VALIDATION_FAILED", message)
    }
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

/// 进程内 MCP 写入状态：待提交计划与已提交计划的幂等缓存（持久化记录在磁盘 `carre/config/mcp/changes.json`）。
#[derive(Default)]
pub struct WriteState {
    pub(crate) plans: HashMap<String, crate::write_tools::PendingPlan>,
    pub(crate) applied: HashMap<String, Value>,
}

pub struct Service {
    caps: PlatformCapabilities,
    write_state: Mutex<WriteState>,
}

impl Service {
    pub fn new(caps: PlatformCapabilities) -> Self {
        Self {
            caps,
            write_state: Mutex::new(WriteState::default()),
        }
    }

    pub fn caps(&self) -> &PlatformCapabilities {
        &self.caps
    }

    pub fn writes_enabled(&self) -> bool {
        settings::writes_enabled()
    }

    pub fn tools(&self) -> Vec<tools::ToolDef> {
        tools::visible_tools(&self.caps, self.writes_enabled())
    }

    pub fn ensure_db(&self) -> Result<(), ServiceError> {
        carre_core::db::check_ready_readonly().map_err(ServiceError::data_not_ready)
    }

    pub fn server_info(&self) -> Value {
        let db_check = carre_core::db::check_ready_readonly();
        let writes_enabled = self.writes_enabled();
        let visible = tools::visible_tools(&self.caps, writes_enabled);
        let groups: Vec<Value> = GROUPS
            .iter()
            .map(|group| {
                let group_tools: Vec<&tools::ToolDef> = visible
                    .iter()
                    .filter(|tool| tool.group == group.id)
                    .collect();
                let names: Vec<&str> = group_tools.iter().map(|tool| tool.name).collect();
                let labels: serde_json::Map<String, Value> = group_tools
                    .iter()
                    .map(|tool| (tool.name.to_string(), Value::String(tool.label.to_string())))
                    .collect();
                let available = if group.requires_data_tools {
                    self.caps.data_tools
                } else if group.requires_write {
                    writes_enabled
                } else {
                    true
                };
                json!({
                    "id": group.id,
                    "label": group.label,
                    "available": available,
                    "requiresDataTools": group.requires_data_tools,
                    "requiresWrite": group.requires_write,
                    "tools": names,
                    "toolLabels": labels,
                })
            })
            .collect();
        let platform = serde_json::to_value(self.caps.platform).unwrap_or(Value::Null);
        json!({
            "name": SERVER_NAME,
            "version": SERVER_VERSION,
            "readOnly": !writes_enabled,
            "writeEnabled": writes_enabled,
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
        let started = std::time::Instant::now();
        let result = self.dispatch_tool(name, args);
        crate::mcp_log::record_call(name, args, &result, started.elapsed().as_millis());
        result
    }

    fn dispatch_tool(&self, name: &str, args: &Value) -> Result<Value, ServiceError> {
        let writes_enabled = self.writes_enabled();
        if !tools::tool_allowed(&self.caps, writes_enabled, name) {
            let known = tools::all_tools().iter().any(|tool| tool.name == name);
            if known {
                let group = tools::group_of(name);
                if group.is_some_and(|g| g.requires_write) && !writes_enabled {
                    let hint = if carre_core::license::status().ok {
                        "请到 AutoKit「设置 → MCP 接入」开启受控写入"
                    } else {
                        "本机尚未完成注册或注册码无效，只读模式下不能写入；请先到「设置 → 注册」完成注册，再到「设置 → MCP 接入」开启受控写入"
                    };
                    return Err(ServiceError::capability(format!(
                        "工具 {name} 属于受控写入分组，当前未开启；{hint}"
                    )));
                }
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
        if tools::group_of(name).is_some_and(|group| group.requires_write) {
            let mut state = self
                .write_state
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            return write_tools::call(name, args, &mut state);
        }
        if matches!(
            name,
            "lookup_dj_connector_part" | "lookup_amp_connector_part"
        ) {
            return connector_online::call(name, args);
        }
        if matches!(
            name,
            "get_power_allocation" | "get_ground_allocation" | "get_power_calc"
        ) {
            return power_tools::call(name, args);
        }
        if name.starts_with("search_")
            || matches!(
                name,
                "lookup_standard_part"
                    | "list_symbols"
                    | "get_symbol"
                    | "list_code_books"
                    | "get_code_book"
            )
        {
            return library_tools::call(name, args);
        }
        harness_tools::call(name, args)
    }

    pub fn list_resources(&self) -> Vec<Value> {
        let mut out = vec![json!({
            "uri": "autokit://server/info",
            "name": "AutoKit MCP 服务信息",
            "description": "平台、访问模式（只读 / 受控写入）、数据根、schema 版本与能力分组。",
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
