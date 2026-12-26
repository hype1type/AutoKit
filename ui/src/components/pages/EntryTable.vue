<script setup lang="ts">
/**
 * 数据页里的「表格」那一块（从 `PageView.vue` 拆出来的）。
 *
 * 只管表格自身：行 / 列的增删改、右键菜单、列定义弹窗、CSV 导入、复制框选。
 * 条目表单、草稿保存、模板校验都留在 `PageView.vue` —— 这里不碰 `dirty` 与落盘，
 * 改完只 emit `dirty`（父组件标脏）和 `widths-changed`（列变了要重算列宽）。
 *
 * **数据仍然写在父组件传进来的 `draft` 上**（`draft.表.行` / `draft.表列`）：
 * 和拆分前一致，也和数据页「整条草稿一起保存」的模型一致 —— 若这里再持一份副本，
 * 保存时就会漏掉表格这部分改动。
 *
 * 对齐规则（CSV 表头怎么对列、多出来的列怎么命名）在 `ui/csvImport.ts`，是纯函数。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { open as openDialogFn } from '@tauri-apps/plugin-dialog'
import { parseCsv } from '@virt-table/vanilla/sheet-import'

import type { BlockTableValue, ColumnDef, Entry, TableRow } from '../../api/pages'
import { copyText } from '../../api/clipboard'
import { readTextFile } from '../../api/system'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { planCsvImport } from '../../ui/csvImport'
import { useAppStore } from '../../stores/app'
import { useTableView } from '../../composables/useTableView'
import { useTableClipboard } from '../../composables/useTableClipboard'
import ColumnEditDialog from '../template/ColumnEditDialog.vue'
import DataTable from '../DataTable.vue'
import TableToolbar from './TableToolbar.vue'
import TableCellMenu, { type CellMenuKind } from './TableCellMenu.vue'

const props = defineProps<{
  /** 条目草稿（表格数据就写在这上面）。表格块模式下只用来接 `dirty` 之外的上下文。 */
  draft: Entry
  /** 当前生效的列（编辑态 + 模板「列不固定」时是草稿自己的列）。 */
  columns: ColumnDef[]
  mode: 'view' | 'edit'
  keyColumn: string
  colWidth: number
  rowHeight: number
  align: string
  showBorders: boolean
  autoWidth: boolean
  widths: number[]
  mergeByValue: boolean
  /** 模板允许改列（`列不固定`）：决定能不能加列 / 右键里的列操作。 */
  openColumns: boolean
  /** 当前页名：排序 / 筛选 / 列显隐的偏好按页存（`ui_extra` 的 `tableView:<页>`）。 */
  pageName: string
  /**
   * 表格块的数据（`{列, 行}`）。
   *
   * 给了它就**不碰 `draft.表`**：表格块的值自包含，一张条目可以有好几张表。
   * 没给就是老行为（页面上那一张共用的表）。
   */
  blockValue?: BlockTableValue | null
  /**
   * 嵌在卡片里（表格块）：去掉「占满剩余高度」和顶部那条分隔线 ——
   * 那张表是一页的主体，这张表是卡片里的一段。
   */
  embedded?: boolean
}>()

const emit = defineEmits<{
  /** 表格内容变了（父组件标脏）。 */
  (e: 'dirty'): void
  /** 列变了，父组件要重算列宽。 */
  (e: 'widths-changed'): void
}>()

const app = useAppStore()

/** 表格组件实例：复制框选区域要读它的选区。 */
const tableRef = ref<InstanceType<typeof DataTable> | null>(null)

const editable = computed(() => props.mode === 'edit')

/**
 * 数据源：表格块给了 `blockValue` 就读写它，否则还是页面那一张共用的表。
 *
 * 这两个函数是**唯一**的读写入口 —— 原来有六处直接摸 `props.draft.表`，
 * 加表格块时漏改一处就会「界面上改了、存下去没变」，所以集中到这里。
 */
