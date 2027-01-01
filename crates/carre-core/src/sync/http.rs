//! 极简局域网 HTTP/1.1 服务端与客户端（只跑明文、只走内网、只服务同步协议）。
//!
//! 为什么不用 reqwest / tiny_http：同步端点只有三个（清单 / 信息 / 按序号取文件），
//! 手写一个「单请求 = 单连接」的循环就能覆盖 Windows 与 Android 原生 socket，
//! 不额外拉 TLS / HTTP 依赖，也不受 Android WebView 明文策略限制。

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::{
    snapshot, DiscoveryReply, Manifest, APP_ID, DEFAULT_PORT, DISCOVERY_PORT, DISCOVERY_PROBE,
    PROTOCOL_VERSION,
};

const MAX_HEAD: usize = 16 * 1024;
const MAX_MANIFEST_BYTES: usize = 64 * 1024 * 1024;
const STREAM_BUF: usize = 64 * 1024;

/// 绑定共享监听口：优先固定口，被占用就交给系统分配。
pub fn bind_listener() -> Result<TcpListener, String> {
    match TcpListener::bind(("0.0.0.0", DEFAULT_PORT)) {
        Ok(listener) => Ok(listener),
        Err(_) => {
            TcpListener::bind(("0.0.0.0", 0)).map_err(|e| format!("无法监听局域网同步端口：{e}"))
        }
    }
}

pub fn spawn_server(
    listener: TcpListener,
    snapshot_dir: PathBuf,
    base: PathBuf,
    manifest: Arc<Manifest>,
    stop: Arc<AtomicBool>,
) -> Result<JoinHandle<()>, String> {
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("设置共享端口为非阻塞失败：{e}"))?;
    let snapshot_data_dir = snapshot_dir.join("data");
    thread::Builder::new()
        .name("autokit-sync-http".to_string())
        .spawn(move || {
            // 资料库清单按需生成一次；服务线程串行处理请求，缓存与哈希缓存都只在这里读写。
            let mut library_cache = snapshot::LibraryHashCache::load(&base);
            let mut library_manifest: Option<Manifest> = None;
            while !stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
                        let _ = handle_client(
                            &mut stream,
                            &snapshot_data_dir,
                            &base,
                            &manifest,
                            &mut library_manifest,
                            &mut library_cache,
                        );
                    }
                    Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(80));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(200)),
                }
            }
        })
        .map_err(|e| format!("启动共享线程失败：{e}"))
}

fn ensure_library_manifest<'a>(
    base: &Path,
    manifest: &Manifest,
    slot: &'a mut Option<Manifest>,
    cache: &mut snapshot::LibraryHashCache,
) -> Result<&'a Manifest, String> {
    if slot.is_none() {
        *slot = Some(snapshot::build_library_manifest(base, manifest, cache)?);
    }
    Ok(slot.as_ref().expect("library manifest just built"))
}

fn serve_file(
    stream: &mut TcpStream,
    path: &Path,
    fallback_size: u64,
    missing_text: &str,
) -> io::Result<()> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(_) => return respond_text(stream, "404 Not Found", missing_text),
    };
    let len = file.metadata().map(|meta| meta.len()).unwrap_or(fallback_size);
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {len}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    )?;
    io::copy(&mut file, stream)?;
    stream.flush()
}

