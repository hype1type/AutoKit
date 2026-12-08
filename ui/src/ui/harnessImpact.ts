/**
 * 变更影响的显示规则（纯函数，可单测；视图只管调用）。
 *
 * 判断一条引用算不算影响全在后端（`harness/impact.rs`）：这一层只把结果写成
 * 人话，以及决定「要不要弹框」。两档必须分开说 —— 断引用是删完要人收拾的，
 * 「一起没了」是删之前就该想清楚的，混成一句「有 5 处影响」等于没说。
 */

import type { ImpactDoc } from '../api/harness'

/** 一行摘要（状态栏 / 按钮旁用）：`3 处断引用，1 处会一起删掉`。 */
export function impactSummary(doc: ImpactDoc): string {
  const parts: string[] = []
  if (doc.broken > 0) parts.push(`${doc.broken} 处断引用`)
  if (doc.lost > 0) parts.push(`${doc.lost} 处会一起删掉`)
  return parts.join('，')
}

/** 要不要在删之前拦一下：没有影响就别弹框（多一次无谓的确认最招人烦）。 */
export function needsImpactConfirm(doc: ImpactDoc | null): boolean {
  return !!doc && doc.items.length > 0
}

/** 最多列几条。列表太长时弹框会被撑满，人也读不完 —— 摘要里仍然是全量。 */
export const IMPACT_LIST_LIMIT = 8

/**
 * 删除确认框的正文（多行文本，视图用 `preformatted` 显示）。
 *
 * `action` 是「删接插件」这种动作名：标题里带一件东西，正文里就不必重复。
 */
export function impactMessage(doc: ImpactDoc, action = '删除'): string {
  if (!doc.items.length) return `${action}「${doc.target}」？`
  const lines = [`${action}「${doc.target}」会留下：`]
  for (const item of doc.items.slice(0, IMPACT_LIST_LIMIT)) {
    lines.push(`· ${item.kind} · ${item.place} —— ${item.detail}`)
  }
  if (doc.items.length > IMPACT_LIST_LIMIT) {
    lines.push(`…还有 ${doc.items.length - IMPACT_LIST_LIMIT} 处`)
  }
  const tail: string[] = []
  if (doc.broken > 0) tail.push(`${doc.broken} 处断引用要人工收拾`)
  if (doc.lost > 0) tail.push(`${doc.lost} 处数据会跟着删掉`)
  if (tail.length) lines.push('', tail.join('；') + '。')
  return lines.join('\n')
}
