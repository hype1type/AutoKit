<script setup lang="ts">
/**
 * 接插件解析右栏（方案 B 三栏工作台）：选中型号的检查器。
 *
 * 大型号 + 一句话结论 + 一行紧凑属性 + 「字段 / 原文 / 含义」竖排对齐的分段明细表
 * + 备注 + 去重键。为什么分段竖排而不是碎片块：检查器要的是「哪一位没对上」
 * 一眼扫下来，三列对齐比一长串色块好找；碎片块留给中栏折叠区就够了（已改掉）。
 *
 * 纯展示：选中的行由 `ConnectorView` 持有，复制只 emit。
 */
import { CopyDocument } from '@element-plus/icons-vue'

import type { ConnectorRow } from '../../ui/connectorTable'

defineProps<{
  row: ConnectorRow | null
}>()

const emit = defineEmits<{
  (e: 'copy', text: string, label: string): void
}>()
</script>

<template>
  <aside class="conn-detail">
    <template v-if="row">
      <div class="detail-scroll">
        <div v-if="row.input && row.input !== row.model" class="crumbs">
          <span class="raw" :title="row.input">原文 {{ row.input }}</span>
        </div>

        <div class="hero">
          <div class="hero-model">{{ row.model }}</div>
          <button type="button" class="btn-copy" @click="emit('copy', row.model, '型号')">
            <el-icon class="btn-ico"><CopyDocument /></el-icon>
            复制型号
          </button>
        </div>

        <div class="title-line" :class="{ bad: row.bad }">{{ row.conclusion }}</div>

        <div class="stat-grid">
          <div class="stat">
            <span class="k">类型</span>
            <span class="v">{{ row.kindText }}</span>
          </div>
          <div class="stat">
            <span class="k">置信度</span>
            <span class="v" :class="{ no: row.lowConfidence }">{{ row.confidence }}%</span>
          </div>
          <div class="stat">
            <span class="k">分段命中</span>
            <span class="v mono" :class="{ no: row.okCount < row.totalCount }">
              {{ row.okCount }} / {{ row.totalCount }}
            </span>
          </div>
          <div class="stat">
            <span class="k">识别规则</span>
            <span class="v">{{ row.ruleText }}</span>
          </div>
        </div>

        <div class="section">
          <h3>
            分段明细
            <em>{{ row.totalCount }}</em>
          </h3>
          <div class="seg-table">
            <div class="seg-tr hd">
              <span class="f">字段</span>
              <span class="t">原文</span>
              <span class="m">含义</span>
            </div>
            <div v-for="(segment, at) in row.segments" :key="at" class="seg-tr" :class="{ bad: !segment.ok }">
              <span class="f" :title="segment.field">{{ segment.field }}</span>
              <span class="t">{{ segment.text || '—' }}</span>
              <span class="m" :class="{ none: !segment.meaning }">{{ segment.meaning || '—' }}</span>
            </div>
          </div>
        </div>

        <div v-if="row.notes.length" class="section">
          <h3>
            备注
            <em>{{ row.notes.length }}</em>
          </h3>
          <div class="note-list">
            <div v-for="(note, at) in row.notes" :key="at" class="note-item">{{ note }}</div>
          </div>
        </div>

        <div class="section">
          <h3>去重键</h3>
          <div class="spec-box">
            <template v-if="row.specKey">
              <code class="spec-code">{{ row.specKey }}</code>
              <button type="button" class="btn-copy sm" @click="emit('copy', row.specKey, '去重键')">
                <el-icon class="btn-ico"><CopyDocument /></el-icon>
                复制
              </button>
              <span class="spec-hint">材质 / 包装 / 镀层 / 标记不同的算同一规格</span>
            </template>
            <span v-else class="spec-hint">没有可靠的规格，不能拿它去合并 / 去重。</span>
          </div>
        </div>
      </div>
    </template>

    <div v-else class="empty">
      <span class="empty-ico">
        <svg
          viewBox="0 0 24 24"
          width="19"
          height="19"
          fill="none"
          stroke="currentColor"
          stroke-width="1.9"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M8 4v4M12 4v4M16 4v4M8 16v4M12 16v4M16 16v4" />
          <rect x="4" y="8" width="16" height="8" rx="2" />
        </svg>
      </span>
      <b>没有选中的型号</b>
      <p>在中间清单里选一条，或者调整筛选 / 搜索条件。</p>
    </div>
  </aside>
</template>

<style scoped>
.conn-detail {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
}

.detail-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 16px 18px;
}

.crumbs {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 6px;
  min-width: 0;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
}

.crumbs .sep {
  opacity: 0.5;
}

