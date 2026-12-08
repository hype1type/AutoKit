//! 接插件型号解析的命令层。
//!
//! 规则全在 `carre_core::connector`（规则表是 core 里的常量，有单测）；
//! 这里只收参数、转一手。

use carre_core::connector::{parse_lines, Parsed, Rule};

/// 一段多行文本 → 若干条解析结果。
///
/// 一次收整段而不是一条一条调：粘贴一屏型号就是十几条 IPC，而且中间没人
/// 改规则，分次调只是慢。空行由 core 跳过，前端不用先洗数据。
#[tauri::command]
pub fn parse_connectors(text: String, rule: String) -> Vec<Parsed> {
    parse_lines(&text, Rule::from_str(&rule))
}
