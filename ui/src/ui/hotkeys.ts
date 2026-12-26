/**
 * 键盘快捷键层。
 *
 * 对齐旧 gpui 版 `state/keys.rs` 的分发顺序：
 *  1. 弹层先吃 Esc（Element Plus 的 dialog 自己处理，这里只管自建面板）；
 *  2. Ctrl 组合键全局有效（旧版就是这样：`key_ctrl` 排在焦点分发之前）；
 *  3. 无修饰键（↑↓ / Enter / F1 …）只在**焦点不在输入框里**时生效
 *     —— 与旧版「工具快捷键只在无焦点时生效」一致。
 *
 * `inEditable: true` 的表项例外，输入框里也响应（例如 Ctrl+S 保存、
 * Ctrl+Enter 解析、Esc 关面板）。
 */

import { onBeforeUnmount, onMounted } from 'vue'

export interface HotkeySpec {
  /** `e.key` 的小写形式；逗号写 `comma`、方向键写 `arrowup` / `arrowdown`。 */
  key: string
  ctrl?: boolean
  shift?: boolean
  alt?: boolean
  /** 焦点在输入框里也响应（默认 false）。 */
  inEditable?: boolean
  handler: (event: KeyboardEvent) => void
}

function normalizeKey(event: KeyboardEvent): string {
  // Android WebView / 输入法补全偶尔派发 key 为 undefined 的 keydown；
  // 直接调用 toLowerCase 会抛未捕获异常打断全局快捷键层。
  const raw = String(event.key ?? '')
  switch (raw) {
    case ',':
      return 'comma'
    case ' ':
      return 'space'
    default:
      return raw.toLowerCase()
  }
}

/** 这个元素是不是「正在打字」的地方。 */
export function isEditable(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null
  if (!el) return false
  const tag = el.tagName
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true
  return el.isContentEditable === true
}

/** 当前是否「焦点在输入框里」。 */
export function hasFocusInEditable(): boolean {
  return isEditable(document.activeElement)
}

/** 注册表：后注册的先匹配（视图晚于外壳挂载 → 视图优先）。 */
const registry: HotkeySpec[][] = []

function onGlobalKeydown(event: KeyboardEvent): void {
  if (event.defaultPrevented) return
  const ctrl = event.ctrlKey || event.metaKey
  const key = normalizeKey(event)
  const typing = isEditable(event.target)

  for (let i = registry.length - 1; i >= 0; i -= 1) {
    for (const spec of registry[i]) {
      if (spec.key !== key) continue
      if (Boolean(spec.ctrl) !== ctrl) continue
      if (Boolean(spec.shift) !== event.shiftKey) continue
      if (Boolean(spec.alt) !== event.altKey) continue
      if (typing && !spec.inEditable) continue
      // Ctrl + C/X/V/A/Z 在输入框里留给浏览器/textarea 自己处理
      if (typing && ctrl && ['c', 'x', 'v', 'a', 'z'].includes(key) && !spec.inEditable) continue
      spec.handler(event)
      if (!event.defaultPrevented) event.preventDefault()
      return
    }
  }
}

/**
 * 注册一组快捷键（组件卸载时自动注销）。
 *
 * 传函数而不是数组：处理器里常要用到 `ref` 的最新值，每次按键现读一遍最省心。
 */
export function useHotkeys(getSpecs: () => HotkeySpec[]): void {
  const specs = getSpecs()
  onMounted(() => {
    if (registry.length === 0) window.addEventListener('keydown', onGlobalKeydown)
    registry.push(specs)
  })
  onBeforeUnmount(() => {
    const index = registry.indexOf(specs)
    if (index >= 0) registry.splice(index, 1)
    if (registry.length === 0) window.removeEventListener('keydown', onGlobalKeydown)
  })
}
