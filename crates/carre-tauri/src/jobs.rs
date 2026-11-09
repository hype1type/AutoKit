//! 长任务的进度与取消。
//!
//! 备份、还原、扫孤儿图片、AI 识别都要跑几秒到几分钟。以前这些命令是「一次
//! `invoke` 进去、回来才有结果」：界面上只有一个转圈的按钮，用户既不知道做到哪了，
//! 也没法中止（点了取消只能等它做完）。
//!
//! 这里给每个任务一个 id + 一个取消标志，配合两个约定：
//!
//! - 命令开跑前 `Job::new()` 登记，跑完 `finish()` 注销；
//! - 干活过程中调 `job.progress(app, done, total, text)` 发事件（`job:progress`），
//!   每一步检查 `job.cancelled()`；返回 [`CANCELLED`] 表示用户按了取消。
//!
//! `total = 0` 表示「算不出总数」（比如等模型返回），界面显示成不确定进度条。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};

/// 用户取消时命令返回的错误文本。前端按这个字符串识别「不是失败，是取消」。
pub const CANCELLED: &str = "已取消";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobProgress {
    pub id: String,
    pub kind: String,
    pub done: u64,
    /// 0 = 算不出总数（不确定进度）。
    pub total: u64,
    pub text: String,
}

fn registry() -> &'static Mutex<HashMap<String, Arc<AtomicBool>>> {
    static JOBS: OnceLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn next_id() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    format!("job-{nanos:x}-{}", SEQ.fetch_add(1, Ordering::Relaxed))
}

/// 一个正在跑的长任务。
pub struct Job {
    id: String,
    kind: String,
    flag: Arc<AtomicBool>,
}

impl Job {
    pub fn new(kind: &str) -> Self {
        Self::attach(kind, None)
    }

    /// 用前端给的 id 登记（前端要先拿到 id 才能点「取消」）。
    ///
    /// 前端没给就自己生成 —— 老调用方（脚本、测试）不传 job 也能跑，只是没法取消。
    pub fn attach(kind: &str, id: Option<String>) -> Self {
        let id = id.filter(|s| !s.trim().is_empty()).unwrap_or_else(next_id);
        let flag = Arc::new(AtomicBool::new(false));
        registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.clone(), flag.clone());
        Self {
            id,
            kind: kind.to_string(),
            flag,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// 用户按了取消没有。
    pub fn cancelled(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
    }

    /// 发一条进度。事件发不出去（窗口已经关了）不算错误 —— 任务本身还能继续跑完。
    pub fn progress<R: Runtime>(&self, app: &AppHandle<R>, done: u64, total: u64, text: &str) {
        let _ = app.emit(
            "job:progress",
            JobProgress {
                id: self.id.clone(),
                kind: self.kind.clone(),
                done,
                total,
                text: text.to_string(),
            },
        );
    }

    /// 取消标志的副本：交给 `spawn_blocking` 里的重活去查（`Job` 本身不跨线程）。
    pub fn flag(&self) -> Arc<AtomicBool> {
        self.flag.clone()
    }

    /// 注销。调用方**必须**在成功和失败路径上都调到 —— 否则登记表会越跑越长。
    pub fn finish(&self) {
        registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&self.id);
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.finish();
    }
}

/// 命令：取消某个任务（界面上的「取消」按钮）。
///
/// 只置标志，不强杀线程：重活在下一个检查点自己退出，这样文件不会写到一半。
#[tauri::command]
pub fn cancel_job(id: String) {
    if let Some(flag) = registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&id)
    {
        flag.store(true, Ordering::Relaxed);
    }
}

/// 把 core 的取消错误映射成前端认识的那句话。
pub fn cancelled_error() -> String {
    CANCELLED.to_string()
}
