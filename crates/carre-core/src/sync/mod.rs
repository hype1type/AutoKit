//! 局域网双端同步（Windows ↔ Android）。
//!
//! 设计取舍（和备份保持同一套边界）：
//! - **只同步 `carre/data/`**：页面、模板、线束项目、标准件 / 接插件库、代号册、图片、
//!   规格分片等「丢了要重录」的内容；`config/`（注册信息、本机界面偏好、外部程序路径）
//!   和日志不跨设备。
//! - **快照先落地再传输**：共享端开启时先做一份带哈希清单的快照（SQLite 先
//!   `wal_checkpoint(TRUNCATE)`），客户端下载到暂存目录并逐个校验大小与哈希，
//!   全部通过后才动本地数据 —— 网络断了不会留下半份数据。
//! - **同步前自动备份**：任何写入前先调用 `backup::make(base, "同步前")`；覆盖模式里
//!   被替换掉的本机独有文件挪进 `data/.trash/`，不直接 `remove_file`。
//! - **两种模式**：
//!   - `overwrite`：本机内容变成共享端的完整副本（本机独有的文件进回收站）；
//!   - `incremental`：只下载有变化的文件；本机独有的文件与 SQLite 行保留，
//!     同名文件 / 同主键行以共享端为准（见 [`dbmerge`]）。
//! - 不引第三方 HTTP 依赖：LAN 明文 HTTP/1.1 + UDP 广播发现，服务端 / 客户端都在
//!   [`http`] 里，纯 `std::net`，Android release 的原生 socket 不受 WebView 明文策略影响。

pub mod dbmerge;
pub mod http;
pub mod qr;
pub mod snapshot;
pub mod trash;

use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr, TcpListener, UdpSocket};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

pub const APP_ID: &str = "autokit-sync";
/// 同步协议版本。v3：共享快照不再复制 `data/library/`，资料库清单按需生成与传输。
pub const PROTOCOL_VERSION: u32 = 3;
/// 共享端默认 TCP 端口（被占用时自动改用系统分配的端口，并在界面上显示实际值）。
pub const DEFAULT_PORT: u16 = 47821;
/// UDP 广播发现端口。
pub const DISCOVERY_PORT: u16 = 47823;
pub(crate) const DISCOVERY_PROBE: &[u8] = b"AUTOKIT_SYNC_DISCOVER_V1";
/// 用户取消时返回的错误文本，和备份保持一致。
pub const CANCELLED: &str = crate::backup::CANCELLED;

/// 进度回调：`(已完成, 总数, 当前动作)`，返回 `false` 表示用户取消。
pub type SyncProgress<'a> = dyn FnMut(u64, u64, &str) -> bool + 'a;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub app: String,
    pub version: u32,
    pub snapshot_id: String,
    pub device_name: String,
    pub created_at: String,
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFile {
    /// 相对 `carre/data/` 的路径，统一用 `/` 分隔。
    pub path: String,
    pub size: u64,
    /// 64 位 FNV-1a 十六进制（只用来判断内容是否变化，不是安全校验）。
    pub hash: String,
}

impl Manifest {
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    pub fn info(&self, host: &str, port: u16) -> PeerInfo {
        PeerInfo {
            name: self.device_name.clone(),
            host: host.to_string(),
            port,
            snapshot_id: self.snapshot_id.clone(),
            created_at: self.created_at.clone(),
            files: self.files.len(),
            bytes: self.total_bytes(),
        }
    }
}

/// 给界面看的设备 / 快照摘要（手动连接、扫描结果共用）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerInfo {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub snapshot_id: String,
    pub created_at: String,
    pub files: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostStatus {
    pub active: bool,
    pub port: u16,
    pub addresses: Vec<String>,
    pub device_name: String,
    pub snapshot_id: String,
    pub created_at: String,
    pub files: usize,
    pub bytes: u64,
    /// 本机是否存在 `data/library/`，供界面提示资料库可按需同步（不计入上面快照文件数）。
    pub library_available: bool,
}

