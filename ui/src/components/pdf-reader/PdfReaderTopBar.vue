<script setup lang="ts">
/** 读图顶栏：打开 PDF（含最近记录）、翻页、页面统计、左右栏开关与分类规则入口。 */
import { onBeforeUnmount, onMounted, ref } from 'vue'

import { recentPdfName } from '../../ui/pdfReaderDisplay'

const props = defineProps<{
  fileName: string
  filePath: string
  pageCount: number
  pageIndex: number
  loading: boolean
  hasPage: boolean
  trimmed: boolean
  totalTexts: number
  totalGroups: number
  leftOpen: boolean
  rightOpen: boolean
  recentFiles: string[]
}>()

const emit = defineEmits<{
  (e: 'pick'): void
  (e: 'open-recent', path: string): void
  (e: 'remove-recent', path: string): void
  (e: 'clear-recent'): void
  (e: 'change-page', delta: number): void
  (e: 'toggle-left'): void
  (e: 'toggle-right'): void
  (e: 'open-rules'): void
}>()

const historyOpen = ref(false)
const openGroupRef = ref<HTMLElement | null>(null)

function toggleHistory(): void {
  if (props.loading) return
  historyOpen.value = !historyOpen.value
}

function pick(): void {
  historyOpen.value = false
  emit('pick')
}

function openRecent(path: string): void {
  if (props.loading) return
  historyOpen.value = false
  emit('open-recent', path)
}

function onDocPointerDown(event: PointerEvent): void {
  if (!historyOpen.value) return
  const target = event.target as Node | null
  if (target && openGroupRef.value?.contains(target)) return
  historyOpen.value = false
}

onMounted(() => document.addEventListener('pointerdown', onDocPointerDown, true))
onBeforeUnmount(() => document.removeEventListener('pointerdown', onDocPointerDown, true))
</script>

<template>
  <div class="rd-bar">
    <div ref="openGroupRef" class="rd-open-group">
      <button type="button" class="rd-btn primary" :disabled="loading" @click="pick">
        打开 PDF
      </button>
      <button
        v-if="recentFiles.length"
        type="button"
        class="rd-btn"
        :class="{ on: historyOpen }"
        :disabled="loading"
        :aria-expanded="historyOpen"
        title="最近打开的 PDF 历史记录"
        @click="toggleHistory"
      >历史 {{ recentFiles.length }}</button>
      <div v-if="historyOpen" class="rd-history" role="menu" @pointerdown.stop>
        <div class="rd-history-head">
          <strong>最近打开的 PDF</strong>
          <button type="button" class="rd-history-clear" @click="emit('clear-recent')">
            清空
          </button>
        </div>
        <div class="rd-history-list">
          <div
            v-for="path in recentFiles"
            :key="path"
            class="rd-history-row"
            :class="{ active: path === filePath }"
          >
            <button
              type="button"
              class="rd-history-main"
              :title="path"
              :disabled="loading"
              @click="openRecent(path)"
            >
              <span class="rd-history-name">{{ recentPdfName(path) }}</span>
              <span class="rd-history-path">{{ path }}</span>
            </button>
            <button
              type="button"
              class="rd-history-del"
              title="从历史记录移除"
              @click="emit('remove-recent', path)"
            >×</button>
          </div>
        </div>
      </div>
    </div>
    <span class="rd-file" :title="filePath">{{ fileName || '未导入图纸' }}</span>
    <template v-if="pageCount > 0">
      <span class="rd-sep" />
      <button type="button" class="rd-btn slim" :disabled="loading || pageCount <= 1" @click="emit('change-page', -1)">‹</button>
      <span class="rd-page">第 {{ pageIndex + 1 }} / {{ pageCount }} 页</span>
      <button type="button" class="rd-btn slim" :disabled="loading || pageCount <= 1" @click="emit('change-page', 1)">›</button>
      <span v-if="trimmed" class="rd-chip" title="已按内容自动裁掉多余空白">已自动裁边</span>
      <span v-if="hasPage" class="rd-meta">
        本页文字批注 {{ totalTexts }} 条 · 分组 {{ totalGroups }} 个
      </span>
    </template>
    <span class="rd-fill" />
    <button
      type="button"
      class="rd-btn"
      :class="{ on: leftOpen }"
      :aria-pressed="leftOpen"
      title="显示 / 收起左侧分类"
      @click="emit('toggle-left')"
    >分类</button>
    <button
      type="button"
      class="rd-btn"
      :class="{ on: rightOpen }"
      :aria-pressed="rightOpen"
      title="显示 / 收起右侧信息"
      @click="emit('toggle-right')"
    >信息</button>
    <button type="button" class="rd-btn" @click="emit('open-rules')">分类规则</button>
  </div>
