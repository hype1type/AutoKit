/**
 * 数据页那一串「导出 / 导入」（从 `PageView.vue` 拆出来的）。
 *
 * 这些动作全都是同一个形状：弹保存/打开对话框 → 调一个 command → 弹提示，
 * 与页面状态没有关系（只用到页名和「导完要重读一遍」）。留在视图里除了占行数，
 * 还容易在改别的逻辑时被顺手动到；挪到这里之后 `PageView` 只剩「点了哪个菜单项」。
 *
 * 所有失败都就地弹错，不往外抛 —— 调用方是菜单项，没有地方能接住。
 */
import { open as openDialogFn, save as saveDialogFn } from '@tauri-apps/plugin-dialog'

import {
  deletePage,
  exportPageFill,
  exportPageJsonFile,
  exportPageMarkdownFile,
  exportSingleEntry,
  importEntryFile,
  importPageFile,
  importPageFill,
  type Entry
} from '../api/pages'
import { useAppStore } from '../stores/app'
import { toastError, toastOk } from '../ui/feedback'

export function usePageIo(options: {
  /** 当前页名（用 getter：切页后要拿到新的那个）。 */
  pageName: () => string
  /** 导入后重读一遍页面（条目可能被就地改写了）。 */
  reload: () => Promise<void>
}) {
  const app = useAppStore()

  /** 导出一整页（`markdown` = 给人看的；否则是可再导入的 JSON）。 */
  async function exportPage(markdown: boolean) {
    const name = options.pageName()
    try {
      const path = await saveDialogFn({
        defaultPath: markdown ? `${name}.md` : `${name}.json`,
        filters: markdown
          ? [{ name: 'Markdown', extensions: ['md'] }]
          : [{ name: 'JSON', extensions: ['json'] }]
      })
      if (!path) return
      const bytes = markdown
        ? await exportPageMarkdownFile(name, path)
        : await exportPageJsonFile(name, path)
      toastOk(`已导出：${path}（${bytes} 字节）`)
    } catch (err) {
      toastError(err, '导出失败')
    }
  }

  /** 导出单个条目。 */
  async function exportEntry(entry: Entry) {
    try {
      const path = await saveDialogFn({
        defaultPath: `${entry.标题 || '条目'}.json`,
        filters: [{ name: '条目 JSON', extensions: ['json'] }]
      })
      if (!path) return
      const bytes = await exportSingleEntry(options.pageName(), entry.id, path)
      toastOk(`已导出这一条：${path}（${bytes} 字节）`)
    } catch (err) {
      toastError(err, '导出条目失败')
    }
  }

  /** 导出「填写用」JSON：字段骨架 + 现有数据，交给 AI 填。 */
  async function exportFill() {
    const name = options.pageName()
    try {
      const path = await saveDialogFn({
        defaultPath: `${name}-填写用.json`,
        filters: [{ name: 'JSON', extensions: ['json'] }]
      })
      if (!path) return
      const bytes = await exportPageFill(name, path)
      toastOk(`已导出填写用 JSON：${path}（${bytes} 字节）`)
    } catch (err) {
      toastError(err, '导出填写用 JSON 失败')
    }
  }

  /** 导入填写结果：就地写回本页（不另存新页）。 */
  async function importFill() {
    try {
      const picked = await openDialogFn({
        multiple: false,
        filters: [{ name: 'JSON', extensions: ['json'] }]
      })
      if (!picked || Array.isArray(picked)) return
      const [updated, added, skipped] = await importPageFill(options.pageName(), picked)
      await options.reload()
      if (updated === 0 && added === 0) {
        app.setStatus(`没有可写回的数据（跳过 ${skipped} 条空行）`, 'error')
        return
      }
      toastOk(`已写回 ${updated} 条 · 新增 ${added} 条${skipped ? ` · 跳过 ${skipped} 条` : ''}`)
    } catch (err) {
      toastError(err, '导入填写结果失败')
    }
  }

  /** 导入一条条目文件（追加到本页）。 */
  async function importEntry() {
    try {
      const picked = await openDialogFn({
        multiple: false,
        filters: [{ name: '条目 JSON', extensions: ['json'] }]
      })
      if (!picked || Array.isArray(picked)) return
      const message = await importEntryFile(options.pageName(), picked)
      await options.reload()
      toastOk(message)
    } catch (err) {
      toastError(err, '导入条目失败')
    }
  }

  /** 导入一整页（导入后直接切过去）。 */
  async function importPage() {
    try {
      const picked = await openDialogFn({
        multiple: false,
        filters: [
          { name: '页面 JSON', extensions: ['json'] },
          { name: '所有文件', extensions: ['*'] }
        ]
      })
      if (!picked || Array.isArray(picked)) return
      const name = await importPageFile(picked)
      await app.loadPageTools()
      toastOk(`已导入页面：${name}`)
      app.setTool(`page:${name}`)
    } catch (err) {
      toastError(err, '导入失败')
    }
  }

  /** 删掉整页（进回收站），删完回到工具页。 */
  async function removePage(pageTitle: string) {
    try {
      const message = await deletePage(pageTitle)
      await app.loadPageTools()
      app.setTool('parser')
      toastOk(message)
    } catch (err) {
      toastError(err, '删除页面失败')
    }
  }

  return { exportPage, exportEntry, exportFill, importFill, importEntry, importPage, removePage }
}
