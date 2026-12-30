//! MCP 调用日志：写入应用现有的 `carre/logs/app-YYYY-MM-DD.log`。
//!
//! 设置页「最近日志」读的就是这个目录，所以把每次 MCP 工具调用（含参数摘要、
//! 成功/失败、耗时，以及写入类工具的结果摘要）记在这里，用户不需要额外翻
//! MCP 自己的输出窗口。写入失败绝不影响工具返回。

use std::fs::{self, OpenOptions};
use std::io::Write;

use serde_json::Value;

use crate::ServiceError;

const MAX_ARGS_CHARS: usize = 600;
const MAX_OUTCOME_CHARS: usize = 1800;
const MAX_MESSAGE_CHARS: usize = 600;

/// 记一条非工具调用事件（例如服务启动）。失败静默。
pub fn record_event(level: &str, text: &str) {
    write_line(level, text);
}

/// 记一次工具调用。`args` 只保留字段摘要，敏感字段会被打码。
pub fn record_call(
    tool: &str,
    args: &Value,
    result: &Result<Value, ServiceError>,
    duration_ms: u128,
) {
    let args_summary = summarize_args(args);
    let project = str_field(args, "projectId").unwrap_or_else(|| "-".into());
    let harness = str_field(args, "harnessId").unwrap_or_else(|| "-".into());
    let (level, ok, outcome) = match result {
        Ok(value) => ("INFO", true, summarize_result(tool, value)),
        Err(err) => (
            "WARN",
            false,
            format!(
                "errorCode={} message={}",
                err.code,
                sanitize(&shorten(&err.message, MAX_MESSAGE_CHARS))
            ),
        ),
    };
    let line = format!(
        "[MCP] tool={tool} ok={ok} project={project} harness={harness} durationMs={duration_ms} args={args_summary} outcome={outcome}"
    );
    write_line(level, &line);
}

fn write_line(level: &str, text: &str) {
    let dir = carre_core::paths::logs_dir();
    write_line_in(&dir, level, text);
}

fn write_line_in(dir: &std::path::Path, level: &str, text: &str) {
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let now = chrono::Local::now();
    let path = dir.join(format!("app-{}.log", now.format("%Y-%m-%d")));
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    // 与 carre-tauri/src/logging.rs 的格式保持一致：[HH:MM:SS.mmm] LEVEL  正文
    let body = sanitize(text);
    let _ = writeln!(file, "[{}] {level:<5} {body}", now.format("%H:%M:%S%.3f"));
}

fn str_field(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| sanitize(&shorten(s, 80)))
}

fn summarize_args(args: &Value) -> String {
    let safe = redact(args);
    let text = serde_json::to_string(&safe).unwrap_or_else(|_| "{}".into());
    shorten(&sanitize(&text), MAX_ARGS_CHARS)
}

/// 递归把 token / 密钥类字段打码，避免日志泄漏访问令牌。
fn redact(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, item) in map {
                let lower = key.to_ascii_lowercase();
                if lower.contains("token")
                    || lower.contains("secret")
                    || lower.contains("password")
                    || lower.contains("authorization")
                    || lower.contains("apikey")
                    || lower.contains("api_key")
                {
                    out.insert(key.clone(), Value::String("***".into()));
                } else {
                    out.insert(key.clone(), redact(item));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(redact).collect()),
        other => other.clone(),
    }
}

