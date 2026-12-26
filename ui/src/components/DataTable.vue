<script setup lang="ts">
/**
 * 数据页表格 —— `@virt-table/vanilla` 的**薄桥接**（迁移文档 §1.1、§5.2）。
 *
 * 这里只做三件事：
 *  1. 把 core 的 `ColumnDef` 翻译成 VirtTable 的列配置；
 *  2. 把 Vue 的生命周期 / 数据变化翻译成 VirtTable 的命令式 API；
 *  3. 把单元格编辑写回行对象（业务规则一概不碰）。
 *
 * 虚拟滚动、冻结表头（sticky）、固定首列、合并单元格、列宽拖拽全交给 VirtTable，
 * 前端**不**用 CSS sticky 手写冻结、**不**自己写虚拟滚动。
 */
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { VirtTable, type VirtTableColumn } from '@virt-table/vanilla'
import '@virt-table/vanilla/core.css'
// 单元格编辑只引这一个插件（按需引入，用不到的连 CSS 一起摇掉）
import { vtCellEditor } from '@virt-table/vanilla/plugins/cell-editor'
import { vtCellSelection } from '@virt-table/vanilla/plugins/cell-selection'
import { vtKeyboardNav } from '@virt-table/vanilla/plugins/keyboard-nav'
import '@virt-table/vanilla/plugins/cell-editor.css'
import '@virt-table/vanilla/plugins/cell-selection.css'

import type { ColumnDef, TableRow } from '../api/pages'

const props = defineProps<{
  columns: ColumnDef[]
  rows: TableRow[]
  /** 行键列（哪一列是规格代号 / 首列），会被固定在最左边。 */
  keyColumn: string
  /** 统一列宽（像素，0 = 默认 90）。 */
  colWidth: number
  /** 行高（像素，0 = 默认）。 */
  rowHeight: number
  /** 内容对齐：left / center / right。 */
  align: string
  /** 显示单元格分隔线。 */
  showBorders: boolean
  /** 列宽自适应：按表头与内容最长的算。 */
  autoWidth: boolean
  /** 相同文本的相邻单元格合并显示（表里一片重复值时靠它才看得下去）。 */
  mergeByValue?: boolean
  /** 只读（查看视图）：不挂单元格编辑器。 */
  readonly?: boolean
  /** 后端按 core 的排版规则算好的列宽（优先于 colWidth/列自己的宽度）。 */
  widths?: number[]
  /**
   * 显示顺序（行下标）。排序 / 筛选算出来的，**不改行数组本身**：
   * 这里按这个顺序渲染，`__idx` 仍然是真实下标，编辑照旧写回原来那一行。
   */
  order?: number[]
  /** 不画的列（列显隐）。 */
  hiddenKeys?: string[]
  /** 额外固定在左侧的列（行键列永远固定）。 */
  frozenKeys?: string[]
}>()

const emit = defineEmits<{
  (e: 'edit', payload: { rowIndex: number; key: string; value: string }): void
  /** 点表头：父组件据此排序（升序 → 降序 → 取消）。 */
  (e: 'header-click', payload: { colKey: string; x: number; y: number }): void
  /** 右键单元格 / 表头：父组件弹「插入行 / 删除这列…」的菜单。 */
  (e: 'cell-context', payload: { rowIndex: number; colKey: string; header: boolean; x: number; y: number }): void
}>()

const host = ref<HTMLDivElement | null>(null)
let table: VirtTable<TableRow> | null = null

const DEFAULT_COL_WIDTH = 90

/** 表头文字：多段用空格连（`specs::columns` 与 `ColumnDef::header_text` 的规则一致）。 */
function headerText(column: ColumnDef): string {
  const parts = column.表头?.length ? column.表头 : [column.键]
  const text = parts.filter((part: string) => part && part.trim()).join(' ')
  return column.单位 ? `${text}（${column.单位}）` : text
}

/**
 * 列宽：优先用后端算好的（`layout::table_widths`：首列自适应内容、其余跟随
 * 列宽设置），拿不到才退回「列自己的 > 统一列宽 > 90」这条同样的回退链。
 */
function widthOf(column: ColumnDef, index: number): number {
  const planned = props.widths?.[index]
  if (planned && planned > 0) return Math.round(planned)
  if (column.宽度 && column.宽度 > 0) return Math.round(column.宽度)
  if (props.colWidth && props.colWidth > 0) return Math.round(props.colWidth)
  return DEFAULT_COL_WIDTH
}

