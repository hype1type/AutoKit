/**
 * 回收站的读盘与还原 / 彻底删除 / 清空（各类回收站各一套）。
 *
 * 从 `TrashPanel.vue` 里提出来：那一段全是「失败时提示什么、删了一半怎么收场」的
 * 业务收尾，和表格长什么样没关系。提出来之后面板只剩画表 + 转发事件，
 * 也不用再为了加一栏就往组件里塞五十行。
 *
 * **线束 / 项目这两栏和别的不一样**：它们回收的是**整目录**（`.trash/` 里一个
 * `{id}-{时间戳}` 文件夹），不是一份 json，所以走 `harness_trash_*` 那四个命令；
 * 其余栏还是原来那套「一份文件」的接口；同步快照和历史遗留各有自己的目录级清理命令。两个共用这一个页签状态。
 *
 * 返回的 `tab` / `currentCount` 也在这里：清空是「按当前页签」动作，页签属于这份状态。
 */
import { computed, ref } from 'vue'

import { imageTrash, purgeTrashedImage, restoreTrashedImage, type TrashRow } from '../api/image'
import { entryTrash, purgeEntry, purgeEntryTrash, restoreEntry, type EntryTrashRow } from '../api/pages'
import { useDataTrash } from './useDataTrash'
import {
  historyTrash,
  purgeAllHistoryTrash,
  purgeHistoryTrash,
  restoreHistoryTrash,
  type HistoryTrashRow
} from '../api/parser'
import {
  emptyHarnessTrash,
  emptyLeftoverTrash,
  emptySyncTrash,
  harnessTrash,
  leftoverTrash,
  orphanTrash,
  pageTrash,
  purgeAllPageTrash,
  purgeAllTemplateTrash,
  purgeHarnessTrash,
  purgeLeftoverTrash,
  purgeOrphanTrash,
  purgePageTrash,
  purgeSyncTrash,
  purgeTemplateTrash,
  restoreHarnessTrash,
  restoreOrphanTrash,
  restorePageTrash,
  restoreSyncTrash,
  restoreTemplateTrash,
  syncTrash,
  schematicTrash,
  restoreSchematicTrash,
  purgeSchematicTrash,
  emptySchematicTrash,
  templateTrash,
  type HarnessTrashRow,
  type LeftoverTrashRow,
  type OrphanTrashRow,
  type SchematicTrashRow,
  type SyncTrashRow,
  type TrashFileRow
} from '../api/maintenance'
import { listProjects } from '../api/projects'
import { useAppStore } from '../stores/app'
import { bytesText } from '../ui/trashBytes'
import { confirmAction, toastError, toastOk } from '../ui/feedback'

export type TrashTab =
  | 'harnesses'
  | 'projects'
  | 'images'
  | 'pages'
  | 'schematics'
  | 'templates'
  | 'entries'
  | 'history'
  | 'sync'
  | 'leftovers'
  | 'codebooks'
  | 'checks'
  | 'records'

/** 线束 / 项目那两栏用的是同一种行，只是 `kind` 不同。 */
export interface HarnessTrashView extends HarnessTrashRow {
  /** 大小标签（`38 KB`），表格直接用。 */
  sizeText: string
}

