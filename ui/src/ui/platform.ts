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
  imageCrop: true,
  desktopWindow: true
}

export function capabilitiesOf(
  info: { capabilities?: PlatformCapabilities } | null | undefined
): PlatformCapabilities {
  return info?.capabilities ?? desktopCapabilities
}

/**
 * 某个工具页入口在当前平台是否可见。
 * - 数据工具（数据模板、运行时自建页）只在 dataTools 开启时出现；
 * - 回收站跨端保留（Android 也能查看 / 还原同步覆盖留下的 `.trash`）；
 * - 设置永远保留（Android 需要在设置里改数据根目录）；
 * - 标准件/电气工具页由各自页面按读写能力处理，不在这里隐藏。
 */
export function toolAllowed(
  id: string,
  caps: PlatformCapabilities | null | undefined = desktopCapabilities
): boolean {
  const c = caps ?? desktopCapabilities
  if (id === 'settings' || id === 'recycle') return true
  if (!c.dataTools && (id === 'template' || id.startsWith('page:'))) {
    return false
  }
  return true
}

/** 运行时是否 Android WebView：启动秒级窗口内 `app_info` 还没回来时，用于压住桌面入口。 */
export function isAndroidClient(): boolean {
  return typeof navigator !== 'undefined' && /Android/i.test(navigator.userAgent || '')
}

/**
 * 等后端把 `AppState` 注册好再启动界面。
 *
 * Android 上 WebView 可能早于 Rust setup 完成就开始加载；此时调用带 `State<AppState>`
 * 的命令会得到 `state not managed`。任何错误都重试到成功或超时，最后一次错误原样抛出。
 */
export async function waitForBackendReady(
  probe: () => Promise<unknown>,
  attempts = 150,
  delayMs = 40
): Promise<void> {
  let lastError: unknown = new Error('后端尚未就绪')
  for (let i = 0; i < attempts; i += 1) {
    try {
      await probe()
      return
    } catch (err) {
      lastError = err
      if (i < attempts - 1 && delayMs > 0) {
        await new Promise<void>((resolve) => setTimeout(resolve, delayMs))
      }
    }
  }
  throw lastError
}

/** 目录本身使用的分隔符（Windows 反斜杠，Android/Unix 斜杠）。 */
export function pathSepOf(dir: string): string {
  return dir.includes('\\') && !dir.includes('/') ? '\\' : '/'
}

/** 按目录本身的分隔符拼展示用路径。 */
export function joinDisplayPath(dir: string, ...parts: string[]): string {
  return [dir.replace(/[\\/]+$/, ''), ...parts].join(pathSepOf(dir))
}