function tableData(readonly: boolean): { rows: TableRow[]; columns: ColumnDef[] } {
  if (props.blockValue) {
    if (!readonly && !props.blockValue.列) props.blockValue.列 = []
    if (!readonly && !props.blockValue.行) props.blockValue.行 = []
    return {
      rows: props.blockValue.行 ?? [],
      columns: props.blockValue.列 ?? []
    }
  }
  if (readonly) {
    return { rows: props.draft.表?.行 ?? [], columns: props.draft.表列 ?? [] }
  }
  if (!props.draft.表) props.draft.表 = { 行: [] }
  if (!props.draft.表.行) props.draft.表.行 = []
  return {
    rows: props.draft.表.行,
    columns: props.draft.表列 ?? (props.draft.表列 = [])
  }
}

const rows = computed<TableRow[]>(() => tableData(true).rows)

/** 排序 / 筛选 / 列显隐（视图层，不进草稿；按页存 ui_extra）。 */
const {
  view,
  order,
  filteredOut,
  columnsShown,
  active: viewActive,
  toggleSort,
  setFilter,
  clearFilters,
  toggleHidden,
  toggleFrozen,
  showAllColumns
} = useTableView({
  pageName: () => props.pageName,
  columns: () => props.columns,
  rows: () => rows.value,
  keyColumn: () => props.keyColumn
})

/** 列被动过（藏了列 / 额外冻结）：工具条上亮个小圆点。 */
const columnsTouched = computed(() => view.value.hidden.length > 0 || view.value.frozen.length > 0)

/** 显示着的列键（粘贴 / 填充都按「看得见的列」算，和用户眼睛一致）。 */
function shownKeys(): string[] {
  return columnsShown.value.columns.map((column) => column.键)
}

/** 工具条选列排序：选一列 = 升序，清空 = 取消。 */
function setSortKey(key: string) {
  if (!key) {
    clearFilters()
    return
  }
  if (view.value.sortKey === key) toggleSort(key)
  else {
    toggleSort(key)
  }
}

// ---------------------------------------------------------------------------
// 行
// ---------------------------------------------------------------------------

/** 表格里当前「有身份」的那一行：右键过的，或最近点过的那一行。 */
const activeRow = ref(-1)

function tableRows(): TableRow[] {
  return tableData(false).rows
}

/** 写入列定义的那一份（表格块写值里，页面表写草稿的 `表列`）。 */
function columnList(): ColumnDef[] {
  return tableData(false).columns
}

function onCellEdit(edit: { rowIndex: number; key: string; value: string }) {
  // 只读态（或者刚切回查看）不该再改数据：表格已经重建过，这里是兜底
  if (!editable.value) return
  const row = tableRows()[edit.rowIndex]
  if (!row) return
  row[edit.key] = edit.value
  emit('dirty')
}

/** 在 `index` 位置插一行（-1 / 超界 = 追加到末尾）。 */
function insertRowAt(index: number) {
  if (!editable.value) return
  const list = tableRows()
  const row: TableRow = {}
  for (const column of props.columns) row[column.键] = ''
  const at = index < 0 || index > list.length ? list.length : index
  list.splice(at, 0, row)
  activeRow.value = at
  emit('dirty')
}

/** 复制这一行（整行的值照抄）。 */
function duplicateRowAt(index: number) {
  if (!editable.value) return
  const list = tableRows()
  const source = list[index]
  if (!source) return
  list.splice(index + 1, 0, { ...source })
  activeRow.value = index + 1
  emit('dirty')
}

function deleteRowAt(index: number) {
  if (!editable.value) return
  const list = tableRows()
  if (index < 0 || index >= list.length) return
  list.splice(index, 1)
  activeRow.value = -1
  emit('dirty')
}

/** 「＋行」：追加到末尾。 */
function addRow() {
  insertRowAt(-1)
}

/** 「－行」：删掉当前选中的那一行（没选就删最后一行）。 */
function removeRow() {
  const list = tableRows()
  if (list.length === 0) return
  const index =
    activeRow.value >= 0 && activeRow.value < list.length ? activeRow.value : list.length - 1
  deleteRowAt(index)
}

