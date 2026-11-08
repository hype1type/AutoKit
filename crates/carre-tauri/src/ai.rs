//! 多模态识别适配层：把槽位里的规格图交给 **OpenAI 兼容**的 `chat/completions`，
//! 换回一份校核表（`carre_core::check::CheckFile`）。
//!
//! 三条边界：
//!
//! - **不碰 UI、不碰命令**：图和编号由 command 传进来，这里只收发 HTTP + 处理字节；
//! - **纯函数可测**：`build_payload` / `build_messages` / `extract_content` 不联网，
//!   图片切片在 `ai/tiles.rs`（`tile_plan` / `prepare` 同样可单测），联网的只有
//!   `HttpVision::ask`，测试里用假 `Vision` 替掉；
//! - **错误说人话**：状态码、超时、DNS 全部翻成用户能照着做的提示（见 `explain`）。
//!
//! 图片策略见 `docs/ai-checks.md` §5.4：**不缩宽度**（1200px 是认小字的底线），
//! 按**总像素**切片，长图切成带重叠的几片一起送，合并交给 prompt 里的约定。

mod tiles;

pub use tiles::{prepare, prepare_path, Prepared};

use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use carre_core::check::{parse_model_output, CheckFile, CHECK_PROMPT};

// ---- 默认值（都是「改了也不会崩」的量，配置文件里可覆盖） ----

const MAX_TOKENS: u32 = 8000;
const TIMEOUT_SEC: u64 = 120;
/// 单张图的像素上限：默认 160 万，刚好让常见的 1200×1300 单张通过、不切片。
const MAX_PX: u32 = 1_600_000;
const TILE_OVERLAP: u32 = 120;
/// 重试时回灌给模型的上一版输出最多留这么多字符（防止把上下文撑爆）。
const RETRY_ECHO: usize = 4000;

// ===================================================================
// 配置：carre/config/ai.json
// ===================================================================

/// 一条供应商。`id` 是稳定标识（日志、`active` 都用它），`name` 只是给人看的。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Provider {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// 例如 `https://api.deepseek.com/v1`（不带 `/chat/completions`）。
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub note: String,
}

impl Provider {
    /// 日志和提示里用哪个名字（没有 name 就退回 id）。
    pub fn label(&self) -> String {
        let name = self.name.trim();
        if name.is_empty() {
            self.id.clone()
        } else {
            name.to_string()
        }
    }
}

/// `carre/config/ai.json` 的完整内容。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiConfig {
    /// 当前用哪一条供应商的 `id`；留空就用第一条。
    #[serde(default)]
    pub active: String,
    #[serde(default)]
    pub providers: Vec<Provider>,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    #[serde(default = "default_timeout")]
    pub timeout_sec: u64,
    #[serde(default = "default_max_px")]
    pub max_px: u32,
    #[serde(default = "default_overlap")]
    pub tile_overlap: u32,
    #[serde(default)]
    pub temperature: f64,
    /// 某些实现不认 `system` role：把约束并进第一条 user 消息。
    #[serde(default)]
    pub system_as_user: bool,
    /// 新版 OpenAI 用 `max_completion_tokens`。
    #[serde(default)]
    pub use_max_completion_tokens: bool,
}

fn default_max_tokens() -> u32 {
    MAX_TOKENS
}

fn default_timeout() -> u64 {
    TIMEOUT_SEC
}

fn default_max_px() -> u32 {
    MAX_PX
}

fn default_overlap() -> u32 {
    TILE_OVERLAP
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            active: String::new(),
            providers: Vec::new(),
            max_tokens: MAX_TOKENS,
            timeout_sec: TIMEOUT_SEC,
            max_px: MAX_PX,
            tile_overlap: TILE_OVERLAP,
            temperature: 0.0,
            system_as_user: false,
            use_max_completion_tokens: false,
        }
    }
}

