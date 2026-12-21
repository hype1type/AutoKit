//! 写盘互斥：**进程内一把锁**，覆盖所有「读一整份 → 改 → 写回」。
//!
//! 为什么必须有：页面和模板的写入都是**整页重写**（`load_page` → 改 → `save_page`）。
//! Tauri 的 `#[tauri::command]`（非 async）跑在线程池里，**不同的命令会真的并发执行**。
//! 两个写命令撞在同一页上就是：
//!
//! ```text
//! A 读 → B 读 → A 写 → B 写     // A 的改动被 B 静默覆盖，全程没有报错
//! ```
//!
//! 用户看到的是"刚填的东西自己变回去了"。这类问题在前端也修过一次（`flushDraft` 串行化），
//! 但前端只能保证**同一个页面组件**不并发，挡不住"保存条目"和"改页图标"这种不同命令同时到。
//!
//! 约定（`AGENTS.md` §4.2）：
//!
//! - **要在锁里改一整份文件，就用 `page::update` / `template::update`**，别自己
//!   `load` 了再 `save` —— 那样锁只盖住了写，中间那段时间别人照样能插进来。
//! - 单次写（新建、删除这种不依赖旧内容的）直接调 `save_*`，它内部会拿锁。
//! - 锁不可重入：`update` 持锁期间调的是 `save_*_locked`（无锁内部版），
//!   所以**不要在持锁闭包里再去调对外的 `save_page` / `save_template`**。

use std::sync::{Mutex, MutexGuard};

/// 全局写锁。粒度是「整个进程」，不是「每个文件一把」。
///
/// 故意做得这么粗：写盘不是热路径（一次几毫秒），而按文件分锁要维护一张
/// 文件名→锁的表，还得处理改名，收益远不如复杂度。真到了吞吐不够再说。
static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// 拿写锁。作用域结束自动释放。
///
/// 中毒（持锁线程 panic）时**继续用**，不向上传播：锁保护的只是"别同时改"这个约定，
/// 而文件本身是靠 `write_atomic` 的临时文件 + rename 保证的，被 panic 打断也不会
/// 留下半个文件。为一个已经崩掉的线程把后续所有保存都变成失败，损失更大。
pub(crate) fn write_guard() -> MutexGuard<'static, ()> {
    WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 给 `write_atomic` 用的一次性临时文件名里的序号。
///
/// 光用 pid 不够：同一个进程里两个线程同时写同一个文件仍然会撞。
pub(crate) fn next_seq() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    SEQ.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// 锁真的互斥：两个线程各拿一次，同一时刻只有一个在锁内。
    #[test]
    fn guard_is_exclusive() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let inside = Arc::new(AtomicUsize::new(0));
        let max_seen = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::new();
        for _ in 0..8 {
            let inside = Arc::clone(&inside);
            let max_seen = Arc::clone(&max_seen);
            handles.push(std::thread::spawn(move || {
                for _ in 0..200 {
                    let _guard = write_guard();
                    let now = inside.fetch_add(1, Ordering::SeqCst) + 1;
                    max_seen.fetch_max(now, Ordering::SeqCst);
                    inside.fetch_sub(1, Ordering::SeqCst);
                }
            }));
        }
        for handle in handles {
            handle.join().expect("线程炸了");
        }
        assert_eq!(max_seen.load(Ordering::SeqCst), 1, "锁没拦住并发");
    }

    /// 序号是唯一的（临时文件名靠它区分）。
    #[test]
    fn seq_is_unique() {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..1000 {
            assert!(seen.insert(next_seq()), "序号重复了");
        }
    }
}
