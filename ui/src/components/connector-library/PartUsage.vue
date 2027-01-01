<script setup lang="ts">
/**
 * 物料使用关系：护套看谁直接点用了它，端子/防水栓/盲堵看 BOM 推导用到了哪些线束。
 *
 * 只展示后端算好的结果（`part_usage`），前端不重新推导 BOM。
 */
import { computed } from 'vue'

import type { PartUsageDoc, PartUsageRow } from '../../api/connectorLibrary'
import { usageSummary } from '../../ui/partUsage'

const props = defineProps<{
  usage: PartUsageDoc | null
  loading: boolean
  error: string
  kind: string
}>()

const rows = computed<PartUsageRow[]>(() => {
  const doc = props.usage
  if (!doc) return []
  return [...doc.direct, ...doc.derived]
})

const summary = computed(() => usageSummary(props.usage))
</script>

<template>
  <section class="usage">
    <div class="usage-head">
      <b>使用关系</b>
      <span v-if="summary" class="usage-count">{{ summary }}</span>
    </div>

    <div v-if="loading" class="usage-empty">正在读取当前项目的引用…</div>
    <div v-else-if="error" class="usage-empty bad" :title="error">{{ error }}</div>
    <div v-else-if="!rows.length" class="usage-empty">
      当前项目的线束里还没有引用这条{{ kind || '物料' }}（只统计已保存的数据）
    </div>
    <div v-else class="usage-list">
      <div v-for="row in rows" :key="`${row.role}-${row.harness}-${row.place}-${row.detail}`" class="usage-row">
        <span class="role" :class="{ derived: row.role !== '直接引用' }">{{ row.role }}</span>
        <span class="usage-text">
          <b class="mono">{{ row.place }}</b>
          <span>{{ row.detail }}</span>
        </span>
        <span v-if="row.qty > 1 || row.role === 'BOM 推导'" class="qty">×{{ row.qty }}</span>
      </div>
    </div>
    <p v-for="(note, idx) in usage?.notes ?? []" :key="idx" class="usage-note">{{ note }}</p>
  </section>
</template>

<style scoped>
.usage {
  margin-top: 10px;
  padding: 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius-panel);
  background: var(--panel-2);
}

.usage-head {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 8px;
  flex-wrap: wrap;
}

.usage-head b {
  font-size: var(--font-size-sm);
  font-weight: 650;
  color: var(--text);
}

.usage-count {
  margin-left: auto;
  font-family: var(--font-mono);
  font-size: var(--font-size-2xs);
  color: var(--hint-text, var(--muted));
}

.usage-empty {
  padding: 12px 8px;
  border: 1px dashed var(--border);
  border-radius: var(--radius-control);
  text-align: center;
  font-size: var(--font-size-xs);
  line-height: 1.6;
  color: var(--hint-text, var(--muted));
  word-break: break-word;
}

.usage-empty.bad {
  border-color: color-mix(in srgb, var(--card-warn) 45%, var(--border));
  color: var(--card-warn);
}

.usage-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-height: 176px;
  overflow: auto;
}

.usage-row {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  padding: 5px 7px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
}

.role {
  flex: none;
  padding: 1px 5px;
  border-radius: var(--radius-micro);
  background: var(--accent-soft);
  color: var(--accent-deep, var(--accent));
  font-size: var(--font-size-2xs);
  font-weight: 650;
  white-space: nowrap;
}

.role.derived {
  background: var(--panel-2);
  color: var(--muted);
}

.usage-text {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.usage-text b {
  font-size: var(--font-size-xs);
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.usage-text span {
  font-size: var(--font-size-2xs);
  color: var(--hint-text, var(--muted));
  line-height: 1.4;
  word-break: break-word;
}

.qty {
  margin-left: auto;
  flex: none;
  font-family: var(--font-mono);
  font-size: var(--font-size-2xs);
  color: var(--muted);
}

.usage-note {
  margin: 6px 0 0;
  font-size: var(--font-size-2xs);
  line-height: 1.5;
  color: var(--hint-text, var(--muted));
  word-break: break-word;
}
</style>