.crumbs .raw {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.kind-tag {
  flex: none;
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 7px;
  border-radius: var(--radius-control);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
  line-height: 1;
  white-space: nowrap;
}

.kind-tag.term {
  background: var(--tag-tone-2-bg);
  color: var(--tag-tone-2-fg);
}

.kind-tag.housing {
  background: var(--tag-tone-0-bg);
  color: var(--tag-tone-0-fg);
}

.kind-tag.unknown {
  background: var(--card-bg-error);
  color: var(--card-error);
}

.hero {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
}

.hero-model {
  min-width: 0;
  font: 800 23px/1.2 var(--font-mono);
  color: var(--color-text);
  word-break: break-all;
}

.btn-copy {
  flex: none;
  height: 28px;
  padding: 0 11px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font: 600 12px/1 var(--font-ui);
  display: inline-flex;
  align-items: center;
  gap: 6px;
  cursor: pointer;
  white-space: nowrap;
  transition: background var(--transition-fast), border-color var(--transition-fast), color var(--transition-fast);
}

.btn-copy:hover {
  background: var(--color-surface-hover);
  border-color: var(--color-border-strong);
  color: var(--color-text);
}

.btn-copy.sm {
  height: 25px;
  padding: 0 8px;
  font-size: var(--font-size-sm);
}

.btn-ico {
  font-size: var(--font-size-md);
}

.btn-copy.sm .btn-ico {
  font-size: var(--font-size-sm);
}

.title-line {
  margin-top: 7px;
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-semibold);
  line-height: 1.5;
  color: var(--color-text);
}

.title-line.bad {
  color: var(--card-error);
}

/* 属性压成一行：类型 / 置信度 / 分段命中 / 识别规则横向排，把纵向空间留给分段明细 */
.stat-grid {
  display: flex;
  align-items: center;
  gap: 0;
  margin-top: 10px;
  padding: 6px 9px;
  border-radius: var(--radius-md);
  background: var(--color-surface-subtle);
  border: 1px solid var(--color-border-subtle);
  overflow: hidden;
}

.stat {
  display: flex;
  align-items: baseline;
  gap: 5px;
  min-width: 0;
  padding: 0 9px;
  border-left: 1px solid var(--color-border-subtle);
}

.stat:first-child {
  padding-left: 0;
  border-left: 0;
}

.stat:last-child {
  flex: 1 1 auto;
  padding-right: 0;
}

.stat .k {
  flex: none;
  display: inline;
  margin: 0;
  font-size: var(--font-size-2xs);
  color: var(--color-text-muted);
  white-space: nowrap;
}

.stat .v {
  display: inline;
  min-width: 0;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.stat .v.mono {
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
}

.stat .v.no {
  color: var(--card-error);
}

.section {
  margin-top: 15px;
}

.section h3 {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0 0 7px;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
  color: var(--color-text-muted);
  letter-spacing: 0.02em;
}

.section h3 em {
  font-style: normal;
  font-weight: var(--font-weight-semibold);
  font-size: var(--font-size-xs);
  padding: 1px 6px;
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
}

.seg-table {
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  overflow: hidden;
}

.seg-tr {
  display: grid;
  grid-template-columns: 76px 64px minmax(0, 1fr);
  gap: 8px;
  align-items: center;
  padding: 6px 9px;
  font-size: var(--font-size-sm);
}

.seg-tr + .seg-tr {
  border-top: 1px solid var(--color-border-subtle);
}

.seg-tr.hd {
  background: var(--color-surface-subtle);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
  color: var(--color-text-muted);
  letter-spacing: 0.02em;
}

.seg-tr .f {
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.seg-tr .t {
  font: 700 12px/1.3 var(--font-mono);
  color: var(--color-accent-soft-fg);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.seg-tr .m {
  color: var(--color-text-secondary);
  line-height: 1.45;
  word-break: break-word;
}

.seg-tr .m.none {
  color: var(--color-text-faint);
}

.seg-tr.bad {
  background: var(--card-bg-error);
}

.seg-tr.bad .f,
.seg-tr.bad .t,
.seg-tr.bad .m {
  color: var(--card-error);
}

.note-list {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.note-item {
  padding: 7px 9px;
  border-radius: var(--radius-control);
  background: var(--color-warning-soft);
  border: 1px solid var(--color-border-subtle);
  border-left: 3px solid var(--card-warn);
  font-size: var(--font-size-sm);
  line-height: 1.65;
  color: var(--color-text-secondary);
  word-break: break-word;
}

.spec-box {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  padding: 8px 10px;
  border-radius: var(--radius-panel);
  background: var(--color-surface-subtle);
  border: 1px solid var(--color-border-subtle);
}

.spec-code {
  font: 700 12.5px/1.4 var(--font-mono);
  color: var(--color-accent-soft-fg);
  background: var(--color-accent-soft);
  padding: 2px 7px;
  border-radius: var(--radius-control);
  word-break: break-all;
}

.spec-hint {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.empty {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 28px 22px;
  text-align: center;
  color: var(--color-text-muted);
}

.empty-ico {
  width: 40px;
  height: 40px;
  margin-bottom: 2px;
  border-radius: var(--radius-xl);
  background: var(--color-surface-muted);
  color: var(--color-text-faint);
  display: grid;
  place-items: center;
}

.empty b {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.empty p {
  margin: 0;
  max-width: 280px;
  font-size: var(--font-size-sm);
  line-height: 1.75;
  color: var(--color-text-muted);
}
</style>