</template>

<style scoped>
.rd-bar {
  position: relative;
  /* 高于紧凑抽屉(z6)与遮罩(z5)，历史浮层在自身层叠上下文内再抬到 z20。 */
  z-index: 7;
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 42px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--rd-line);
  background: var(--rd-panel);
  box-sizing: border-box;
  flex-wrap: wrap;
}
.rd-open-group {
  position: relative;
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.rd-history {
  position: absolute;
  left: 0;
  top: calc(100% + 6px);
  z-index: 20;
  width: min(420px, calc(100vw - 28px));
  max-height: min(56vh, 420px);
  display: flex;
  flex-direction: column;
  border: 1px solid var(--rd-line);
  border-radius: var(--radius-panel);
  background: var(--rd-panel);
  box-shadow: var(--shadow-overlay, 0 8px 26px rgba(20, 30, 50, 0.18));
  overflow: hidden;
}
.rd-history-head {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 7px 10px;
  border-bottom: 1px solid var(--rd-line-soft);
  font-size: 12px;
  color: var(--rd-text);
}
.rd-history-clear {
  border: 0;
  background: transparent;
  color: var(--rd-muted);
  font-size: 11px;
  cursor: pointer;
  padding: 2px 4px;
}
.rd-history-clear:hover {
  color: var(--rd-accent-ink);
}
.rd-history-list {
  min-height: 0;
  overflow: auto;
  padding: 4px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.rd-history-row {
  display: flex;
  align-items: center;
  gap: 2px;
  border-radius: var(--radius-control);
}
.rd-history-row:hover {
  background: var(--rd-hover);
}
.rd-history-row.active {
  background: var(--rd-accent-soft);
}
.rd-history-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 1px;
  padding: 5px 6px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--rd-text2);
  text-align: left;
  cursor: pointer;
}
.rd-history-main:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.rd-history-name {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--rd-text);
  font-size: 12px;
}
.rd-history-path {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--rd-muted);
  font-size: 10px;
}
.rd-history-del {
  flex: none;
  width: 24px;
  height: 24px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--rd-faint);
  font-size: 14px;
  line-height: 1;
  cursor: pointer;
}
.rd-history-del:hover {
  color: var(--rd-accent-ink);
  background: var(--rd-panel);
}
.rd-btn {
  height: 28px;
  padding: 0 11px;
  border: 1px solid var(--rd-line);
  border-radius: var(--radius-control);
  background: var(--rd-panel);
  color: var(--rd-text2);
  font-size: 12px;
  cursor: pointer;
  white-space: nowrap;
}
.rd-btn:hover:not(:disabled) {
  border-color: var(--rd-accent);
  color: var(--rd-accent-ink);
}
.rd-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.rd-btn.primary {
  background: var(--rd-accent);
  border-color: var(--rd-accent);
  color: #fff;
}
.rd-btn.primary:hover:not(:disabled) {
  color: #fff;
  filter: brightness(1.04);
}
.rd-btn.on {
  background: var(--rd-accent-soft);
  border-color: var(--rd-accent-border);
  color: var(--rd-accent-ink);
}
.rd-btn.slim {
  width: 28px;
  padding: 0;
  font-size: 15px;
  line-height: 1;
}
.rd-file {
  max-width: 260px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: var(--font-weight-semibold);
  color: var(--rd-text);
}
.rd-sep {
  width: 1px;
  height: 18px;
  background: var(--rd-line);
}
.rd-page {
  font-size: 12px;
  color: var(--rd-text2);
  white-space: nowrap;
}
.rd-chip {
  padding: 1px 7px;
  border-radius: var(--radius-pill);
  background: var(--rd-ok-soft);
  color: var(--rd-ok);
  font-size: 11px;
  white-space: nowrap;
}
.rd-meta {
  font-size: 12px;
  color: var(--rd-muted);
  white-space: nowrap;
}
.rd-fill {
  flex: 1;
  min-width: 4px;
}
:global(html.is-android .reader-workbench .rd-bar .rd-btn) {
  height: 34px;
  padding: 0 12px;
  font-size: 13px;
}
:global(html.is-android .reader-workbench .rd-bar .rd-btn.slim) {
  width: 34px;
  padding: 0;
}
:global(html.is-android .reader-workbench .rd-history-main) {
  min-height: 44px;
}
:global(html.is-android .reader-workbench .rd-history-del) {
  width: 32px;
  height: 32px;
  font-size: 16px;
}
@media (max-width: 900px) {
  .rd-file {
    max-width: 150px;
  }
  .rd-meta {
    display: none;
  }
}
</style>