/** 内容对齐：列自己的设置优先，其次表格的。core 存的是「居左/居中/居右」。 */
function alignOf(column: ColumnDef): 'left' | 'center' | 'right' | undefined {
  const raw = (column.对齐 || props.align || '').trim()
  if (raw === '居中' || raw === '中' || raw === 'center') return 'center'
  if (raw === '居右' || raw === '右' || raw === 'right') return 'right'
  if (raw === '居左' || raw === '左' || raw === 'left') return 'left'
  return undefined
}

/**
 * 行数据的副本 + 一个内部行键。
 *
 * 为什么要 `__idx`：VirtTable 的 `itemKey` 必须是**唯一**字段，而业务表里
 * 「行键列」的值未必唯一（比如两行都叫「最大值」）。内部键不参与存档，
 * 编辑时靠它反查真实行，所以列里看不到它。
 *
 * 排序 / 筛选只是**换渲染顺序**：`__idx` 存的仍是真实下标，所以第 3 行显示的是
 * 第 7 条数据时，改它写的还是第 7 条。
 */
function indexedRows(): TableRow[] {
  const order = props.order?.length ? props.order : props.rows.map((_, index) => index)
  return order
    .map((index) => ({ index, row: props.rows[index] }))
    .filter((item): item is { index: number; row: TableRow } => Boolean(item.row))
    .map((item) => ({ ...item.row, __idx: String(item.index) }))
}

/** 显示位置 → 真实行下标（复制 / 粘贴要按显示位置算）。 */
function realIndex(displayIndex: number): number {
  const order = props.order?.length ? props.order : props.rows.map((_, index) => index)
  return order[displayIndex] ?? displayIndex
}

/** 现在显示着哪些列（列显隐 + 冻结）。 */
function shownColumns(): ColumnDef[] {
  const hidden = new Set(props.hiddenKeys ?? [])
  return props.columns.filter((column) => !hidden.has(column.键))
}

const internalKey = '__idx'

/** 内容总宽（序号列 + 所有数据列）：.vt-root 按它限宽，库就不会再等比拉伸。 */
const contentWidth = ref(0)

/**
 * 不补白列，也不让库把列等比放大。
 *
 * 这个库在「列宽之和 < 容器宽」时会给所有列乘一个拉伸系数（`.vt-table` 带
 * `min-width:100%`）。我们要的是「每列就是内容宽度，表格可以比容器窄」，
 * 所以下面用 CSS 把 `min-width` 归零、让 `.vt-client` 按内容排 —— 拉伸系数
 * 算出来是 1，列宽就是后台算好的那个值。
 */

function buildColumns(): VirtTableColumn<TableRow>[] {
  const columns: VirtTableColumn<TableRow>[] = [
    // 序号列：功能列由库自己画（不参与框选复制）
    { key: '__no', title: '#', width: 44, type: 'index', fixed: 'left' } as VirtTableColumn<TableRow>
  ]
  const visible = shownColumns()
  const dataWidths = visible.map((column) => widthOf(column, props.columns.indexOf(column)))
  // +2 给根节点左右各 1px 的边框：不然表格比 .vt-root 宽 1px，最右一列右边线被裁掉
  contentWidth.value = 44 + dataWidths.reduce((sum, width) => sum + width, 0) + 2
  const frozen = new Set([props.keyColumn, ...(props.frozenKeys ?? [])])
  columns.push(...visible.map((column, index) => {
    const fixedFirst = column.键 === props.keyColumn
    const pinned = fixedFirst || frozen.has(column.键)
    return {
      key: column.键,
      title: headerText(column),
      width: dataWidths[index],
      // 固定首列 = 行键列（规格代号）：横向滚动时它不动
      fixed: (pinned ? 'left' : undefined) as 'left' | undefined,
      // 相邻同值合并：只在显式开着时合并（固定列不参与，库的坐标系里固定列不合并）
      mergeKey: !fixedFirst && props.mergeByValue ? true : undefined,
      align: alignOf(column),
      resizable: true,
      // 只读视图不挂编辑器：点格子不会变成输入框
      renderEditor: props.readonly
        ? undefined
        : (ctx: { value: unknown; row: TableRow }) => {
            const input = document.createElement('input')
            input.type = 'text'
            input.className = 'cell-input'
            input.value = ctx.value == null ? '' : String(ctx.value)
            const commit = () => {
              const rowIndex = Number(ctx.row[internalKey] ?? -1)
              if (rowIndex < 0) return
              emit('edit', { rowIndex, key: column.键, value: input.value })
            }
            input.addEventListener('change', commit)
            input.addEventListener('blur', commit)
            input.addEventListener('keydown', (event) => {
              if (event.key === 'Enter') {
                event.preventDefault()
                commit()
                input.blur()
              }
              if (event.key === 'Escape') input.blur()
            })
            // 让编辑浮层自己聚焦（库只负责把返回的元素挂进去）
            setTimeout(() => input.focus(), 0)
            return input
          }
    }
  }))
  return columns
}

