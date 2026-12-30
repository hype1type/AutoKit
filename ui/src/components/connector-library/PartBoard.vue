<script setup lang="ts">
/**
 * 接插件库中间卡片墙（方案 B）。
 *
 * 纯展示 + emit select：卡片上的图形只认 `kind` 和 `cavities`，规格摘要复用
 * `connectorLibraryForm` 的 `partSummary`，前端不另算适配关系（那在后端算）。
 */
import type { PartRow } from '../../api/connectorLibrary'
import { kindChipClass, partSummary } from '../../ui/connectorLibraryForm'
import PartGlyph from './PartGlyph.vue'

defineProps<{
  rows: PartRow[]
  active: string
  title: string
  subtitle: string
  emptyText: string
}>()

const emit = defineEmits<{
  select: [code: string]
}>()

function specChips(part: PartRow): string[] {
  return partSummary(part)
    .split(' · ')
    .filter(Boolean)
    .slice(0, 4)
}

function footText(part: PartRow): string {
  if (part.kind === '护套') return part.sealing || `${part.cavities ?? '—'} 孔`
  if (part.kind === '端子') return part.gender || '端子'
  return part.sealing || part.gender || part.series || '—'
}
</script>

<template>
  <section class="pane board">
    <div class="board-head">
      <b>{{ title }}</b>
      <span class="sub">{{ subtitle }}</span>
      <span class="fill" />
      <span class="sort-hint">按类别 / 系列展示</span>
    </div>
    <div v-if="rows.length" class="grid scroll">
      <article
        v-for="row in rows"
        :key="row.code"
        class="card"
        :class="{ active: row.code === active }"
        @click="emit('select', row.code)"
      >
        <div class="card-top">
          <PartGlyph :kind="row.kind" :cavities="row.cavities" />
          <div class="badges">
            <span class="group" :title="`分组：${row.group || '未分组'}`">{{ row.group || '未分组' }}</span>
            <span class="kind" :class="kindChipClass(row.kind)">{{ row.kind }}</span>
          </div>
        </div>
        <div class="card-text">
          <div class="code mono" :title="row.code">{{ row.code }}</div>
          <div class="name" :title="row.name">{{ row.name || '（无名）' }}</div>
        </div>
        <div class="specs">
          <span v-for="(item, at) in specChips(row)" :key="at" class="spec">{{ item }}</span>
        </div>
        <div class="card-foot">
          <span class="foot-left">{{ footText(row) }}</span>
          <span class="foot-right">详情 →</span>
        </div>
      </article>
    </div>
    <div v-else class="empty">
      <b>没有匹配的接插件物料</b>
      <span>{{ emptyText }}</span>
    </div>
  </section>
</template>

<style scoped>
.board {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  overflow: hidden;
}

.board-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 9px 12px 8px;
}

.board-head b {
  font-size: var(--font-size-sm);
  font-weight: 650;
  color: var(--text);
}

.board-head .sub {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-xs);
  color: var(--hint-text, var(--muted));
}

.fill {
  flex: 1;
}

.sort-hint {
  flex: none;
  padding: 1px 7px;
  border: 1px solid var(--border);
  border-radius: var(--radius-pill);
  background: var(--panel);
  color: var(--muted);
  font-size: var(--font-size-2xs);
  white-space: nowrap;
}

.grid {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 0 10px 12px;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(182px, 1fr));
  gap: 8px;
  align-content: start;
}

.card {
  border: 1px solid var(--border);
  border-radius: var(--radius-panel);
  background: var(--panel);
  padding: 9px;
  cursor: pointer;
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast), background var(--transition-fast), transform var(--transition-fast);
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.card:hover {
  border-color: var(--border-strong, var(--line-strong));
  box-shadow: var(--shadow-sm);
  transform: translateY(-1px);
}

.card.active {
  border-color: var(--accent);
  box-shadow: 0 0 0 2px var(--accent-soft);
  background: color-mix(in srgb, var(--accent-soft) 24%, var(--panel));
}

.card-top {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 5px;
}

.badges {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 3px;
  min-width: 0;
}

.group {
  max-width: 82px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  display: inline-flex;
  align-items: center;
  height: 18px;
  padding: 0 5px;
  border: 1px solid var(--border);
  border-radius: var(--radius-micro);
  background: var(--panel-2);
  color: var(--muted);
  font-size: 9.5px;
  font-weight: var(--font-weight-semibold);
}

.kind {
  flex: none;
  display: inline-flex;
  align-items: center;
  height: 19px;
  padding: 0 6px;
  border-radius: var(--radius-micro);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
}

.k-shield {
  background: var(--kind-shield-bg);
  color: var(--kind-shield-fg);
}

.k-term {
  background: var(--kind-term-bg);
  color: var(--kind-term-fg);
}

.k-seal {
  background: var(--kind-seal-bg);
  color: var(--kind-seal-fg);
}

.k-plug {
  background: var(--kind-plug-bg);
  color: var(--kind-plug-fg);
}

.card-text {
  min-width: 0;
}

.code {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
  line-height: 1.3;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.name {
  margin-top: 2px;
  font-size: var(--font-size-sm);
  line-height: 1.35;
  color: var(--text2, var(--text));
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.specs {
  display: flex;
  flex-wrap: wrap;
  gap: 3px;
  margin-top: 1px;
}

.spec {
  font-size: 9.5px;
  color: var(--muted);
  background: var(--panel-2);
  border: 1px solid var(--border);
  border-radius: var(--radius-micro);
  padding: 1px 5px;
  white-space: nowrap;
}

.card-foot {
  display: flex;
  align-items: center;
  gap: 5px;
  padding-top: 6px;
  border-top: 1px solid var(--border);
  font-size: var(--font-size-2xs);
  color: var(--hint-text, var(--muted));
}

.foot-left {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.foot-right {
  margin-left: auto;
  flex: none;
  color: var(--accent-deep, var(--accent));
  font-weight: var(--font-weight-semibold);
}

.empty {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 30px 16px;
  text-align: center;
  color: var(--hint-text, var(--muted));
  font-size: var(--font-size-sm);
  line-height: 1.6;
}

.empty b {
  font-size: var(--font-size-md);
  color: var(--text2, var(--text));
}
</style>