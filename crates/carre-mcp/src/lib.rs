//! AutoKit 只读 MCP 服务。
//!
//! 这一层只依赖 `carre-core` 与标准库：
//! - `protocol`：JSON-RPC 2.0 / MCP 方法分发与 stdio 传输；
//! - `http`：Android / 应用内本机 loopback HTTP（Streamable HTTP 的 JSON 响应子集）；
//! - `service`：只读工具、资源、平台能力过滤；
//! - `tools`：工具清单与输入 schema；
//! - `harness_tools` / `library_tools` / `page_tools`：具体只读查询。

pub mod args;
pub mod harness_tools;
pub mod http;
pub mod library_tools;
pub mod page_tools;
pub mod protocol;
pub mod service;
pub mod tools;
pub mod workspace;

pub use protocol::{handle_message, serve_stdio};
pub use service::{Service, ServiceError};

pub const SERVER_NAME: &str = "autokit-mcp";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const READ_ONLY: bool = true;
