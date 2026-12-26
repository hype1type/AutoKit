<script setup lang="ts">
/**
 * 模板编辑器的「表与列」区（从 `TemplateView.vue` 拆出来的）。
 *
 * 表的**属性**（键、行键列、列宽、行高、对齐、三个开关）是就地改父给的那个对象 ——
 * 和拆分前一样（原代码就是 `v-model="table.键"` 直接写在父的草稿上，整页靠
 * `dirty` 的 JSON 快照判断有没有改动）。拆成组件后再套一层 v-model 只会多一份
 * 要同步的状态，所以这里保留就地改；**结构性的增删**（有没有表、加减列）才走事件。
 */
import { computed, ref } from 'vue'
import { Plus } from '@element-plus/icons-vue'

import type { ColumnDef, TableDef } from '../../api/pages'
import { useRowDrag } from '../../composables/useRowDrag'
import { confirmAction } from '../../ui/feedback'
import ColumnEditDialog from './ColumnEditDialog.vue'

const props = defineProps<{
  table: TableDef | null
  /** 模板随工具页锁定：整块只读。 */
  locked: boolean
}>()

const emit = defineEmits<{
  (e: 'create'): void
  (e: 'remove'): void
  (e: 'add-column', column: ColumnDef): void
  (e: 'update-column', index: number, column: ColumnDef): void
  (e: 'remove-column', index: number): void
  (e: 'move-column', from: number, to: number): void
  /** 内容变过（父拿去重新校验）。 */
  (e: 'changed'): void
}>()

const alignOptions = ['居左', '居中', '居右']

const editing = ref<{ open: boolean; index: number; column: ColumnDef | null }>({
  open: false,
  index: -1,
  column: null
})

const columns = computed(() => props.table?.列 ?? [])

/** 除自己以外已经用掉的列键：给弹窗查重，也用来生成「新列」「新列2」。 */
const otherKeys = computed(() =>
  columns.value.filter((_column, index) => index !== editing.value.index).map((column) => column.键)
)

/** 表格行带上真实下标：`el-table` 回调给的是行对象，在响应式数组上 indexOf 找不到。 */
const rows = computed(() => columns.value.map((column, index) => ({ column, index })))

async function toggleTable() {
  if (!props.table || props.locked) return
  const ok = await confirmAction('去掉这张表？表定义会丢，页面上已经录的表数据仍保留在条目里。', {
    title: '去掉表',
    danger: true,
    confirmText: '去掉'
  })
  if (!ok) return
  emit('remove')
  emit('changed')
}

function addTable() {
  if (props.locked) return
  emit('create')
  emit('changed')
}

function addColumn() {
  if (!props.table || props.locked) return
  editing.value = { open: true, index: -1, column: null }
}

function editColumn(index: number) {
  const column = columns.value[index]
  if (!column || props.locked) return
  editing.value = { open: true, index, column }
}

function onConfirm(column: ColumnDef) {
  if (editing.value.index >= 0) emit('update-column', editing.value.index, column)
  else emit('add-column', column)
  emit('changed')
}