function ensureTable() {
  if (table || !host.value) return
  const columns = buildColumns()
  table = new VirtTable<TableRow>(host.value, {
    list: indexedRows(),
    columns,
    itemKey: internalKey,
    estimatedSize: props.rowHeight && props.rowHeight > 0 ? props.rowHeight : 26,
    buffer: 6,
    border: props.showBorders,
    showHeader: true,
    textOverflow: 'ellipsis',
    stripe: true,
    // 框选 + 键盘导航：方向键走格、Shift 扩选区（复制由外层菜单做 —— 插件自带的
    // 复制在 tauri.localhost 上会静默失败）。
    // 编辑态挂单元格编辑器（**单击**就进编辑，和网页表格一样）；只读态不挂。
    plugins: props.readonly
      ? [vtCellSelection(), vtKeyboardNav()]
      : [
          vtCellSelection(),
          vtKeyboardNav(),
          vtCellEditor({ trigger: 'click', activeCell: true })
        ]
  })
}

/**
 * 列配置的「指纹」：变了才 setColumns。
 *
 * `setColumns` 会重建表头 + 重算几何，是这套表格里最贵的操作。以前每次
 * rows/宽度变化都调它，编辑一个格子也会整表重建 —— 这就是「不如网页端流畅」的来源。
 */
let columnsSignature = ''

function columnsKey(): string {
  return [
    props.columns.map((column) => `${column.键}:${headerText(column)}`).join('|'),
    props.keyColumn,
    props.autoWidth ? 'auto' : 'fixed',
    props.mergeByValue ? 'merge' : 'plain',
    props.readonly ? 'ro' : 'rw',
    (props.hiddenKeys ?? []).join(','),
    (props.frozenKeys ?? []).join(','),
    (props.widths ?? []).join(',')
  ].join('#')
}

function sync() {
  if (!table) return
  // 让 .vt-root 的宽度 = min(内容总宽, 容器宽)：库拿它当「可用宽度」，
  // 于是列宽之和 >= 可用宽度时拉伸系数就是 1，设置多少显示多少
  host.value?.style.setProperty('--vt-content-width', `${contentWidth.value}px`)
  const key = columnsKey()
  if (key !== columnsSignature) {
    columnsSignature = key
    table.setColumns(buildColumns())
  }
  table.setList(indexedRows())
  if (props.rowHeight && props.rowHeight > 0) table.setRowHeight(Math.round(props.rowHeight))
  table.refresh()
}

/**
 * 右键菜单：虚拟表格每个 `<tr data-row-key>` / `<td data-col-key>` 都带着身份，
 * 用事件委托读出来交给父组件 —— 插入行、删列这些操作改的是「这一条数据」，
 * 不该由表格组件自己动。
 */
/**
 * 点中一格时的「十字高亮」：把这一行、这一列整条淡淡标出来（像 Excel 的行列指示）。
 *
 * 为什么用内联样式而不是 class：虚拟表格只渲染可视区，滚动后 `<tr>` 会重建，
 * 内联样式跟着 DOM 一起丢 —— 所以滚一次就重新刷一遍（`scroll` 上挂了个 rAF 节流的重刷）。
 */
let highlightRow = -1
let highlightCol = ''

/** 滚动后行是新建的：把高亮重新画一遍（一帧一次，别跟着每个 scroll 事件画）。 */
let crosshairFrame = 0
function onCrosshairScroll() {
  if (crosshairFrame) return
  crosshairFrame = requestAnimationFrame(() => {
    crosshairFrame = 0
    paintCrosshair()
  })
}