impl HostStatus {
    pub fn inactive() -> Self {
        Self {
            active: false,
            port: 0,
            addresses: Vec::new(),
            device_name: String::new(),
            snapshot_id: String::new(),
            created_at: String::new(),
            files: 0,
            bytes: 0,
            library_available: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncMode {
    Overwrite,
    Incremental,
}

impl SyncMode {
    pub fn parse(text: &str) -> Result<Self, String> {
        match text.trim().to_ascii_lowercase().as_str() {
            "overwrite" | "覆盖" | "覆盖同步" => Ok(Self::Overwrite),
            "incremental" | "增量" | "增量同步" => Ok(Self::Incremental),
            other => Err(format!("不认识的同步方式：{other}")),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Overwrite => "覆盖同步",
            Self::Incremental => "增量同步",
        }
    }
}

/// 一次同步的结果。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullSummary {
    pub mode: SyncMode,
    pub include_library: bool,
    pub device_name: String,
    pub files_total: usize,
    pub downloaded: usize,
    pub copied: usize,
    pub skipped: usize,
    pub trashed: usize,
    pub merged_rows: usize,
    pub backup_name: String,
    pub backup_dir: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DiscoveryReply {
    app: String,
    version: u32,
    name: String,
    port: u16,
    snapshot_id: String,
    created_at: String,
    files: usize,
    bytes: u64,
}

/// 解析用户输入的地址：`192.168.1.8` / `192.168.1.8:47821` / `http://192.168.1.8:47821/`。
///
/// 省略端口时用 [`DEFAULT_PORT`]；IPv6 不在这里支持（家用 / 车间的局域网地址以 IPv4 为主）。
pub fn parse_address(text: &str) -> Result<(String, u16), String> {
    let mut text = text.trim();
    if let Some(rest) = text.strip_prefix("http://") {
        text = rest;
    }
    let text = text.trim_end_matches('/');
    if text.is_empty() {
        return Err("请先填写共享端地址，例如 192.168.1.8:47821".into());
    }
    if text.contains('/') || text.chars().any(char::is_whitespace) {
        return Err("共享端地址格式不正确，应类似 192.168.1.8:47821".into());
    }
    let (host, port) = match text.rsplit_once(':') {
        Some((host, port)) => {
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                return Err("共享端地址的端口号必须是数字，例如 192.168.1.8:47821".into());
            }
            let port: u16 = port
                .parse()
                .map_err(|_| "端口号超出范围（1–65535）".to_string())?;
            (host.to_string(), port)
        }
        None => (text.to_string(), DEFAULT_PORT),
    };
    if host.is_empty() {
        return Err("共享端地址格式不正确，应类似 192.168.1.8:47821".into());
    }
    if port == 0 {
        return Err("端口号超出范围（1–65535）".into());
    }
    Ok((host, port))
}

/// 默认设备名：优先用主机名，取不到就用自己的主机名兜底。
pub fn default_device_name() -> String {
    for key in ["COMPUTERNAME", "HOSTNAME"] {
        if let Ok(name) = std::env::var(key) {
            let name = name.trim();
            if !name.is_empty() {
                return name.to_string();
            }
        }
    }
    "AutoKit 设备".to_string()
}

/// 本机在局域网里的 IPv4 地址（UDP connect 不发包，只让系统选出口地址）。
pub fn local_ip() -> Option<IpAddr> {
    for target in ["8.8.8.8:80", "1.1.1.1:80"] {
        let sock = UdpSocket::bind(("0.0.0.0", 0)).ok()?;
        if sock.connect(target).is_ok() {
            if let Ok(addr) = sock.local_addr() {
                let ip = addr.ip();
                if ip.is_ipv4() && !ip.is_loopback() {
                    return Some(ip);
                }
            }
        }
    }
    None
}

/// 共享端句柄：停止标志 + HTTP / UDP 两个后台线程。
pub struct Host {
    stop: Arc<AtomicBool>,
    http: Option<JoinHandle<()>>,
    udp: Option<JoinHandle<()>>,
    manifest: Arc<Manifest>,
    port: u16,
    addresses: Vec<String>,
    library_available: bool,
}

impl Host {
    pub fn start(base: &Path) -> Result<Self, String> {
        Self::start_named(base, None)
    }

    /// 生成新的共享快照并开始监听。重复调用前调用方应先 `stop()` 旧句柄。
    pub fn start_named(base: &Path, device_name: Option<&str>) -> Result<Self, String> {
        let name = device_name
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .unwrap_or_else(default_device_name);
        let (snapshot_dir, manifest) = snapshot::build_snapshot(base, name)?;
        let manifest = Arc::new(manifest);
        let library_available = base
            .join("carre")
            .join("data")
            .join("library")
            .is_dir();

        let listener = http::bind_listener()?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("读取共享端口失败：{e}"))?
            .port();
        let stop = Arc::new(AtomicBool::new(false));
        let http = http::spawn_server(
            listener,
            snapshot_dir,
            base.to_path_buf(),
            manifest.clone(),
            stop.clone(),
        )?;
        let udp = http::spawn_discovery_responder(manifest.clone(), port, stop.clone());

        let ip_text = local_ip()
            .map(|ip| ip.to_string())
            .unwrap_or_else(|| "127.0.0.1".to_string());
        let addresses = vec![format!("{ip_text}:{port}")];

        Ok(Self {
            stop,
            http: Some(http),
            udp,
            manifest,
            port,
            addresses,
            library_available,
        })
    }

    pub fn status(&self) -> HostStatus {
        HostStatus {
            active: true,
            port: self.port,
            addresses: self.addresses.clone(),
            device_name: self.manifest.device_name.clone(),
            snapshot_id: self.manifest.snapshot_id.clone(),
            created_at: self.manifest.created_at.clone(),
            files: self.manifest.files.len(),
            bytes: self.manifest.total_bytes(),
            library_available: self.library_available,
        }
    }

    /// 停掉后台监听并等线程退出（非阻塞 accept/recv 循环最多等一个轮询间隔）。
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.http.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.udp.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// 扫描同一局域网里正在共享的设备（UDP 广播；设备没响应就返回空列表）。
///
/// 有些 Wi-Fi 会拦截广播 / 组播，界面同时提供手动输入 `IP:端口`。
pub fn discover(timeout_ms: u64) -> Result<Vec<PeerInfo>, String> {
    let socket = UdpSocket::bind(("0.0.0.0", 0)).map_err(|e| format!("创建扫描套接字失败：{e}"))?;
    socket
        .set_broadcast(true)
        .map_err(|e| format!("开启局域网广播失败：{e}"))?;
    socket
        .set_read_timeout(Some(Duration::from_millis(250)))
        .map_err(|e| format!("设置扫描超时失败：{e}"))?;

    let target = SocketAddr::from(([255, 255, 255, 255], DISCOVERY_PORT));
    socket
        .send_to(DISCOVERY_PROBE, target)
        .map_err(|e| format!("发送扫描广播失败：{e}"))?;

    let deadline = Instant::now() + Duration::from_millis(timeout_ms.clamp(500, 8000));
    let mut buf = [0u8; 2048];
    let mut seen = HashSet::new();
    let mut peers = Vec::new();
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        match socket.recv_from(&mut buf) {
            Ok((len, src)) => {
                let Ok(reply) = serde_json::from_slice::<DiscoveryReply>(&buf[..len]) else {
                    continue;
                };
                if reply.app != APP_ID || reply.version != PROTOCOL_VERSION || reply.port == 0 {
                    continue;
                }
                let host = src.ip().to_string();
                if !seen.insert((host.clone(), reply.port)) {
                    continue;
                }
                peers.push(PeerInfo {
                    name: reply.name,
                    host,
                    port: reply.port,
                    snapshot_id: reply.snapshot_id,
                    created_at: reply.created_at,
                    files: reply.files,
                    bytes: reply.bytes,
                });
            }
            Err(err)
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                if Instant::now() >= deadline {
                    break;
                }
            }
            Err(err) => return Err(format!("接收扫描响应失败：{err}")),
        }
    }
    peers.sort_by(|a, b| a.name.cmp(&b.name).then(a.host.cmp(&b.host)));
    Ok(peers)
}

