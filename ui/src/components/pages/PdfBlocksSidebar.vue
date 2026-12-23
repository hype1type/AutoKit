<script setup lang="ts">
/**
 * PDF 预览左侧「版面大纲」（方案 B）。
 *
 * 只做一件事：按模板分节列出当前页全部可上纸的块，勾选 = 该块**这一次**不上纸。
 * 勾选变化只往上抛 `update:hiddenKeys`，纸面由 `usePagePdf` 重铺；不写模板、不落盘。
 * 过滤标签、分节、旧规则一键隐藏都是这一屏的视图状态，放在组件内，退出预览即清空。
 */
import { computed, ref } from 'vue'

import type { BlockDef } from '../../api/pages'
import { buildEntrySections } from '../../ui/entrySections'
import { legacyHiddenKeys, outlineBlocks } from '../../ui/printSheet'

type Filter = 'all' | 'visible' | 'hidden'

const props = defineProps<{
  blocks: BlockDef[]
  pageTitle: string
  /** 勾了「不上纸」的块键（只含本次预览里有效的键）。 */
  hiddenKeys: string[]
}>()

const emit = defineEmits<{
  (e: 'update:hiddenKeys', keys: string[]): void
  (e: 'collapse'): void
}>()

const KIND_META: Record<string, { cat: 'input' | 'compound' | 'action' | 'layout'; icon: string }> = {
  文字: { cat: 'input', icon: 'T' },
  长文本: { cat: 'input', icon: '¶' },
  数值: { cat: 'input', icon: '#' },
  日期: { cat: 'input', icon: '◷' },
  下拉: { cat: 'input', icon: '▾' },
  链接: { cat: 'input', icon: '↗' },
  标签: { cat: 'input', icon: '⌗' },
  标准件: { cat: 'input', icon: '⬡' },
  组合块: { cat: 'compound', icon: '◫' },
  表格: { cat: 'compound', icon: '▦' },
  图片: { cat: 'compound', icon: '▧' },
  附件: { cat: 'compound', icon: '⊕' },
  知识工程: { cat: 'compound', icon: '◈' },
  BOM清单: { cat: 'compound', icon: '☰' },
  三维线束: { cat: 'compound', icon: '⌁' },
  交叉引用: { cat: 'compound', icon: '⇄' },
  判断: { cat: 'action', icon: '✓' },
  复制: { cat: 'action', icon: '⧉' },
  脚本: { cat: 'action', icon: '▶' },
  CATIA宏: { cat: 'action', icon: '⚙' },
  小标题: { cat: 'layout', icon: 'H' },
  分隔线: { cat: 'layout', icon: '—' }
}

const filter = ref<Filter>('all')

const allBlocks = computed(() => outlineBlocks(props.blocks))
const allKeys = computed(() => new Set(allBlocks.value.map((block) => block.键)))
const hiddenSet = computed(() => {
  // 只认侧边栏里列出来的块；外部传进来的脏键不参与计数
  return new Set(props.hiddenKeys.filter((key) => allKeys.value.has(key)))
})
const visibleCount = computed(() => allBlocks.value.length - hiddenSet.value.size)
const hiddenCount = computed(() => hiddenSet.value.size)
const legacyKeys = computed(() => Array.from(new Set(legacyHiddenKeys(props.blocks))))

const sections = computed(() =>
  buildEntrySections(allBlocks.value).map((section, index) => ({
    ...section,
    no: String(index + 1).padStart(2, '0')
  }))
)

function matches(block: BlockDef): boolean {
  const off = hiddenSet.value.has(block.键)
  if (filter.value === 'hidden') return off
  if (filter.value === 'visible') return !off
  return true
}

const groups = computed(() =>
  sections.value
    .map((section) => ({
      ...section,
      items: section.blocks.filter(matches)
    }))
    .filter((section) => section.items.length > 0)
)

const emptyText = computed(() => {
  if (allBlocks.value.length === 0) return '这一页的模板里还没有可上纸的字段'
  if (filter.value === 'hidden') return '还没有勾选任何块，切回「全部」可继续选择'
  if (filter.value === 'visible') return '所有块都已设为不上纸'
  return '没有可显示的块'
})

function labelOf(block: BlockDef): string {
  return block.显示名?.trim() || block.键 || '未命名块'
}

function metaOf(kind: string) {
  return KIND_META[kind] ?? { cat: 'input' as const, icon: '·' }
}

