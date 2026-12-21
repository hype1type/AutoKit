/**
 * 原理图版面模板的读写：模板存 ui_extra，跨线束复用；保存 / 应用是纯函数在
 * `ui/boardLayoutTemplates.ts`，这里只负责加载、去重合并与落盘。
 */
import { ref } from 'vue'

import type { BoardModel, BoardView } from '../ui/schematicBoard'
import type { BoardPositions } from '../ui/schematicBoardLayout'
import {
  createLayoutTemplate,
  normalizeLayoutTemplates,
  type BoardLayoutTemplate
} from '../ui/boardLayoutTemplates'
import { uiExtraGet, uiExtraSet } from '../api/uiExtra'

export function useBoardLayoutTemplates() {
  const templates = ref<BoardLayoutTemplate[]>([])
  let currentKey = ''
  let loadSeq = 0

  async function load(key: string): Promise<void> {
    currentKey = key
    const seq = ++loadSeq
    templates.value = []
    if (!key) return
    try {
      const raw = await uiExtraGet<unknown>(key)
      if (seq !== loadSeq) return
      templates.value = normalizeLayoutTemplates(raw)
    } catch {
      // 模板读不到不影响画板
    }
  }

  async function persist(next: BoardLayoutTemplate[]): Promise<void> {
    templates.value = next
    if (!currentKey) return
    await uiExtraSet(currentKey, next)
  }

  async function saveFromBoard(
    model: BoardModel,
    view: BoardView,
    positions: BoardPositions,
    name: string
  ): Promise<BoardLayoutTemplate | null> {
    const template = createLayoutTemplate(model, view, positions, name)
    if (template.entries.length === 0) return null
    const next = [template, ...templates.value].slice(0, 100)
    await persist(next)
    return template
  }

  async function remove(id: string): Promise<void> {
    await persist(templates.value.filter((item) => item.id !== id))
  }

  async function importTemplates(list: BoardLayoutTemplate[]): Promise<number> {
    const stamp = Date.now().toString(36)
    const fresh = list.map((item, index) => ({
      ...item,
      id: `${item.id}-${stamp}-${index}`
    }))
    const next = normalizeLayoutTemplates([...fresh, ...templates.value])
    await persist(next)
    return fresh.length
  }

  return { templates, load, saveFromBoard, remove, importTemplates }
}