export function useTrashActions(onChanged: () => void) {
  const app = useAppStore()
  const tab = ref<TrashTab>('harnesses')
  const loading = ref(false)
  const images = ref<TrashRow[]>([])
  const pages = ref<TrashFileRow[]>([])
  const schematicRows = ref<SchematicTrashRow[]>([])
  const templates = ref<TrashFileRow[]>([])
  const entries = ref<EntryTrashRow[]>([])
  const historyRows = ref<HistoryTrashRow[]>([])
  /** 孤儿图片（清理面板挪进 `images/.trash` / `media/.trash` 的那种）。 */
  const orphans = ref<OrphanTrashRow[]>([])
  /** 删掉的线束 / 项目（整目录快照，含所属项目 id）。 */
  const harnessRows = ref<HarnessTrashView[]>([])
  const projectRows = ref<HarnessTrashView[]>([])
  /** 项目 id → `P01 甲方车型`，线束那栏要显示它；项目本身被删了就退回 id。 */
  const projectNames = ref<Record<string, string>>({})
  /** 覆盖同步留下的本机旧文件快照（`data/.trash/sync-*`）。 */
  const syncRows = ref<SyncTrashRow[]>([])
  /** `.trash` 根部未被其他分类接管的迁移/恢复遗留条目，只能查看与彻底删除。 */
  const leftoverRows = ref<LeftoverTrashRow[]>([])
  /** 代号册 / 校核文件 / 记录型快照（接插件物料、器件、自定义符号）。 */
  const dataTrash = useDataTrash(onChanged)

  const TABS: { id: TrashTab; label: string; count: () => number }[] = [
    { id: 'harnesses', label: '线束', count: () => harnessRows.value.length },
    { id: 'projects', label: '项目', count: () => projectRows.value.length },
    { id: 'images', label: '图片', count: () => images.value.length + orphans.value.length },
    { id: 'pages', label: '页面', count: () => pages.value.length },
    { id: 'schematics', label: '原理图', count: () => schematicRows.value.length },
    { id: 'templates', label: '模板', count: () => templates.value.length },
    { id: 'entries', label: '条目', count: () => entries.value.length },
    { id: 'history', label: '解析历史', count: () => historyRows.value.length },
    { id: 'sync', label: '同步覆盖', count: () => syncRows.value.length },
    { id: 'leftovers', label: '历史遗留', count: () => leftoverRows.value.length },
    { id: 'codebooks', label: '代号册', count: () => dataTrash.count('codebooks') },
    { id: 'checks', label: '校核文件', count: () => dataTrash.count('checks') },
    { id: 'records', label: '资料库', count: () => dataTrash.count('records') }
  ]

  /** 当前栏的数量（「清空这一栏」按它决定能不能点）。 */
  const currentCount = computed(() => TABS.find((item) => item.id === tab.value)?.count() ?? 0)

  async function reload() {
    loading.value = true
    try {
      const [dirs, projects, img, orph, pg, sch, tpl, ent, hist, sync, leftovers] =
        await Promise.all([
          harnessTrash().catch(() => []),
          listProjects()
            .then((doc) => doc.projects)
            .catch(() => []),
          imageTrash().catch(() => []),
          orphanTrash().catch(() => []),
          pageTrash().catch(() => []),
          schematicTrash().catch(() => []),
          templateTrash().catch(() => []),
          entryTrash().catch(() => []),
          historyTrash().catch(() => []),
          syncTrash().catch(() => []),
          leftoverTrash().catch(() => []),
          dataTrash.reload()
        ])
      const rows = dirs.map((row) => ({ ...row, sizeText: bytesText(row.bytes) }))
      harnessRows.value = rows.filter((row) => row.kind === 'harness')
      projectRows.value = rows.filter((row) => row.kind === 'project')
      projectNames.value = Object.fromEntries(
        projects.map((item) => [item.id, item.code ? `${item.code} ${item.name}`.trim() : item.name])
      )
      images.value = img
      orphans.value = orph
      pages.value = pg
      schematicRows.value = sch
      templates.value = tpl
      entries.value = ent
      historyRows.value = hist
      syncRows.value = sync
      leftoverRows.value = leftovers
    } catch (err) {
      toastError(err, '读取回收站失败')
    } finally {
      loading.value = false
    }
  }

  /** 线束栏的「属于哪个项目」；项目已经不在清单里时说清楚。 */
  function projectLabel(id: string): string {
    if (!id) return '—'
    const known = projectNames.value[id]
    return known ? `${known}（${id}）` : `${id}（已删除）`
  }

  /**
   * 还原一份整目录快照（线束 / 项目共用）。
   *
   * **原号被占用时会换号**，提示必须照着后端返回的 id 说 —— 用户点的是「还原」，
   * 结果东西叫了另一个号，不说清楚就会以为没还原上。项目还原完还要刷一次
   * 项目下拉：那是 `app.projects`，不刷就只刷新回收站这一页。
   */
  async function restoreDirRow(row: HarnessTrashView, what: '线束' | '项目') {
    try {
      const landed = await restoreHarnessTrash(row.kind, row.project, row.dir)
      if (row.kind === 'project') await app.loadProjects()
      await reload()
      onChanged()
      const name = row.code || row.name || row.id
      const renamed = landed === row.id ? '' : `（原号 ${row.id} 已被占用，改给 ${landed}）`
      toastOk(`已还原${what}：${name}${renamed}`)
    } catch (err) {
      toastError(err, `还原${what}失败`)
    }
  }

  /** 彻底删掉一份快照（不可恢复，先确认）。 */
  async function purgeDirRow(row: HarnessTrashView, what: '线束' | '项目') {
    const name = row.code || row.name || row.id
    const more = row.kind === 'project' && row.harnesses > 0 ? `，连同里面 ${row.harnesses} 条线束` : ''
    const ok = await confirmAction(`彻底删除${what}「${name}」${more}？不可恢复。`, {
      title: '彻底删除',
      danger: true,
      confirmText: '删除'
    })
    if (!ok) return
    try {
      await purgeHarnessTrash(row.kind, row.project, row.dir)
      await reload()
      toastOk('已彻底删除')
    } catch (err) {
      toastError(err, '删除失败')
    }
  }

  async function restoreSchematicRow(row: SchematicTrashRow) {
    try {
      await restoreSchematicTrash(row.file)
      await reload()
      onChanged()
      toastOk(`已还原原理图：${row.name || row.id}`)
    } catch (err) {
      toastError(err, '还原原理图失败')
    }
  }

  async function purgeSchematicRow(row: SchematicTrashRow) {
    const ok = await confirmAction(`彻底删除原理图「${row.name || row.id}」？不可恢复。`, {
      title: '彻底删除',
      danger: true,
      confirmText: '删除'
    })
    if (!ok) return
    try {
      await purgeSchematicTrash(row.file)
      await reload()
      toastOk('已彻底删除')
    } catch (err) {
      toastError(err, '删除失败')
    }
  }

  const restoreHarnessRow = (row: HarnessTrashView) => restoreDirRow(row, '线束')
  const restoreProjectRow = (row: HarnessTrashView) => restoreDirRow(row, '项目')
  const purgeHarnessRow = (row: HarnessTrashView) => purgeDirRow(row, '线束')
  const purgeProjectRow = (row: HarnessTrashView) => purgeDirRow(row, '项目')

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
      const text = await restoreEntry(row.path)
      await reload()
      onChanged()
      toastOk(`已还原条目：${text}`)
    } catch (err) {
      toastError(err, '还原条目失败')
    }
  }

  async function purgeEntryRow(row: EntryTrashRow) {
    const ok = await confirmAction(`彻底删除条目「${row.file}」？不可恢复。`, {
      title: '彻底删除',
      danger: true,
      confirmText: '删除'
    })
    if (!ok) return
    try {
      await purgeEntry(row.path)
      await reload()
      toastOk('已彻底删除')
    } catch (err) {
      toastError(err, '删除失败')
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

  async function restoreSyncRow(row: SyncTrashRow) {
    try {
      const text = await restoreSyncTrash(row.dir)
      await reload()
      onChanged()
      toastOk(text)
    } catch (err) {
      toastError(err, '还原同步覆盖失败')
    }
  }

  async function purgeSyncRow(row: SyncTrashRow) {
    const ok = await confirmAction(
      `彻底删除同步覆盖快照「${row.dir}」（${row.files} 份文件）？不可恢复。`,
      { title: '彻底删除', danger: true, confirmText: '删除' }
    )
    if (!ok) return
    try {
      await purgeSyncTrash(row.dir)
      await reload()
      toastOk('已彻底删除')
    } catch (err) {
      toastError(err, '删除失败')
    }
  }

  async function purgeLeftoverRow(row: LeftoverTrashRow) {
    const ok = await confirmAction(
      `彻底删除历史遗留条目「${row.name}」（${row.files} 份文件）？\n其中可能包含旧版迁移或恢复备份，删除后不可恢复。`,
      { title: '彻底删除', danger: true, confirmText: '删除' }
    )
    if (!ok) return
    try {
      await purgeLeftoverTrash(row.name)
      await reload()
      toastOk('已彻底删除')
    } catch (err) {
      toastError(err, '删除失败')
    }
  }

  async function emptyTab() {
    const labels: Record<TrashTab, string> = {
      harnesses: '全部线束（所有项目）',
      projects: '全部项目',
      images: '全部图片',
      pages: '全部页面',
      schematics: '全部原理图',
      templates: '全部模板',
      entries: '全部条目',
      history: '全部解析历史',
      sync: '全部同步覆盖快照',
      leftovers: '全部历史遗留条目',
      codebooks: '全部代号册快照',
      checks: '全部校核文件快照',
      records: '全部资料库快照'
    }
    const ok = await confirmAction(
      `清空${labels[tab.value]}（${currentCount.value} 项）？不可恢复。`,
      { title: '清空回收站', danger: true, confirmText: '清空' }
    )
    if (!ok) return
    try {
      if (tab.value === 'harnesses' || tab.value === 'projects') {
        // 空项目号 = 不按项目过滤：线束那栏本来就是跨项目平铺的
        await emptyHarnessTrash(tab.value === 'harnesses' ? 'harness' : 'project', '')
      } else if (tab.value === 'images') {
        for (const row of images.value) await purgeTrashedImage(row.file)
        for (const row of orphans.value) await purgeOrphanTrash(row.file)
      } else if (tab.value === 'pages') {
        await purgeAllPageTrash()
      } else if (tab.value === 'schematics') {
        await emptySchematicTrash()
      } else if (tab.value === 'templates') {
        await purgeAllTemplateTrash()
      } else if (tab.value === 'entries') {
        await purgeEntryTrash()
      } else if (tab.value === 'sync') {
        await emptySyncTrash()
      } else if (tab.value === 'leftovers') {
        await emptyLeftoverTrash()
      } else if (
        tab.value === 'codebooks' ||
        tab.value === 'checks' ||
        tab.value === 'records'
      ) {
        await dataTrash.empty(tab.value)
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
    schematicRows,
    templates,
    entries,
    historyRows,
    harnessRows,
    projectRows,
    projectLabel,
    syncRows,
    leftoverRows,
    codebookRows: dataTrash.codebookRows,
    checkRows: dataTrash.checkRows,
    recordRows: dataTrash.recordRows,
    TABS,
    currentCount,
    reload,
    restoreImage,
    purgeImage,
    restoreFile,
    purgeFile,
    restoreSchematicRow,
    purgeSchematicRow,
    restoreEntryRow,
    purgeEntryRow,
    restoreDataRow: dataTrash.restore,
    purgeDataRow: dataTrash.purge,
    restoreOrphanRow,
    purgeOrphanRow,
    restoreHistoryRow,
    purgeHistoryRow,
    restoreHarnessRow,
    restoreProjectRow,
    purgeHarnessRow,
    purgeProjectRow,
    restoreSyncRow,
    purgeSyncRow,
    purgeLeftoverRow,
    emptyTab
  }
}