// ---------------------------------------------------------------------------
// 列（只有模板开了「列不固定」才能改）
// ---------------------------------------------------------------------------

/** `index >= 0` = 改这一列；`insertAt >= 0` = 在这之前插一列；都 -1 = 追加到末尾。 */
const columnDialog = ref<{ open: boolean; index: number; insertAt: number; column: ColumnDef | null }>(
  { open: false, index: -1, insertAt: -1, column: null }
)

/** 弹窗查重要用的「已被别人占用的键」（不含正在编辑的这一列）。 */
const takenKeys = computed(() =>
  props.columns.filter((_, at) => at !== columnDialog.value.index).map((column) => column.键)
)

function openColumnDialog(index = -1, insertAt = -1) {
  if (!editable.value) return
  columnDialog.value = {
    open: true,
    index,
    insertAt,
    column: index >= 0 ? (props.columns[index] ?? null) : null
  }
}

/** 弹窗自己关掉（点取消 / 点遮罩）：把内部状态一起清掉，下次打开才是干净的。 */
function onColumnDialogToggle(open: boolean) {
  if (!open) closeColumnDialog()
}

function closeColumnDialog() {
  columnDialog.value = { open: false, index: -1, insertAt: -1, column: null }
}

function onColumnConfirm(column: ColumnDef) {
  const { index, insertAt } = columnDialog.value
  const list = columnList()
  if (index >= 0) {
    // 改键要连数据一起搬（否则原来的值全变孤儿）
    const previous = list[index]
    list[index] = column
    if (previous && previous.键 !== column.键) {
      for (const row of tableRows()) {
        if (row[previous.键] !== undefined) {
          row[column.键] = row[previous.键]
          delete row[previous.键]
        }
      }
    }
  } else {
    if (insertAt >= 0) list.splice(insertAt, 0, column)
    else list.push(column)
    for (const row of tableRows()) row[column.键] = ''
  }
  closeColumnDialog()
  emit('dirty')
  emit('widths-changed')
}

async function deleteColumnAt(index: number) {
  const column = props.columns[index]
  if (!editable.value || !column) return
  const ok = await confirmAction(`删掉列「${column.键}」？这一列的数据会一起丢掉。`, {
    title: '删列',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  const list = columnList()
  list.splice(index, 1)
  for (const row of tableRows()) delete row[column.键]
  emit('dirty')
  emit('widths-changed')
}

// ---------------------------------------------------------------------------
// 右键菜单
// ---------------------------------------------------------------------------

const cellMenu = ref<{
  rowIndex: number
  colKey: string
  header: boolean
  x: number
  y: number
} | null>(null)

function onCellContext(target: { rowIndex: number; colKey: string; x: number; y: number; header: boolean }) {
  // 查看态也弹：只留「复制选中区域」——看数据时最常干的就是把它复制出去
  activeRow.value = target.rowIndex
  cellMenu.value = target
}

function closeCellMenu() {
  cellMenu.value = null
}

/** 菜单动作总入口：复制 / 粘贴 / 填充 / 行 / 列。 */
async function onMenuAct(kind: CellMenuKind) {
  if (kind === 'copy') return copySelection()
  if (kind === 'paste') return pasteFromClipboard()
  if (kind === 'fill-copy') return fillDownAction('copy')
  if (kind === 'fill-series') return fillDownAction('series')
  return cellMenuAct(kind)
}

/** 右键菜单里的动作：行操作 + 列操作（列操作只在「列不固定」时出现）。 */
async function cellMenuAct(
  kind:
    | 'insert-above'
    | 'insert-below'
    | 'duplicate'
    | 'delete-row'
    | 'insert-left'
    | 'insert-right'
    | 'edit-column'
    | 'delete-column'
) {
  const target = cellMenu.value
  cellMenu.value = null
  if (!target) return
  const index = target.rowIndex
  // 点的是表格空白处（没有具体行列）：插到末尾
  const hasRow = index >= 0
  if (kind === 'insert-above') return insertRowAt(hasRow ? index : -1)
  if (kind === 'insert-below') return insertRowAt(hasRow ? index + 1 : -1)
  if (kind === 'duplicate') return duplicateRowAt(hasRow ? index : -1)
  if (kind === 'delete-row') return deleteRowAt(hasRow ? index : -1)
  const colIndex = props.columns.findIndex((column) => column.键 === target.colKey)
  if (kind === 'insert-left') {
    // 表头右键也行：插到这一列前面
    return openColumnDialog(-1, colIndex >= 0 ? colIndex : props.columns.length)
  }
  if (kind === 'insert-right') {
    return openColumnDialog(-1, colIndex >= 0 ? colIndex + 1 : props.columns.length)
  }
  if (kind === 'edit-column') {
    if (colIndex >= 0) openColumnDialog(colIndex)
    return
  }
  if (colIndex >= 0) await deleteColumnAt(colIndex)
}

// ---------------------------------------------------------------------------
// 粘贴 / 向下填充（实现在 `composables/useTableClipboard.ts`）
// ---------------------------------------------------------------------------

const { pasteFromClipboard, fillDownAction, onKeydown } = useTableClipboard({
  editable: () => editable.value,
  rows: () => rows.value,
  draftRows: () => tableRows(),
  table: () => tableRef.value,
  shownKeys: () => shownKeys(),
  contextCell: () => ({ row: cellMenu.value?.rowIndex ?? -1, colKey: cellMenu.value?.colKey ?? "" }),
  status: (text: string) => app.setStatus(text, 'error'),
  onDirty: () => emit('dirty'),
  onWidths: () => emit('widths-changed')
})

onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))


