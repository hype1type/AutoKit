/**
 * 原理图画板节点锁定：锁定状态按线束存 ui_extra，视图之间互不影响。
 * 只存 key 数组；真正挡拖动 / 对齐 / 微调的动作在 Workbench 里做。
 */
import { ref } from 'vue'

import type { BoardView } from '../ui/schematicBoard'
import { uiExtraGet, uiExtraSet } from '../api/uiExtra'

type LockMap = Record<BoardView, string[]>

function emptyLocks(): LockMap {
  return { sheet: [], blocks: [], lanes: [] }
}

function normalizeLocks(raw: unknown): LockMap {
  const out = emptyLocks()
  if (!raw || typeof raw !== 'object') return out
  const obj = raw as Record<string, unknown>
  for (const view of ['sheet', 'blocks', 'lanes'] as BoardView[]) {
    const list = obj[view]
    if (Array.isArray(list)) out[view] = [...new Set(list.filter((item): item is string => typeof item === 'string' && !!item))]
  }
  return out
}

export function useBoardLocks() {
  const lockedByView = ref<LockMap>(emptyLocks())
  let currentKey = ''
  let loadSeq = 0

  async function load(key: string): Promise<void> {
    currentKey = key
    const seq = ++loadSeq
    lockedByView.value = emptyLocks()
    if (!key) return
    try {
      const raw = await uiExtraGet<unknown>(key)
      if (seq !== loadSeq) return
      lockedByView.value = normalizeLocks(raw)
    } catch {
      // 读不到界面状态不挡画板，按未锁处理
    }
  }

  function persist(): void {
    if (!currentKey) return
    void uiExtraSet(currentKey, lockedByView.value).catch(() => undefined)
  }

  function toggle(view: BoardView, keys: string[]): boolean {
    const unique = [...new Set(keys)].filter(Boolean)
    if (unique.length === 0) return false
    const current = new Set(lockedByView.value[view])
    const allLocked = unique.every((key) => current.has(key))
    for (const key of unique) {
      if (allLocked) current.delete(key)
      else current.add(key)
    }
    lockedByView.value = { ...lockedByView.value, [view]: [...current] }
    persist()
    return !allLocked
  }

  function unlockAll(view: BoardView): void {
    if (lockedByView.value[view].length === 0) return
    lockedByView.value = { ...lockedByView.value, [view]: [] }
    persist()
  }

  return { lockedByView, load, toggle, unlockAll }
}