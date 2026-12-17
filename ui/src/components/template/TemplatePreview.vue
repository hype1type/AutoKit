<script setup lang="ts">
/**
 * 模板的**排版预览**：把模板的块画成一张真表单，在块中间的分隔条上拖就能分宽。
 *
 * 为什么单独一个弹窗，而不是塞进模板编辑器右栏：预览得够宽（12 栏铺开后
 * 每栏才 27px），右栏塞进去会把块压成一条缝，拖动也就没法拖准。
 *
 * 预览用的是 `EntryForm` 本身（同一个组件、同一套栅格），配一个空条目 ——
 * 「预览里看到的」和「条目里看到的」不可能不一致，这是不复刻一套渲染的理由。
 * 空条目的块值全空，所以这里看到的是**骨架**：标签、必填星号、说明、控件的
 * 空态。要改的是排版，不是值。
 *
 * 拖宽只在 `locked === false` 时给（模板随工具页锁定时连字段都不能改）。
 */
import { computed } from 'vue'

import type { BlockDef, Entry } from '../../api/pages'
import EntryForm from '../pages/EntryForm.vue'
import { COLUMNS, MIN_COLS } from '../../ui/blockWidth'

const props = defineProps<{
  modelValue: boolean
  blocks: BlockDef[]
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

/** 空条目：预览只看排版，值一个都不填。 */
const stubEntry = computed<Entry>(() => ({
  id: 'template-preview',
  标题: props.name,
  块: {},
  更新时间: ''
}))

/** 有没有能排版的块（全是分隔线就没什么可预览的）。 */
const hasBlocks = computed(() => props.blocks.some((block) => block.类型 !== '分隔线'))
</script>

<template>
  <el-dialog
    v-model="visible"
    :title="`排版预览 · ${name}`"
    width="min(1040px, 94vw)"
    align-center
    class="preview-dlg"
  >
    <!-- 用 div 不用 p：p 里嵌 <template> 会被当成未闭合（Vue 编译器直接报错） -->
    <div class="tip">
      拖两个块中间的分隔条分配宽度 —— 左右此消彼长，一共 {{ COLUMNS }} 栏，每块最少 {{ MIN_COLS }} 栏。
      <template v-if="locked">模板随工具页锁定，这里只能看。</template>
    </div>

    <!-- 纸：白底 + 内边距，尽量像条目里看到的样子 -->
    <div v-if="hasBlocks" class="paper">
      <EntryForm
        page-name="预览"
        :entry="stubEntry"
        :blocks="blocks"
        :orphans="[]"
        readonly
        :resizable="!locked"
        @resize="(pairs) => emit('resize', pairs)"
      />
    </div>
    <el-empty v-else description="这个模板还没有可排版的块" :image-size="80" />
  </el-dialog>
</template>

<style scoped>
.tip {
  margin: 0 0 10px;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.6;
}

.paper {
  border: 1px solid var(--border);
  border-radius: 4px;
  background: var(--color-surface);
  /* 上限高度：块多的时候内部滚，不把弹窗撑到屏幕外 */
  max-height: 68vh;
  overflow: auto;
}
</style>