fn handle_client(
    stream: &mut TcpStream,
    snapshot_data_dir: &Path,
    base: &Path,
    manifest: &Manifest,
    library_manifest: &mut Option<Manifest>,
    library_cache: &mut snapshot::LibraryHashCache,
) -> io::Result<()> {
    let Some(target) = read_request_target(stream)? else {
        return Ok(());
    };
    if let Some(prefix) = target.strip_prefix("/autokit-sync/library/file?i=") {
        let Ok(index) = prefix.parse::<usize>() else {
            return respond_text(stream, "400 Bad Request", "资料库文件编号不正确");
        };
        let lib = match ensure_library_manifest(base, manifest, library_manifest, library_cache) {
            Ok(lib) => lib,
            Err(err) => return respond_text(stream, "500 Internal Server Error", &err),
        };
        let Some(entry) = lib.files.get(index) else {
            return respond_text(stream, "404 Not Found", "资料库清单里没有这个文件");
        };
        let rel = match snapshot::safe_relative(&entry.path) {
            Ok(rel) => rel,
            Err(_) => return respond_text(stream, "400 Bad Request", "文件路径不安全"),
        };
        let path = base.join("carre").join("data").join(rel);
        return serve_file(stream, &path, entry.size, "共享资料库里找不到这个文件");
    }
    if let Some(prefix) = target.strip_prefix("/autokit-sync/file?i=") {
        let Ok(index) = prefix.parse::<usize>() else {
            return respond_text(stream, "400 Bad Request", "文件编号不正确");
        };
        let Some(entry) = manifest.files.get(index) else {
            return respond_text(stream, "404 Not Found", "清单里没有这个文件");
        };
        let rel = match snapshot::safe_relative(&entry.path) {
            Ok(rel) => rel,
            Err(_) => return respond_text(stream, "400 Bad Request", "文件路径不安全"),
        };
        let path = snapshot_data_dir.join(rel);
        return serve_file(stream, &path, entry.size, "共享快照里找不到这个文件");
    }
    match target.as_str() {
        "/autokit-sync/manifest" => {
            let body = serde_json::to_vec(manifest)
                .map_err(|e| io::Error::other(format!("清单序列化失败：{e}")))?;
            respond_bytes(stream, "200 OK", "application/json; charset=utf-8", &body)
        }
        "/autokit-sync/library-manifest" => {
            let lib = match ensure_library_manifest(base, manifest, library_manifest, library_cache)
            {
                Ok(lib) => lib,
                Err(err) => return respond_text(stream, "500 Internal Server Error", &err),
            };
            let body = serde_json::to_vec(lib)
                .map_err(|e| io::Error::other(format!("资料库清单序列化失败：{e}")))?;
            respond_bytes(stream, "200 OK", "application/json; charset=utf-8", &body)
        }
        "/autokit-sync/ping" => respond_text(stream, "200 OK", APP_ID),
        _ => respond_text(stream, "404 Not Found", "没有这个同步接口"),
    }
}

fn read_request_target(stream: &mut TcpStream) -> io::Result<Option<String>> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() > MAX_HEAD {
            return Ok(None);
        }
    }
    let head = String::from_utf8_lossy(&buf);
    let Some(first) = head.lines().next() else {
        return Ok(None);
    };
    let mut parts = first.split_whitespace();
    let Some(method) = parts.next() else {
        return Ok(None);
    };
    let Some(target) = parts.next() else {
        return Ok(None);
    };
    if method != "GET" {
        return Ok(None);
    }
    Ok(Some(target.to_string()))
}

fn respond_bytes(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}

fn respond_text(stream: &mut TcpStream, status: &str, text: &str) -> io::Result<()> {
    respond_bytes(stream, status, "text/plain; charset=utf-8", text.as_bytes())
}

/// 共享端同时监听 UDP 广播，用来回复「谁在共享」。
pub fn spawn_discovery_responder(
    manifest: Arc<Manifest>,
    port: u16,
    stop: Arc<AtomicBool>,
) -> Option<JoinHandle<()>> {
    let socket = UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)).ok()?;
    socket.set_nonblocking(true).ok()?;
    let reply = serde_json::to_vec(&DiscoveryReply {
        app: APP_ID.to_string(),
        version: PROTOCOL_VERSION,
        name: manifest.device_name.clone(),
        port,
        snapshot_id: manifest.snapshot_id.clone(),
        created_at: manifest.created_at.clone(),
        files: manifest.files.len(),
        bytes: manifest.total_bytes(),
    })
    .ok()?;
    thread::Builder::new()
        .name("autokit-sync-udp".to_string())
        .spawn(move || {
            let mut buf = [0u8; 256];
            while !stop.load(Ordering::Relaxed) {
                match socket.recv_from(&mut buf) {
                    Ok((len, src)) => {
                        if &buf[..len] == DISCOVERY_PROBE {
                            let _ = socket.send_to(&reply, src);
                        }
                    }
                    Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(80));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(200)),
                }
            }
        })
        .ok()
}

