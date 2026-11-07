/**
 * 回收站的读盘与还原 / 彻底删除 / 清空（五种回收站各一套）。
 *
 * 从 `TrashPanel.vue` 里提出来：那一段全是「失败时提示什么、删了一半怎么收场」的
 * 业务收尾，和表格长什么样没关系。提出来之后面板只剩画表 + 转发事件，
 * 也不用再为了加一栏就往组件里塞五十行。
 *
 * 返回的 `tab` / `currentCount` 也在这里：清空是「按当前页签」动作，页签属于这份状态。
 */
import { computed, ref } from 'vue'

import { imageTrash, purgeTrashedImage, restoreTrashedImage, type TrashRow } from '../api/image'
import { entryTrash, purgeEntryTrash, restoreEntry, type EntryTrashRow } from '../api/pages'
import {
  historyTrash,
  purgeAllHistoryTrash,
  purgeHistoryTrash,
  restoreHistoryTrash,
  type HistoryTrashRow
} from '../api/parser'
import {
  orphanTrash,
  pageTrash,
  purgeAllPageTrash,
  purgeAllTemplateTrash,
  purgeOrphanTrash,
  purgePageTrash,
  purgeTemplateTrash,
  restoreOrphanTrash,
  restorePageTrash,
  restoreTemplateTrash,
  templateTrash,
  type OrphanTrashRow,
  type TrashFileRow
} from '../api/maintenance'
import { confirmAction, toastError, toastOk } from '../ui/feedback'

export type TrashTab = 'images' | 'pages' | 'templates' | 'entries' | 'history'

