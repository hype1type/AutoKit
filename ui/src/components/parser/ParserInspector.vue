<!--
  标准件解析 · 右侧检查器：选中那一条的全部解析字段 / 状态 / 位置。

  纯展示 + 两个动作（目录打开 / 标记），不持状态 —— 选中谁由 `ParserView` 决定。
-->
<script setup lang="ts">
import { computed } from 'vue'

import type { TableRow } from '../../ui/parserTable'

const props = defineProps<{
  row: TableRow
  /** 在当前筛选结果里的位置（0 起）。 */
  pos: number
  total: number
}>()

const emit = defineEmits<{
  (e: 'mark', row: TableRow): void
  (e: 'catalog', row: TableRow): void
}>()

const stateText = computed(() =>
  props.row.mark === 'on' ? '已录入（本批）' : props.row.mark === 'hist' ? '历史已录' : '未录入'
)

const stateCls = computed(() => (props.row.mark === 'on' ? 'on' : props.row.mark === 'hist' ? 'hist' : ''))

const nameTitle = computed(() =>
  props.row.remark ? `${props.row.name} · ${props.row.remark}` : props.row.name
)

/** 错误行的原因：`rows` 里标签带「错误」的那一条（和 `parserTable.ts` 同一口径）。 */
const errorReason = computed(() => {
  for (const [label, value] of props.row.detail) {
    if (label.includes('错误')) return value.trim() || '—'
  }
  return '—'
})
</script>

<template>
  <aside class="c-insp">
    <div class="ci-scroll selectable">
      <div class="ci-head">
        <div class="ci-top">
          <span class="ci-code" :title="row.code">{{ row.code }}</span>
          <span v-if="row.tag" class="tag" :class="row.tag.cls">{{ row.tag.text }}</span>
        </div>
        <div class="ci-name" :class="{ err: row.isError }" :title="nameTitle">
          <span class="nm-t">{{ row.name }}</span>
          <span v-if="row.remark" class="ci-rm">· {{ row.remark }}</span>
        </div>
        <div class="ci-meta">
          <span class="state-pill" :class="stateCls"><i />{{ stateText }}</span>
          <span class="fill" />
          <span class="ci-pos">第 {{ pos + 1 }} 条 / {{ total }}</span>
        </div>
      </div>

      <div v-if="row.isError" class="ci-err">
        <b>错误原因</b><br />
        {{ errorReason }}
      </div>
      <template v-else>
        <div class="ci-sec-t">全部解析字段</div>
        <div class="ci-kv">
          <template v-for="([key, value], i) in row.detail" :key="`${i}-${key}`">
            <div class="k" :title="key">{{ key }}</div>
            <div class="v" :title="value">{{ value }}</div>
          </template>
        </div>
        <p v-if="row.detail.length === 0" class="ci-empty">这一条没有解析字段</p>
      </template>
    </div>

    <div class="ci-foot">
      <el-button size="small" @click="emit('catalog', row)">在标准件目录打开</el-button>
      <el-button size="small" type="primary" :disabled="row.isError" @click="emit('mark', row)">
        {{ row.mark === 'on' ? '取消标记' : '标记已录入' }}
      </el-button>
    </div>
  </aside>
</template>

<style scoped src="./parserMarks.css"></style>
<style scoped>
.c-insp {
  width: 306px;
  flex: none;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface-subtle);
  border-left: 1px solid var(--color-border-subtle);
}

.ci-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 12px 14px;
  user-select: text;
  -webkit-user-select: text;
  -webkit-touch-callout: default;
  display: flex;
  flex-direction: column;
  gap: 11px;
}

.ci-head {
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding-bottom: 10px;
  border-bottom: 1px solid var(--color-border-subtle);
}

.ci-top {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.ci-code {
  flex: 1;
  min-width: 0;
  font-family: var(--font-mono);
  font-size: var(--font-size-xl);
  font-weight: var(--font-weight-bold);
  line-height: 1.2;
  color: var(--color-text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ci-name {
  display: flex;
  gap: 6px;
  min-width: 0;
  font-size: var(--font-size-md);
  color: var(--color-text-secondary);
  line-height: 1.5;
  overflow: hidden;
  white-space: nowrap;
}

.ci-name .nm-t {
  flex: 0 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ci-name.err {
  color: var(--card-error);
}

.ci-name .ci-rm {
  flex: 0 3 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--color-text-faint);
  font-size: var(--font-size-sm);
}

.ci-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.ci-pos {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.state-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 20px;
  padding: 0 8px;
  border-radius: var(--radius-pill);
  font-size: var(--font-size-xs);
  white-space: nowrap;
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
}

.state-pill i {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}

.state-pill.on {
  background: var(--color-success-soft);
  color: var(--color-success);
}

.state-pill.hist {
  background: transparent;
  box-shadow: inset 0 0 0 1px var(--color-border);
  color: var(--color-success);
}

.ci-sec-t {
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  letter-spacing: 0.4px;
  color: var(--color-text-faint);
  margin-bottom: -5px;
}

/* 键值表：标签 88px 固定，值一列 —— 放不下就省略号，完整值看悬停 */
.ci-kv {
  display: grid;
  grid-template-columns: 88px minmax(0, 1fr);
  gap: 4px 10px;
  font-size: var(--font-size-sm);
  line-height: 1.65;
}

.ci-kv .k {
  color: var(--color-text-muted);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.ci-kv .v {
  color: var(--color-text);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.ci-err {
  padding: 8px 10px;
  border-radius: var(--radius-control);
  background: var(--card-bg-error);
  color: var(--card-error);
  border: 1px solid var(--color-border-subtle);
  font-size: var(--font-size-sm);
  line-height: 1.6;
  word-break: break-word;
}

.ci-err b {
  font-weight: var(--font-weight-semibold);
}

.ci-empty {
  margin: 0;
  font-size: var(--font-size-sm);
  color: var(--color-text-faint);
}

.ci-foot {
  flex: none;
  display: flex;
  gap: 6px;
  padding: 9px 12px 11px;
  border-top: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.ci-foot :deep(.el-button) {
  flex: 1;
  margin-left: 0;
  padding: 0 6px;
}
</style>