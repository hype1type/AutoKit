<script setup lang="ts">
/**
 * 数据模板页「纸面工作台」（方案 A）。
 *
 * 中间画布列：模板文档条 → 点阵画布 + 白色纸面 → 底部状态条；右侧 296px 检查器
 * （字段属性 / 模板设置 两个页签）。父组件仍是草稿唯一持有者。
 */
import { computed, ref, watch } from 'vue'
import { EditPen } from '@element-plus/icons-vue'

import type { BlockDef, ColumnDef, Problem, TableDef, Template } from '../../api/pages'
import { blankBlockForm, blockFromForm } from '../../ui/templateForms'
import { confirmAction } from '../../ui/feedback'
import { useAppStore } from '../../stores/app'
import TableSection from './TableSection.vue'
import TemplateInspector from './TemplateInspector.vue'
import TemplatePreviewSheet from './TemplatePreviewSheet.vue'

const props = defineProps<{
  draft: Template
  blocks: BlockDef[]
  table: TableDef | null
  locked: boolean
  readonly: boolean
  savedName: string
  usedBy: string[]
  problems: Problem[]
  kinds: string[]
  scripts: string[]
  scriptsLoading: boolean
  macros: string[]
  macrosLoading: boolean
}>()

const emit = defineEmits<{
  (e: 'add', block: BlockDef): void
  (e: 'remove', index: number): void
  (e: 'move', from: number, to: number): void
  (e: 'changed'): void
  (e: 'rename'): void
  (e: 'create-table'): void
  (e: 'remove-table'): void
  (e: 'add-column', column: ColumnDef): void
  (e: 'update-column', index: number, column: ColumnDef): void
  (e: 'remove-column', index: number): void
  (e: 'move-column', from: number, to: number): void
  (e: 'reload-scripts'): void
  (e: 'reload-macros'): void
}>()

/** 当前选中的字段下标（-1 = 没选字段）。 */
const activeIndex = ref(props.blocks.length > 0 ? 0 : -1)
/** 当前选中的是底部那张表（Demo A 的「表格属性」页）。 */
const tableActive = ref(false)

const app = useAppStore()
/**
 * 中间纸面 / 右栏检查器的字号缩放。
 *
 * 整页已经按 `template` 缩放过了，这里只补乘「独立字号 ÷ 整页字号」的相对比例：
 * 没单独设置时是 1（完全跟随数据模板），设置后只改变自己这一块。
 */
const previewStyle = computed(() => ({ zoom: app.templatePreviewScale }))
const inspectorStyle = computed(() => ({ zoom: app.templateInspectorScale }))

watch(
  () => props.draft,
  () => {
    activeIndex.value = props.blocks.length > 0 ? 0 : -1
    tableActive.value = false
  }
)

watch(
  () => props.blocks.length,
  (length) => {
    if (length === 0) activeIndex.value = -1
    else if (!tableActive.value && activeIndex.value < 0) activeIndex.value = 0
    else if (activeIndex.value >= length) activeIndex.value = length - 1
  }
)

watch(
  () => props.table,
  (table) => {
    if (!table) tableActive.value = false
  }
)

const subtitle = computed(() => {
  const desc = props.draft.说明?.trim() || '这个模板的字段定义'
  return `${desc} · ${props.blocks.length} 个块${props.table ? '（含 1 张表）' : ''}`
})

const errorCount = computed(() => props.problems.filter((item) => item.error).length)
const warnCount = computed(() => props.problems.length - errorCount.value)

function selectBlock(index: number) {
  tableActive.value = false
  activeIndex.value = index
}

function selectTable() {
  tableActive.value = true
  activeIndex.value = -1
}

// ---------------------------------------------------------------------------
// 加一块：直接按「文字」空块落到草稿并选中，全部在检查器里改
// ---------------------------------------------------------------------------
const takenKeys = computed(() => props.blocks.map((block) => block.键))
const takenTitles = computed(() => props.blocks.map((block) => block.显示名).filter(Boolean))

function addBlockQuick() {
  if (props.readonly) return
  const block = blockFromForm(blankBlockForm(takenKeys.value, takenTitles.value))
  const addedIndex = props.blocks.length
  emit('add', block)
  tableActive.value = false
  activeIndex.value = addedIndex
  emit('changed')
}

async function removeBlock(index: number) {
  const block = props.blocks[index]
  if (!block || props.readonly) return
  const ok = await confirmAction(
    `删掉块「${block.显示名 || block.键}」？\n页面上已经录的值会变成孤儿数据，仍然保留在文件里。`,
    { title: '删除块', danger: true, confirmText: '删除' }
  )
  if (!ok) return
  emit('remove', index)
  activeIndex.value = props.blocks.length > 0 ? Math.min(index, props.blocks.length - 1) : -1
  tableActive.value = false
  emit('changed')
}

