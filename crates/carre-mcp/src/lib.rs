//! AutoKit MCP 服务（默认只读，可开启受控写入）。
//!
//! 这一层只依赖 `carre-core` 与标准库：
//! - `protocol`：JSON-RPC 2.0 / MCP 方法分发与 stdio 传输；
//! - `http`：应用内 HTTP 服务（Android / Windows 可选，支持本机与局域网；Streamable HTTP 的 JSON 响应子集）；
//! - `service`：工具、资源、平台能力过滤与受控写入状态；
//! - `tools`：工具清单与输入 schema；
//! - `harness_tools` / `library_tools` / `connector_online` / `power_tools` / `page_tools`：具体只读查询。

pub mod args;
pub mod connector_online;
mod data_write;
pub mod harness_tools;
pub mod http;
pub mod library_tools;
pub mod mcp_log;
mod notify;
pub mod page_tools;
pub mod power_tools;
pub mod protocol;
pub mod service;
pub mod settings;
pub mod tools;
pub mod workspace;
pub mod write_tools;

pub use protocol::{handle_message, serve_stdio};
pub use service::{Service, ServiceError};

pub const SERVER_NAME: &str = "autokit-mcp";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