impl AiConfig {
    /// 当前该用的那条供应商（顺带校验它填全了）。
    pub fn active_provider(&self) -> Result<&Provider, String> {
        let id = self.active.trim();
        let found = if id.is_empty() {
            self.providers.first()
        } else {
            self.providers.iter().find(|provider| provider.id == id)
        };
        let provider = found.ok_or_else(|| {
            "还没配置 AI 识别：去「设置 → AI 识别」加一个供应商，并填上 base_url / 模型 / key"
                .to_string()
        })?;
        let label = provider.label();
        if provider.base_url.trim().is_empty() {
            return Err(format!(
                "供应商「{label}」没有填 base_url（形如 https://api.example.com/v1）"
            ));
        }
        if !provider.base_url.trim().starts_with("http") {
            return Err(format!("供应商「{label}」的 base_url 要以 http:// 或 https:// 开头"));
        }
        if provider.model.trim().is_empty() {
            return Err(format!("供应商「{label}」没有填模型名"));
        }
        if provider.api_key.trim().is_empty() {
            return Err(format!("供应商「{label}」还没有填 API key"));
        }
        Ok(provider)
    }

    /// `<base_url>/chat/completions`（容忍末尾多个斜杠）。
    pub fn endpoint(&self) -> Result<String, String> {
        let provider = self.active_provider()?;
        Ok(format!(
            "{}/chat/completions",
            provider.base_url.trim().trim_end_matches('/')
        ))
    }
}

/// `carre/config/ai.json`
pub fn config_path() -> PathBuf {
    carre_core::paths::config_dir().join("ai.json")
}

/// 读配置；文件缺失 / 解析失败都退回默认值（设置页要能读到一个空模板）。
pub fn load_optional() -> AiConfig {
    let path = config_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return AiConfig::default();
    };
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_else(|err| {
        crate::log_warn!("{} 解析失败，按空配置处理：{err}", path.display());
        AiConfig::default()
    })
}

/// 读配置，并要求当前供应商可用（识别命令走这条）。
pub fn load() -> Result<AiConfig, String> {
    let cfg = load_optional();
    cfg.active_provider()?;
    Ok(cfg)
}

/// key 脱敏：只留后 3 位。界面上、日志里都只出现这个。
pub fn mask_key(key: &str) -> String {
    let key = key.trim();
    if key.is_empty() {
        return String::new();
    }
    // 太短的 key 连后 3 位都不给，否则等于把整把钥匙贴出去
    if key.chars().count() <= 6 {
        return "…".to_string();
    }
    let tail: String = {
        let chars: Vec<char> = key.chars().collect();
        chars[chars.len() - 3..].iter().collect()
    };
    format!("…{tail}")
}

/// 这是不是一个脱敏值（前端把掩码原样传回来时，不能拿它覆盖真 key）。
pub fn is_masked(key: &str) -> bool {
    key.trim().starts_with('…')
}

/// 把前端传来的配置和盘上的旧配置合并：**掩码的 key 保留旧的**。
pub fn merge_secrets(mut incoming: AiConfig, previous: &AiConfig) -> AiConfig {
    for provider in incoming.providers.iter_mut() {
        if !is_masked(&provider.api_key) {
            continue;
        }
        match previous
            .providers
            .iter()
            .find(|old| old.id == provider.id)
        {
            Some(old) => provider.api_key = old.api_key.clone(),
            // 新加的供应商带了个掩码 key：说明前端没填，清空让 `active_provider` 报错
            None => provider.api_key.clear(),
        }
    }
    incoming
}

fn validate(cfg: &AiConfig) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for provider in &cfg.providers {
        let id = provider.id.trim();
        if id.is_empty() {
            return Err(format!("供应商「{}」缺少 id", provider.label()));
        }
        if id.contains('/') || id.contains('\\') {
            return Err(format!("供应商 id「{id}」不能带斜杠"));
        }
        if seen.contains(&id) {
            return Err(format!("供应商 id「{id}」重复了"));
        }
        seen.push(id);
    }
    if !cfg.active.trim().is_empty() && !cfg.providers.iter().any(|p| p.id == cfg.active) {
        return Err(format!("active 指向的供应商「{}」不存在", cfg.active));
    }
    Ok(())
}

