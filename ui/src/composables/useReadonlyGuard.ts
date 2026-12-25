/**
 * 离线注册只读模式的全局交互闸门（挂在 App 外壳上）。
 *
 * 后端已经把所有写命令拦住了；这里负责界面层「看起来、点起来都像只读」：
 * - 输入框 / 文本域 / 下拉 / 开关 / 勾选等表单控件不让改（搜索 / 筛选框和设置页注册区例外）；
 * - 带保存、新增、删除、编辑、导入、清空等写动词的按钮 / 菜单项点了不触发，只在状态栏提示；
 * - 粘贴、拖放、输入法上屏、清空按钮这些旁路一并拦住；
 * - 侧栏切页、页签、展开收起、行选中、搜索筛选、复制、导出仍然可用。
 *
 * 听的是 document 捕获阶段，所以弹窗（teleport 到 body）同样生效；卸载时统一移除。
 */
import { onBeforeUnmount, onMounted, watch } from 'vue'

import { useAppStore } from '../stores/app'
import { isStandardPartsTool, standardPartsReadOnly } from '../ui/platform'
import {
  PLATFORM_READONLY_MESSAGE,
  READONLY_MESSAGE,
  blockedFloatingValueOf,
  blockedInputAffixOf,
  blockedValueControlOf,
  controlLabel,
  editableControlOf,
  inReadonlyAllowArea,
  isAllowedNativeControl,
  isBlockedEditable,
  isReadonlyButtonBlocked
} from '../ui/readonly'

const BUTTON_SELECTOR =
  'button, [role="button"], [role="menuitem"], [role="option"], .el-button, .el-dropdown-menu__item, .ctx li'

const TEXT_INPUT_TYPES = new Set([
  '',
  'text',
  'search',
  'email',
  'number',
  'password',
  'tel',
  'url',
  'date',
  'datetime-local',
  'month',
  'time',
  'week'
])