// ---------------------------------------------------------------------------
// 复制 / CSV 导入
// ---------------------------------------------------------------------------

/** 有框选就复制框选那一片，没有就复制右键点到的那一行（TSV，粘到 Excel 直接成表）。 */
async function copySelection() {
  const rowIndex = cellMenu.value?.rowIndex ?? -1
  const text = tableRef.value?.selectionText() || tableRef.value?.rowText(rowIndex) || ''
  cellMenu.value = null
  if (!text) {
    app.setStatus('先在表格里点一格（或拖一片）再复制', 'error')
    return
  }
  try {
    await copyText(text)
    toastOk(`已复制 ${text.split('\n').length} 行（Tab 分隔，可直接粘进 Excel）`)
  } catch (err) {
    toastError(err, '复制失败')
  }
}

/** 导入 CSV：解析走后端读文件，对齐规则在 `ui/csvImport.ts`。 */
async function importCsv() {
  if (!editable.value) {
    app.setStatus('先切到编辑态再导入', 'error')
    return
  }
  try {
    const picked = await openDialogFn({
      multiple: false,
      filters: [{ name: 'CSV / TSV', extensions: ['csv', 'tsv', 'txt'] }]
    })
    if (!picked || Array.isArray(picked)) return
    const grid = parseCsv(await readTextFile(picked))
    if (grid.length === 0) {
      app.setStatus('这个文件里没有可读的行', 'error')
      return
    }
    const plan = planCsvImport(grid, props.columns, { allowNewColumns: props.openColumns })
    if (props.columns.length === 0 && plan.addColumns.length === 0) {
      app.setStatus('这一条还没有表列，先在模板里定义列', 'error')
      return
    }
    if (plan.addColumns.length > 0) {
      const list = columnList()
      for (const column of plan.addColumns) {
        list.push(column)
        // 已有的行也要补上这一列的空值，否则新列在旧行上是「不存在」而不是「空」
        for (const row of tableRows()) row[column.键] = ''
      }
    }
    tableRows().push(...plan.rows)
    emit('dirty')
    emit('widths-changed')
    const tail = plan.unmatched ? ` · ${plan.unmatched} 列没对上，留着空` : ''
    toastOk(
      `已导入 ${plan.rows.length} 行${plan.looksLikeHeader ? '（按表头对齐）' : '（按列顺序）'}${tail}`
    )
  } catch (err) {
    toastError(err, '导入 CSV 失败')
  }
}