/// 落盘（先合并掩码 key，再原子写）。返回**真正保存的**配置。
pub fn save(incoming: AiConfig) -> Result<AiConfig, String> {
    let merged = merge_secrets(incoming, &load_optional());
    validate(&merged)?;
    let text = serde_json::to_string_pretty(&merged).map_err(|e| format!("序列化失败：{e}"))?;
    carre_core::catalog::write_atomic(&config_path(), format!("{text}\n").as_bytes())?;
    Ok(merged)
}


fn data_url(jpeg: &[u8]) -> String {
    format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(jpeg)
    )
}

// ===================================================================
// 请求体（纯函数，测试直接断言 JSON）
// ===================================================================

/// 重试时要回灌的内容：上一版输出 + 解析错误。
pub struct Retry<'a> {
    pub previous: &'a str,
    pub error: &'a str,
}

/// 组装 `messages`。
pub fn build_messages(
    cfg: &AiConfig,
    images: &[String],
    note: &str,
    retry: Option<Retry<'_>>,
) -> Vec<Value> {
    let note = note.trim();
    let ask = if note.is_empty() {
        "按上面的约束识别这张（这些）规格表图片，只输出 JSON 对象。".to_string()
    } else {
        format!("补充说明：{note}\n\n只输出 JSON 对象，不要解释。")
    };
    let mut messages: Vec<Value> = Vec::new();
    let mut user_content: Vec<Value> = Vec::new();
    if cfg.system_as_user {
        // 有些实现不认 system role：把整份约束并进第一条 user 消息
        user_content.push(json!({"type": "text", "text": CHECK_PROMPT}));
    } else {
        messages.push(json!({"role": "system", "content": CHECK_PROMPT}));
    }
    user_content.push(json!({"type": "text", "text": ask}));
    for url in images {
        user_content.push(json!({"type": "image_url", "image_url": {"url": url}}));
    }
    messages.push(json!({"role": "user", "content": user_content}));
    if let Some(retry) = retry {
        messages.push(json!({
            "role": "assistant",
            "content": truncate(retry.previous, RETRY_ECHO),
        }));
        messages.push(json!({
            "role": "user",
            "content": format!(
                "你的输出不是合法 JSON：{}\n请只输出一个 JSON 对象，不要围栏、不要任何解释。",
                retry.error
            ),
        }));
    }
    messages
}

/// 组装完整请求体。两个兼容开关只改键名，不改值。
pub fn build_payload(cfg: &AiConfig, model: &str, messages: Vec<Value>) -> Value {
    let mut payload = json!({
        "model": model,
        "temperature": cfg.temperature,
        "messages": messages,
    });
    if let Some(map) = payload.as_object_mut() {
        let key = if cfg.use_max_completion_tokens {
            "max_completion_tokens"
        } else {
            "max_tokens"
        };
        map.insert(key.to_string(), json!(cfg.max_tokens));
    }
    payload
}

/// 从响应里取正文：`choices[0].message.content`，兼容「分段数组」写法。
pub fn extract_content(body: &str) -> Result<String, String> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| format!("返回的不是 JSON：{}", brief(body)))?;
    if let Some(message) = value
        .get("error")
        .and_then(|error| error.get("message"))
        .and_then(Value::as_str)
    {
        return Err(format!("服务端报错：{message}"));
    }
    let content = value
        .pointer("/choices/0/message/content")
        .ok_or_else(|| format!("响应里没有 choices[0].message.content：{}", brief(body)))?;
    let text = match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join(""),
        _ => String::new(),
    };
    if text.trim().is_empty() {
        return Err("模型返回了空内容（可能被内容过滤或 max_tokens 用尽）".to_string());
    }
    Ok(text)
}

fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let head: String = text.chars().take(limit).collect();
    format!("{head}…（后略）")
}

/// 取前 160 个字符用于报错。
fn brief(text: &str) -> String {
    truncate(text.trim(), 160)
}

// ===================================================================
// 联网：trait Vision + 一个 OpenAI 兼容实现
// ===================================================================

/// 模型调用的最小接口。测试里注入假实现，端到端不联网。
pub trait Vision {
    fn model(&self) -> String;
    fn ask(&self, images: &[String], note: &str, retry: Option<Retry<'_>>) -> Result<String, String>;
}

/// OpenAI 兼容的 `chat/completions`。
pub struct HttpVision {
    cfg: AiConfig,
    provider: Provider,
}

impl HttpVision {
    pub fn from_config() -> Result<Self, String> {
        let cfg = load()?;
        let provider = cfg.active_provider()?.clone();
        Ok(Self { cfg, provider })
    }

    fn agent(&self) -> ureq::Agent {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(self.cfg.timeout_sec.clamp(10, 600))))
            // 4xx/5xx 自己处理：服务端的报错正文比状态码有用得多
            .http_status_as_error(false)
            .tls_config(tls_config())
            .build();
        ureq::Agent::new_with_config(config)
    }
}

/// TLS 口径：**必须显式指定 native-tls**。
///
/// 只启用了 `native-tls` 特性（不引 rustls，省约 1 MB），而 ureq 3 默认 provider 是
/// Rustls 且文档写明「never picked up automatically」。漏掉这行的后果不是报错，是
/// **第一次 https 请求 panic**；release 是 `panic = "abort"` → 整个程序当场退出，
/// 用户看到的就是「点 AI 识别直接闪退」。单测 `agent_uses_native_tls` 钉住这条。
fn tls_config() -> ureq::tls::TlsConfig {
    ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .build()
}

impl Vision for HttpVision {
    fn model(&self) -> String {
        self.provider.model.clone()
    }

    fn ask(&self, images: &[String], note: &str, retry: Option<Retry<'_>>) -> Result<String, String> {
        let messages = build_messages(&self.cfg, images, note, retry);
        let payload = build_payload(&self.cfg, &self.provider.model, messages);
        let endpoint = self.cfg.endpoint()?;
        let mut response = self
            .agent()
            .post(&endpoint)
            .header("Authorization", format!("Bearer {}", self.provider.api_key.trim()))
            .header("Content-Type", "application/json")
            .send_json(&payload)
            .map_err(|err| explain(err, &self.provider))?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("读返回内容失败：{e}"))?;
        if !(200..300).contains(&status) {
            return Err(status_error(status, &text, &self.provider));
        }
        extract_content(&text)
    }
}

/// 把 `ureq` 的错误翻成人话（表格见 `docs/ai-checks.md` §5.5）。
fn explain(err: ureq::Error, provider: &Provider) -> String {
    let host = host_of(&provider.base_url);
    match err {
        ureq::Error::StatusCode(code) => format!("服务端返回 HTTP {code}"),
        ureq::Error::Timeout(_) => {
            "请求超时了：可以在「设置 → AI 识别」把超时调大，或者先少挂几张图".to_string()
        }
        ureq::Error::HostNotFound => format!("找不到主机 {host}，检查 base_url 与网络"),
        ureq::Error::Io(inner) => format!("连不上 {host}：{inner}（检查 base_url 与网络）"),
        ureq::Error::BadUri(uri) => format!("base_url 不是合法地址：{uri}"),
        other => format!("请求失败：{other}"),
    }
}

