<script setup lang="ts">
/**
 * 数据模板页的「预览 + 检查器」工作区（Scheme D）。
 *
 * 左边模板清单在 TemplateView 里；这里是中间预览 + 右侧检查器：
 * - 顶部一行模板名（只出现一次）+ 锁定标签 + 说明/字段数 + 工具页引用 + 文件名；
 * - 字段条：点哪个字段，预览和检查器一起选中；
 * - 预览：真实块定义画成表单骨架，点字段 / 表；
 * - 检查器：完整替代原来的块编辑弹窗（基本属性、类型专属设置、脚本/宏/子字段都在右侧改），
 *   底部模板设置与校验。
 *
 * 父组件仍是草稿唯一持有者：结构性增删改 emit 回 TemplateView，检查器里的快捷属性直接
 * 改块对象（和 TableSection 同一口径），改完 emit changed 让父重新校验。
 */
import { computed, ref, watch } from 'vue'
import { Document, EditPen, Plus } from '@element-plus/icons-vue'

import type { BlockDef, ColumnDef, Problem, TableDef, Template } from '../../api/pages'
import { blankBlockForm, blockFromForm } from '../../ui/templateForms'
import { padIndex } from '../../ui/templateVisual'
import { confirmAction } from '../../ui/feedback'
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

/** 当前选中的字段下标（-1 = 没选）。 */
const activeIndex = ref(props.blocks.length > 0 ? 0 : -1)

// 换模板（draft 整份替换）回到第一个字段；与旧版选中第一条的口径一致
watch(
  () => props.draft,
  () => {
    activeIndex.value = props.blocks.length > 0 ? 0 : -1
  }
)

watch(
  () => props.blocks.length,
  (length) => {
    if (length === 0) activeIndex.value = -1
    else if (activeIndex.value < 0) activeIndex.value = 0
    else if (activeIndex.value >= length) activeIndex.value = length - 1
  }
)

const subtitle = computed(() => {
  const desc = props.draft.说明?.trim() || '这个模板的字段定义'
  return `${desc} · ${props.blocks.length} 个字段${props.table ? ' · 1 张表' : ''}`
})

// ---------------------------------------------------------------------------
// 加一块：不再弹窗，直接按「文字」空块落到草稿里并选中，全部在检查器里改
// ---------------------------------------------------------------------------
const takenKeys = computed(() => props.blocks.map((block) => block.键))
const takenTitles = computed(() => props.blocks.map((block) => block.显示名).filter(Boolean))

function addBlockQuick() {
  if (props.readonly) return
  const block = blockFromForm(blankBlockForm(takenKeys.value, takenTitles.value))
  const addedIndex = props.blocks.length
  emit('add', block)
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
</script>

<template>
  <div class="designer">
    <div class="d-head">
      <div class="d-head-main">
        <span class="d-head-ico"><Document /></span>
        <div class="d-head-copy">
          <div class="d-head-title">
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
            <span class="tag" :class="{ amber: locked }">{{ locked ? '随页锁定' : '未锁定' }}</span>
          </div>
          <span class="d-head-sub">{{ subtitle }}</span>
        </div>
      </div>
      <div class="d-head-right">
        <span class="usage">
          <span class="udot" :class="{ off: usedBy.length === 0 }" />
          <span>{{ usedBy.length ? `${usedBy.length} 个工具页在用` : '还没有工具页在用' }}</span>
        </span>
        <span class="file-chip">{{ savedName ? `${savedName}.json` : '尚未保存' }}</span>
      </div>
    </div>

    <div class="d-chips-bar">
      <span class="d-chips-label">字段</span>
      <div class="d-chips">
        <button
          v-for="(block, index) in blocks"
          :key="block.键"
          type="button"
          class="d-chip"
          :class="{ on: activeIndex === index }"
          :title="`${block.显示名 || block.键} · ${block.类型}`"
          @click="activeIndex = index"
        >
          <span class="d-chip-idx">{{ padIndex(index) }}</span>
          <span class="d-chip-name">{{ block.显示名 || block.键 }}</span>
          <span v-if="block.必填" class="d-chip-req" />
        </button>
        <span v-if="blocks.length === 0" class="d-chips-empty">还没有字段</span>
      </div>
      <button type="button" class="soft-btn" :disabled="readonly" @click="addBlockQuick">
        <Plus class="btn-ico" />
        <span>加一块</span>
      </button>
    </div>

    <div class="c-body">
      <div class="c-stage">
        <TemplatePreviewSheet
          :blocks="blocks"
          :table="table"
          :active-index="activeIndex"
          :readonly="readonly"
          @select="activeIndex = $event"
          @create-table="createTable"
          @edit-table="openTableDialog"
        />
      </div>

      <TemplateInspector
        :draft="draft"
        :blocks="blocks"
        :active-index="activeIndex"
        :readonly="readonly"
        :locked="locked"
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
        @reload-scripts="emit('reload-scripts')"
        @reload-macros="emit('reload-macros')"
      />
    </div>

    <!-- 表设置：列与表属性都沿用原来的 TableSection，不在检查器里硬塞宽表 -->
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