/// 连接共享端读取快照摘要（不写入本地任何数据，只含基础数据清单）。
pub fn preview(address: &str) -> Result<PeerInfo, String> {
    preview_with_library(address, false)
}

/// 连接共享端读取快照摘要；`include_library` 为真时合并按需生成的资料库清单。
pub fn preview_with_library(address: &str, include_library: bool) -> Result<PeerInfo, String> {
    let (host, port) = parse_address(address)?;
    let remote = http::fetch_manifest_with(&host, port, include_library)?;
    Ok(remote.manifest.info(&host, port))
}

/// 从共享端拉取并应用数据（默认不含 `library`）。`mode` 决定覆盖或增量；
/// 真正写入前必做 `同步前` 备份。
pub fn pull(
    base: &Path,
    address: &str,
    mode: SyncMode,
    on: &mut SyncProgress<'_>,
) -> Result<PullSummary, String> {
    pull_with_library(base, address, mode, false, on)
}

/// 从共享端拉取并应用数据；`include_library` 决定是否同步 `data/library/`。
pub fn pull_with_library(
    base: &Path,
    address: &str,
    mode: SyncMode,
    include_library: bool,
    on: &mut SyncProgress<'_>,
) -> Result<PullSummary, String> {
    let (host, port) = parse_address(address)?;
    if !on(0, 0, "正在读取共享端清单…") {
        return Err(CANCELLED.into());
    }
    let remote = http::fetch_manifest_with(&host, port, include_library)?;
    let manifest = remote.manifest;
    let library_start = remote.library_start;
    let files: Vec<(snapshot::FileSource, &ManifestFile, std::path::PathBuf)> = manifest
        .files
        .iter()
        .enumerate()
        .map(|(idx, file)| {
            // 基础清单在前、资料库清单在后：分别对应服务端的 /file 与 /library/file。
            let source = if idx < library_start {
                snapshot::FileSource::Snapshot(idx)
            } else {
                snapshot::FileSource::Library(idx - library_start)
            };
            snapshot::safe_relative(&file.path)
                .map(|rel| (source, file, rel))
                .map_err(|err| format!("共享端清单里路径不安全（{}）：{err}", file.path))
        })
        .collect::<Result<_, _>>()?;
    let summary = snapshot::pull_verified(
        base,
        &host,
        port,
        &manifest,
        &files,
        mode,
        include_library,
        on,
    )?;
    Ok(summary)
}

/// 读一次 host 的绑定地址（测试用；生产用 [`Host::status`]）。
#[allow(dead_code)]
pub(crate) fn bound_port(listener: &TcpListener) -> u16 {
    listener.local_addr().map(|addr| addr.port()).unwrap_or(0)
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