// ---------------------------------------------------------------------------
// 客户端
// ---------------------------------------------------------------------------

fn connect(host: &str, port: u16, read_secs: u64) -> Result<TcpStream, String> {
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .map_err(|_| format!("共享端地址格式不正确：{host}:{port}"))?;
    let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).map_err(|e| {
        format!("连接 {host}:{port} 失败：{e}（请确认两台设备在同一局域网、共享端已开启）")
    })?;
    stream
        .set_read_timeout(Some(Duration::from_secs(read_secs)))
        .map_err(|e| format!("设置读取超时失败：{e}"))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(15)))
        .map_err(|e| format!("设置发送超时失败：{e}"))?;
    Ok(stream)
}

fn send_get(stream: &mut TcpStream, host: &str, port: u16, target: &str) -> Result<(), String> {
    write!(
        stream,
        "GET {target} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n"
    )
    .map_err(|e| format!("发送同步请求失败：{e}"))?;
    stream.flush().map_err(|e| format!("发送同步请求失败：{e}"))
}

fn read_head<R: BufRead>(reader: &mut R) -> Result<(u16, Vec<(String, String)>), String> {
    let mut first = String::new();
    let n = reader
        .read_line(&mut first)
        .map_err(|e| format!("读取同步响应失败：{e}"))?;
    if n == 0 {
        return Err("共享端没有返回响应（连接被关闭）".into());
    }
    let status = first
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| format!("共享端响应格式不正确：{}", first.trim()))?;
    let mut headers = Vec::new();
    let mut total = first.len();
    loop {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| format!("读取同步响应头失败：{e}"))?;
        if n == 0 {
            break;
        }
        total += n;
        if total > MAX_HEAD {
            return Err("共享端响应头过大".into());
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
        }
    }
    Ok((status, headers))
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

fn content_length(headers: &[(String, String)]) -> Result<usize, String> {
    header(headers, "content-length")
        .ok_or_else(|| "共享端响应缺少 Content-Length".to_string())?
        .parse::<usize>()
        .map_err(|_| "共享端响应的 Content-Length 不正确".to_string())
}

fn error_body<R: Read>(reader: &mut R, headers: &[(String, String)]) -> String {
    let len = header(headers, "content-length")
        .and_then(|text| text.parse::<usize>().ok())
        .unwrap_or(0)
        .min(4096);
    if len == 0 {
        return String::new();
    }
    let mut buf = vec![0u8; len];
    let _ = reader.read_exact(&mut buf);
    String::from_utf8_lossy(&buf).trim().to_string()
}

/// 合并后的远端清单：前 `library_start` 条来自共享快照，其余来自按需资料库清单。
pub(crate) struct RemoteManifest {
    pub manifest: Manifest,
    pub library_start: usize,
}

fn fetch_manifest_at(
    host: &str,
    port: u16,
    target: &str,
    read_secs: u64,
) -> Result<Manifest, String> {
    let mut stream = connect(host, port, read_secs)?;
    send_get(&mut stream, host, port, target)?;
    let mut reader = BufReader::new(stream);
    let (status, headers) = read_head(&mut reader)?;
    if status != 200 {
        let msg = error_body(&mut reader, &headers);
        return Err(if msg.is_empty() {
            format!("共享端返回错误（HTTP {status}）")
        } else {
            format!("共享端返回错误（HTTP {status}）：{msg}")
        });
    }
    let len = content_length(&headers)?;
    if len > MAX_MANIFEST_BYTES {
        return Err("共享端清单过大，拒绝读取".into());
    }
    let mut body = vec![0u8; len];
    reader
        .read_exact(&mut body)
        .map_err(|e| format!("读取共享端清单失败：{e}"))?;
    let manifest: Manifest =
        serde_json::from_slice(&body).map_err(|e| format!("共享端清单格式不正确：{e}"))?;
    Ok(manifest)
}