export function useReadonlyGuard() {
  const app = useAppStore()
  let lastNotice = 0

  function active(): boolean {
    // 注册只读是全站；Android 的标准件只读只作用于标准件组，电气页照常编辑。
    return (
      app.readOnly ||
      (standardPartsReadOnly(app.capabilities) && isStandardPartsTool(app.activeTool))
    )
  }

  function notify(): void {
    const now = Date.now()
    if (now - lastNotice < 1200) return
    lastNotice = now
    app.setStatus(app.readOnly ? READONLY_MESSAGE : PLATFORM_READONLY_MESSAGE, 'error')
  }

  function swallow(event: Event): void {
    event.preventDefault()
    event.stopPropagation()
    event.stopImmediatePropagation()
    notify()
  }

  /** 文本输入框（可以允许移动光标 / 复制，但拦下会改内容的按键）。 */
  function isTextLike(el: HTMLElement): boolean {
    if (el instanceof HTMLTextAreaElement || el.isContentEditable) return true
    if (el instanceof HTMLInputElement) return TEXT_INPUT_TYPES.has((el.type || '').toLowerCase())
    return false
  }

  function allowKey(event: KeyboardEvent, el: HTMLElement): boolean {
    if (event.key === 'Tab' || event.key === 'Escape') return true
    if (!isTextLike(el)) return false
    // 复制、全选不影响内容
    if ((event.ctrlKey || event.metaKey) && ['c', 'a'].includes(event.key.toLowerCase())) return true
    if (['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End', 'PageUp', 'PageDown'].includes(event.key)) {
      return true
    }
    return false
  }

  function onBeforeInput(event: Event): void {
    if (!active()) return
    const el = editableControlOf(event.target)
    if (el && isBlockedEditable(el)) swallow(event)
  }

  function onInput(event: Event): void {
    if (!active()) return
    const el = editableControlOf(event.target)
    if (el && isBlockedEditable(el)) swallow(event)
  }

  function onKeyDown(event: KeyboardEvent): void {
    if (!active()) return
    const target = event.target
    if (inReadonlyAllowArea(target instanceof Element ? target : null)) return
    const el = editableControlOf(target)
    if (el && isBlockedEditable(el)) {
      if (allowKey(event, el)) return
      swallow(event)
      return
    }
    const ctrl = blockedValueControlOf(target)
    if (ctrl) {
      if (event.key === 'Tab' || event.key === 'Escape') return
      swallow(event)
    }
  }

  function onClipboard(event: Event): void {
    if (!active()) return
    if (inReadonlyAllowArea(event.target instanceof Element ? event.target : null)) return
    // 粘贴 / 剪切 / 输入法：只有在放行的搜索 / 注册框里才让过
    const el = editableControlOf(event.target)
    if (el && isAllowedNativeControl(el)) return
    swallow(event)
  }

  function onDrop(event: Event): void {
    if (!active()) return
    if (inReadonlyAllowArea(event.target instanceof Element ? event.target : null)) return
    swallow(event)
  }

  function onPointerBlock(event: Event): void {
    if (!active()) return
    if (blockedValueControlOf(event.target) || blockedFloatingValueOf(event.target) || blockedInputAffixOf(event.target)) {
      swallow(event)
    }
  }

  function onClick(event: MouseEvent): void {
    if (!active()) return
    const target = event.target instanceof Element ? event.target : null
    if (!target) return
    if (inReadonlyAllowArea(target)) return

    // 复杂控件 / 浮动下拉选项 / 输入框上的清除按钮：先拦，避免它们抢在按钮判定前改值
    if (blockedValueControlOf(target) || blockedFloatingValueOf(target) || blockedInputAffixOf(target)) {
      swallow(event)
      return
    }

    // 原生 checkbox / radio / file / select：点一下就会改值
    const native = target.closest('input, select')
    if (native && isBlockedEditable(native)) {
      if (native instanceof HTMLInputElement) {
        const type = (native.type || '').toLowerCase()
        if (type === 'checkbox' || type === 'radio' || type === 'file' || type === 'range') {
          swallow(event)
          return
        }
      } else if (native instanceof HTMLSelectElement) {
        swallow(event)
      }
    }

    // 写操作按钮 / 菜单项
    const btn = target.closest(BUTTON_SELECTOR)
    if (btn && !inReadonlyAllowArea(btn) && isReadonlyButtonBlocked(controlLabel(btn))) {
      swallow(event)
    }
  }

  function onMouseDown(event: MouseEvent): void {
    if (!active()) return
    const target = event.target instanceof Element ? event.target : null
    if (!target) return
    if (blockedValueControlOf(target) || blockedFloatingValueOf(target) || blockedInputAffixOf(target)) {
      event.preventDefault()
      event.stopPropagation()
      event.stopImmediatePropagation()
    }
  }

  const listeners: Array<[string, EventListener, AddEventListenerOptions]> = [
    ['beforeinput', onBeforeInput as EventListener, { capture: true }],
    ['input', onInput as EventListener, { capture: true }],
    ['keydown', onKeyDown as EventListener, { capture: true }],
    ['paste', onClipboard as EventListener, { capture: true }],
    ['cut', onClipboard as EventListener, { capture: true }],
    ['compositionstart', onClipboard as EventListener, { capture: true }],
    ['compositionupdate', onClipboard as EventListener, { capture: true }],
    ['drop', onDrop as EventListener, { capture: true }],
    ['click', onClick as EventListener, { capture: true }],
    ['mousedown', onMouseDown as EventListener, { capture: true }],
    ['pointerdown', onPointerBlock as EventListener, { capture: true }]
  ]

  let installed = false

  function install(): void {
    if (installed) return
    installed = true
    for (const [name, fn, opts] of listeners) {
      document.addEventListener(name, fn, opts)
    }
  }

  function uninstall(): void {
    if (!installed) return
    installed = false
    for (const [name, fn, opts] of listeners) {
      document.removeEventListener(name, fn, opts)
    }
  }

  watch(
    () => app.readOnly,
    (readOnly) => {
      if (readOnly) document.documentElement.dataset.readonly = '1'
      else delete document.documentElement.dataset.readonly
    },
    { immediate: true }
  )

  onMounted(install)
  onBeforeUnmount(() => {
    uninstall()
    delete document.documentElement.dataset.readonly
  })
}