fn status_error(status: u16, body: &str, provider: &Provider) -> String {
    let host = host_of(&provider.base_url);
    let server = extract_error_message(body);
    let hint = match status {
        401 | 403 => "key 无效，或者这个 key 没有该模型的权限".to_string(),
        404 => format!("地址或模型名不对：{host} 上可能少了 /v1，或者没有「{}」这个模型", provider.model),
        413 => "图片太大，可在「设置 → AI 识别」把最大像素调小".to_string(),
        429 => "触发限流了，稍等一会儿再试".to_string(),
        _ => "服务端拒绝了这次请求".to_string(),
    };
    match server {
        Some(message) => format!("HTTP {status}：{hint}（服务端说：{message}）"),
        None => format!("HTTP {status}：{hint}（返回：{}）", brief(body)),
    }
}

fn extract_error_message(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    value
        .pointer("/error/message")
        .and_then(Value::as_str)
        .map(|text| truncate(text, 200))
}

/// `https://api.example.com/v1` → `api.example.com`（提示里只说主机）。
fn host_of(base_url: &str) -> String {
    let rest = base_url
        .trim()
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(base_url.trim());
    rest.split('/').next().unwrap_or(rest).to_string()
}

// ===================================================================
// 识别：调用 → 解析 → 失败回灌一次
// ===================================================================

/// 一次成功识别的结果。
#[derive(Debug)]
pub struct Recognized {
    pub file: CheckFile,
    pub warnings: Vec<String>,
    pub model: String,
    pub images: usize,
    /// 送出去的图（旋转后）的尺寸，界面上显示「1200×1300 · 2 片」。
    pub width: u32,
    pub height: u32,
}

/// 命令层入口：读图、切片、调模型、解析。（**重活，必须在 `spawn_blocking` 里跑**）
pub fn recognize(path: &Path, rotation: u32, note: &str) -> Result<Recognized, String> {
    let vision = HttpVision::from_config()?;
    let prepared = prepare_path(path, rotation, vision.cfg.max_px, vision.cfg.tile_overlap)?;
    let mut result = recognize_with(&vision, &prepared, note)?;
    // 切片提示（「被切成 N 片」）也带给界面，和解析告警一起显示
    let mut warnings = prepared.warnings.clone();
    warnings.extend(result.warnings);
    result.warnings = warnings;
    Ok(result)
}

/// 识别并要求能解析成校核表；解析失败回灌一次（模型常第二次就对了）。
pub fn recognize_with(
    vision: &dyn Vision,
    prepared: &Prepared,
    note: &str,
) -> Result<Recognized, String> {
    if prepared.images.is_empty() {
        return Err("没有可发送的图片".to_string());
    }
    let urls: Vec<String> = prepared.images.iter().map(|jpeg| data_url(jpeg)).collect();
    let raw = vision.ask(&urls, note, None)?;
    let parsed = match parse_model_output(&raw) {
        Ok(parsed) => parsed,
        Err(first) => {
            crate::log_warn!("AI 输出解析失败，回灌重试：{first}");
            let retry = Retry {
                previous: &raw,
                error: &first,
            };
            let again = vision.ask(&urls, note, Some(retry))?;
            parse_model_output(&again).map_err(|second| {
                format!(
                    "模型输出解析失败：{second}\n（已自动重试 1 次，原始输出开头：{}）",
                    brief(&again)
                )
            })?
        }
    };
    Ok(Recognized {
        file: parsed.file,
        warnings: parsed.warnings,
        model: vision.model(),
        images: prepared.images.len(),
        width: prepared.width,
        height: prepared.height,
    })
}

/// 「测试连接」：不带图，只确认 base_url / key / 模型名这三样能通。
pub fn test_connection() -> Result<String, String> {
    let vision = HttpVision::from_config()?;
    let reply = vision.ask(&[], "这是一次连通性测试，请只回复两个字：可用", None)?;
    Ok(format!(
        "{} · {} 连接正常（模型回了：{}）",
        vision.provider.label(),
        vision.provider.model,
        brief(reply.trim())
    ))
}

