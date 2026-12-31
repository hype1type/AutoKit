//! 应用内 HTTP MCP 服务（Android 应用内 / Windows 桌面局域网可选服务）。
//!
//! 绑定 `0.0.0.0:<固定端口>`（端口来自持久化配置，只有用户显式重新生成才变化），
//! 同一设备可通过 loopback 地址访问，同一局域网设备可通过本机局域网 IPv4 地址访问；
//! 每个请求都校验 `Authorization: Bearer <token>`（Token 同样持久固定），
//! 存在 `Origin` 头时只允许本机 / Tauri 来源，避免浏览器网页借 DNS rebinding 调用。
//! 传输层是 Streamable HTTP 的 JSON 响应子集：`POST /mcp` 收单条 JSON-RPC，
//! 请求返回 `200 application/json`，通知返回 `202 Accepted`。

use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use carre_core::platform::PlatformCapabilities;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::protocol::handle_message;
use crate::Service;

const MAX_HEADER_BYTES: usize = 32 * 1024;
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostInfo {
    pub port: u16,
    /// 本机回环地址，供同一设备上的客户端使用。
    pub url: String,
    /// 局域网地址（http://<本机局域网 IPv4>:<port>/mcp），无法检测时为 None。
    pub lan_url: Option<String>,
    pub token: String,
}

