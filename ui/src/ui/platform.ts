/**
 * 多端能力过滤：后端 `app_info` 下发的 capability 是唯一真相，这里只负责把它
 * 翻译成「哪些入口能看、哪些能点」。纯函数，方便单测钉住 Android 范围。
 */
import type { PlatformCapabilities } from '../api/system'

/** 后端未返回能力（旧数据、单测）时的兜底：按桌面全功能处理，避免 Windows 被误伤。 */
export const desktopCapabilities: PlatformCapabilities = {
  platform: 'windows',
  standardParts: 'readWrite',
  electrical: 'readWrite',
  dataTools: true,
  multiWindow: true,
  customDataRoot: true,
  catia: true,
  pythonKb: true,
  nativePrint: true,
  folderReveal: true,
  clipboardImage: true,
  desktopWindow: true
}

export function capabilitiesOf(
  info: { capabilities?: PlatformCapabilities } | null | undefined
): PlatformCapabilities {
  return info?.capabilities ?? desktopCapabilities
}

/**
 * 某个工具页入口在当前平台是否可见。
 * - 数据工具（数据模板、回收站、运行时自建页）只在 dataTools 开启时出现；
 * - 设置永远保留（Android 需要在设置里改数据根目录）；
 * - 标准件/电气工具页由各自页面按读写能力处理，不在这里隐藏。
 */
export function toolAllowed(
  id: string,
  caps: PlatformCapabilities | null | undefined = desktopCapabilities
): boolean {
  const c = caps ?? desktopCapabilities
  if (id === 'settings') return true
  if (!c.dataTools && (id === 'template' || id === 'recycle' || id.startsWith('page:'))) {
    return false
  }
  return true
}

/** 汽车标准件组的工具页 id（Android 这些页只读，电气组不在此列）。 */
export const STANDARD_PARTS_TOOL_IDS: readonly string[] = [
  'parser',
  'quicklook',
  'catalog',
  'coverage',
  'connector',
  'terminal'
]

/** 当前工具页是否属于「汽车标准件」只读范围。 */
export function isStandardPartsTool(id: string): boolean {
  return STANDARD_PARTS_TOOL_IDS.includes(id)
}

/** 汽车标准件是否只读（Android 只查不改）。 */
export function standardPartsReadOnly(caps: PlatformCapabilities | null | undefined): boolean {
  return caps?.standardParts === 'readOnly'
}