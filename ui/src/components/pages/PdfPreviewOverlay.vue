<script setup lang="ts">
/**
 * PDF 预览整屏外壳：左侧「PDF 版面大纲」+ 右侧纸面 + 底部保存条。
 *
 * 为什么从 `PageView` 抽出来：视图已经超过 900 行上限，而且这一整块是
 * 「预览层的布局 / 事件转发」，和条目页的编辑、分组、保存没关系。
 * 这里只持有一个纯界面状态：侧边栏收起/展开（每次重新铺纸组件会重新挂载，自然展开）。
 * 纸面 `sheet` / 勾选 `hiddenKeys` / `busy` 由 `usePagePdf` 给，勾选、保存、取消一律
 * emit 回 `PageView`。
 */
import { ref } from 'vue'

import PdfBlocksSidebar from './PdfBlocksSidebar.vue'
import PdfPreviewBar from './PdfPreviewBar.vue'
import PrintSheet from './PrintSheet.vue'
import type { BlockDef } from '../../api/pages'
import type { PrintSheet as PrintSheetData } from '../../ui/printSheet'

defineProps<{
  sheet: PrintSheetData
  pageName: string
  blocks: BlockDef[]
  hiddenKeys: string[]
  busy: boolean
}>()

defineEmits<{
  (e: 'update:hiddenKeys', keys: string[]): void
  (e: 'save'): void
  (e: 'cancel'): void
}>()

const collapsed = ref(false)
</script>

<template>
  <Teleport to="body">
    <div class="print-overlay" :class="{ 'side-collapsed': collapsed }">
      <PdfBlocksSidebar
        :blocks="blocks"
        :page-title="sheet.pageTitle || pageName"
        :hidden-keys="hiddenKeys"
        @update:hidden-keys="$emit('update:hiddenKeys', $event)"
        @collapse="collapsed = true"
      />

      <div class="print-stage">
        <div class="print-stage-meta">
          <span class="stage-dot" />
          <span>当前页</span>
          <i>·</i>
          <b>{{ sheet.pageTitle || pageName || '未命名页' }}</b>
          <i>·</i>
          <span>共 {{ sheet.entries.length }} 条</span>
        </div>
        <PrintSheet :sheet="sheet" :page-name="pageName" />
      </div>

      <PdfPreviewBar
        :count="sheet.entries.length"
        :single="sheet.single"
        :busy="busy"
        :hidden-count="hiddenKeys.length"
        @cancel="$emit('cancel')"
        @save="$emit('save')"
      />

      <button
        v-if="collapsed"
        type="button"
        class="print-side-fab"
        title="展开 PDF 版面大纲"
        @click="collapsed = false"
      >
        <span>☰</span><span>PDF 显示内容</span><em>{{ hiddenKeys.length }}</em>
      </button>

      <div v-if="busy" class="print-busy">正在生成 PDF…</div>
    </div>
  </Teleport>
</template>