pub struct Host {
    port: u16,
    token: Arc<RwLock<String>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Host {
    /// 在系统分配的临时端口启动，并生成一次性 Token；用于测试或临时监听。
    pub fn start(caps: PlatformCapabilities) -> Result<Self, String> {
        Self::start_on(caps, 0, generate_token())
    }

    /// 在指定端口和指定 Token 上启动；端口为 0 时由系统临时分配。
    pub fn start_on(
        caps: PlatformCapabilities,
        port: u16,
        token: String,
    ) -> Result<Self, String> {
        if token.trim().is_empty() {
            return Err("MCP 访问 Token 不能为空".to_string());
        }
        let listener = TcpListener::bind(("0.0.0.0", port)).map_err(|e| {
            if port == 0 {
                format!("绑定 MCP 端口失败：{e}")
            } else {
                format!("绑定 MCP 端口 {port} 失败：{e}")
            }
        })?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("读取 MCP 端口失败：{e}"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("设置 MCP 监听非阻塞失败：{e}"))?;
        let token_state = Arc::new(RwLock::new(token));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_token = Arc::clone(&token_state);
        let thread_stop = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("autokit-mcp-http".to_string())
            .spawn(move || {
                let service = Service::new(caps);
                while !thread_stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let token = thread_token
                                .read()
                                .unwrap_or_else(|e| e.into_inner())
                                .clone();
                            handle_connection(stream, &service, &token);
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(20));
                        }
                        Err(_) => thread::sleep(Duration::from_millis(50)),
                    }
                }
            })
            .map_err(|e| format!("启动 MCP 监听线程失败：{e}"))?;
        Ok(Self {
            port,
            token: token_state,
            stop,
            thread: Some(thread),
        })
    }

    pub fn info(&self) -> HostInfo {
        let token = self
            .token
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let lan_url = carre_core::sync::local_ip()
            .map(|ip| format!("http://{ip}:{}/mcp", self.port));
        HostInfo {
            port: self.port,
            url: format!("http://127.0.0.1:{}/mcp", self.port),
            lan_url,
            token,
        }
    }

    pub fn rotate_token(&self) -> String {
        let next = generate_token();
        self.set_token(next.clone());
        next
    }

    /// 用持久化配置里的 Token 覆盖当前内存中的值（不重新生成）。
    pub fn set_token(&self, token: String) {
        *self.token.write().unwrap_or_else(|e| e.into_inner()) = token;
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// 选一个当前可用的临时端口，避开 `exclude`；只用于「重新生成地址」时挑选新端口。
pub fn pick_available_port(exclude: Option<u16>) -> Result<u16, String> {
    for _ in 0..20 {
        let listener = TcpListener::bind(("0.0.0.0", 0))
            .map_err(|e| format!("查找可用 MCP 端口失败：{e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("读取可用端口失败：{e}"))?
            .port();
        drop(listener);
        if Some(port) != exclude {
            return Ok(port);
        }
    }
    Err("找不到可用的 MCP 端口，请稍后重试".to_string())
}

pub(crate) fn generate_token() -> String {
    use std::collections::hash_map::RandomState;
    let mut out = String::with_capacity(64);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = u32::from(std::process::id());
    for index in 0..4u32 {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u128(nanos);
        hasher.write_u32(pid);
        hasher.write_u32(index);
        out.push_str(&format!("{:016x}", hasher.finish()));
    }
    out
}

struct Request {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> Result<Request, String> {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| format!("设置读取超时失败：{e}"))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| format!("设置写入超时失败：{e}"))?;
    let reader_stream = stream
        .try_clone()
        .map_err(|e| format!("复制连接句柄失败：{e}"))?;
    let mut reader = BufReader::new(reader_stream);
    let mut request_line = String::new();
    let read = reader
        .read_line(&mut request_line)
        .map_err(|e| format!("读取请求行失败：{e}"))?;
    if read == 0 {
        return Err("空连接".to_string());
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let target = parts.next().unwrap_or_default().to_string();
    let path = target.split('?').next().unwrap_or_default().to_string();

    let mut headers = HashMap::new();
    let mut header_bytes = request_line.len();
    loop {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| format!("读取请求头失败：{e}"))?;
        if n == 0 {
            break;
        }
        header_bytes += n;
        if header_bytes > MAX_HEADER_BYTES {
            return Err("请求头过大".to_string());
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            headers.insert(key.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }

    let content_length = headers
        .get("content-length")
        .and_then(|raw| raw.trim().parse::<usize>().ok())
        .unwrap_or(0);
    if content_length > MAX_BODY_BYTES {
        return Err("请求体过大".to_string());
    }
    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader
            .read_exact(&mut body)
            .map_err(|e| format!("读取请求体失败：{e}"))?;
    }
    Ok(Request {
        method,
        path,
        headers,
        body,
    })
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    content_type: &str,
    extra_headers: &[(&str, &str)],
    body: &[u8],
) {
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n",
        body.len()
    );
    for (key, value) in extra_headers {
        head.push_str(&format!("{key}: {value}\r\n"));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn json_response(stream: &mut TcpStream, status: u16, reason: &str, body: Value) {
    let text = serde_json::to_string(&body).unwrap_or_else(|_| "{}".to_string());
    write_response(
        stream,
        status,
        reason,
        "application/json; charset=utf-8",
        &[],
        text.as_bytes(),
    );
}

fn header<'a>(request: &'a Request, key: &str) -> Option<&'a str> {
    request.headers.get(key).map(String::as_str)
}

fn authorized(request: &Request, token: &str) -> bool {
    let Some(value) = header(request, "authorization") else {
        return false;
    };
    let Some(rest) = value.strip_prefix("Bearer ") else {
        return false;
    };
    rest.trim() == token && !token.is_empty()
}

pub fn origin_allowed(origin: Option<&str>) -> bool {
    let Some(origin) = origin.map(str::trim).filter(|value| !value.is_empty()) else {
        return true;
    };
    if origin.eq_ignore_ascii_case("null") {
        return true;
    }
    let mut rest = origin;
    if let Some(after) = rest.strip_prefix("http://") {
        rest = after;
    } else if let Some(after) = rest.strip_prefix("https://") {
        rest = after;
    } else if let Some(after) = rest.strip_prefix("tauri://") {
        rest = after;
    } else {
        return false;
    }
    let authority = rest.split('/').next().unwrap_or_default();
    let host = if authority.starts_with('[') {
        authority.split(']').next().map(|h| format!("{h}]")).unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or_default().to_string()
    };
    matches!(
        host.to_ascii_lowercase().as_str(),
        "localhost" | "127.0.0.1" | "[::1]" | "tauri.localhost"
    )
}

fn handle_connection(mut stream: TcpStream, service: &Service, token: &str) {
    let request = match read_request(&mut stream) {
        Ok(request) => request,
        Err(err) => {
            if err == "请求体过大" {
                json_response(&mut stream, 413, "Payload Too Large", json!({ "error": "payload_too_large" }));
            } else if err == "请求头过大" {
                json_response(&mut stream, 431, "Request Header Fields Too Large", json!({ "error": "headers_too_large" }));
            }
            return;
        }
    };
    if request.method != "POST" || request.path != "/mcp" {
        if request.path == "/mcp" {
            json_response(
                &mut stream,
                405,
                "Method Not Allowed",
                json!({ "error": "method_not_allowed" }),
            );
        } else {
            json_response(&mut stream, 404, "Not Found", json!({ "error": "not_found" }));
        }
        return;
    }
    if !origin_allowed(header(&request, "origin")) {
        json_response(
            &mut stream,
            403,
            "Forbidden",
            json!({ "error": "origin_not_allowed" }),
        );
        return;
    }
    if !authorized(&request, token) {
        write_response(
            &mut stream,
            401,
            "Unauthorized",
            "application/json; charset=utf-8",
            &[("WWW-Authenticate", "Bearer")],
            br#"{"error":"unauthorized"}"#,
        );
        return;
    }
    if let Some(content_type) = header(&request, "content-type") {
        if !content_type.to_ascii_lowercase().contains("application/json") {
            json_response(
                &mut stream,
                415,
                "Unsupported Media Type",
                json!({ "error": "unsupported_media_type" }),
            );
            return;
        }
    }
    let message: Value = match serde_json::from_slice(&request.body) {
        Ok(value) => value,
        Err(err) => {
            json_response(
                &mut stream,
                400,
                "Bad Request",
                json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("Parse error: {err}") }
                }),
            );
            return;
        }
    };
    if message.is_array() {
        json_response(
            &mut stream,
            400,
            "Bad Request",
            json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": { "code": -32600, "message": "Invalid Request: batch not supported" }
            }),
        );
        return;
    }
    match handle_message(service, &message) {
        Some(response) => json_response(&mut stream, 200, "OK", response),
        None => write_response(
            &mut stream,
            202,
            "Accepted",
            "application/json; charset=utf-8",
            &[],
            b"",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use carre_core::platform::PlatformKind;

    fn post(port: u16, token: Option<&str>, origin: Option<&str>, body: &str) -> (u16, String, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        let mut req = format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
            body.as_bytes().len()
        );
        if let Some(token) = token {
            req.push_str(&format!("Authorization: Bearer {token}\r\n"));
        }
        if let Some(origin) = origin {
            req.push_str(&format!("Origin: {origin}\r\n"));
        }
        req.push_str("Connection: close\r\n\r\n");
        stream.write_all(req.as_bytes()).unwrap();
        stream.write_all(body.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let status = response
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|code| code.parse::<u16>().ok())
            .unwrap_or(0);
        let body = response
            .split_once("\r\n\r\n")
            .map(|(_, body)| body.to_string())
            .unwrap_or_default();
        (status, response, body)
    }

    #[test]
    fn http_requires_token_and_rejects_foreign_origin() {
        let host = Host::start(PlatformCapabilities::for_platform(PlatformKind::Android)).unwrap();
        let info = host.info();
        let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;

        let (status, _, _) = post(info.port, None, None, init);
        assert_eq!(status, 401);

        let (status, _, _) = post(info.port, Some("wrong"), None, init);
        assert_eq!(status, 401);

        let (status, _, _) = post(
            info.port,
            Some(&info.token),
            Some("https://evil.example.com"),
            init,
        );
        assert_eq!(status, 403);

        let (status, _, body) = post(info.port, Some(&info.token), None, init);
        assert_eq!(status, 200);
        assert!(body.contains("autokit-mcp"));
    }

    #[test]
    fn http_handles_notification_and_android_capability_error() {
        let host = Host::start(PlatformCapabilities::for_platform(PlatformKind::Android)).unwrap();
        let info = host.info();
        let notification = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        let (status, _, body) = post(
            info.port,
            Some(&info.token),
            Some("http://localhost:1420"),
            notification,
        );
        assert_eq!(status, 202);
        assert!(body.is_empty());

        let call = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_templates","arguments":{}}}"#;
        let (status, _, body) = post(info.port, Some(&info.token), None, call);
        assert_eq!(status, 200);
        assert!(body.contains("CAPABILITY_UNAVAILABLE"));
    }

    #[test]
    fn host_starts_on_fixed_port_and_token() {
        let port = pick_available_port(None).unwrap();
        let token = "fixed-token-for-test".to_string();
        let host = Host::start_on(
            PlatformCapabilities::for_platform(PlatformKind::Android),
            port,
            token.clone(),
        )
        .unwrap();
        let info = host.info();
        assert_eq!(info.port, port);
        assert_eq!(info.token, token);
        assert_eq!(info.url, format!("http://127.0.0.1:{port}/mcp"));
        host.set_token("updated-token".to_string());
        assert_eq!(host.info().token, "updated-token");
        host.stop();
    }

    #[test]
    fn host_rejects_empty_token() {
        let err = Host::start_on(
            PlatformCapabilities::for_platform(PlatformKind::Android),
            0,
            "   ".to_string(),
        )
        .err()
        .expect("空 Token 应拒绝启动");
        assert!(err.contains("Token"));
    }

    #[test]
    fn rotating_token_invalidates_previous_token() {
        let host = Host::start(PlatformCapabilities::for_platform(PlatformKind::Android)).unwrap();
        let old = host.info().token;
        let new = host.rotate_token();
        assert_ne!(old, new);
        let init = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
        let (status, _, _) = post(host.info().port, Some(&old), None, init);
        assert_eq!(status, 401);
        let (status, _, _) = post(host.info().port, Some(&new), None, init);
        assert_eq!(status, 200);
        host.stop();
    }

    #[test]
    fn origin_rules_allow_local_and_absent_only() {
        assert!(origin_allowed(None));
        assert!(origin_allowed(Some("null")));
        assert!(origin_allowed(Some("http://localhost:1420")));
        assert!(origin_allowed(Some("http://127.0.0.1:8300")));
        assert!(origin_allowed(Some("tauri://localhost")));
        assert!(!origin_allowed(Some("https://evil.example.com")));
        assert!(!origin_allowed(Some("http://localhost.evil.com")));
    }
}