export function useTrashActions(onChanged: () => void) {
  const tab = ref<TrashTab>('images')
  const loading = ref(false)
  const images = ref<TrashRow[]>([])
  const pages = ref<TrashFileRow[]>([])
  const templates = ref<TrashFileRow[]>([])
  const entries = ref<EntryTrashRow[]>([])
  const historyRows = ref<HistoryTrashRow[]>([])
  /** 孤儿图片（清理面板挪进 `images/.trash` / `media/.trash` 的那种）。 */
  const orphans = ref<OrphanTrashRow[]>([])

  const TABS: { id: TrashTab; label: string; count: () => number }[] = [
    { id: 'images', label: '图片', count: () => images.value.length + orphans.value.length },
    { id: 'pages', label: '页面', count: () => pages.value.length },
    { id: 'templates', label: '模板', count: () => templates.value.length },
    { id: 'entries', label: '条目', count: () => entries.value.length },
    { id: 'history', label: '解析历史', count: () => historyRows.value.length }
  ]

  /** 当前栏的数量（「清空这一栏」按它决定能不能点）。 */
  const currentCount = computed(() => TABS.find((item) => item.id === tab.value)?.count() ?? 0)

  async function reload() {
    loading.value = true
    try {
      const [img, orph, pg, tpl, ent, hist] = await Promise.all([
        imageTrash().catch(() => []),
        orphanTrash().catch(() => []),
        pageTrash().catch(() => []),
        templateTrash().catch(() => []),
        entryTrash().catch(() => []),
        historyTrash().catch(() => [])
      ])
      images.value = img
      orphans.value = orph
      pages.value = pg
      templates.value = tpl
      entries.value = ent
      historyRows.value = hist
    } catch (err) {
      toastError(err, '读取回收站失败')
    } finally {
      loading.value = false
    }
  }

  async function restoreImage(row: TrashRow) {
    try {
      await restoreTrashedImage(row.file)
      await reload()
      onChanged()
      toastOk(`已挂回：${row.code} · ${row.slot}`)
    } catch (err) {
      toastError(err, '挂回失败')
    }
  }

  async function purgeImage(row: TrashRow) {
    const ok = await confirmAction(`彻底删除「${row.original}」？不可恢复。`, {
      title: '彻底删除',
      danger: true,
      confirmText: '删除'
    })
    if (!ok) return
    try {
      await purgeTrashedImage(row.file)
      await reload()
      toastOk('已彻底删除')
    } catch (err) {
      toastError(err, '删除失败')
    }
  }

  async function restoreFile(kind: 'pages' | 'templates', row: TrashFileRow) {
    try {
      const text =
        kind === 'pages' ? await restorePageTrash(row.path) : await restoreTemplateTrash(row.path)
      await reload()
      onChanged()
      toastOk(`已还原：${text}`)
    } catch (err) {
      toastError(err, '还原失败')
    }
  }

  async function purgeFile(kind: 'pages' | 'templates', row: TrashFileRow) {
    const ok = await confirmAction(`彻底删除「${row.name}」？不可恢复。`, {
      title: '彻底删除',
      danger: true,
      confirmText: '删除'
    })
    if (!ok) return
    try {
      if (kind === 'pages') await purgePageTrash(row.path)
      else await purgeTemplateTrash(row.path)
      await reload()
      toastOk('已彻底删除')
    } catch (err) {
      toastError(err, '删除失败')
    }
  }

  async function restoreEntryRow(row: EntryTrashRow) {
    try {
      const text = await restoreEntry(row.file)
      await reload()
      onChanged()
      toastOk(`已还原条目：${text}`)
    } catch (err) {
      toastError(err, '还原条目失败')
    }
  }

  async function restoreOrphanRow(row: OrphanTrashRow) {
    try {
      const landed = await restoreOrphanTrash(row.file)
      await reload()
      onChanged()
      toastOk(`已还原：${landed}`)
    } catch (err) {
      toastError(err, '还原失败')
    }
  }

  async function purgeOrphanRow(row: OrphanTrashRow) {
    const ok = await confirmAction(`彻底删除「${row.name}」？不可恢复。`, {
      title: '彻底删除',
      danger: true,
      confirmText: '删除'
    })
    if (!ok) return
    try {
      await purgeOrphanTrash(row.file)
      await reload()
      toastOk('已彻底删除')
    } catch (err) {
      toastError(err, '删除失败')
    }
  }

  async function restoreHistoryRow(row: HistoryTrashRow) {
    try {
      await restoreHistoryTrash(row.code)
      await reload()
      onChanged()
      toastOk(`已还原历史记录：${row.code}（${row.count} 次）`)
    } catch (err) {
      toastError(err, '还原历史记录失败')
    }
  }

  async function purgeHistoryRow(row: HistoryTrashRow) {
    const ok = await confirmAction(`彻底删除历史记录「${row.code}」？不可恢复。`, {
      title: '彻底删除',
      danger: true,
      confirmText: '删除'
    })
    if (!ok) return
    try {
      await purgeHistoryTrash(row.code)
      await reload()
      toastOk('已彻底删除')
    } catch (err) {
      toastError(err, '删除失败')
    }
  }

  async function emptyTab() {
    const labels: Record<TrashTab, string> = {
      images: '全部图片',
      pages: '全部页面',
      templates: '全部模板',
      entries: '全部条目',
      history: '全部解析历史'
    }
    const ok = await confirmAction(
      `清空${labels[tab.value]}（${currentCount.value} 项）？不可恢复。`,
      { title: '清空回收站', danger: true, confirmText: '清空' }
    )
    if (!ok) return
    try {
      if (tab.value === 'images') {
        for (const row of images.value) await purgeTrashedImage(row.file)
        for (const row of orphans.value) await purgeOrphanTrash(row.file)
      } else if (tab.value === 'pages') {
        await purgeAllPageTrash()
      } else if (tab.value === 'templates') {
        await purgeAllTemplateTrash()
      } else if (tab.value === 'entries') {
        await purgeEntryTrash()
      } else {
        await purgeAllHistoryTrash()
      }
      toastOk('已清空这一栏')
    } catch (err) {
      // 删了一半也会走到这里（文件被占用），列表照样得刷 ——
      // 否则用户看到"失败"却仍是一堆已经不在的条目
      toastError(err, '清空失败')
    } finally {
      await reload()
      onChanged()
    }
  }

  return {
    tab,
    loading,
    images,
    orphans,
    pages,
    templates,
    entries,
    historyRows,
    TABS,
    currentCount,
    reload,
    restoreImage,
    purgeImage,
    restoreFile,
    purgeFile,
    restoreEntryRow,
    restoreOrphanRow,
    purgeOrphanRow,
    restoreHistoryRow,
    purgeHistoryRow,
    emptyTab
  }
}
