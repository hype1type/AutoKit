/**
 * 画布问题条目：文案之外，能定位的带上节点 / 分支段目标。
 *
 * 后端回来的校验问题只有文字，保持不可点；本地能明确知道是哪个节点 / 段的，
 * 带上 `target`，问题列表就能点一下选中并把画布视角挪过去。
 */
export interface TreeProblemTarget {
  kind: 'node' | 'edge'
  id: string
}

export interface TreeProblem {
  text: string
  target?: TreeProblemTarget
}

/** 同一条文案只留一条；如果其中一条带定位目标，优先保留带目标的那条。 */
export function dedupeTreeProblems(items: TreeProblem[]): TreeProblem[] {
  const out: TreeProblem[] = []
  const index = new Map<string, number>()
  for (const item of items) {
    const text = item.text.trim()
    if (!text) continue
    const at = index.get(text)
    if (at === undefined) {
      index.set(text, out.length)
      out.push({ ...item, text })
      continue
    }
    if (!out[at].target && item.target) out[at] = { ...out[at], target: item.target }
  }
  return out
}
