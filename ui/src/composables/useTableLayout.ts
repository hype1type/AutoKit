/**
 * 表格的显示参数：列、行、列宽、行高、对齐、是否合并相同 —— 都是「草稿 + 模板」的
 * 映射，没有一处是页面自己的状态。
 *
 * 从 `PageView.vue` 提出来，因为这几条 computed 之间互相引用（`columns` 读
 * `tableDef`、`canTable` 读 `columns`），中间夹着落盘、切页的代码时很难看出
 * 「改这个开关到底会动到哪儿」。
 *
 * 一条约定要记住：**编辑态优先看草稿，查看态看 `payload`**。
 * `payload.widths` 是按已保存的条目算的，刚拨「列宽自适应」还没保存时那份不会变，
 * 界面上就像开关没反应 —— 所以要 `entry_widths` 当场重算一份（`refreshDraftWidths`）。
 */
import { computed, onBeforeUnmount, ref, watch } from 'vue'

import { entryWidths, type ColumnDef, type Entry, type PagePayload, type TableRow } from '../api/pages'

export interface TableLayoutOptions {
  pageName: () => string
  payload: () => PagePayload | null
  draft: () => Entry | null
  /** 查看态 / 编辑态：`columns` 与 `widths` 都要按它选数据源。 */
  mode: () => 'view' | 'edit'
  /** 改草稿之后通知视图「有改动」。 */
  markDirty: () => void
}

export function useTableLayout(options: TableLayoutOptions) {
  const tableDef = computed(() => options.payload()?.template?.表 ?? null)

  const columns = computed<ColumnDef[]>(() => {
    const draft = options.draft()
    const payload = options.payload()
    if (!draft || !payload) return []
    // 编辑态 + 模板开了「列不固定」：用**草稿里这一条自己的列**。
    // 否则刚加的列要等保存后才出现，看着像「加了没反应」。
    if (options.mode() === 'edit' && tableDef.value?.列不固定 && draft.表列?.length) {
      return draft.表列
    }
    return payload.columns[draft.id] ?? []
  })

  const rows = computed<TableRow[]>(() => options.draft()?.表?.行 ?? [])

  /** 编辑态当场重算的列宽（`null` = 还没算 / 算失败，退回 payload 那份）。 */
  const draftWidths = ref<number[] | null>(null)

  const widths = computed<number[]>(() => {
    const draft = options.draft()
    if (!draft) return []
    if (options.mode() === 'edit' && draftWidths.value) return draftWidths.value
    return options.payload()?.widths[draft.id] ?? []
  })

  /** 按当前草稿重算列宽（切「列宽自适应」、进编辑态时调）。 */
  async function refreshDraftWidths() {
    const draft = options.draft()
    if (!draft || options.mode() !== 'edit') {
      draftWidths.value = null
      return
    }
    try {
      draftWidths.value = await entryWidths(options.pageName(), draft)
    } catch {
      // 算不出来就用 payload 那份：宁可列宽旧一点，也不能让表格空着
      draftWidths.value = null
    }
  }

  const tableKeyColumn = computed(
    () => options.draft()?.行键列 || tableDef.value?.行键列 || ''
  )
  const colWidth = computed(
    () => options.draft()?.表列宽 || tableDef.value?.统一列宽 || 0
  )
  const rowHeight = computed(() => options.draft()?.表行高 || tableDef.value?.行高 || 0)
  const tableAlign = computed(
    () => options.draft()?.表对齐 || tableDef.value?.内容对齐 || '居左'
  )
  const showBorders = computed(() => tableDef.value?.显示表格线 !== false)
  /**
   * 「列宽自适应」**默认开**：列宽按「表头与这一列所有内容里最宽的那个」算。
   * 只有显式关过（存了 false）才按固定列宽走 —— 以前默认是关的，于是
   * 「列宽」设置一直生效，用户改长文本时列不会变宽，看起来就像自适应从来没做过。
   */
  const autoWidth = computed(() => options.draft()?.表自适应列宽 !== false)

  /**
   * 内容变了就**当场重算列宽**（编辑态、且自适应开着时）。
   *
   * 以前只在「进编辑态 / 拨开关」那两下算一次：用户改长一段文字，列宽纹丝不动，
   * 看起来就是「自适应没生效」。这里按 200ms 防抖监听整张表 —— 一次编辑会连着
   * 触发好几次深度变化，逐次重算既慢又会闪。
   */
  let widthTimer: ReturnType<typeof setTimeout> | undefined
  watch(
    () => options.draft()?.表,
    () => {
      if (widthTimer !== undefined) clearTimeout(widthTimer)
      widthTimer = setTimeout(() => {
        widthTimer = undefined
        if (options.mode() === 'edit' && autoWidth.value) void refreshDraftWidths()
      }, 200)
    },
    { deep: true }
  )
  onBeforeUnmount(() => {
    if (widthTimer !== undefined) clearTimeout(widthTimer)
  })
  /**
   * 相同文本的相邻单元格合并显示。
   *
   * 存哪：core 的 `Entry.table` 是个自由 JSON（core 只读其中的 行），所以把
   * 「合并相同」记在这份数据里 —— 跟着条目一起导出 / 导入，换台机器也还在。
   */
  const mergeSame = computed(() => options.draft()?.表?.合并相同 !== false)

  function toggleMerge(value: boolean) {
    const draft = options.draft()
    if (!draft) return
    if (!draft.表) draft.表 = { 行: [] }
    draft.表.合并相同 = value
    options.markDirty()
  }

  /** 「列宽自适应」是**这一条**的显示偏好（core 存在条目上，不在模板里）。 */
  function toggleAutoWidth(value: boolean) {
    const draft = options.draft()
    if (!draft) return
    draft.表自适应列宽 = value
    options.markDirty()
    void refreshDraftWidths()
  }

  const openColumns = computed(() => tableDef.value?.列不固定 === true)
  const canTable = computed(() => columns.value.length > 0)

  return {
    columns,
    rows,
    widths,
    refreshDraftWidths,
    tableKeyColumn,
    tableDef,
    colWidth,
    rowHeight,
    tableAlign,
    showBorders,
    autoWidth,
    mergeSame,
    toggleMerge,
    toggleAutoWidth,
    openColumns,
    canTable
  }
}