function paintCrosshair() {
  if (!host.value) return
  const rowKey = highlightRow
  for (const td of host.value.querySelectorAll<HTMLElement>('tbody td[data-col-key]')) {
    const row = Number(td.parentElement?.getAttribute('data-row-key') ?? -1)
    const col = td.getAttribute('data-col-key') ?? ''
    const inRow = rowKey >= 0 && row === rowKey
    const inCol = highlightCol !== '' && col === highlightCol
    if (inRow && inCol) {
      td.style.boxShadow = 'inset 0 0 0 1px var(--accent)'
      td.style.background = 'var(--accent-soft)'
    } else if (inRow || inCol) {
      td.style.boxShadow = ''
      td.style.background = 'var(--accent-soft)'
    } else {
      td.style.boxShadow = ''
      td.style.background = ''
    }
  }
  // 表头跟着列高亮一下，找列时方便
  for (const th of host.value.querySelectorAll<HTMLElement>('thead th[data-col-key]')) {
    const col = th.getAttribute('data-col-key') ?? ''
    th.style.background = col !== '' && col === highlightCol ? 'var(--accent-soft)' : ''
  }
}

function clearCrosshair() {
  highlightRow = -1
  highlightCol = ''
  paintCrosshair()
}

function onCrosshairClick(event: MouseEvent) {
  const target = event.target as HTMLElement | null
  const cell = target?.closest('td[data-col-key], th[data-col-key]')
  if (!cell) {
    clearCrosshair()
    return
  }
  const col = cell.getAttribute('data-col-key') ?? ''
  const row = cell.closest('tr')?.getAttribute('data-row-key')
  highlightCol = col
  highlightRow = row == null ? -1 : Number(row)
  paintCrosshair()
  // 点表头 = 排序（父组件决定 升序 / 降序 / 取消 的循环）
  if (cell.tagName === 'TH' && col) emit('header-click', { colKey: col, x: event.clientX, y: event.clientY })
}

function onContextMenu(event: MouseEvent) {
  // 只读也允许右键：至少要能「复制选中区域」（改数据那些项由父组件按模式隐藏）
  const target = event.target as HTMLElement | null
  const cell = target?.closest('td[data-col-key], th[data-col-key]')
  if (!cell) {
    // 点在表格右侧的空白区（表格比容器窄时那片「没有列」的地方）也要能弹菜单：
    // 用户在那里右键想加列，什么都不弹会以为「没有插入列这个功能」。
    const body = (event.target as HTMLElement | null)?.closest('.vt-body, .vt-client, .grid')
    if (!body) return
    event.preventDefault()
    emit('cell-context', { rowIndex: -1, colKey: '', header: false, x: event.clientX, y: event.clientY })
    return
  }
  const colKey = cell.getAttribute('data-col-key') ?? ''
  const row = cell.closest('tr')
  const header = cell.tagName === 'TH'
  const rowIndex = row?.getAttribute('data-row-key')
  if (!colKey && rowIndex == null) return
  event.preventDefault()
  emit('cell-context', {
    rowIndex: rowIndex == null ? -1 : Number(rowIndex),
    colKey,
    header,
    x: event.clientX,
    y: event.clientY
  })
}

onMounted(() => {
  host.value?.addEventListener('contextmenu', onContextMenu)
  host.value?.addEventListener('click', onCrosshairClick, true)
  host.value?.addEventListener('scroll', onCrosshairScroll, true)

  ensureTable()
  // 第一帧之后如果行数据换了（父组件异步加载），再同步一次
  sync()
})

onBeforeUnmount(() => {
  if (rowsFrame) cancelAnimationFrame(rowsFrame)
  host.value?.removeEventListener('click', onCrosshairClick, true)
  host.value?.removeEventListener('scroll', onCrosshairScroll, true)
  host.value?.removeEventListener('contextmenu', onContextMenu)
  table?.destroy()
  table = null
})

watch(
  () => props.columns,
  () => sync(),
  { deep: true }
)

/**
 * 行数据变化：合到一帧里再刷（`requestAnimationFrame`）。
 *
 * 深监听在一次编辑里可能连着触发好几次（draft → props → 派生），逐次 `setList`
 * 会看到明显的拖影。合成一帧只刷一次就够。
 */
let rowsFrame = 0
watch(
  () => props.rows,
  () => {
    if (rowsFrame) return
    rowsFrame = requestAnimationFrame(() => {
      rowsFrame = 0
      if (!table) ensureTable()
      else table.setList(indexedRows())
    })
  },
  { deep: true }
)

