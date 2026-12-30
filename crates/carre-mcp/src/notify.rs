//! MCP 写入后的跨进程变更通知。
//!
//! 写文件而不是只发进程内事件：Windows 独立 `autokit-mcp.exe` 和应用 UI 不在同一进程里，
//! 应用内 HTTP 服务也跑在单独的 MCP 线程 / Service 实例上。宿主轮询 `last_change.json`
//! 的内容变化，按递增 `seq` 逐条消费事件并通知当前页面重新读取数据。
//!
//! 文件里保留最近一段事件队列而不是只放最后一条：客户端在宿主轮询间隔内连续提交
//! 多次（例如先写接插件库再写电源）时，两次变更的 scope 都要被宿主看到，不能丢。

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::write_tools::ChangeRecord;

const MAX_EVENTS: usize = 100;

/// 把一次成功写入或撤销的摘要追加进通知文件。失败不影响主流程（刷新只是体验优化）。
pub(crate) fn publish(record: &ChangeRecord, action: &str) {
    let path = crate::settings::notice_path();
    let mut seq = 0u64;
    let mut events: Vec<Value> = Vec::new();
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(old) = serde_json::from_str::<Value>(&text) {
            seq = old.get("seq").and_then(Value::as_u64).unwrap_or(0);
            if let Some(rows) = old.get("events").and_then(Value::as_array) {
                events = rows.clone();
            }
        }
    }
    seq += 1;
    let scope = if record.scope.trim().is_empty() {
        "harness"
    } else {
        record.scope.as_str()
    };
    let at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    events.push(json!({
        "seq": seq,
        "changeSetId": record.id,
        "action": action,
        "atMs": at_ms,
        "tool": record.tool,
        "scope": scope,
        "projectId": record.project_id,
        "harnessId": record.harness_id,
        "summary": record.summary,
    }));
    if events.len() > MAX_EVENTS {
        let overflow = events.len() - MAX_EVENTS;
        events.drain(0..overflow);
    }
    let doc = json!({ "seq": seq, "events": events });
    let Ok(text) = serde_json::to_string(&doc) else {
        return;
    };
    let _ = carre_core::catalog::write_atomic(&path, format!("{text}\n").as_bytes());
}
