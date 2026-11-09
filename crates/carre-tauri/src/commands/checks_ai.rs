//! AI 识别规格图 → 校核文件（命令层）。
//!
//! 这一层只做四件事：**取槽位图 → 调 `ai` 适配层 → 补 `识别` 留痕 → 交给
//! `checks::save_check_file` 落盘**。识别规则在 `carre_core::check`，
//! HTTP 在 `crate::ai`，落盘口径在 `checks.rs` —— 这里不写规则。
//!
//! 为什么单独一个文件：`checks.rs` 已经压到 800 行的线（AGENTS §1.2），
//! 而且 AI 这一路的命令是唯一会**联网**的，单独放便于在护栏里点名。

use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Runtime, State};

use carre_core::check::{AiTrace, CheckFile, CHECK_PROMPT_VERSION};

use crate::ai::{self, AiConfig, Provider};
use crate::commands::checks::{save_check_file, CheckRow};
use crate::state::AppState;

/// 识别一次的结果：草稿表 + 告警 + 本次开销（前端预览用）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiRecognizeResult {
    /// 识别出来的草稿（**还没落盘**，用户在预览里确认/改完之后再调 `check_ai_save`）
    pub file: CheckFile,
    /// 可以照常使用、但需要人看一眼的地方（缺主键、`null` 格子、切片提示…）
    pub warnings: Vec<String>,
    pub model: String,
    /// 实际发出去的图片数（长图会被切片）
    pub images: usize,
    /// 送出去的图（旋转后）的尺寸
    pub width: u32,
    pub height: u32,
    pub elapsed_ms: u64,
}

/// 设置页看到的一条供应商（key 只给后 3 位）。
#[derive(Serialize)]
pub struct ProviderView {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub model: String,
    /// 脱敏后的 key（`…abc`）；前端原样传回来时后端会保留盘上的真 key
    pub api_key: String,
    pub note: String,
    /// 有没有存过 key（前端据此提示「还没填 key」）
    pub has_key: bool,
}

/// 设置页看到的完整配置。
///
/// 字段名与 `ai.json` 保持一致（snake_case），所以前端可以把这份视图**改完直接传回**
/// `check_ai_apply_config` —— `api_key` 是掩码，后端会自动保留真 key。
#[derive(Serialize)]
pub struct AiConfigView {
    pub active: String,
    pub providers: Vec<ProviderView>,
    pub max_tokens: u32,
    pub timeout_sec: u64,
    pub max_px: u32,
    pub tile_overlap: u32,
    pub temperature: f64,
    pub system_as_user: bool,
    pub use_max_completion_tokens: bool,
    /// 要求服务端按 JSON 输出（`response_format`）；设置页可关
    pub json_mode: bool,
    /// 现在能不能直接点「识别」（有供应商且 base_url / 模型 / key 都齐）
    pub ready: bool,
    /// 不能用的原因（能用时是空串）
    pub message: String,
}

fn provider_view(provider: &Provider) -> ProviderView {
    ProviderView {
        id: provider.id.clone(),
        name: provider.name.clone(),
        base_url: provider.base_url.clone(),
        model: provider.model.clone(),
        api_key: ai::mask_key(&provider.api_key),
        note: provider.note.clone(),
        has_key: !provider.api_key.trim().is_empty(),
    }
}

fn view(cfg: &AiConfig) -> AiConfigView {
    let (ready, message) = match cfg.active_provider() {
        Ok(_) => (true, String::new()),
        Err(err) => (false, err),
    };
    AiConfigView {
        active: cfg.active.clone(),
        providers: cfg.providers.iter().map(provider_view).collect(),
        max_tokens: cfg.max_tokens,
        timeout_sec: cfg.timeout_sec,
        max_px: cfg.max_px,
        tile_overlap: cfg.tile_overlap,
        temperature: cfg.temperature,
        system_as_user: cfg.system_as_user,
        use_max_completion_tokens: cfg.use_max_completion_tokens,
        json_mode: cfg.json_mode,
        ready,
        message,
    }
}

/// 命令：读 AI 配置（key 已脱敏）。
#[tauri::command]
pub fn check_ai_config() -> AiConfigView {
    view(&ai::load_optional())
}

/// 命令：保存 AI 配置。
///
/// `api_key` 若以 `…` 开头（前端回传的是掩码），保留盘上原来的真 key，
/// 所以「只改模型名、不动 key」这种操作不会把 key 抹掉。
#[tauri::command]
pub fn check_ai_apply_config(config: AiConfig) -> Result<AiConfigView, String> {
    let saved = ai::save(config)?;
    Ok(view(&saved))
}

/// 命令：测试连接（不带图，只确认 base_url / key / 模型名能通）。
#[tauri::command]
pub async fn check_ai_test() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(ai::test_connection)
        .await
        .map_err(|err| format!("测试任务异常结束：{err}"))?
}

/// 取某个槽位的图：`(路径, 旋转角)`。
fn slot_image(state: &AppState, code: &str, slot: &str) -> Result<(PathBuf, u32), String> {
    let bundle = crate::commands::image::slots(state, code);
    let hit = bundle
        .slots
        .iter()
        .find(|info| info.slot == slot)
        .ok_or_else(|| {
            let names: Vec<&str> = bundle.slots.iter().map(|info| info.slot.as_str()).collect();
            format!("没有「{slot}」这个槽位（这里的槽位是 {}）", names.join(" / "))
        })?;
    let path = hit.path.clone().ok_or_else(|| {
        format!(
            "编号 {code} 的「{slot}」槽位还没有挂图 —— 先在目录里挂一张，或者换一个有图的槽位"
        )
    })?;
    Ok((PathBuf::from(path), hit.rotation))
}

