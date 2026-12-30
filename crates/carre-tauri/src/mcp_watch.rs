//! MCP 外部 / 应用内服务写入后的变更监听。
//!
//! MCP 写入（含 Windows 独立 `autokit-mcp.exe` 与 Android 应用内 HTTP 服务）都会在
//! 数据根的 `carre/config/mcp/last_change.json` 原子替换最近一段变更事件。这里用轻量
//! 轮询看文件内容是否变化，按递增 `seq` 逐条消费尚未处理的事件：刷新接插件库内存
//! 快照，并向所有窗口广播 `carre:mcp-changed`，当前页面据此重读数据（有未保存草稿的
//! 页面只提示、不覆盖）。

use std::time::Duration;

use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::state::AppState;

const MCP_CHANGED_EVENT: &str = "carre:mcp-changed";

fn read_notice(path: &std::path::Path) -> Option<(u64, Vec<Value>)> {
    let text = std::fs::read_to_string(path).ok()?;
    let doc: Value = serde_json::from_str(&text).ok()?;
    let seq = doc.get("seq").and_then(Value::as_u64).unwrap_or(0);
    let events = doc
        .get("events")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Some((seq, events))
}

pub fn start<R: Runtime>(app: AppHandle<R>) {
    let path = carre_mcp::settings::notice_path();
    // 启动前已有的通知是历史残留，不能当成本次会话的新变更重放一次。
    let mut last = std::fs::read_to_string(&path).unwrap_or_default();
    let mut last_seq = read_notice(&path).map(|(seq, _)| seq).unwrap_or(0);
    let spawned = std::thread::Builder::new()
        .name("mcp-change-watch".to_string())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_millis(350));
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if text == last {
                continue;
            }
            let Ok(doc) = serde_json::from_str::<Value>(&text) else {
                // 写入方用原子替换，正常不会读到半截文件；万一读坏也只等下次变化，不重放。
                last = text;
                continue;
            };
            last = text;
            let doc_seq = doc.get("seq").and_then(Value::as_u64).unwrap_or(0);
            let events = doc
                .get("events")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            // 通知文件被重建 / 清空时 seq 会回到 1：重置游标，否则会永久漏掉新事件。
            if doc_seq < last_seq {
                last_seq = 0;
            }
            for payload in events {
                let seq = payload.get("seq").and_then(Value::as_u64).unwrap_or(0);
                if seq <= last_seq {
                    continue;
                }
                last_seq = seq;
                let scope = payload
                    .get("scope")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if scope == "connector_library" {
                    let state = app.state::<AppState>();
                    state.reload_connector_library();
                }
                let _ = app.emit(MCP_CHANGED_EVENT, payload);
            }
        });
    if let Err(err) = spawned {
        crate::log_warn!("启动 MCP 变更监听线程失败：{err}");
    }
}
