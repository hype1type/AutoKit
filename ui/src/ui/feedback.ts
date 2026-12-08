/**
 * 统一的「提示 / 确认 / 输入」入口。
 *
 * 为什么要有这一层：
 *  - 旧 gpui 版的状态栏文字 + rfd 原生弹窗，在 WebView 里对应「状态栏 + ElMessage
 *    + ElMessageBox」；散在各视图里各写一遍必然走样；
 *  - 视图只要 `toastOk()` / `confirmAction()` 就行，文案格式（`在做什么：错误`）
 *    统一在这里生成。
 */

import { ElMessage, ElMessageBox } from 'element-plus'

import { useAppStore } from '../stores/app'
import { reportError } from './errors'

type Tone = 'info' | 'ok' | 'error'

/** 状态栏 + 顶部浮层各说一次（错误必须显眼，成功只更新状态栏）。 */
export function toast(text: string, tone: Tone = 'info'): void {
  const app = useAppStore()
  app.setStatus(text, tone)
  if (tone === 'error') {
    ElMessage({ message: text, type: 'error', duration: 4000, showClose: true })
  } else if (tone === 'ok') {
    ElMessage({ message: text, type: 'success', duration: 1800 })
  }
}

export function toastOk(text: string): void {
  toast(text, 'ok')
}

/** 失败统一走这里：写后端日志 + 状态栏 + 带「复制详情」的提示条。 */
export function toastError(err: unknown, what: string): void {
  reportError(err, what)
}

/**
 * 确认框（替代 window.confirm，危险操作用红按钮）。
 *
 * `preformatted`：正文按行显示（删除前的引用清单要用 —— 一串「· 导线 · W0001」
 * 挤成一行就看不出有几条）。走的是白名单转义，不拼用户以外的标记。
 */
export async function confirmAction(
  message: string,
  options: {
    title?: string
    danger?: boolean
    confirmText?: string
    preformatted?: boolean
  } = {}
): Promise<boolean> {
  try {
    await ElMessageBox.confirm(options.preformatted ? preLine(message) : message, options.title ?? '确认', {
      confirmButtonText: options.confirmText ?? '确定',
      cancelButtonText: '取消',
      type: options.danger ? 'warning' : 'info',
      confirmButtonClass: options.danger ? 'el-button--danger' : undefined,
      dangerouslyUseHTMLString: !!options.preformatted,
      draggable: true
    })
    return true
  } catch {
    return false
  }
}

/** 多行文本转成一个允许换行的片段（内容是用户数据，必须转义）。 */
function preLine(text: string): string {
  const escaped = text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
  return `<div style="white-space:pre-line;line-height:1.7;max-height:50vh;overflow:auto">${escaped}</div>`
}


/** 「有未保存的改动」时用户选了什么。 */
export type SaveChoice = 'save' | 'discard' | 'cancel'

/**
 * 离开前问一句：保存 / 不保存 / 别走。
 *
 * 三态是必须的：只给两个按钮时，「取消」既可能是"别走"也可能被读成"不保存"，
 * 用户猜不出来。这里约定 ——绿键保存、灰键不保存、Esc / 右上角叉 = 别走。
 * `closeOnClickModal: false`：点空白处不能等于放弃改动。
 */
export async function askSaveChanges(what: string): Promise<SaveChoice> {
  try {
    await ElMessageBox.confirm(`有未保存的改动。先保存再${what}吗？`, '未保存的改动', {
      confirmButtonText: `保存并${what}`,
      cancelButtonText: `不保存，直接${what}`,
      distinguishCancelAndClose: true,
      closeOnClickModal: false,
      type: 'warning',
      draggable: true
    })
    return 'save'
  } catch (action) {
    // cancel = 点了「不保存」；close = 叉 / Esc，按「别走」处理
    return action === 'cancel' ? 'discard' : 'cancel'
  }
}

/**
 * 只读提示框（一条「知道了我去改」的确认）。
 *
 * 表格校验失败用它：`ElMessage` 几秒就没了，用户改完第一处回来就找不到剩下几条。
 */
export async function alertText(message: string, title = '提示'): Promise<void> {
  try {
    await ElMessageBox.alert(message, title, {
      confirmButtonText: '去修改',
      type: 'warning',
      draggable: true
    })
  } catch {
    // 关掉弹框 / 按 Esc：不算错误
  }
}

/**
 * 单行输入框（替代 window.prompt）。取消返回 null。
 *
 * `allowEmpty`：可选字段（备注、说明这类）必须能清空 —— 以前这里写死了
 * 「不能为空」的校验，于是「编辑条目」永远改不掉备注（用户报过）。
 */
export async function promptText(
  message: string,
  defaultValue = '',
  options: { title?: string; placeholder?: string; allowEmpty?: boolean } = {}
): Promise<string | null> {
  try {
    const result = await ElMessageBox.prompt(message, options.title ?? '请输入', {
      confirmButtonText: '确定',
      cancelButtonText: '取消',
      inputValue: defaultValue,
      inputPlaceholder: options.placeholder,
      draggable: true,
      inputValidator: options.allowEmpty
        ? undefined
        : (value: string) => (value && value.trim() ? true : '不能为空')
    })
    return result.value ?? null
  } catch {
    return null
  }
}
