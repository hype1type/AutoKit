/**
 * 错误捕获与诊断。
 *
 * 为什么要有这一层：界面里的异常（Vue 渲染报错、事件处理器抛错、没人 await 的
 * Promise 拒绝）默认只写浏览器控制台 —— 打包后的 WebView 里等于消失。
 * 之前「只有一个件时右栏不出图」就是 setup 里的 `ReferenceError` 被 Vue 吞掉，
 * 控制台一行 warning，功能少一半，全靠人肉翻代码才定位。
 *
 * 现在统一走这里：
 *  - 三类未处理异常全部接管（`errorHandler` / `error` / `unhandledrejection`）；
 *  - 每条都写进后端日志（`log_ui`），用户关掉程序之后仍然查得到；
 *  - 提示条上带「复制详情」，一键复制版本 / 页面 / 错误 / 最近日志 ——
 *    用户报障时不用再被问「什么错？截图呢？」。
 */
import { h } from 'vue'
import type { App } from 'vue'
import { ElMessage } from 'element-plus'

import { copyText } from '../api/clipboard'
import { logUi, recentLogs } from '../api/system'
import { useAppStore } from '../stores/app'

/** 最近一次错误（「复制诊断信息」用）。 */
let lastError: { at: string; where: string; text: string } | null = null

/** 刚刚报过的错误指纹 → 时间：同一条错误连报十次（渲染循环）只提示一次。 */
const reported = new Map<string, number>()

function stamp(): string {
  const now = new Date()
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())} ${pad(now.getHours())}:${pad(now.getMinutes())}:${pad(now.getSeconds())}`
}

/**
 * 把任意抛出物转成一句能读的话。
 *
 * Tauri 的 command 失败抛的是字符串（`Err(String)`），不是 `Error` ——
 * 以前统一 `String(err)` 的结果是 `[object Object]`，日志里等于没写。
 */
export function describeError(err: unknown): string {
  if (err == null) return '（空错误）'
  if (typeof err === 'string') return err
  if (err instanceof Error) {
    const head = err.message || err.name
    return err.stack ? `${head}\n${err.stack.split('\n').slice(1, 4).join('\n')}` : head
  }
  if (typeof err === 'object') {
    try {
      const text = JSON.stringify(err)
      if (text && text !== '{}') return text
    } catch {
      /* 循环引用之类，落到下面 */
    }
    return String(err)
  }
  return String(err)
}

/** 当前在哪个工具页（诊断串里最有用的一条上下文）。 */
function currentTool(): string {
  try {
    return useAppStore().activeTool
  } catch {
    return '（未知）'
  }
}

/**
 * 复制诊断信息：版本 / 数据目录 / 时间 / 最近错误 / 最近日志。
 *
 * 日志取 80 行：够看出「出这个错之前发生过什么」，又不至于长得没法粘贴。
 */
export async function copyDiagnosis(): Promise<boolean> {
  const app = useAppStore()
  const info = app.info
  let logs = ''
  try {
    logs = await recentLogs(80)
  } catch {
    logs = '（读日志失败）'
  }
  const head = [
    `汽车工具箱 AutoKit ${info?.version ?? '?'}`,
    `时间：${stamp()}`,
    `工具页：${currentTool()}`,
    `数据目录：${info?.baseDir ?? '?'}`,
    lastError ? `最近错误：${lastError.at} · ${lastError.where}\n${lastError.text}` : '最近错误：无'
  ].join('\n')
  try {
    await copyText(`${head}\n\n--- 最近日志 ---\n${logs}`)
    return true
  } catch {
    return false
  }
}

/**
 * 报告一个错误：写日志 + 状态栏 + 提示条（带「复制详情」）。
 *
 * `silent` 给「预期内的失败」用（比如搜索没命中）：仍然写日志，但不弹提示。
 */
export function reportError(err: unknown, where: string, silent = false): void {
  const text = describeError(err)
  const at = stamp()
  lastError = { at, where, text }

  // 写后端日志：失败了也不能再抛（否则错误处理自己变成错误源）
  void logUi('error', `${where} · ${text}`).catch(() => {})

  try {
    useAppStore().setStatus(`${where}：${text.split('\n')[0]}`, 'error')
  } catch {
    /* 启动早期 store 还没装好：日志已经写了，界面这层跳过 */
  }
  if (silent) return

  const key = `${where}|${text}`
  const now = Date.now()
  const seen = reported.get(key)
  if (seen && now - seen < 3000) return
  reported.set(key, now)
  // 太老的指纹清掉，别让这张表陪程序跑一整天
  for (const [oldKey, oldAt] of reported) if (now - oldAt > 60_000) reported.delete(oldKey)

  const line = text.split('\n')[0]
  ElMessage({
    type: 'error',
    duration: 8000,
    showClose: true,
    message: h('div', { class: 'err-toast' }, [
      h('div', `${where}：${line}`),
      h(
        'button',
        {
          class: 'err-copy',
          onClick: () => {
            void copyDiagnosis().then((ok) => {
              ElMessage({
                type: ok ? 'success' : 'error',
                duration: 1500,
                message: ok ? '诊断信息已复制，可直接发给维护者' : '复制失败（剪贴板不可用）'
              })
            })
          }
        },
        '复制详情'
      )
    ])
  })
}

/**
 * 装上三道网。
 *
 * 必须在 `app.mount()` **之前**调用：`errorHandler` 要在挂载前配置，
 * 否则首屏渲染的异常就漏了。
 */
export function installErrorHandlers(app: App): void {
  app.config.errorHandler = (err, _instance, info) => {
    reportError(err, `界面异常（${info}）`)
  }

  window.addEventListener('error', (event) => {
    // 资源加载失败（<img> 404）也会走这里，但 `error` 为空 —— 那些不是代码异常，
    // 别拿它去打扰用户（图片缺失在界面上本来就有占位）。
    if (!event.error) return
    reportError(event.error, '未捕获异常')
  })

  window.addEventListener('unhandledrejection', (event) => {
    reportError(event.reason, '未处理的异步错误')
  })
}