// ===================================================================
// 测试
// ===================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn cfg() -> AiConfig {
        AiConfig {
            active: "demo".to_string(),
            providers: vec![Provider {
                id: "demo".to_string(),
                name: "演示".to_string(),
                base_url: "https://api.example.com/v1".to_string(),
                model: "demo-vl".to_string(),
                api_key: "sk-1234567890abc".to_string(),
                note: String::new(),
            }],
            ..AiConfig::default()
        }
    }

    #[test]
    fn masks_all_but_last_three() {
        assert_eq!(mask_key("sk-1234567890abc"), "…abc");
        assert_eq!(mask_key("short"), "…");
        assert_eq!(mask_key(""), "");
        assert!(is_masked(&mask_key("sk-1234567890abc")));
    }

    #[test]
    fn masked_key_keeps_the_stored_one() {
        let mut incoming = cfg();
        incoming.providers[0].api_key = "…abc".to_string();
        let merged = merge_secrets(incoming, &cfg());
        assert_eq!(merged.providers[0].api_key, "sk-1234567890abc");
    }

    #[test]
    fn new_provider_with_masked_key_stays_empty() {
        let mut incoming = cfg();
        incoming.providers.push(Provider {
            id: "fresh".to_string(),
            api_key: "…xyz".to_string(),
            ..Provider::default()
        });
        let merged = merge_secrets(incoming, &cfg());
        assert_eq!(merged.providers[1].api_key, "");
    }

    #[test]
    fn active_provider_reports_what_is_missing() {
        let mut broken = AiConfig::default();
        assert!(broken.active_provider().unwrap_err().contains("还没配置"));
        broken.providers.push(Provider::default());
        let err = broken.active_provider().unwrap_err();
        assert!(err.contains("base_url"), "{err}");
        let mut no_key = cfg();
        no_key.providers[0].api_key.clear();
        assert!(no_key.active_provider().unwrap_err().contains("API key"));
    }

    #[test]
    fn endpoint_tolerates_trailing_slash() {
        let mut trailing = cfg();
        trailing.providers[0].base_url = "https://api.example.com/v1///".to_string();
        assert_eq!(
            trailing.endpoint().unwrap(),
            "https://api.example.com/v1/chat/completions"
        );
    }

    #[test]
    fn payload_uses_the_configured_token_key() {
        let mut plain = cfg();
        plain.max_tokens = 1234;
        let payload = build_payload(&plain, "demo-vl", vec![]);
        assert_eq!(payload["max_tokens"], 1234);
        assert!(payload.get("max_completion_tokens").is_none());

        let mut modern = plain.clone();
        modern.use_max_completion_tokens = true;
        let payload = build_payload(&modern, "demo-vl", vec![]);
        assert_eq!(payload["max_completion_tokens"], 1234);
        assert!(payload.get("max_tokens").is_none());
    }

    #[test]
    fn messages_carry_prompt_images_and_retry() {
        let messages = build_messages(
            &cfg(),
            &["data:image/jpeg;base64,AAA".to_string()],
            "表格在下半部分",
            None,
        );
        assert_eq!(messages[0]["role"], "system");
        assert!(messages[0]["content"].as_str().unwrap().contains("kind"));
        let content = messages[1]["content"].as_array().unwrap();
        assert_eq!(content[0]["type"], "text");
        assert!(content[0]["text"].as_str().unwrap().contains("表格在下半部分"));
        assert_eq!(content[1]["image_url"]["url"], "data:image/jpeg;base64,AAA");

        let retry = Retry {
            previous: "抱歉我不能",
            error: "找不到 JSON 对象",
        };
        let messages = build_messages(&cfg(), &[], "", Some(retry));
        assert_eq!(messages[2]["role"], "assistant");
        assert!(messages[3]["content"].as_str().unwrap().contains("不是合法 JSON"));
    }

    #[test]
    fn agent_uses_native_tls() {
        // 退回 Rustls 默认值 → 第一次 https 会 panic，release(panic=abort) 直接闪退
        assert_eq!(tls_config().provider(), ureq::tls::TlsProvider::NativeTls);
    }

    #[test]
    fn system_as_user_moves_the_prompt_into_the_user_message() {
        let mut compat = cfg();
        compat.system_as_user = true;
        let messages = build_messages(&compat, &[], "", None);
        assert_eq!(messages.len(), 1);
        let content = messages[0]["content"].as_array().unwrap();
        assert!(content[0]["text"].as_str().unwrap().contains("kind"));
    }

    #[test]
    fn extracts_content_from_both_shapes() {
        let plain = r#"{"choices":[{"message":{"content":"{\"a\":1}"}}]}"#;
        assert_eq!(extract_content(plain).unwrap(), "{\"a\":1}");
        let parted = r#"{"choices":[{"message":{"content":[{"type":"text","text":"{\"a\":"},{"type":"text","text":"1}"}]}}]}"#;
        assert_eq!(extract_content(parted).unwrap(), "{\"a\":1}");
        let failed = r#"{"error":{"message":"余额不足"}}"#;
        assert!(extract_content(failed).unwrap_err().contains("余额不足"));
        assert!(extract_content("not json").unwrap_err().contains("不是 JSON"));
        assert!(extract_content(r#"{"choices":[]}"#).unwrap_err().contains("content"));
    }

    #[test]
    fn status_errors_say_what_to_do() {
        let provider = cfg().providers.remove(0);
        let unauthorized = status_error(401, "{}", &provider);
        assert!(unauthorized.contains("key 无效"), "{unauthorized}");
        let missing = status_error(404, "{}", &provider);
        assert!(missing.contains("/v1"), "{missing}");
        let body = r#"{"error":{"message":"image too large"}}"#;
        assert!(status_error(400, body, &provider).contains("image too large"));
        assert_eq!(host_of("https://api.example.com/v1"), "api.example.com");
    }

    /// 假模型：第一次给脏输出，第二次给干净 JSON。
    struct FakeVision {
        replies: Vec<String>,
        calls: Cell<usize>,
    }

    impl FakeVision {
        fn new(replies: Vec<String>) -> Self {
            Self {
                replies,
                calls: Cell::new(0),
            }
        }
    }

    impl Vision for FakeVision {
        fn model(&self) -> String {
            "fake-vl".to_string()
        }

        fn ask(&self, images: &[String], _note: &str, retry: Option<Retry<'_>>) -> Result<String, String> {
            assert!(!images.is_empty());
            if retry.is_some() {
                assert!(retry.as_ref().unwrap().error.contains("JSON"));
            }
            let index = self.calls.get();
            self.calls.set(index + 1);
            Ok(self.replies[index.min(self.replies.len() - 1)].clone())
        }
    }

    fn prepared_one() -> Prepared {
        Prepared {
            images: vec![vec![0xFF, 0xD8, 0xFF, 0x00]],
            warnings: Vec::new(),
            width: 1200,
            height: 1300,
        }
    }

    #[test]
    fn retries_once_when_the_model_wraps_json_in_prose() {
        let good = r#"{"columns":[{"key":"d","kind":"key"},{"key":"s","kind":"range"}],
                       "rows":[{"d":"6","s":{"min":9.64,"max":10.0}}]}"#;
        let vision = FakeVision::new(vec!["我需要先说明一下……".to_string(), good.to_string()]);
        let recognized = recognize_with(&vision, &prepared_one(), "").unwrap();
        assert_eq!(vision.calls.get(), 2);
        assert_eq!(recognized.file.rows.len(), 1);
        assert_eq!(recognized.model, "fake-vl");
        assert_eq!(recognized.images, 1);
    }

    #[test]
    fn gives_up_with_the_raw_output_after_one_retry() {
        let vision = FakeVision::new(vec!["我不确定".to_string()]);
        let err = recognize_with(&vision, &prepared_one(), "").unwrap_err();
        assert!(err.contains("已自动重试 1 次"), "{err}");
        assert_eq!(vision.calls.get(), 2);
    }
}
