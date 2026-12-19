/**
 * 线束领域颜色的运行态与持久化（存 `ui_extra.harnessDomainColors`）。
 *
 * 为什么不进 core 的 `UiState`：这些是图纸语义色，不是窗口状态；
 * 走 `ui_extra` 同分割条、侧栏档位一个路数，core 的固定字段不用为颜色再升版本。
 */
import { reactive, ref } from 'vue'

import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import {
  WIRE_COLOR_ALIASES,
  WIRE_DEFAULT_DARK,
  WIRE_DEFAULT_LIGHT,
  cloneDomainDefaults,
  normalizeDomainColors,
  type DomainColorSettings
} from './domainColorDefaults'

/** `ui_extra.json` 里的键名。 */
export const DOMAIN_COLORS_KEY = 'harnessDomainColors'

export const domainColors = reactive<DomainColorSettings>(cloneDomainDefaults())

/** 数值每次变化 +1：Canvas 组件靠它触发重画（raf 里读 reactive 不会被追踪）。 */
export const domainColorRevision = ref(0)

let loaded = false
let pending: Promise<void> | null = null

function copyInto(next: DomainColorSettings): void {
  domainColors.wires = { ...next.wires }
  domainColors.board = { light: { ...next.board.light }, dark: { ...next.board.dark } }
  domainColors.chrome = { light: { ...next.chrome.light }, dark: { ...next.chrome.dark } }
  domainColors.schematic = {
    light: { ...next.schematic.light },
    dark: { ...next.schematic.dark }
  }
  domainColorRevision.value += 1
}

/** 启动 / 独立窗口挂载时读一次；失败保持默认，不让图纸打不开。 */
export function loadDomainColors(force = false): Promise<void> {
  if (loaded && !force) return Promise.resolve()
  if (pending !== null && !force) return pending
  const task = uiExtraGet<unknown>(DOMAIN_COLORS_KEY)
    .then((raw) => {
      copyInto(normalizeDomainColors(raw))
    })
    .catch(() => {
      /* 读不到 / 没配过：默认颜色照常工作 */
    })
    .finally(() => {
      loaded = true
      if (pending === task) pending = null
    })
  pending = task
  return task
}

/** 把当前 reactive 状态校验后落盘；非法值回落默认，不会把坏色写进磁盘。 */
export async function persistDomainColors(): Promise<void> {
  const snapshot = normalizeDomainColors(JSON.parse(JSON.stringify(domainColors)))
  copyInto(snapshot)
  await uiExtraSet(DOMAIN_COLORS_KEY, snapshot)
}

/** 恢复全部默认：删掉 ui_extra 的键，避免以后默认值升级被旧快照卡住。 */
export async function resetDomainColors(): Promise<void> {
  copyInto(cloneDomainDefaults())
  await uiExtraSet(DOMAIN_COLORS_KEY, null)
}

/** 把一个颜色名 / 代号 / 别名解析成标准中文色名；认不出给空串。 */
export function wireColorName(raw: string | undefined | null): string {
  const key = (raw ?? '').trim()
  if (!key) return ''
  return WIRE_COLOR_ALIASES[key] ?? WIRE_COLOR_ALIASES[key.toUpperCase()] ?? ''
}

/**
 * 当前生效的导线色。
 * 用户改过：浅色 / 深色图纸统一用自定义值；没改过：深色纸用提亮过的默认色。
 */
export function wireColorHex(raw: string | undefined | null, dark = false): string {
  const name = wireColorName(raw)
  if (!name) return ''
  const custom = domainColors.wires[name]
  if (custom) return custom
  return (dark ? WIRE_DEFAULT_DARK[name] : WIRE_DEFAULT_LIGHT[name]) ?? ''
}

/** 当前生效的全部导线色（供图纸调色板使用）。 */
export function wirePaletteFor(dark: boolean): Record<string, string> {
  const out: Record<string, string> = {}
  // 直接读 reactive 的键，保证设置保存后依赖它的 computed 会更新
  for (const name of Object.keys(WIRE_DEFAULT_LIGHT)) {
    out[name] = wireColorHex(name, dark)
  }
  return out
}