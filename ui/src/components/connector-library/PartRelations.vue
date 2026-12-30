<script setup lang="ts">
/**
 * 接插件物料详情里的适配关系区。
 *
 * 护套看「能配哪些端子 / 防水栓 / 盲堵」（三个分页），其余类别看「能装进哪些护套」。
 * 关系列表只展示 + emit select，点一条就切到那一条（切换由视图做，先过未保存确认）。
 */
import { computed, ref, watch } from 'vue'

import type { PartRow } from '../../api/connectorLibrary'
import { partSummary } from '../../ui/connectorLibraryForm'
import PartGlyph from './PartGlyph.vue'

const props = defineProps<{
  kind: string
  code: string
  mates: Record<string, PartRow[]>
  hosts: PartRow[]
}>()

const emit = defineEmits<{
  select: [code: string]
}>()

const MATE_TABS = ['端子', '防水栓', '盲堵'] as const
const tab = ref<(typeof MATE_TABS)[number]>('端子')

watch(
  () => props.kind,
  () => {
    tab.value = '端子'
  }
)

const isShield = computed(() => props.kind === '护套')

const currentList = computed<PartRow[]>(() => {
  if (!isShield.value) return props.hosts
  return props.mates[tab.value] ?? []
})

const emptyText = computed(() => {
  if (isShield.value) return `还没有适配的${tab.value}，去「${tab.value}」里把这条护套加进适配名单`
  return '暂时没有能装进它的护套'
})

function countOf(kind: string): number {
  return props.mates[kind]?.length ?? 0
}
</script>

<template>
  <section class="relations">
    <div class="rel-head">
      <b>{{ isShield ? '适配端子 / 配件' : '能装进这些护套' }}</b>
      <span class="rel-count">{{ currentList.length }} 条</span>
    </div>

    <div v-if="isShield" class="tabs">
      <button
        v-for="name in MATE_TABS"
        :key="name"
        type="button"
        class="tab"
        :class="{ on: tab === name }"
        @click="tab = name"
      >
        {{ name }}
        <em>{{ countOf(name) }}</em>
      </button>
    </div>

    <div v-if="currentList.length" class="rel-list">
      <button
        v-for="item in currentList"
        :key="item.code"
        type="button"
        class="rel-row"
        :class="{ on: item.code === code }"
        @click="emit('select', item.code)"
      >
        <PartGlyph :kind="item.kind" :cavities="item.cavities" size="sm" />
        <span class="rel-text">
          <b class="mono">{{ item.code }}</b>
          <span>{{ item.name || partSummary(item) }}</span>
        </span>
        <span class="rel-arrow">→</span>
      </button>
    </div>
    <div v-else class="rel-empty">{{ emptyText }}</div>
  </section>
</template>

<style scoped>
.relations {
  border: 1px solid var(--border);
  border-radius: var(--radius-panel);
  background: var(--panel-2);
  padding: 10px;
}

.rel-head {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 8px;
}

.rel-head b {
  font-size: var(--font-size-sm);
  font-weight: 650;
  color: var(--text);
}

.rel-count {
  margin-left: auto;
  font-family: var(--font-mono);
  font-size: var(--font-size-2xs);
  color: var(--hint-text, var(--muted));
}

.tabs {
  display: flex;
  gap: 4px;
  padding: 3px;
  margin-bottom: 8px;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
}

.tab {
  flex: 1;
  min-width: 0;
  height: 25px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--muted);
  font: inherit;
  font-size: var(--font-size-xs);
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 3px;
  white-space: nowrap;
}

.tab:hover {
  color: var(--text);
}

.tab.on {
  background: var(--panel-2);
  color: var(--accent-deep, var(--accent));
  font-weight: 650;
  box-shadow: var(--shadow-sm);
}

.tab em {
  font-style: normal;
  font-family: var(--font-mono);
  font-size: 9.5px;
  opacity: 0.75;
}

.rel-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-height: 196px;
  overflow: auto;
}

.rel-row {
  display: flex;
  align-items: center;
  gap: 7px;
  width: 100%;
  padding: 5px 7px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  text-align: left;
  font: inherit;
  cursor: pointer;
  transition: border-color var(--transition-fast), background var(--transition-fast);
}

.rel-row:hover {
  border-color: var(--accent-border, var(--border-strong, var(--line-strong)));
  background: color-mix(in srgb, var(--accent-soft) 20%, var(--panel));
}

.rel-row.on {
  border-color: var(--accent);
}

.rel-text {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.rel-text b {
  font-size: var(--font-size-xs);
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.rel-text span {
  font-size: var(--font-size-2xs);
  color: var(--hint-text, var(--muted));
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.rel-arrow {
  margin-left: auto;
  flex: none;
  font-size: var(--font-size-xs);
  color: var(--hint-text, var(--muted));
}

.rel-empty {
  padding: 16px 8px;
  border: 1px dashed var(--border);
  border-radius: var(--radius-control);
  text-align: center;
  font-size: var(--font-size-xs);
  line-height: 1.6;
  color: var(--hint-text, var(--muted));
}
</style>