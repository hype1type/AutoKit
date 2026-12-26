<script setup lang="ts">
/**
 * 模板的**排版预览**：直接复用导出 PDF 的纸面组件 `PrintSheet`。
 *
 * 这里要回答的是「这一套字段排版，导出成 PDF 长什么样」，不是「模板工作区
 * 中栏长什么样」：所以纸面、页头、分节编号、只读值的画法都走 PDF 那一套
 * （方案 D「技术数据单」），弹窗里看到的和条目页导出 PDF 时看到的是同一个
 * 组件、同一套样式。
 *
 * 空条目的块值全空，所以字段值显示为「—」、表格画两行空行 —— 看的是排版。
 * 拖宽只在 `locked === false` 时给（模板随工具页锁定时连字段都不能改）；
 * 改动仍然 emit 回 `TemplateView` 落到草稿，要点「保存」才写盘。
 */
import { computed, ref, watch } from 'vue'

import type { BlockDef, Entry, TableDef } from '../../api/pages'
import PrintSheet from '../pages/PrintSheet.vue'
import {
  alignOf,
  outlineBlocks,
  printableBlocks,
  widthPercents,
  type PrintSheet as PrintSheetData,
  type PrintTable
} from '../../ui/printSheet'
import { COLUMNS, MIN_COLS } from '../../ui/blockWidth'

const props = defineProps<{
  modelValue: boolean
  blocks: BlockDef[]
  /** 模板级的表（和模板工作区底部那张一样），没表就传 null。 */
  table?: TableDef | null
  /** 模板名（预览里的页名 / 标题）。 */
  name: string
  /** 模板锁定（随工具页锁）：不给拖。 */
  locked: boolean
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'resize', pairs: { 键: string; cols: number }[]): void
}>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

/** `2026/12/20 15:40` —— 和条目页导出 / core 的 `now_text` 同一种写法。 */
function stamp(): string {
  const now = new Date()
  const pad = (value: number) => String(value).padStart(2, '0')
  return `${now.getFullYear()}/${now.getMonth() + 1}/${now.getDate()} ${pad(now.getHours())}:${pad(now.getMinutes())}`
}

/** 打开弹窗时拍一次时间，避免草稿变动让纸面时间一直跳。 */
const previewTime = ref(stamp())
watch(
  () => props.modelValue,
  (open) => {
    if (open) previewTime.value = stamp()
  }
)

/** 空条目：预览只看排版，值一个都不填（只读态统一显示「—」）。 */
const stubEntry = computed<Entry>(() => ({
  id: 'template-preview',
  标题: '新条目',
  块: {},
  更新时间: ''
}))

/** 模板级的表 → 纸面上的表：表头 + 两行空行，让人看清列宽和线框。 */
const previewTable = computed<PrintTable | null>(() => {
  const table = props.table
  if (!table) return null
  const cols = (table.列 ?? []).filter((column) => (column.键 ?? '').trim() !== '')
  if (cols.length === 0) return null
  const percents = widthPercents(
    cols.map((column) => Number(column.宽度 ?? 0)),
    cols.length
  )
  return {
    columns: cols.map((column, index) => {
      const parts = (column.表头 ?? []).map((part) => (part ?? '').trim()).filter(Boolean)
      return {
        key: column.键,
        label: parts.length > 0 ? parts.join(' ') : column.键,
        unit: (column.单位 ?? '').trim(),
        align: alignOf(column.对齐 ?? ''),
        width: percents[index] ?? 0
      }
    }),
    rows: [cols.map(() => ''), cols.map(() => '')]
  }
})

/** 和 `buildPrintSheet` 同形的纸面数据：一个空条目，所有块都上纸。 */
const sheet = computed<PrintSheetData>(() => ({
  pageTitle: props.name,
  note: '',
  templateName: props.name,
  time: previewTime.value,
  blocks: printableBlocks(props.blocks),
  totalBlocks: outlineBlocks(props.blocks).length,
  entries: [
    {
      entry: stubEntry.value,
      title: '新条目',
      table: previewTable.value,
      tables: []
    }
  ],
  single: true
}))

/** 有没有能排版的块（全是分隔线且没有表时就没什么可预览的）。 */
const hasContent = computed(
  () => props.blocks.some((block) => block.类型 !== '分隔线') || Boolean(props.table)
)
</script>

<template>
  <el-dialog
    v-model="visible"
    :title="`排版预览 · ${name}`"
    width="min(960px, 92vw)"
    top="4vh"
    append-to-body
    destroy-on-close
    class="template-preview-dialog"
  >
    <!-- 用 div 不用 p：p 里嵌 <template> 会被当成未闭合（Vue 编译器直接报错） -->
    <div class="tip">
      与导出 PDF 同一张纸：拖两个块中间的分隔条分配宽度 —— 左右此消彼长，一共 {{ COLUMNS }} 栏，每块最少 {{ MIN_COLS }} 栏。
      <template v-if="locked">模板随工具页锁定，这里只能看。</template>
    </div>

    <!-- 灰底 + 纸面：和条目页「导出 PDF」预览用的是同一个 PrintSheet 组件 -->
    <div v-if="hasContent" class="preview-stage">
      <div class="print-overlay pp-embed">
        <PrintSheet
          :sheet="sheet"
          :page-name="name"
          :resizable="!locked"
          @resize="(pairs) => emit('resize', pairs)"
        />
      </div>
    </div>
    <el-empty v-else description="这个模板还没有可排版的块" :image-size="80" />
  </el-dialog>
</template>

<style scoped>
.tip {
  margin: 0 0 10px;
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
  line-height: 1.6;
}

/* 和条目页导出 PDF 预览同一种灰底画布（颜色写死：弹窗 teleport 到 body，不依赖页面主题变量） */
.preview-stage {
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  background: var(--color-surface-muted);
  padding: 12px;
  max-height: 68vh;
  overflow: auto;
}

/*
 * 复用 PrintSheet 的纸面样式（它挂在 `.print-overlay` 下），但弹窗里不需要
 * 那一层 fixed 全屏遮罩：把外壳还原成普通块，只留下纸张本身。
 */
.print-overlay.pp-embed {
  position: static;
  inset: auto;
  z-index: auto;
  display: block;
  overflow: visible;
  background: transparent;
  min-height: 0;
}

.pp-embed :deep(.sheet) {
  margin-bottom: 0;
}
</style>