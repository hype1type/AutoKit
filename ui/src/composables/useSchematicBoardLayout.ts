import { computed, nextTick, ref } from 'vue'
import { ElMessageBox } from 'element-plus'

import type { SchematicBoardLayout } from '../api/schematic'
import type { BoardModel, BoardView, SheetLayoutPreset } from '../ui/schematicBoard'
import { autoBoardLayout, buildBoardGeometry, mergeBoardLayout, type BoardPoint, type BoardPositions } from '../ui/schematicBoardLayout'
import { boardExportStem } from '../ui/schematicBoardCopy'
import { buildNetTableLayout } from '../ui/schematicBoardNetTable'
import { clonePositions } from '../ui/boardGeometry'

export type LanesMode = 'lanes' | 'nets'

/**
 * 原理图画板的版面状态：三种视图各存一份位置、自动排布备份与未保存标记。
 * 具体怎么拖 / 怎么画仍由视图和交互 composable 决定，这里只维护“版面数据”。
 */
export function useSchematicBoardLayout(options: {
  model: () => BoardModel
  view: () => BoardView
  initialSheetPreset?: () => SheetLayoutPreset | undefined
  savedLayout: () => SchematicBoardLayout | undefined
  cancelDrag: () => void
  onClearSelection: () => void
  onResetSelection: () => void
  fit: () => void
}) {
  const positionsByView = ref<Record<BoardView, BoardPositions>>({ sheet: {}, lanes: {}, blocks: {} })
  const sheetLayout = ref<SheetLayoutPreset>(options.initialSheetPreset?.() ?? 'standard')
  /** A3 视图内部切到 blocks 时，沿用旧「模块」视图的版面、锁定与导出规则。 */
  const activeView = computed<BoardView>(() =>
    options.view() === 'sheet' && sheetLayout.value === 'blocks' ? 'blocks' : options.view()
  )
  const lanesMode = ref<LanesMode>('lanes')
  const dirty = ref(false)
  const layoutBackups = ref<Record<string, BoardPositions>>({})

  const currentPositions = computed<BoardPositions>(() => positionsByView.value[activeView.value])
  const geometry = computed(() => buildBoardGeometry(options.model(), currentPositions.value, activeView.value))
  const netLayout = computed(() => buildNetTableLayout(options.model()))
  const isNetTable = computed(() => activeView.value === 'lanes' && lanesMode.value === 'nets')
  const activeBounds = computed(() =>
    isNetTable.value ? { width: netLayout.value.width, height: netLayout.value.height } : geometry.value.bounds
  )
  const bounds = computed(() => geometry.value.bounds)
  const exportStem = computed(() =>
    boardExportStem(options.model().harnessCode, activeView.value, lanesMode.value)
  )
  const hasAutoBackup = computed(() => Boolean(layoutBackups.value[activeView.value]))

  function positionsFromSaved(): Record<BoardView, BoardPositions> {
    const saved = options.savedLayout()
    return {
      sheet: mergeBoardLayout(options.model(), 'sheet', saved?.sheet ?? {}),
      blocks: mergeBoardLayout(options.model(), 'blocks', saved?.blocks ?? {}),
      lanes: mergeBoardLayout(options.model(), 'lanes', saved?.lanes ?? {})
    }
  }

  function reloadPositions(): void {
    positionsByView.value = positionsFromSaved()
    dirty.value = false
    layoutBackups.value = {}
  }

  function applyDragPositions(updates: Record<string, BoardPoint>): void {
    const target = positionsByView.value[activeView.value]
    let changed = false
    for (const [key, point] of Object.entries(updates)) {
      const x = Math.max(8, point.x)
      const y = Math.max(8, point.y)
      const prev = target[key]
      if (!prev || Math.abs(prev.x - x) > 1e-6 || Math.abs(prev.y - y) > 1e-6) {
        target[key] = { x, y }
        changed = true
      }
    }
    if (changed) dirty.value = true
  }

  function buildLayoutPayload(): SchematicBoardLayout {
    return {
      sheet: { ...positionsByView.value.sheet },
      blocks: { ...positionsByView.value.blocks },
      lanes: { ...positionsByView.value.lanes }
    }
  }

  async function resetLayout(): Promise<void> {
    if (isNetTable.value) return
    try {
      await ElMessageBox.confirm(
        '将按当前视图重新自动排布，当前手工版面会被替换。排布后可用「撤销排布」恢复这次改动。',
        '自动排布',
        { confirmButtonText: '重新排布', cancelButtonText: '取消', type: 'warning' }
      )
    } catch {
      return
    }
    options.cancelDrag()
    layoutBackups.value = { ...layoutBackups.value, [activeView.value]: clonePositions(currentPositions.value) }
    positionsByView.value[activeView.value] = autoBoardLayout(options.model(), activeView.value)
    dirty.value = true
    options.onClearSelection()
    void nextTick(options.fit)
  }

  function restoreAutoBackup(): void {
    const backup = layoutBackups.value[activeView.value]
    if (!backup) return
    options.cancelDrag()
    positionsByView.value[activeView.value] = clonePositions(backup)
    const next = { ...layoutBackups.value }
    delete next[activeView.value]
    layoutBackups.value = next
    dirty.value = true
    options.onClearSelection()
    void nextTick(options.fit)
  }

  function restoreSavedLayout(): void {
    options.cancelDrag()
    positionsByView.value = positionsFromSaved()
    dirty.value = false
    options.onResetSelection()
    layoutBackups.value = {}
    void nextTick(options.fit)
  }

  return {
    positionsByView,
    sheetLayout,
    activeView,
    lanesMode,
    dirty,
    layoutBackups,
    currentPositions,
    geometry,
    netLayout,
    isNetTable,
    activeBounds,
    bounds,
    exportStem,
    hasAutoBackup,
    reloadPositions,
    applyDragPositions,
    buildLayoutPayload,
    resetLayout,
    restoreAutoBackup,
    restoreSavedLayout
  }
}