/// 命令：识别一个编号某个槽位的图，返回**草稿**（不落盘）。
///
/// 联网 + 图片编码都是重活，必须 `spawn_blocking`（护栏见 `command_async_guard.rs`）。
#[tauri::command]
pub async fn check_ai_recognize<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    code: String,
    slot: String,
    note: String,
    job_id: Option<String>,
) -> Result<AiRecognizeResult, String> {
    // 先在主线程把路径取出来：`State` 不跨 await 借，省得担心 Send
    let (path, rotation) = slot_image(state.inner(), &code, &slot)?;
    let job = crate::jobs::Job::attach("ai", job_id);
    let started = std::time::Instant::now();

    // `total = 0`：等模型返回这段时间算不出百分比，界面按不确定进度显示
    job.progress(&app, 0, 0, "正在识别（等模型返回）…");

    let recognized = tauri::async_runtime::spawn_blocking(move || {
        // `ureq` 是阻塞的、没有中断接口：识别丢进独立线程，外面按取消标志轮询。
        // 取消后这个线程会把这次请求跑完（结果丢弃），但不会再碰任何文件。
        let worker = std::thread::spawn(move || ai::recognize(&path, rotation, &note));
        loop {
            if worker.is_finished() {
                return worker
                    .join()
                    .unwrap_or_else(|_| Err("识别线程异常结束".into()));
            }
            if job.cancelled() {
                return Err(crate::jobs::CANCELLED.to_string());
            }
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
    })
    .await
    .map_err(|err| format!("识别任务异常结束：{err}"))??;

    let elapsed_ms = started.elapsed().as_millis() as u64;

    let mut file = recognized.file;
    file.meta.ai = Some(AiTrace {
        model: recognized.model.clone(),
        prompt_version: CHECK_PROMPT_VERSION.to_string(),
        at: carre_core::page::now_text(),
        images: recognized.images,
    });
    crate::log_info!(
        "AI 识别 {} / {}：{} 行 · {} 张图 · {} ms",
        code,
        slot,
        file.rows.len(),
        recognized.images,
        elapsed_ms
    );
    Ok(AiRecognizeResult {
        file,
        warnings: recognized.warnings,
        model: recognized.model,
        images: recognized.images,
        width: recognized.width,
        height: recognized.height,
        elapsed_ms,
    })
}

/// 命令：把**粘贴进来的 JSON** 变成同一份草稿（不联网）。
///
/// 为什么要有这条：网页端 AI 一次就能给对，比在程序里等两分钟省事得多，
/// 而用户手上已经有那份 JSON 了 —— 与其让他在外部工具里转成文件再「导入」，
/// 不如直接贴进来走同一条预览 → 改格 → 保存的路。
///
/// 解析口径与模型输出完全一致（`parse_model_output`，剥围栏 / 尾逗号 / 前后废话），
/// 所以这里**不写第二套规则**。
#[tauri::command]
pub fn check_ai_import_text(
    code: String,
    text: String,
) -> Result<AiRecognizeResult, String> {
    let parsed = carre_core::check::parse_model_output(&text)?;
    crate::log_info!("粘贴 JSON 作为校核草稿：{code}（{} 行）", parsed.file.rows.len());
    Ok(AiRecognizeResult {
        file: parsed.file,
        warnings: parsed.warnings,
        model: "粘贴的 JSON".to_string(),
        images: 0,
        width: 0,
        height: 0,
        elapsed_ms: 0,
    })
}

/// 命令：把用户确认过的草稿落盘（口径与 `check_import` 完全一致）。
#[tauri::command]
pub fn check_ai_save(
    state: State<'_, AppState>,
    code: String,
    file: CheckFile,
    overwrite: bool,
) -> Result<CheckRow, String> {
    save_check_file(state.inner(), &code, file, overwrite)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> AiConfig {
        AiConfig {
            active: "demo".to_string(),
            providers: vec![Provider {
                id: "demo".to_string(),
                name: "演示".to_string(),
                base_url: "https://api.example.com/v1".to_string(),
                model: "demo-vl".to_string(),
                api_key: "sk-abcdef123456".to_string(),
                note: String::new(),
            }],
            ..AiConfig::default()
        }
    }

    #[test]
    fn view_masks_the_key_and_reports_readiness() {
        let ready = view(&cfg());
        assert!(ready.ready, "{}", ready.message);
        assert_eq!(ready.providers[0].api_key, "…456");
        assert!(ready.providers[0].has_key);

        let missing = view(&AiConfig::default());
        assert!(!missing.ready);
        assert!(missing.message.contains("还没配置"), "{}", missing.message);
        assert!(missing.providers.is_empty());
    }

    /// 设置页的开关读的是这个字段：视图里漏掉它，用户关掉「要求 JSON 输出」也不生效。
    #[test]
    fn view_carries_the_json_mode_switch() {
        assert!(view(&cfg()).json_mode);
        let mut off = cfg();
        off.json_mode = false;
        assert!(!view(&off).json_mode);
    }

    #[test]
    fn slot_name_is_checked_before_hitting_the_network() {
        let state = crate::test_support::state();
        let err = slot_image(&state, "Q32005", "不存在的槽位").unwrap_err();
        assert!(err.contains("槽位"), "{err}");
    }
}