/** 模式切换时整表重建（`key` 跟着 `mode` 走），行高亮不该跨模式留着。 */
watch(
  () => props.mode,
  () => {
    activeRow.value = -1
    closeCellMenu()
  }
)

defineExpose({ importCsv })
</script>

<template>
  <div class="table-wrap" :class="{ embedded }">
    <div class="table-head">
      <span class="hint">
        表格 {{ rows.length }} 行 × {{ columns.length }} 列
        <template v-if="keyColumn"> · 行键列「{{ keyColumn }}」固定在最左</template>
      </span>
      <span class="fill" />
      <TableToolbar
        :columns="columns"
        :view="view"
        :key-column="keyColumn"
        :row-count="rows.length"
        :filtered-out="filteredOut"
        :active="viewActive"
        :columns-touched="columnsTouched"
        @set-sort="setSortKey"
        @set-filter="setFilter"
        @clear-filters="clearFilters"
        @toggle-hidden="toggleHidden"
        @toggle-frozen="toggleFrozen"
        @show-all-columns="showAllColumns"
      />
      <template v-if="editable">
        <el-button v-if="openColumns" size="small" @click="openColumnDialog(-1)">＋列</el-button>
        <el-button size="small" @click="addRow">＋行</el-button>
        <el-button size="small" :disabled="rows.length === 0" @click="removeRow">－行</el-button>
        <span class="hint small">双击单元格改；右键插入 / 删除行列</span>
      </template>
    </div>

    <!-- key 跟着模式走：查看 / 编辑切换时整表重建，只读那套不会残留编辑器 -->
    <DataTable
      ref="tableRef"
      :key="mode"
      :columns="columns"
      :rows="rows"
      :order="order"
      :hidden-keys="view.hidden"
      :frozen-keys="view.frozen"
      :key-column="keyColumn"
      :col-width="colWidth"
      :row-height="rowHeight"
      :align="align"
      :show-borders="showBorders"
      :auto-width="autoWidth"
      :readonly="mode === 'view'"
      :widths="widths"
      :merge-by-value="mergeByValue"
      @edit="onCellEdit"
      @cell-context="onCellContext"
      @header-click="(payload: { colKey: string }) => toggleSort(payload.colKey)"
    />

    <TableCellMenu
      v-if="cellMenu"
      :x="cellMenu.x"
      :y="cellMenu.y"
      :row-index="cellMenu.rowIndex"
      :col-key="cellMenu.colKey"
      :editable="editable"
      :open-columns="openColumns"
      @act="onMenuAct"
      @close="closeCellMenu"
    />

    <ColumnEditDialog
      :model-value="columnDialog.open"
      :column="columnDialog.column"
      :taken-keys="takenKeys"
      @update:model-value="onColumnDialogToggle"
      @confirm="onColumnConfirm"
    />
  </div>
</template>

<style scoped>
.table-wrap {
  /* 表格离两侧留点白：贴着窗口边缘太挤（用户实测反馈） */
  padding: 0 10px 8px;

  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 320px;
  border-top: 1px solid var(--border);
  margin-top: 8px;
}

.table-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 10px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
}

/*
 * 嵌在卡片里的表（表格块）：不出「占满剩余高度」，也不画那条把页面切开的分隔线。
 * 表格块在一页里可能有好几张，每张都抢高度的话，卡片会被撑成一屏一张。
 */
.table-wrap.embedded {
  flex: none;
  min-height: 0;
  margin-top: 0;
  padding: 0;
  border-top: 0;
}

.table-wrap.embedded .table-head {
  background: transparent;
  padding-left: 0;
  padding-right: 0;
}

.table-head :deep(.el-button) {
  margin-left: 0;
}

.hint.small {
  font-size: var(--font-size-xs);
}

.fill {
  flex: 1;
}

</style>