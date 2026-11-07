/**
 * 「离开当前视图之前，先问我一句」的登记处。
 *
 * 侧栏切工具、右键跳转、快捷键跳转都由 `app.setTool` 一处统一入口完成，
 * 所以只要那里问一次就够，不用每个视图自己去拦。
 *
 * 为什么需要：模板编辑器、条目编辑态都是「改本地草稿 → 点保存」的模型，
 * 视图一卸载草稿就没了。之前切个工具页再切回来，改动无声消失。
 *
 * 同一时刻只认一个守卫（屏幕上也只有一个视图），后注册的覆盖先注册的；
 * 卸载时用 `clearLeaveGuard(fn)` 摘掉自己那一份，避免摘掉别人刚登记的。
 */
type Guard = () => Promise<boolean>

let current: Guard | null = null

/** 登记「要离开我这儿了，能不能走」。返回 `false` 表示先别走。 */
export function setLeaveGuard(fn: Guard): void {
  current = fn
}

/** 注销；传 `fn` 时只在当前就是它自己的情况下注销。 */
export function clearLeaveGuard(fn?: Guard): void {
  if (!fn || current === fn) current = null
}

/**
 * 问一下当前视图能不能走（没登记就直接放行）。
 *
 * 守卫自己抛异常时按「能走」处理：拦人的逻辑不该把整个导航锁死。
 */
export async function askLeave(): Promise<boolean> {
  const fn = current
  if (!fn) return true
  try {
    return await fn()
  } catch {
    return true
  }
}