/**
 * 排序 / 筛选只改渲染顺序，行数据没变 —— 必须单独听 `order`，
 * 否则点表头只会亮起「按 xx 降序」，行还是原来的顺序（实测就是这样）。
 */
watch(
  () => props.order,
  () => {
    if (!table) ensureTable()
    else table.setList(indexedRows())
    table?.refresh()
  },
  { deep: true }
)

watch(
  () => [props.rowHeight, props.showBorders, props.autoWidth, props.align, props.widths],
  () => sync()
)

defineExpose({
  /** 外部改了行数据后强制重画。 */
  refresh: () => table?.refresh(),
  scrollToTop: () => table?.scrollToTop(),
  /**
   * 当前框选区域拼成 TSV（复制用）。
   *
   * 为什么不让表格自己写剪贴板：`tauri.localhost` 不是安全上下文，
   * `navigator.clipboard` 常常是 undefined；复制统一由页面层走后端命令。
   *
   * 注意 `startRow` / `endRow` 是**显示位置**（排序后），要过 `realIndex` 才拿到数据。
   */
  selectionText(): string {
    const range = table?.getCellSelection?.() ?? null
    if (!range) return ''
    const lines: string[] = []
    for (let row = range.startRow; row <= range.endRow; row += 1) {
      const item = props.rows[realIndex(row)]
      if (!item) continue
      lines.push(
        shownColumns()
          .map((column) => String(item[column.键] ?? ''))
          .slice(range.startCol, range.endCol + 1)
          .join('\t')
      )
    }
    return lines.join('\n')
  },
  /** 框选区域（**显示坐标**：行是排序后的位置，列是可见列的位置）；没框选返回 null。 */
  selectionRange(): { startRow: number; endRow: number; startCol: number; endCol: number } | null {
    return table?.getCellSelection?.() ?? null
  },
  /** 显示位置 → 真实行下标（粘贴 / 填充要用）。 */
  realRowIndex: (displayIndex: number) => realIndex(displayIndex),
  /** 现在显示着的列键（按显示顺序）。 */
  shownKeys: () => shownColumns().map((column) => column.键),
  /**
   * 最后点中的那一格（真实行下标 + 列键）。
   *
   * 粘贴 / 填充的落点靠它：框选插件在固定列 / 某些点击下不会更新自己的选区，
   * 只认 `getCellSelection()` 会把内容粘到上一次框选的位置（实测粘到第 5 列，
   * 直接报「超出列数」）。没有点过就返回 null。
   */
  activeCell(): { row: number; colKey: string } | null {
    if (highlightRow < 0 || highlightCol === '') return null
    return { row: highlightRow, colKey: highlightCol }
  },
  /** 有没有框选区域（没有就没什么可复制的）。 */
  hasSelection: () => Boolean(table?.getCellSelection?.()),
  /** 某一行的全部单元格（复制用；行不存在的返回空串）。 */
  rowText(displayIndex: number): string {
    const item = props.rows[realIndex(displayIndex)]
    if (!item) return ''
    return shownColumns().map((column) => String(item[column.键] ?? '')).join('\t')
  }
})
</script>

<template>
  <div ref="host" class="grid" />
</template>

<style scoped>
/* 列宽之和可以小于容器：不让库把列等比放大（否则「设置多少就是多少」永远不成立） */
.grid :deep(.vt-root) {
  width: min(var(--vt-content-width, 100%), 100%);
  /* 格子内边距压到 8px：core 的 `layout::text_need` 按「左右各 8px」估宽，
     用库默认的 14px 会让每列都差 12px，窄列直接变成省略号 */
  --vt-density-cell-padding-x: 8px;
  --vt-density-cell-padding-y: 5px;
  --vt-density-header-padding-y: 5px;
  --vt-density-font-size: var(--font-size-sm);
  --vt-density-line-height: 20px;
}

.grid {
  flex: 1;
  min-height: 0;
  min-width: 0;
  /* VirtTable 要求容器有明确的宽高 */
  height: 100%;
  width: 100%;
  background: var(--panel);
}

:deep(.cell-input) {
  width: 100%;
  height: 100%;
  border: none;
  outline: none;
  background: transparent;
  font: inherit;
  color: inherit;
  padding: 0 4px;
}
</style>
