/**
 * 表格视图状态：排序 / 筛选 / 列显隐 / 冻结列 + 落盘。
 *
 * 为什么单独一个 composable：这几件事成对出现（一组状态 + 一组动作），
 * 而且**不能进草稿**（草稿是数据，改一列显隐不该让条目变脏），所以存
 * `ui_extra.json` 的 `tableView:<页名>`。
 *
 * 入参一律传 getter（§1.5）：页名、列、行都会随条目切换整个换掉。
 */
import { computed, ref, watch } from 'vue'

import type { ColumnDef, TableRow } from '../api/pages'
import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import {
  emptyView,
  filteredOutCount,
  shownColumns,
  viewIsActive,
  visibleRowOrder,
  type TableView
} from '../ui/tableView'

export interface TableViewOptions {
  pageName: () => string
  columns: () => ColumnDef[]
  rows: () => TableRow[]
  keyColumn: () => string
}

export function useTableView(options: TableViewOptions) {
  const view = ref<TableView>(emptyView())
  const loaded = ref(false)

  const savedKey = computed(() => `tableView:${options.pageName()}`)

  async function load() {
    const page = options.pageName()
    if (!page) return
    try {
      const raw = await uiExtraGet<unknown>(savedKey.value)
      view.value = normalize(raw, options.columns())
    } catch {
      view.value = emptyView()
    } finally {
      loaded.value = true
    }
  }

  /** 结构坏了就回默认；认不出的列键剔掉（列删了以后不该还记着它）。 */
  function normalize(raw: unknown, columns: ColumnDef[]): TableView {
    const fallback = emptyView()
    if (!raw || typeof raw !== 'object') return fallback
    const source = raw as Partial<TableView>
    const known = new Set(columns.map((column) => column.键))
    const filters: Record<string, string> = {}
    for (const [key, text] of Object.entries(source.filters ?? {})) {
      if (known.has(key) && typeof text === 'string') filters[key] = text
    }
    return {
      sortKey: typeof source.sortKey === 'string' && known.has(source.sortKey) ? source.sortKey : '',
      sortDir: source.sortDir === 'desc' ? 'desc' : 'asc',
      filters,
      hidden: (source.hidden ?? []).filter((key) => known.has(key)),
      frozen: (source.frozen ?? []).filter((key) => known.has(key))
    }
  }

  async function persist() {
    if (!loaded.value || !options.pageName()) return
    try {
      await uiExtraSet(savedKey.value, view.value)
    } catch {
      // 视图偏好存不下不影响用，不弹错误
    }
  }

  /** 换页之后重新读（同名页不会重读）。 */
  watch(
    () => options.pageName(),
    () => {
      loaded.value = false
      void load()
    },
    { immediate: true }
  )

  /** 列被删掉之后把视图里的残留剔掉（否则表格会去隐藏一个不存在的列）。 */
  watch(
    () => options.columns().map((column) => column.键).join('|'),
    () => {
      if (!loaded.value) return
      const next = normalize(view.value, options.columns())
      if (JSON.stringify(next) === JSON.stringify(view.value)) return
      view.value = next
      void persist()
    }
  )

  const order = computed(() => visibleRowOrder(options.rows(), options.columns(), view.value))
  const filteredOut = computed(() =>
    filteredOutCount(options.rows(), options.columns(), view.value)
  )
  const columnsShown = computed(() =>
    shownColumns(options.columns(), view.value, options.keyColumn())
  )
  const active = computed(() => viewIsActive(view.value))

  /** 点表头：升序 → 降序 → 取消。 */
  function toggleSort(key: string) {
    if (!key) return
    const current = view.value
    if (current.sortKey !== key) {
      view.value = { ...current, sortKey: key, sortDir: 'asc' }
    } else if (current.sortDir === 'asc') {
      view.value = { ...current, sortDir: 'desc' }
    } else {
      view.value = { ...current, sortKey: '', sortDir: 'asc' }
    }
    void persist()
  }

  function setFilter(key: string, text: string) {
    const filters = { ...view.value.filters }
    if (text.trim() === '') delete filters[key]
    else filters[key] = text
    view.value = { ...view.value, filters }
    void persist()
  }

  function clearFilters() {
    view.value = { ...view.value, filters: {}, sortKey: '' }
    void persist()
  }

  function toggleHidden(key: string) {
    const hidden = new Set(view.value.hidden)
    if (hidden.has(key)) hidden.delete(key)
    else hidden.add(key)
    view.value = { ...view.value, hidden: [...hidden] }
    void persist()
  }

  function toggleFrozen(key: string) {
    const frozen = new Set(view.value.frozen)
    if (frozen.has(key)) frozen.delete(key)
    else frozen.add(key)
    view.value = { ...view.value, frozen: [...frozen] }
    void persist()
  }

  /** 全部显示（列显隐用）。 */
  function showAllColumns() {
    view.value = { ...view.value, hidden: [], frozen: [] }
    void persist()
  }

  return {
    view,
    order,
    filteredOut,
    columnsShown,
    active,
    toggleSort,
    setFilter,
    clearFilters,
    toggleHidden,
    toggleFrozen,
    showAllColumns
  }
}
