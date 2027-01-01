import { nextTick, type Ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import type { BoardModel, BoardView } from '../ui/schematicBoard'
import type { BoardPositions } from '../ui/schematicBoardLayout'
import type { BoardLayoutTemplate } from '../ui/boardLayoutTemplates'
import { applyLayoutTemplate } from '../ui/boardLayoutTemplates'
import { boardViewLabel, boardViewTitle } from '../ui/schematicBoardCopy'

/**
 * 确认框必须压在版面模板弹窗（z-index 3200）之上，否则套用 / 删除的确认框会被弹窗挡住。
 * ElMessageBox 内部会把 zIndex 重置成递增的全局 z-index，所以只能靠 modalClass + 全局 CSS 抬层。
 */
const CONFIRM_MODAL_CLASS = 'board-template-confirm'

interface TemplateActionsOptions {
  model: () => BoardModel
  view: () => BoardView
  lanesMode: () => 'lanes' | 'nets'
  positions: () => BoardPositions
  positionsByView: Ref<Record<BoardView, BoardPositions>>
  dirty: Ref<boolean>
  templatesOpen: Ref<boolean>
  templates: Ref<BoardLayoutTemplate[]>
  saveFromBoard: (model: BoardModel, view: BoardView, positions: BoardPositions, name: string) => Promise<BoardLayoutTemplate | null>
  remove: (id: string) => Promise<void>
  importTemplates: (list: BoardLayoutTemplate[]) => Promise<number>
  cancelNodeDrag: () => void
  clearSelection: () => void
  fitView: () => void
}

/** 版面模板的界面动作（保存 / 套用 / 删除 / 导入）——持久化在 useBoardLayoutTemplates。 */
export function useBoardTemplateActions(options: TemplateActionsOptions) {
  async function onSaveTemplate(name: string): Promise<void> {
    try {
      const saved = await options.saveFromBoard(options.model(), options.view(), options.positions(), name)
      if (!saved) {
        ElMessage.warning('当前视图没有可保存的元件坐标')
        return
      }
      ElMessage.success(`已保存版面模板「${saved.name}」`)
    } catch (error) {
      ElMessage.error(`保存版面模板失败：${error instanceof Error ? error.message : String(error)}`)
    }
  }

  async function onApplyTemplate(id: string): Promise<void> {
    const template = options.templates.value.find((item) => item.id === id)
    if (!template) return
    const targetView = options.view()
    const sourceNote =
      template.view !== targetView ? `（模板保存自「${boardViewLabel(template.view)}」）` : ''
    try {
      await ElMessageBox.confirm(
        `套用版面模板「${template.name}」${sourceNote}会替换当前「${boardViewTitle(targetView, options.lanesMode()).strong}」视图里的元件位置；没匹配到的元件保持原位。`,
        '套用版面模板',
        {
          confirmButtonText: '套用',
          cancelButtonText: '取消',
          type: 'warning',
          modalClass: CONFIRM_MODAL_CLASS
        }
      )
    } catch {
      return
    }
    options.cancelNodeDrag()
    const result = applyLayoutTemplate(options.model(), template, options.positions(), targetView)
    options.positionsByView.value[options.view()] = result.positions
    options.dirty.value = true
    options.clearSelection()
    options.templatesOpen.value = false
    void nextTick(options.fitView)
    ElMessage.success(`已套用「${template.name}」：匹配 ${result.matched}/${result.total} 个元件`)
  }

  async function onRemoveTemplate(id: string): Promise<void> {
    const template = options.templates.value.find((item) => item.id === id)
    if (!template) return
    try {
      await ElMessageBox.confirm(`删除版面模板「${template.name}」？`, '删除版面模板', {
        confirmButtonText: '删除',
        cancelButtonText: '取消',
        type: 'warning',
        modalClass: CONFIRM_MODAL_CLASS
      })
    } catch {
      return
    }
    try {
      await options.remove(id)
      ElMessage.success('已删除版面模板')
    } catch (error) {
      ElMessage.error(`删除版面模板失败：${error instanceof Error ? error.message : String(error)}`)
    }
  }

  async function onImportTemplates(list: BoardLayoutTemplate[]): Promise<void> {
    try {
      const count = await options.importTemplates(list)
      ElMessage.success(`已导入 ${count} 个版面模板`)
    } catch (error) {
      ElMessage.error(`导入版面模板失败：${error instanceof Error ? error.message : String(error)}`)
    }
  }

  return { onSaveTemplate, onApplyTemplate, onRemoveTemplate, onImportTemplates }
}