async function removeColumn(index: number) {
  const column = columns.value[index]
  if (!column || props.locked) return
  const ok = await confirmAction(`删掉列「${column.键}」？`, {
    title: '删除列',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  emit('remove-column', index)
  emit('changed')
}

const { drag, begin, rowClassOf } = useRowDrag({
  canDrag: () => !props.locked,
  onDrop: (from, to) => {
    emit('move-column', from, to)
    emit('changed')
  }
})

/** 表格里「表头」一列的显示文本。 */
const headerText = (column: ColumnDef) => (column.表头 ?? []).join(' / ') || '—'
</script>

<template>
  <section class="section">
    <header>
      <h4>表</h4>
      <span class="fill" />
      <el-button v-if="table" size="small" :disabled="locked" @click="toggleTable">去掉表</el-button>
      <el-button v-else size="small" :disabled="locked" @click="addTable">加一张表</el-button>
    </header>

    <div v-if="!table" class="hint">这个模板没有表（只用块录文字 / 数值）。</div>
    <template v-else>
      <div class="basic">
        <label class="field">
          <span>表名（键）</span>
          <el-input v-model="table.键" size="small" :disabled="locked" />
        </label>
        <label class="field">
          <span>行键列</span>
          <el-input
            v-model="table.行键列"
            size="small"
            :disabled="locked"
            placeholder="留空 = 每条自己选"
          />
        </label>
        <label class="field narrow">
          <span>统一列宽</span>
          <el-input-number
            v-model="table.统一列宽"
            size="small"
            :min="0"
            :step="10"
            :disabled="locked"
            controls-position="right"
          />
        </label>
        <label class="field narrow">
          <span>行高</span>
          <el-input-number
            v-model="table.行高"
            size="small"
            :min="0"
            :step="2"
            :disabled="locked"
            controls-position="right"
          />
        </label>
        <label class="field">
          <span>内容对齐</span>
          <el-select v-model="table.内容对齐" size="small" :disabled="locked">
            <el-option v-for="item in alignOptions" :key="item" :label="item" :value="item" />
          </el-select>
        </label>
      </div>

      <div class="switches">
        <el-checkbox v-model="table.列不固定" :disabled="locked">列不固定（每条自己定列）</el-checkbox>
        <el-checkbox v-model="table.显示表格线" :disabled="locked">显示表格线</el-checkbox>
        <el-checkbox v-model="table.整栏" :disabled="locked">整栏（表格独占一行）</el-checkbox>
      </div>

      <header class="sub">
        <h4>列 {{ table.列.length }}</h4>
        <span class="fill" />
        <el-button size="small" :icon="Plus" :disabled="locked" @click="addColumn">加列</el-button>
      </header>
      <div class="tbl-wrap">
        <el-table
          :data="rows"
          :row-class-name="rowClassOf"
          size="small"
          class="tbl"
          empty-text="还没有列，点「加列」"
          @row-click="(row: { column: ColumnDef; index: number }) => editColumn(row.index)"
        >
          <el-table-column width="30" align="center">
            <template #default="{ row }">
              <span
                class="grip"
                :class="{ moving: drag.from === row.index }"
                title="按住往左/往右拖，松手落位"
                @pointerdown.stop="begin(row.index, $event)"
                @click.stop
              >
                ⠿
              </span>
            </template>
          </el-table-column>
          <el-table-column label="键" width="120">
            <template #default="{ row }"><span class="mono">{{ row.column.键 }}</span></template>
          </el-table-column>
          <el-table-column label="表头（多段用 / 分隔）" min-width="180">
            <template #default="{ row }">{{ headerText(row.column) }}</template>
          </el-table-column>
          <el-table-column label="单位" width="70">
            <template #default="{ row }">{{ row.column.单位 || '—' }}</template>
          </el-table-column>
          <el-table-column label="类型" width="70">
            <template #default="{ row }">{{ row.column.类型 || '文字' }}</template>
          </el-table-column>
          <el-table-column label="宽度" width="70">
            <template #default="{ row }">
              {{ row.column.宽度 > 0 ? `${row.column.宽度}px` : '默认' }}
            </template>
          </el-table-column>
          <el-table-column width="40" align="right">
            <template #default="{ row }">
              <el-button
                size="small"
                text
                type="danger"
                :disabled="locked"
                title="删掉这一列"
                @click.stop="removeColumn(row.index)"
              >
                ×
              </el-button>
            </template>
          </el-table-column>
        </el-table>
      </div>
    </template>

    <ColumnEditDialog
      v-model="editing.open"
      :column="editing.column"
      :taken-keys="otherKeys"
      @confirm="onConfirm"
    />
  </section>
</template>

<style scoped>
.section {
  border-top: 1px solid var(--border);
  padding-top: 8px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.section header,
header.sub {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
}

header.sub {
  margin-top: 4px;
}

.section h4 {
  margin: 0;
  font-size: var(--font-size-sm);
  color: var(--muted);
  font-weight: var(--font-weight-semibold);
}

.fill {
  flex: 1;
}

/* 五个字段排一行：原来是 flex-wrap，各自宽度不一（150 / 150 / 110 / 110 / 150），
   一到窄屏就折成两三行，而且折完标签与输入框对不齐。
   按比例分列而不是写死 px —— 右栏被拖窄时一起缩，不会溢出。 */
.basic {
  display: grid;
  grid-template-columns: 1.15fr 1.4fr 0.85fr 0.85fr 1fr;
  gap: 8px 14px;
  align-items: end;
  max-width: 720px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.field.narrow {
  min-width: 0;
  width: auto;
}

/* 栅格里三个控件都要吃满本列：Element Plus 给 input-number 默认 150px，
   给 select 也是固定宽，不改就会顶出格子、右边那列被挤没。 */
.basic :deep(.el-input-number),
.basic :deep(.el-select) {
  width: 100%;
}

.field > span {
  font-size: var(--font-size-xs);
  color: var(--muted);
}

.switches {
  display: flex;
  flex-wrap: wrap;
  gap: 2px 18px;
}

.tbl {
  --el-table-border-color: var(--border);
  font-size: var(--font-size-sm);
}

.tbl :deep(.el-table__row) {
  cursor: pointer;
}

.tbl :deep(.el-table .el-table__cell),
.tbl :deep(td.el-table__cell),
.tbl :deep(th.el-table__cell) {
  padding: 1px 0;
}

.tbl :deep(.el-table .cell) {
  padding: 0 8px;
  line-height: 18px;
}

.grip {
  display: inline-block;
  width: 18px;
  text-align: center;
  color: var(--hint-text);
  cursor: grab;
  user-select: none;
}

.grip:hover {
  color: var(--accent);
}

.grip.moving {
  color: var(--accent);
  cursor: grabbing;
}

.tbl :deep(tr.drag-over > td) {
  box-shadow: inset 0 2px 0 var(--accent);
}

.tbl :deep(tr.drag-self > td) {
  opacity: 0.55;
}

.tbl-wrap {
  min-height: 8px;
}

.tbl :deep(.el-button) {
  height: 18px;
  min-height: 18px;
  padding: 0 4px;
  font-size: var(--font-size-sm);
}
</style>
