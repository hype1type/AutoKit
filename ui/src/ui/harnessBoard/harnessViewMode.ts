/** 线束图画板视图模式：两种视图共用同一份线束 / 走向 / 版面数据。 */
export type HarnessViewMode = 'schematic' | 'bundle'

export const HARNESS_VIEW_MODE_LABELS: Record<HarnessViewMode, string> = {
  schematic: '原理图',
  bundle: '束线图'
}

const STORAGE_KEY = 'carre-harness-view-mode'

export function normalizeHarnessViewMode(value: unknown): HarnessViewMode {
  return value === 'bundle' ? 'bundle' : 'schematic'
}

export function readHarnessViewMode(): HarnessViewMode {
  try {
    if (typeof localStorage === 'undefined') return 'schematic'
    return normalizeHarnessViewMode(localStorage.getItem(STORAGE_KEY))
  } catch {
    return 'schematic'
  }
}

export function saveHarnessViewMode(mode: HarnessViewMode): void {
  try {
    if (typeof localStorage === 'undefined') return
    localStorage.setItem(STORAGE_KEY, normalizeHarnessViewMode(mode))
  } catch {
    // 忽略隐身 / 禁止本地存储等场景，仅本次会话生效。
  }
}

/** 视图模式对应的图纸标题文字。 */
export function harnessViewLabel(mode: HarnessViewMode): string {
  return mode === 'bundle' ? '束线图' : '原理图式线束图'
}
