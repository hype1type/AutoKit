<script setup lang="ts">
/** 目录右栏：编号详情（阶段 1 是纯文本；图片三栏在阶段 2 接进来）。 */
import { computed } from 'vue'

import type { CatalogDetail } from '../../api/catalog'

const props = defineProps<{
  detail: CatalogDetail | null
  slotNames: string[]
  loading: boolean
}>()

const segments = computed(() => {
  const map = props.detail?.spec?.segments ?? {}
  return Object.entries(map)
})

const specKind = computed(() => {
  const status = props.detail?.spec?.checkStatus ?? ''
  if (!status) return ''
  if (status === '符合') return 'ok'
  return 'warn'
})
</script>

<template>
  <div class="detail">
    <div v-if="loading" class="placeholder hint">读取中…</div>
    <div v-else-if="!detail" class="placeholder hint">从左边的目录里挑一个编号</div>
    <template v-else>
      <div class="title-row">
        <h2 class="code mono">{{ detail.row.code }}</h2>
        <span class="name">{{ detail.row.name }}</span>
        <span v-if="detail.row.page > 0" class="badge">页次 {{ detail.row.page }}</span>
        <span class="badge ghost">分组 {{ detail.row.group }}</span>
      </div>

      <div class="fields">
        <div class="field">
          <span class="label">采用标准</span>
          <span class="value selectable">{{ detail.row.standard || '—' }}</span>
        </div>
        <div class="field">
          <span class="label">备注</span>
          <span class="value selectable">{{ detail.row.remark || '—' }}</span>
        </div>
      </div>

      <section class="block">
        <h3>挂图状态</h3>
        <div class="slots">
          <div v-for="(slot, i) in slotNames" :key="slot" class="slot" :class="{ on: detail.hasFile[i] }">
            <span class="slot-name">{{ slot }}</span>
            <span class="slot-state">{{ detail.hasFile[i] ? '已挂图' : '缺图' }}</span>
            <span v-if="detail.sources[slot] && detail.sources[slot] !== detail.row.code" class="slot-from">
              借用 {{ detail.sources[slot] }}
            </span>
          </div>
        </div>
      </section>

      <section class="block">
        <h3>规格</h3>
        <div v-if="!detail.spec" class="hint">这个编号没有可用的规格视图（core 只在带尺寸代号的完整编号上给出规格）</div>
        <template v-else>
          <div class="spec-head">
            <span class="badge ghost mono">{{ detail.spec.partKey }}</span>
            <span v-if="detail.spec.sizeCode" class="badge ghost mono">规格 {{ detail.spec.sizeCode }}</span>
            <span v-if="detail.spec.checkStatus" class="badge" :class="specKind">
              {{ detail.spec.checkStatus }}
            </span>
            <span v-if="!detail.spec.found" class="badge warn">未找到规格行</span>
          </div>
          <div v-if="segments.length" class="segments">
            <span v-for="[key, value] in segments" :key="key" class="segment">
              <i>{{ key }}</i>{{ value }}
            </span>
          </div>
          <p v-if="detail.spec.summary" class="summary selectable">{{ detail.spec.summary }}</p>
          <p v-if="detail.spec.checkText" class="check selectable">{{ detail.spec.checkText }}</p>
        </template>
      </section>
    </template>
  </div>
</template>

<style scoped>
.detail {
  flex: 1;
  min-width: 0;
  overflow: auto;
  padding: 14px 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.placeholder {
  margin: auto;
}

.title-row {
  display: flex;
  align-items: baseline;
  gap: 10px;
  flex-wrap: wrap;
}

.code {
  margin: 0;
  font-size: 20px;
  letter-spacing: 0.5px;
  color: var(--accent-deep);
}

.name {
  font-size: 14px;
  font-weight: 600;
}

.badge {
  font-size: 11px;
  padding: 1px 7px;
  border-radius: 10px;
  background: var(--accent-soft);
  color: var(--accent-deep);
  border: 1px solid transparent;
}

.badge.ghost {
  background: transparent;
  border-color: var(--border);
  color: var(--muted);
}

.badge.ok {
  background: var(--card-bg-marked);
  color: var(--spec-ok);
}

.badge.warn {
  background: var(--card-bg-warn);
  color: var(--spec-attention);
}

.fields {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.field {
  display: flex;
  gap: 10px;
  font-size: 13px;
}

.field .label {
  width: 72px;
  flex: none;
  color: var(--muted);
}

.field .value {
  flex: 1;
  word-break: break-all;
}

.block {
  border-top: 1px solid var(--border);
  padding-top: 10px;
}

.block h3 {
  margin: 0 0 8px;
  font-size: 12px;
  color: var(--muted);
  font-weight: 600;
}

.slots {
  display: flex;
  gap: 10px;
  flex-wrap: wrap;
}

.slot {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 6px 10px;
  border: 1px dashed var(--border);
  border-radius: var(--radius-sm);
  min-width: 110px;
  font-size: 11px;
  color: var(--muted);
}

.slot.on {
  border-style: solid;
  border-color: var(--card-marked);
  background: var(--card-bg-marked);
}

.slot-name {
  font-size: 12px;
  font-weight: 600;
  color: var(--text);
}

.slot-state {
  font-size: 11px;
}

.slot-from {
  font-size: 10px;
  color: var(--accent-deep);
}

.spec-head {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
  margin-bottom: 8px;
}

.segments {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
  margin-bottom: 8px;
}

.segment {
  font-size: 12px;
  padding: 1px 8px;
  border-radius: var(--radius-sm);
  background: var(--sheet-bg);
  border: 1px solid var(--border);
}

.segment i {
  font-style: normal;
  color: var(--muted);
  margin-right: 4px;
}

.summary,
.check {
  margin: 4px 0;
  font-size: 12px;
  line-height: 1.6;
}

.check {
  color: var(--spec-attention);
}
</style>