pub(crate) fn fetch_manifest_with(
    host: &str,
    port: u16,
    include_library: bool,
) -> Result<RemoteManifest, String> {
    let base = fetch_manifest_at(host, port, "/autokit-sync/manifest", 15)?;
    snapshot::validate_manifest(&base)?;
    let mut combined = base.clone();
    let library_start = combined.files.len();
    if include_library {
        // 首次生成可能要哈希整个资料库（几百 MB 图片），给足读取超时；后续复用缓存。
        let lib = fetch_manifest_at(host, port, "/autokit-sync/library-manifest", 180)?;
        snapshot::validate_manifest(&lib)?;
        if lib.snapshot_id != base.snapshot_id
            || lib.created_at != base.created_at
            || lib.device_name != base.device_name
        {
            return Err("共享端资料库清单与当前快照不一致，请刷新预览后重试".into());
        }
        for file in &lib.files {
            if !file.path.starts_with("library/") {
                return Err(format!(
                    "共享端资料库清单包含非 library 路径：{}",
                    file.path
                ));
            }
        }
        combined.files.extend(lib.files);
        snapshot::validate_manifest(&combined)?;
    }
    Ok(RemoteManifest {
        manifest: combined,
        library_start,
    })
}

#[allow(dead_code)]
pub fn fetch_manifest(host: &str, port: u16) -> Result<Manifest, String> {
    fetch_manifest_with(host, port, false).map(|remote| remote.manifest)
}

fn download_at(
    host: &str,
    port: u16,
    target: &str,
    dest: &Path,
    expected_size: u64,
) -> Result<u64, String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建下载暂存目录失败：{e}"))?;
    }
    let mut stream = connect(host, port, 60)?;
    send_get(&mut stream, host, port, target)?;
    let mut reader = BufReader::new(stream);
    let (status, headers) = read_head(&mut reader)?;
    if status != 200 {
        let msg = error_body(&mut reader, &headers);
        return Err(if msg.is_empty() {
            format!("下载文件失败（HTTP {status}）")
        } else {
            format!("下载文件失败（HTTP {status}）：{msg}")
        });
    }
    let len = content_length(&headers)? as u64;
    if len != expected_size {
        return Err(format!(
            "共享端文件大小与清单不一致（清单 {expected_size} 字节，实际 {len} 字节）"
        ));
    }
    let mut file = File::create(dest).map_err(|e| format!("创建暂存文件失败：{e}"))?;
    let mut buf = vec![0u8; STREAM_BUF];
    let mut done = 0u64;
    while done < expected_size {
        let want = ((expected_size - done) as usize).min(buf.len());
        let n = reader
            .read(&mut buf[..want])
            .map_err(|e| format!("下载文件失败：{e}"))?;
        if n == 0 {
            return Err(format!("下载中断（已收到 {done} / {expected_size} 字节）"));
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("写入暂存文件失败：{e}"))?;
        done += n as u64;
    }
    file.flush().map_err(|e| format!("写入暂存文件失败：{e}"))?;
    Ok(done)
}

/// 下载快照清单中第 `index` 个文件到 `dest`，返回实际字节数。
pub fn download_file(
    host: &str,
    port: u16,
    index: usize,
    dest: &Path,
    expected_size: u64,
) -> Result<u64, String> {
    download_at(
        host,
        port,
        &format!("/autokit-sync/file?i={index}"),
        dest,
        expected_size,
    )
}

/// 下载实时资料库清单中第 `index` 个文件到 `dest`，返回实际字节数。
pub fn download_library_file(
    host: &str,
    port: u16,
    index: usize,
    dest: &Path,
    expected_size: u64,
) -> Result<u64, String> {
    download_at(
        host,
        port,
        &format!("/autokit-sync/library/file?i={index}"),
        dest,
        expected_size,
    )
}