fn summarize_result(tool: &str, value: &Value) -> String {
    if is_write_tool(tool) {
        // 写入类结果保留可核对的关键字段：状态、计划/变更集 id、摘要、修改结果与差异。
        let mut picked = serde_json::Map::new();
        if let Some(obj) = value.as_object() {
            for key in [
                "status",
                "planId",
                "tool",
                "changeSetId",
                "summary",
                "error",
                "validation",
                "result",
                "diff",
                "changeSet",
                "undo",
                "harnessId",
            ] {
                if let Some(item) = obj.get(key) {
                    picked.insert(key.to_string(), item.clone());
                }
            }
            if let Some(impact) = obj.get("impact").filter(|value| value.is_object()) {
                picked.insert(
                    "impactCounts".into(),
                    serde_json::json!({
                        "newIssues": impact
                            .get("newIssues")
                            .and_then(Value::as_array)
                            .map(Vec::len)
                            .unwrap_or(0),
                        "resolvedIssues": impact
                            .get("resolvedIssues")
                            .and_then(Value::as_array)
                            .map(Vec::len)
                            .unwrap_or(0),
                    }),
                );
            }
        }
        if picked.is_empty() {
            picked.insert("result".into(), value.clone());
        }
        let text = serde_json::to_string(&Value::Object(picked)).unwrap_or_default();
        return shorten(&sanitize(&text), MAX_OUTCOME_CHARS);
    }
    // 只读类不把整页数据写进日志，只记条数/关键状态。
    let mut parts = vec!["ok".to_string()];
    if let Some(obj) = value.as_object() {
        if let Some(total) = obj.get("total").and_then(Value::as_u64) {
            parts.push(format!("total={total}"));
        }
        for key in ["items", "projects", "harnesses", "connectors", "wires", "symbols"] {
            if let Some(arr) = obj.get(key).and_then(Value::as_array) {
                parts.push(format!("{key}={}", arr.len()));
            }
        }
    }
    parts.join(" ")
}

fn is_write_tool(tool: &str) -> bool {
    tool.starts_with("plan_") || matches!(tool, "apply_change_plan" | "undo_change_set")
}

fn sanitize(text: &str) -> String {
    text.replace(['\r', '\n', '\t'], " ")
}

fn shorten(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn redacts_tokens_and_sanitizes_newlines() {
        let args = json!({ "projectId": "p-0001", "accessToken": "secret-123", "nested": { "token": "x" } });
        let text = summarize_args(&args);
        assert!(!text.contains("secret-123"), "token 不能进日志: {text}");
        assert!(text.contains("***"));
        assert!(!summarize_args(&json!({ "note": "a\nb" })).contains('\n'));
        assert_eq!(sanitize("a\nb"), "a b");
    }

    #[test]
    fn write_tool_outcome_keeps_result_and_diff() {
        let value = json!({
            "status": "applied",
            "changeSetId": "c-1",
            "summary": "修改导线",
            "result": { "no": "W0001" },
            "diff": { "wires": { "added": [], "changed": ["W0001"] } },
            "ignored": "big blob"
        });
        let text = summarize_result("apply_change_plan", &value);
        assert!(text.contains("\"changeSetId\":\"c-1\""));
        assert!(text.contains("\"result\""));
        assert!(text.contains("\"diff\""));
        assert!(!text.contains("ignored"));
    }

    #[test]
    fn record_call_appends_application_log_line() {
        let dir = std::env::temp_dir().join(format!(
            "carre-mcp-log-test-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let ok = Ok(json!({ "total": 3, "items": [1, 2, 3] }));
        record_call_to(&dir, "list_projects", &json!({}), &ok, 12);
        let text = fs::read_to_string(
            dir.join(format!("app-{}.log", chrono::Local::now().format("%Y-%m-%d"))),
        )
        .unwrap();
        assert!(text.contains("[MCP] tool=list_projects ok=true"));
        assert!(text.contains("outcome=ok total=3"));
        let _ = fs::remove_dir_all(&dir);
    }

    fn record_call_to(
        dir: &std::path::Path,
        tool: &str,
        args: &Value,
        result: &Result<Value, ServiceError>,
        duration_ms: u128,
    ) {
        let (level, ok, outcome) = match result {
            Ok(value) => ("INFO", true, summarize_result(tool, value)),
            Err(err) => ("WARN", false, format!("errorCode={} message={}", err.code, err.message)),
        };
        let line = format!(
            "[MCP] tool={tool} ok={ok} project=- harness=- durationMs={duration_ms} args={} outcome={outcome}",
            summarize_args(args)
        );
        write_line_in(dir, level, &line);
    }
}
