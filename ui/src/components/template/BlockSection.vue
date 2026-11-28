<script setup lang="ts">
/**
 * 模板编辑器的「块（表单字段）」区：只读列表 + 加块 / 点行改 / 拖动排序。
 *
 * 从 `TemplateView.vue` 拆出来的。列表本身不持数据：`blocks` 是父那份草稿里的数组，
 * 这里只负责「用户点了什么」，结构性的增删改一律 emit 回父（父是这份草稿唯一的持有者）。
 *
 * 为什么是只读列表 + 弹窗，不是常驻一堆输入框：录入时字段多，每行都放编辑框会花掉
 * 半屏，还看不出来「现在改的是哪一条」—— 旧版就是这么定的，这里照搬。
 */
import { computed, ref } from 'vue'
import { Plus } from '@element-plus/icons-vue'

import type { BlockDef } from '../../api/pages'
import { COLUMNS, MIN_COLS, setWidth, widthOf } from '../../ui/blockWidth'
import { useRowDrag } from '../../composables/useRowDrag'
import { confirmAction } from '../../ui/feedback'
import BlockEditDialog from './BlockEditDialog.vue'

const props = defineProps<{
  blocks: BlockDef[]
  /** 模板随工具页锁定：整块只读。 */
  locked: boolean
  kinds: string[]
  scripts: string[]
  scriptsLoading: boolean
  macros: string[]
  macrosLoading: boolean
}>()

const emit = defineEmits<{
  (e: 'add', block: BlockDef): void
  (e: 'update', index: number, block: BlockDef): void
  (e: 'remove', index: number): void
  (e: 'move', from: number, to: number): void
  /** 内容变过（父拿去重新校验）。 */
  (e: 'changed'): void
  (e: 'reload-scripts'): void
  (e: 'reload-macros'): void
}>()

/** 弹窗开着时正在改哪一行（-1 = 新增）。 */
const editing = ref<{ open: boolean; index: number; block: BlockDef | null }>({
  open: false,
  index: -1,
  block: null
})

/** 除自己以外已经用掉的键：既给弹窗查重，也用来生成「新块」「新块2」。 */
const otherKeys = computed(() =>
  props.blocks.filter((_block, index) => index !== editing.value.index).map((block) => block.键)
)

/** 可以被「判断 / 复制 / 脚本 / CATIA宏」引用的块（排除正在编辑的这块）。 */
const candidates = computed(() =>
  props.blocks.filter((_block, index) => index !== editing.value.index)
)

function addBlock() {
  if (props.locked) return
  editing.value = { open: true, index: -1, block: null }
}

function editBlock(index: number) {
  const block = props.blocks[index]
  if (!block || props.locked) return
  editing.value = { open: true, index, block }
}

function onConfirm(block: BlockDef) {
  if (editing.value.index >= 0) emit('update', editing.value.index, block)
  else emit('add', block)
  emit('changed')
}

async function removeBlock(index: number) {
  const block = props.blocks[index]
  if (!block || props.locked) return
  const ok = await confirmAction(
    `删掉块「${block.显示名 || block.键}」？\n页面上已经录的值会变成孤儿数据，仍然保留在文件里。`,
    { title: '删除块', danger: true, confirmText: '删除' }
  )
  if (!ok) return
  emit('remove', index)
  emit('changed')
}

/** 表格行带上真实下标：`el-table` 回调给的是行对象，在响应式数组上 indexOf 找不到。 */
const rows = computed(() => props.blocks.map((block, index) => ({ block, index })))

/**
 * 就地改一个块的占宽（12 栏）。
 *
 * 走的是和其他编辑一样的 `update` 通道，父那边统一标脏 / 重新校验，
 * 这里不自己改 `props.blocks`（父是这份草稿唯一的持有者）。
 */
function setBlockWidth(index: number, cols: number) {
  const block = props.blocks[index]
  if (!block || props.locked || !Number.isFinite(cols)) return
  const next = { ...block }
  setWidth(next, cols)
  emit('update', index, next)
  emit('changed')
}

const { drag, begin, rowClassOf } = useRowDrag({
  canDrag: () => !props.locked,
  onDrop: (from, to) => {
    emit('move', from, to)
    emit('changed')
  }
})

/** 块列表里「排版」一列的显示文本（对齐 · 字号 · 粗）。 */
const layoutText = (block: BlockDef) =>
  [block.对齐 || '居左', block.字号 || '正常', block.加粗 ? '粗' : ''].filter(Boolean).join(' · ')

/** 组里有几个子字段（0 = 还没铺开，列表上提示一下）。 */
function subCount(block: BlockDef): number {
  return block.子块?.length ?? 0
}

/** 表格块预填了几列。 */
function columnCount(block: BlockDef): number {
  return block.类型 === '表格' ? (block.选项?.length ?? 0) : 0
}
</script>