function moveBlock(index: number, delta: number) {
  const to = index + delta
  if (props.readonly || to < 0 || to >= props.blocks.length) return
  emit('move', index, to)
  activeIndex.value = to
  emit('changed')
}

// ---------------------------------------------------------------------------
// 表设置弹窗：沿用原来的 TableSection（列增删改、拖动、表属性都在里面）
// ---------------------------------------------------------------------------
const tableDialog = ref(false)

function openTableDialog() {
  if (!props.table) return
  tableDialog.value = true
}

watch(
  () => props.table,
  (table) => {
    if (!table) tableDialog.value = false
  }
)

function createTable() {
  if (props.readonly) return
  emit('create-table')
  emit('changed')
}

async function removeTableQuick() {
  if (props.readonly || !props.table) return
  const ok = await confirmAction('移除这张表？\n表里已经录的行会变成孤儿数据，仍然保留在文件里。', {
    title: '移除表',
    danger: true,
    confirmText: '移除'
  })
  if (!ok) return
  emit('remove-table')
  tableActive.value = false
  emit('changed')
}
</script>

<template>
  <div class="designer dw-workspace">
    <div class="dw-canvas-col">
      <!-- 文档条：模板名 + 状态 + 用量 / 文件名 -->
      <div class="docbar">
        <span class="doc-ico">模</span>
        <div class="doc-copy">
          <div class="doc-title">
            <b>{{ draft.名称 || '未命名模板' }}</b>
            <button
              v-if="!readonly"
              type="button"
              class="rename-btn"
              title="重命名模板（模板文件名也会跟着改）"
              @click="emit('rename')"
            >
              <EditPen />
            </button>
            <span class="dw-pill" :class="locked ? 'warn' : 'muted'">
              {{ locked ? '随页锁定' : '未锁定' }}
            </span>
          </div>
          <small>{{ subtitle }}</small>
        </div>
        <div class="doc-right">
          <span class="usage">
            <i :class="{ off: usedBy.length === 0 }" />
            <span>{{ usedBy.length ? `${usedBy.length} 个工具页在用` : '未被引用' }}</span>
          </span>
          <span class="filechip">{{ savedName ? `${savedName}.json` : '尚未保存' }}</span>
        </div>
      </div>

      <!-- 点阵画布 + 纸面 -->
      <div class="dw-stagebg" :style="previewStyle">
        <TemplatePreviewSheet
          :blocks="blocks"
          :table="table"
          :active-index="activeIndex"
          :table-active="tableActive"
          :readonly="readonly"
          @select="selectBlock"
          @select-table="selectTable"
          @add-field="addBlockQuick"
          @create-table="createTable"
          @edit-table="openTableDialog"
        />
      </div>

      <!-- 底栏状态 -->
      <div class="dw-canvas-foot">
        <span v-if="errorCount > 0"><i class="dw-warndot" />{{ errorCount }} 个错误</span>
        <span v-else-if="warnCount > 0"><i class="dw-warndot" />{{ warnCount }} 个提醒</span>
        <span v-else><i class="dw-okdot" />结构校验通过</span>
        <span>· {{ blocks.length }} 个字段{{ table ? ' · 1 张表' : '' }}</span>
        <span class="hint">点字段选中，属性修改即时反映到纸面</span>
      </div>
    </div>

    <TemplateInspector
      :style="inspectorStyle"
      :draft="draft"
      :blocks="blocks"
      :table="table"
      :table-active="tableActive"
      :active-index="activeIndex"
      :readonly="readonly"
      :locked="locked"
      :saved-name="savedName"
      :used-by="usedBy"
      :problems="problems"
      :kinds="kinds"
      :scripts="scripts"
      :scripts-loading="scriptsLoading"
      :macros="macros"
      :macros-loading="macrosLoading"
      @changed="emit('changed')"
      @remove="removeBlock"
      @move="moveBlock"
      @edit-table="openTableDialog"
      @remove-table="removeTableQuick"
      @reload-scripts="emit('reload-scripts')"
      @reload-macros="emit('reload-macros')"
    />

    <el-dialog v-model="tableDialog" title="表设置" width="min(860px, 92vw)" align-center>
      <TableSection
        v-if="table"
        :table="table"
        :locked="readonly"
        @create="createTable"
        @remove="emit('remove-table')"
        @add-column="emit('add-column', $event)"
        @update-column="(index: number, column: ColumnDef) => emit('update-column', index, column)"
        @remove-column="emit('remove-column', $event)"
        @move-column="(from: number, to: number) => emit('move-column', from, to)"
        @changed="emit('changed')"
      />
    </el-dialog>
  </div>
</template>

<style scoped src="./TemplateDesigner.css"></style>