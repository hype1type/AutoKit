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

import { errorText } from '../api/ipc'
import { useAppStore } from '../stores/app'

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

/** 失败统一走这里：`在做什么失败：具体错误`，同时进日志与状态栏。 */
export function toastError(err: unknown, what: string): void {
  toast(`${what}：${errorText(err)}`, 'error')
}

/** 确认框（替代 window.confirm，危险操作用红按钮）。 */
export async function confirmAction(
  message: string,
  options: { title?: string; danger?: boolean; confirmText?: string } = {}
): Promise<boolean> {
  try {
    await ElMessageBox.confirm(message, options.title ?? '确认', {
      confirmButtonText: options.confirmText ?? '确定',
      cancelButtonText: '取消',
      type: options.danger ? 'warning' : 'info',
      confirmButtonClass: options.danger ? 'el-button--danger' : undefined,
      draggable: true
    })
    return true
  } catch {
    return false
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