<template>
  <section class="section">
    <header>
      <h4>块（表单字段）{{ blocks.length }}</h4>
      <span class="fill" />
      <el-button size="small" :icon="Plus" :disabled="locked" @click="addBlock">加块</el-button>
    </header>
    <div class="tbl-wrap">
      <el-table
        :data="rows"
        :row-class-name="rowClassOf"
        size="small"
        class="tbl"
        empty-text="还没有块，点「加块」"
        @row-click="(row: { block: BlockDef; index: number }) => editBlock(row.index)"
      >
        <el-table-column width="30" align="center">
          <template #default="{ row }">
            <span
              class="grip"
              :class="{ moving: drag.from === row.index }"
              title="按住往上/往下拖，松手落位"
              @pointerdown.stop="begin(row.index, $event)"
              @click.stop
            >
              ⠿
            </span>
          </template>
        </el-table-column>
        <el-table-column label="显示名" min-width="140">
          <template #default="{ row }">
            <span>{{ row.block.显示名 || '—' }}</span>
            <span class="hint mono key-under">{{ row.block.键 }}</span>
          </template>
        </el-table-column>
        <el-table-column label="类型" width="118">
          <template #default="{ row }">
            {{ row.block.类型 }}
            <span v-if="subCount(row.block)" class="hint">· {{ subCount(row.block) }} 字段</span>
            <span v-else-if="columnCount(row.block)" class="hint">· {{ columnCount(row.block) }} 列</span>
            <span v-else-if="row.block.类型 === '分组'" class="hint warn">· 空组</span>
          </template>
        </el-table-column>
        <el-table-column label="分组" width="90">
          <template #default="{ row }">{{ row.block.分组 || '—' }}</template>
        </el-table-column>
        <el-table-column label="排版" width="132">
          <template #default="{ row }">{{ layoutText(row.block) }}</template>
        </el-table-column>
        <el-table-column label="占宽" width="96">
          <template #default="{ row }">
            <!-- 12 栏栅格：这里给精确值，拖拽改宽在排版预览里 -->
            <!--
              `@click.stop` 不能删：步进器在表格行里，而 `el-table` 的 row-click
              会打开块编辑弹窗 —— 不拦住的话点一下 +/- 就弹一次弹窗，
              数字还没改完窗口就盖上来。
            -->
            <el-input-number
              :model-value="widthOf(row.block)"
              :min="MIN_COLS"
              :max="COLUMNS"
              :step="1"
              step-strictly
              size="small"
              controls-position="right"
              :disabled="locked"
              class="w-num"
              @click.stop
              @update:model-value="(v: number | undefined) => setBlockWidth(row.index, Number(v))"
            />
          </template>
        </el-table-column>
        <el-table-column label="必填" width="56">
          <template #default="{ row }">{{ row.block.必填 ? '是' : '—' }}</template>
        </el-table-column>
        <el-table-column width="40" align="right">
          <template #default="{ row }">
            <el-button
              size="small"
              text
              type="danger"
              :disabled="locked"
              title="删掉这个块"
              @click.stop="removeBlock(row.index)"
            >
              ×
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </div>
    <div class="hint">点一行改它；键定下就别改（改键等于让存量数据变成孤儿）。</div>

    <BlockEditDialog
      v-model="editing.open"
      :block="editing.block"
      :taken-keys="otherKeys"
      :kinds="kinds"
      :candidates="candidates"
      :scripts="scripts"
      :scripts-loading="scriptsLoading"
      :macros="macros"
      :macros-loading="macrosLoading"
      @confirm="onConfirm"
      @reload-scripts="emit('reload-scripts')"
      @reload-macros="emit('reload-macros')"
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

.section header {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
}

.section h4 {
  margin: 0;
  font-size: 12px;
  color: var(--muted);
  font-weight: 600;
}

.fill {
  flex: 1;
}

.tbl {
  --el-table-border-color: var(--border);
  font-size: 12px;
}

.tbl :deep(.el-table__row) {
  cursor: pointer;
}

/* 紧凑一点：这些表动辄十几行，默认 40~48px 行高太吃屏幕（旧版就是 20 来像素一行） */
.tbl :deep(.el-table .el-table__cell),
.tbl :deep(td.el-table__cell),
.tbl :deep(th.el-table__cell) {
  padding: 1px 0;
}

.tbl :deep(.el-table .cell) {
  padding: 0 8px;
  line-height: 18px;
}

/* 拖动把手：行首一个 ⠿，按住就能整行挪 */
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

/* 拖动时：落点行上方一条强调线，正在拖的那行淡下去 */
.tbl :deep(tr.drag-over > td) {
  box-shadow: inset 0 2px 0 var(--accent);
}

.tbl :deep(tr.drag-self > td) {
  opacity: 0.55;
}

.tbl-wrap {
  /* 拖放目标就是整块表格：松手在哪一行就插到哪一行前面 */
  min-height: 8px;
}

/* 行尾的 × 也压到 18px，否则按钮本身把行撑高 */
.tbl :deep(.el-button) {
  height: 18px;
  min-height: 18px;
  padding: 0 4px;
  font-size: 12px;
}

.key-under {
  margin-left: 6px;
  font-size: 10.5px;
}

/* 占宽步进器：压成一行高，别把列表行撑开 */
.w-num {
  width: 74px;
}

.w-num :deep(.el-input__inner) {
  padding-left: 4px;
}
</style>
