<script setup lang="ts">
/** 原理图绘制左栏：图纸列表 + 可拖放 / 点击放置的符号库。 */
import { computed, ref } from 'vue'
import type { SchematicPageSummary } from '../../api/schematicEditor'
import { symbolKind } from '../../ui/schematicEditorModel'
import type { SymbolDef } from '../../ui/symbolLibrary'

const props = defineProps<{
  symbols: SymbolDef[]
  pages: SchematicPageSummary[]
  currentId: string
  mobile?: boolean
}>()

const emit = defineEmits<{
  'pick-page': [id: string]
  'new-page': []
  'delete-page': [id: string]
  'place-symbol': [symbolId: string]
  'drag-symbol': [symbolId: string]
}>()

const query = ref('')

const filtered = computed(() => {
  const q = query.value.trim().toLowerCase()
  return props.symbols
    .filter((item) => item.status !== '已停用' && item.category !== '图纸辅助')
    .filter((item) => {
      if (!q) return true
      const text = [item.name, item.en, item.id, item.category, symbolKind(item), ...(item.keywords ?? [])]
        .join(' ')
        .toLowerCase()
      return text.includes(q)
    })
    .slice(0, 80)
})

function dragStart(event: DragEvent, id: string): void {
  event.dataTransfer?.setData('text/plain', id)
  if (event.dataTransfer) event.dataTransfer.effectAllowed = 'copy'
  emit('drag-symbol', id)
}
</script>

<template>
  <aside class="ed-left" :class="{ mobile }">
    <section class="block">
      <header class="block-head">
        <b>绘制图纸</b>
        <button type="button" class="mini-btn primary" @click="emit('new-page')">＋ 新建</button>
      </header>
      <div class="page-list">
        <div
          v-for="item in pages"
          :key="item.id"
          class="page-item"
          :class="{ active: item.id === currentId }"
          role="button"
          tabindex="0"
          @click="emit('pick-page', item.id)"
          @keydown.enter="emit('pick-page', item.id)"
        >
          <span class="page-name">{{ item.name }}</span>
          <span class="page-meta">
            {{ item.paper === 'A3-portrait' ? 'A3 竖' : 'A3 横' }} · {{ item.nodeCount }} 符号 · {{ item.wireCount }} 线
            <em v-if="item.bound">已绑定</em>
          </span>
          <button
            type="button"
            class="icon-btn"
            title="删除图纸"
            @click.stop="emit('delete-page', item.id)"
          >×</button>
        </div>
        <p v-if="!pages.length" class="hint">还没有图纸，点「新建」开始画第一张 A3 原理图。</p>
      </div>
    </section>

    <section class="block grow">
      <header class="block-head">
        <b>符号库</b>
        <input v-model="query" class="search" type="search" placeholder="搜索符号 / 类别" />
      </header>
      <p class="hint">点一下放到画布中央，或拖到画布指定位置。</p>
      <div class="symbol-grid">
        <button
          v-for="item in filtered"
          :key="item.id"
          type="button"
          class="symbol-item"
          draggable="true"
          :title="`${item.name}（${item.category}）`"
          @dragstart="dragStart($event, item.id)"
          @click="emit('place-symbol', item.id)"
        >
          <svg class="thumb" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">
            <g v-html="item.svg || ''"></g>
          </svg>
          <span class="sym-name">{{ item.name }}</span>
          <span class="sym-cat">{{ item.category }}</span>
        </button>
        <p v-if="!filtered.length" class="hint">没有匹配的符号。</p>
      </div>
    </section>
  </aside>
</template>

<style scoped>
.ed-left {
  display: flex;
  flex-direction: column;
  width: 228px;
  flex: 0 0 228px;
  min-height: 0;
  border-right: 1px solid var(--border, #d6dce6);
  background: var(--panel, #fff);
  overflow: hidden;
}
.ed-left.mobile {
  width: 100%;
  flex: 1 1 auto;
  border-right: 0;
}
.block {
  display: flex;
  flex-direction: column;
  min-height: 0;
  padding: 10px;
  border-bottom: 1px solid var(--border, #d6dce6);
}
.block.grow {
  flex: 1 1 auto;
  border-bottom: 0;
}
.block-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 6px;
  font-size: 13px;
}
.search {
  width: 122px;
  height: 26px;
  padding: 0 7px;
  border: 1px solid var(--border, #d6dce6);
  border-radius: 6px;
  background: #fff;
  color: var(--text, #1f2937);
  font: inherit;
  font-size: 12px;
}
.page-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-height: 178px;
  overflow-y: auto;
}
.page-item {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 7px 26px 7px 8px;
  border: 1px solid transparent;
  border-radius: 7px;
  cursor: pointer;
}
.page-item:hover {
  background: var(--panel-alt, #f4f6fa);
}
.page-item.active {
  border-color: var(--accent, #3b6ea5);
  background: #eef4fb;
}
.page-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12.5px;
  font-weight: 600;
}
.page-meta {
  font-size: 10.5px;
  color: var(--muted, #6b7280);
}
.page-meta em {
  margin-left: 4px;
  color: #2f7d4f;
  font-style: normal;
}
.icon-btn {
  position: absolute;
  top: 5px;
  right: 4px;
  width: 20px;
  height: 20px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--muted, #6b7280);
  cursor: pointer;
}
.icon-btn:hover {
  background: #fee2e2;
  color: #b91c1c;
}
.mini-btn {
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--border, #d6dce6);
  border-radius: 6px;
  background: #fff;
  color: var(--text, #1f2937);
  font: inherit;
  font-size: 11.5px;
  cursor: pointer;
}
.mini-btn.primary {
  border-color: var(--accent, #3b6ea5);
  color: var(--accent, #3b6ea5);
}
.hint {
  margin: 0 0 6px;
  font-size: 11px;
  line-height: 1.45;
  color: var(--muted, #6b7280);
}
.symbol-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 6px;
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  align-content: start;
  padding-right: 2px;
}
.symbol-item {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  padding: 7px 4px 6px;
  border: 1px solid var(--border, #d6dce6);
  border-radius: 8px;
  background: #fff;
  color: var(--text, #1f2937);
  font: inherit;
  cursor: grab;
}
.symbol-item:hover {
  border-color: var(--accent, #3b6ea5);
  background: #f5f9ff;
}
.thumb {
  width: 30px;
  height: 30px;
  color: #1f2937;
}
.sym-name {
  width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
  font-weight: 600;
}
.sym-cat {
  font-size: 9.5px;
  color: var(--muted, #6b7280);
}
</style>