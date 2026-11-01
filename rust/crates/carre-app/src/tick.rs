//! 主线程定时任务的「安全一拍」。
//!
//! ## 为什么需要这层壳
//!
//! 2026-10-22 记了两次闪退，`crash.log` 里都是：
//!
//! ```text
//! gpui-0.2.2/src/app/async_context.rs:57  RefCell already borrowed
//! ```
//!
//! 第 57 行是 `AsyncApp::update_entity` 里的 `app.borrow_mut()`。复现路径：
//!
//! 1. 点「选图 / 文件…」→ `rfd` 的对话框是**阻塞**的，它在主线程里跑自己的
//!    Windows 消息循环；此时 gpui 的 `App` 还被这次点击借着（`borrow_mut`
//!    还在栈上没放）；
//! 2. 那个消息循环会把我们排队的主线程任务（光标闪烁 530ms、剪贴板 700ms、
//!    平移 10ms）泵出来执行；
//! 3. 任务里的 `this.update(cx, ..)` 内部无条件 `borrow_mut()` → panic；
//!    release 是 `panic = "abort"`，于是整个窗口「闪退」。
//!
//! ## 这层壳做了什么
//!
//! 不走 `Entity::update`（那条路借不到就直接 panic），改走窗口句柄上的
//! `update_window` —— 它用的是 `try_borrow_mut`，借不到只是返回 `Err`。
//! 借不到只可能是「主线程正卡在模态框里自己泵消息」，这一拍**跳过完全无害**：
//! 光标晚 0.5 秒闪、剪贴板晚 0.7 秒看，用户根本感觉不到；而窗口活着。
//!
//! 调用方按返回值决定下一拍：
//! - `Done(v)`：正常算完，`v` 由调用方解释（比如 `false` 表示循环该收摊）；
//! - `Busy`：被模态框占着，**下一拍再来**（别 break，否则任务就停了）；
//! - `Gone`：实体 / 窗口 / App 已经没了，循环该结束。

use std::cell::BorrowMutError;

use gpui::{AnyWindowHandle, AsyncApp, Context, WeakEntity};

/// 一拍的结果。
pub enum Tick<R> {
    /// 正常跑完。
    Done(R),
    /// `App` 正被占用（模态对话框在自己泵消息），这一拍跳过。
    Busy,
    /// 实体或窗口已经没了，别再循环了。
    Gone,
}

/// 本程序只有一个窗口：`spawn` 之前取好它的句柄。
///
/// `Context` 上没有直接的 `window_handle()`（只有 `AsyncWindowContext` 有），
/// 所以从 `App::windows()` 里取第一个 —— 单窗口程序里就是它。
pub fn window<V: 'static>(cx: &Context<V>) -> Option<AnyWindowHandle> {
    cx.windows().into_iter().next()
}

/// 在异步任务里更新 `entity`，但**借不到就跳过**，绝不 panic。
///
/// `window` 用 [`window`] 在 `spawn` 之前取好传进来。
pub fn run<T, R>(
    window: AnyWindowHandle,
    entity: &WeakEntity<T>,
    cx: &mut AsyncApp,
    update: impl FnOnce(&mut T, &mut Context<T>) -> R,
) -> Tick<R>
where
    T: 'static,
{
    let Some(entity) = entity.upgrade() else {
        return Tick::Gone;
    };
    match window.update(cx, move |_view, _window, app| entity.update(app, update)) {
        Ok(value) => Tick::Done(value),
        // 只有「已经借着」才是 Busy；其余（窗口关了、App 没了）当作 Gone 收摊。
        Err(err) if err.downcast_ref::<BorrowMutError>().is_some() => Tick::Busy,
        Err(_) => Tick::Gone,
    }
}