function hiddenIn(blocks: BlockDef[]): number {
  return blocks.filter((block) => hiddenSet.value.has(block.键)).length
}

function toggle(key: string, event: Event) {
  const checked = (event.target as HTMLInputElement).checked
  const next = new Set(hiddenSet.value)
  if (checked) next.add(key)
  else next.delete(key)
  emit('update:hiddenKeys', Array.from(next))
}

function showAll() {
  if (hiddenCount.value === 0) return
  emit('update:hiddenKeys', [])
}

function hideLegacy() {
  if (legacyKeys.value.length === 0) return
  emit('update:hiddenKeys', legacyKeys.value)
}
</script>

<template>
  <aside class="print-side" aria-label="PDF 不上纸设置">
    <div class="side-head">
      <div class="sh-top">
        <div class="sh-title">
          <div class="side-kicker">CURRENT PAGE</div>
          <h2>PDF 版面大纲</h2>
        </div>
        <button class="icon-btn" type="button" title="收起侧边栏" aria-label="收起侧边栏" @click="$emit('collapse')">
          ‹
        </button>
      </div>

      <div class="page-chip" :title="pageTitle || '未命名页'">
        <span class="pc-dot" />
        <span>当前页</span>
        <b>{{ pageTitle || '未命名页' }}</b>
      </div>

      <div class="stat-cards">
        <div class="stat-card ok">
          <small>上纸</small>
          <b>{{ visibleCount }}</b><span>/ {{ allBlocks.length }} 块</span>
        </div>
        <div class="stat-card warn">
          <small>不上纸</small>
          <b>{{ hiddenCount }}</b><span>块</span>
        </div>
      </div>

      <div class="filter-tabs" role="tablist" aria-label="筛选块">
        <button
          type="button"
          role="tab"
          :class="{ on: filter === 'all' }"
          :aria-selected="filter === 'all'"
          @click="filter = 'all'"
        >
          全部<em>{{ allBlocks.length }}</em>
        </button>
        <button
          type="button"
          role="tab"
          :class="{ on: filter === 'visible' }"
          :aria-selected="filter === 'visible'"
          @click="filter = 'visible'"
        >
          上纸<em>{{ visibleCount }}</em>
        </button>
        <button
          type="button"
          role="tab"
          :class="{ on: filter === 'hidden' }"
          :aria-selected="filter === 'hidden'"
          @click="filter = 'hidden'"
        >
          不上纸<em>{{ hiddenCount }}</em>
        </button>
      </div>
    </div>

    <div class="side-list">
      <div v-if="groups.length === 0" class="empty-hint">{{ emptyText }}</div>
      <div v-for="section in groups" :key="section.key" class="grp">
        <div class="grp-head">
          <span class="grp-no">{{ section.no }}</span>
          <b>{{ section.title }}</b>
          <span class="grp-count">{{ hiddenIn(section.blocks) }} / {{ section.blocks.length }} 不上纸</span>
        </div>
        <label
          v-for="block in section.items"
          :key="block.键"
          class="row"
          :class="{ hidden: hiddenSet.has(block.键) }"
        >
          <input
            class="cbx"
            type="checkbox"
            :checked="hiddenSet.has(block.键)"
            :aria-label="`不上纸：${labelOf(block)}`"
            @change="toggle(block.键, $event)"
          />
          <span class="row-ico" :data-cat="metaOf(block.类型).cat">{{ metaOf(block.类型).icon }}</span>
          <span class="row-txt">
            <span class="row-label" :title="labelOf(block)">{{ labelOf(block) }}</span>
            <span class="row-kind">{{ block.类型 }}</span>
          </span>
          <span v-if="hiddenSet.has(block.键)" class="off-tag">不上纸</span>
        </label>
      </div>
    </div>

    <div class="side-actions">
      <button class="mini-btn" type="button" :disabled="hiddenCount === 0" @click="showAll">
        全部上纸
      </button>
      <button
        class="mini-btn"
        type="button"
        title="隐藏图片 / 附件 / 脚本 / CATIA 宏"
        :disabled="legacyKeys.length === 0"
        @click="hideLegacy"
      >
        按旧规则隐藏 {{ legacyKeys.length }} 项
      </button>
    </div>
    <div class="side-foot">
      <span class="foot-dot" />
      勾选左侧复选框 = 该块不上纸 · 仅本次导出
    </div>
  </aside>
</template>

<style scoped src="./PdfBlocksSidebar.css"></style>

