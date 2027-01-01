<script setup lang="ts">
/** 版面模板弹窗：保存当前视图版面、套用 / 删除模板，支持导入导出 JSON。 */
import { computed, onBeforeUnmount, ref, watch } from 'vue'

import type { BoardView } from '../../ui/schematicBoard'
import { boardViewTitle, boardViewLabel } from '../../ui/schematicBoardCopy'
import {
  layoutTemplatePayload,
  parseLayoutTemplatesJson,
  type BoardLayoutTemplate
} from '../../ui/boardLayoutTemplates'

const props = defineProps<{
  open: boolean
  view: BoardView
  templates: BoardLayoutTemplate[]
}>()
const emit = defineEmits<{
  (e: 'close'): void
  (e: 'save', name: string): void
  (e: 'apply', id: string): void
  (e: 'remove', id: string): void
  (e: 'import', list: BoardLayoutTemplate[]): void
}>()

const name = ref('')
const error = ref('')
const fileInput = ref<HTMLInputElement | null>(null)

const viewTitle = computed(() => boardViewTitle(props.view, 'lanes').strong)
/** 模板不再按当前视图藏起来：标准横向 / 四区模块 / 泳道共用同一份模板库，列表里标明来源视图。 */
const visibleTemplates = computed(() => props.templates)

