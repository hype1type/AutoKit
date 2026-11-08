//! `carre/config/ai.json`：供应商列表、key 掩码、合并与落盘。
//!
//! 从 `ai.rs` 拆出来的原因：那边已经压到 800 行的线（AGENTS §1.2），而「配置长什么样、
//! 怎么存」和「请求怎么发」本来就是两件事。拆开之后这里没有网络、没有 UI，
//! 掩码 / 合并 / 校验都能直接单测。
//!
//! 一个刻意的取舍：**配置字段只增不改名**。`ai.json` 是用户手改过的文件，
//! 改字段名等于把人家填的 key 和模型名丢掉；新字段一律给 `serde(default)`。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

// ---- 默认值（都是「改了也不会崩」的量，配置文件里可覆盖） ----

/// 一次回答的输出上限（**含推理模型的思考 token**）。
///
/// 8000 不够用：实测 `deepseek-flash` 认一张 1277×1589 的规格表就烧掉 5k 思考 token，
/// 表格再宽一点就会在 `finish_reason = length` 处被砍断。截断会自动翻倍重试一次
/// （见 `ai::HttpVision::ask`），这里给一个不那么容易撞上限的默认值。
pub(crate) const MAX_TOKENS: u32 = 16000;
/// 自动翻倍时的上限（再大有些服务端会直接 400）。
pub(crate) const MAX_TOKENS_CAP: u32 = 32000;
pub(crate) const TIMEOUT_SEC: u64 = 120;
/// 单张图的像素上限：默认 160 万，刚好让常见的 1200×1300 单张通过、不切片。
pub(crate) const MAX_PX: u32 = 1_600_000;
pub(crate) const TILE_OVERLAP: u32 = 120;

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
    /// 要求服务端按 JSON 输出（`response_format: {"type":"json_object"}`）。
    ///
    /// **默认开**，理由是实测：同一个模型、同一张图，不带这一项时推理模型会把整份
    /// `max_tokens` 烧在思考上（`reasoning_tokens = 8000`、`content` 为空、
    /// `finish_reason = length`），用户看到的就是「AI 解析失败」。带上之后它只思考
    /// 5k、正文正常吐出，而且快十几秒。服务端不认这个字段时会自动去掉重发
    /// （见 [`HttpVision::ask`]）。
    #[serde(default = "default_json_mode")]
    pub json_mode: bool,
}

fn default_max_tokens() -> u32 {
    MAX_TOKENS
}

fn default_json_mode() -> bool {
    true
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
            json_mode: default_json_mode(),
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
