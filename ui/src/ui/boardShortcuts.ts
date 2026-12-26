/** 原理图画板快捷键解析：只判断按了什么，不碰组件状态。 */
export type BoardShortcut =
  | { kind: 'select-all' }
  | { kind: 'search' }
  | { kind: 'toggle-lock' }
  | { kind: 'save' }
  | { kind: 'nudge'; dx: number; dy: number }
  | { kind: 'fit' }
  | { kind: 'zoom'; factor: number }
  | { kind: 'escape' }

export function boardShortcut(event: KeyboardEvent, options: { isNetTable: boolean; hasSelection: boolean }): BoardShortcut | null {
  const mod = event.ctrlKey || event.metaKey
  const key = String(event.key ?? '').toLowerCase()
  if (mod && key === 'a' && !options.isNetTable) return { kind: 'select-all' }
  if (mod && key === 'f') return { kind: 'search' }
  if (mod && key === 'l' && !options.isNetTable) return { kind: 'toggle-lock' }
  if (mod && key === 's' && !options.isNetTable) return { kind: 'save' }
  if (!mod && !event.altKey && !options.isNetTable && options.hasSelection) {
    const step = event.shiftKey ? 10 : 1
    const dx = event.key === 'ArrowLeft' ? -step : event.key === 'ArrowRight' ? step : 0
    const dy = event.key === 'ArrowUp' ? -step : event.key === 'ArrowDown' ? step : 0
    if (dx !== 0 || dy !== 0) return { kind: 'nudge', dx, dy }
  }
  if (!mod && !event.altKey && (event.key === '0' || key === 'f')) return { kind: 'fit' }
  if (!mod && !event.altKey && (event.key === '+' || event.key === '=')) return { kind: 'zoom', factor: 1.15 }
  if (!mod && !event.altKey && (event.key === '-' || event.key === '_')) return { kind: 'zoom', factor: 1 / 1.15 }
  if (event.key === 'Escape') return { kind: 'escape' }
  return null
}