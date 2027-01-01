/**
 * 物料使用关系 / 保存前变更预览的文案拼装（纯函数，可单测）。
 */

import type { PartChangePreview, PartUsageDoc } from '../api/connectorLibrary'

/** 使用关系区块的一行摘要。 */
export function usageSummary(doc: PartUsageDoc | null): string {
  if (!doc) return ''
  const bits: string[] = []
  if (doc.direct.length) bits.push(`${doc.direct.length} 处直接引用`)
  if (doc.derived.length) bits.push(`${doc.derived.length} 处 BOM 使用，共 ${doc.totalQty} 件`)
  return bits.join(' · ')
}

/** 保存前预览确认框的正文（多行文本）。 */
export function changePreviewMessage(preview: PartChangePreview, code: string): string {
  const lines: string[] = []
  const refs = preview.references.length
  const harnesses = new Set(preview.references.map((row) => row.harness)).size
  if (refs) {
    lines.push(
      `库里的「${code}」当前被 ${harnesses} 条线束的 ${refs} 处引用。`
    )
  } else {
    lines.push(`当前项目里没有线束引用「${code}」。`)
  }

  if (preview.changeCount > 0) {
    lines.push('保存后物料清单会这样变：')
    let shown = 0
    for (const item of preview.changes) {
      lines.push(`· ${item.harnessCode}（${item.lines.length} 处）`)
      for (const line of item.lines) {
        if (shown >= 12) break
        lines.push(`  - ${line}`)
        shown += 1
      }
      if (shown >= 12) break
    }
    if (preview.changeCount > shown) {
      lines.push(`…还有 ${preview.changeCount - shown} 处未列出`)
    }
  } else {
    lines.push('保存后不会改变任何线束的物料清单用量或缺口。')
  }

  for (const note of preview.notes) {
    lines.push(`说明：${note}`)
  }
  lines.push('', '确认保存这条改动吗？')
  return lines.join('\n')
}