function fmtDate(value: string): string {
  if (!value) return ''
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return ''
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`
}

function submitSave(): void {
  const text = name.value.trim()
  if (!text) {
    error.value = '先给模板起个名字'
    return
  }
  error.value = ''
  emit('save', text)
  name.value = ''
}

function onFileChange(event: Event): void {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  void file
    .text()
    .then((text) => {
      const list = parseLayoutTemplatesJson(text)
      error.value = ''
      emit('import', list)
    })
    .catch((err: unknown) => {
      error.value = err instanceof Error ? err.message : String(err)
    })
}

function exportJson(): void {
  if (props.templates.length === 0) {
    error.value = '还没有可导出的模板'
    return
  }
  error.value = ''
  const blob = new Blob([layoutTemplatePayload(props.templates)], { type: 'application/json;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  const now = new Date()
  const pad = (n: number) => String(n).padStart(2, '0')
  link.href = url
  link.download = `carre-board-layouts-${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}.json`
  document.body.appendChild(link)
  link.click()
  link.remove()
  window.setTimeout(() => URL.revokeObjectURL(url), 1000)
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape') emit('close')
}

watch(
  () => props.open,
  (open) => {
    if (open) {
      error.value = ''
      window.addEventListener('keydown', onKeydown, true)
    } else {
      window.removeEventListener('keydown', onKeydown, true)
    }
  },
  { immediate: true }
)

onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown, true))
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="tpl-overlay" @pointerdown.self="emit('close')">
      <div class="tpl-dialog" role="dialog" aria-label="版面模板" @pointerdown.stop>
        <header class="tpl-head">
          <div>
            <strong>版面模板</strong>
            <span>当前视图：{{ viewTitle }} · 模板可套用到任一图纸视图，按编号匹配元件</span>
          </div>
          <button type="button" class="tpl-close" title="关闭" @click="emit('close')">×</button>
        </header>

        <section class="tpl-save">
          <input
            v-model="name"
            type="text"
            maxlength="40"
            placeholder="模板名称，例如：标准右风道"
            @keydown.enter="submitSave"
          />
          <button type="button" class="tpl-btn primary" @click="submitSave">保存当前版面</button>
        </section>

        <div v-if="error" class="tpl-error">{{ error }}</div>

        <section class="tpl-list">
          <div v-if="visibleTemplates.length === 0" class="tpl-empty">还没有版面模板，先给当前版面起个名字保存</div>
          <div v-for="item in visibleTemplates" :key="item.id" class="tpl-row">
            <div class="tpl-info">
              <strong>{{ item.name }}</strong>
              <span>{{ boardViewLabel(item.view) }}模板 · {{ item.entries.length }} 个元件 · {{ fmtDate(item.savedAt) || '手工导入' }}</span>
            </div>
            <button type="button" class="tpl-btn primary" @click="emit('apply', item.id)">套用</button>
            <button type="button" class="tpl-btn danger" @click="emit('remove', item.id)">删除</button>
          </div>
        </section>

        <footer class="tpl-foot">
          <button type="button" class="tpl-btn" @click="fileInput?.click()">导入 JSON</button>
          <button type="button" class="tpl-btn" :disabled="templates.length === 0" @click="exportJson">导出全部 JSON</button>
          <input ref="fileInput" type="file" accept=".json,application/json" hidden @change="onFileChange" />
          <span class="tpl-note">所有视图的模板都会列在这里，可直接套用到当前视图</span>
        </footer>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.tpl-overlay {
  position: fixed;
  inset: 0;
  z-index: 3200;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(12, 18, 28, 0.35);
}
.tpl-dialog {
  width: min(540px, calc(100vw - 36px));
  max-height: min(620px, calc(100vh - 48px));
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 14px;
  border: 1px solid var(--border, #d0d7e2);
  border-radius: var(--radius-panel);
  background: var(--panel, #fff);
  color: var(--text, #1c2430);
  box-shadow: var(--shadow-lg);
  font-size: var(--font-size-sm);
}
.tpl-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}
.tpl-head > div {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.tpl-head strong {
  font-size: var(--font-size-lg);
}
.tpl-head span {
  color: var(--muted, #7a8599);
  font-size: var(--font-size-xs);
}
.tpl-close {
  border: 0;
  background: transparent;
  color: var(--muted, #7a8599);
  font-size: var(--font-size-2xl);
  line-height: 1;
  cursor: pointer;
}
.tpl-save {
  display: flex;
  gap: 8px;
}
.tpl-save input {
  flex: 1 1 auto;
  min-width: 0;
  height: 29px;
  padding: 0 9px;
  border: 1px solid var(--border, #d0d7e2);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle, #f6f8fb);
  color: var(--text, #1c2430);
  font-size: var(--font-size-sm);
  font-family: inherit;
  outline: none;
}
.tpl-save input:focus {
  border-color: var(--accent, #4a69bd);
}
.tpl-error {
  padding: 5px 8px;
  border-radius: var(--radius-control);
  background: color-mix(in srgb, #c0392b 12%, transparent);
  color: #c0392b;
  font-size: var(--font-size-xs);
}
.tpl-list {
  flex: 1 1 auto;
  min-height: 120px;
  max-height: 360px;
  overflow: auto;
  border: 1px solid var(--border, #d0d7e2);
  border-radius: var(--radius-panel);
  padding: 4px;
}
.tpl-empty {
  padding: 30px 10px;
  text-align: center;
  color: var(--muted, #7a8599);
}
.tpl-row {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 6px 7px;
  border-radius: var(--radius-control);
}
.tpl-row:hover {
  background: var(--color-surface-subtle, #f6f8fb);
}
.tpl-info {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.tpl-info strong {
  font-size: var(--font-size-sm);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.tpl-info span {
  color: var(--muted, #7a8599);
  font-size: var(--font-size-2xs);
}
.tpl-foot {
  display: flex;
  align-items: center;
  gap: 7px;
  flex-wrap: wrap;
}
.tpl-note {
  margin-left: auto;
  color: var(--muted, #7a8599);
  font-size: var(--font-size-2xs);
}
.tpl-btn {
  height: 27px;
  padding: 0 9px;
  border: 1px solid var(--border, #d0d7e2);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle, #f6f8fb);
  color: var(--text, #1c2430);
  font-size: var(--font-size-xs);
  font-family: inherit;
  cursor: pointer;
  white-space: nowrap;
}
.tpl-btn:hover:not(:disabled) {
  border-color: var(--accent, #4a69bd);
  color: var(--accent, #4a69bd);
}
.tpl-btn.primary {
  border-color: var(--accent, #4a69bd);
  background: var(--accent, #4a69bd);
  color: #fff;
}
.tpl-btn.primary:hover:not(:disabled) {
  color: #fff;
  filter: brightness(1.06);
}
.tpl-btn.danger {
  color: #c0392b;
}
.tpl-btn.danger:hover:not(:disabled) {
  border-color: #c0392b;
  color: #c0392b;
}
.tpl-btn:disabled {
  opacity: 0.45;
  cursor: default;
}
</style>