<script setup lang="ts">
/** 编号查询的结果卡：头部状态、告警条、展示方式切换与复制按钮。 */
import { computed } from 'vue'

import type { QuickResult } from '../../api/parser'
import { quickViewOf } from '../../ui/quickLook'
import QuickResultFields from './QuickResultFields.vue'

const props = defineProps<{
  result: QuickResult
  viewMode: 'structured' | 'raw'
  copied: boolean
}>()

const emit = defineEmits<{
  'update:viewMode': [value: 'structured' | 'raw']
  copy: []
}>()

const view = computed(() => quickViewOf(props.result))
</script>

<template>
  <article class="result-card" :class="`kind-${view.kind}`">
    <div class="result-head">
      <span class="result-badge">
        <svg v-if="view.kind === 'normal' || view.kind === 'dup'" viewBox="0 0 16 16">
          <path
            d="m3.4 8.4 3 3 6.2-6.6"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </svg>
        <svg v-else-if="view.kind === 'warn'" viewBox="0 0 16 16">
          <path d="M8 2.2 14 13H2L8 2.2Z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" />
          <path d="M8 6.2v3.2M8 11.2v.2" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
        </svg>
        <svg v-else viewBox="0 0 16 16">
          <circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.4" />
          <path d="m5.8 5.8 4.4 4.4m0-4.4-4.4 4.4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
        </svg>
      </span>
      <div class="result-title">
        <div class="code-line">
          <span class="result-code">{{ result.code }}</span>
          <span class="kind-tag" :class="view.kind">{{ view.kindText }}</span>
        </div>
        <div class="part-name">
          <strong v-if="view.kind === 'normal' || view.kind === 'warn'">{{ view.partName }}</strong>
          <template v-else>{{ view.partName }}</template>
        </div>
      </div>
      <div class="result-actions">
        <div class="seg" role="tablist" aria-label="结果展示方式">
          <button
            class="seg-btn"
            :class="{ on: viewMode === 'structured' }"
            type="button"
            role="tab"
            :aria-selected="viewMode === 'structured'"
            @click="emit('update:viewMode', 'structured')"
          >
            结构化
          </button>
          <button
            class="seg-btn"
            :class="{ on: viewMode === 'raw' }"
            type="button"
            role="tab"
            :aria-selected="viewMode === 'raw'"
            @click="emit('update:viewMode', 'raw')"
          >
            原始文本
          </button>
        </div>
        <button class="btn sm" :class="{ copied }" type="button" :disabled="copied" @click="emit('copy')">
          <svg viewBox="0 0 16 16">
            <rect x="5.2" y="5.2" width="7.6" height="8" rx="1.2" fill="none" stroke="currentColor" stroke-width="1.25" />
            <path
              d="M10.6 5.2V4.2A1.2 1.2 0 0 0 9.4 3H4.2A1.2 1.2 0 0 0 3 4.2v6.2A1.2 1.2 0 0 0 4.2 11.6h1"
              fill="none"
              stroke="currentColor"
              stroke-width="1.25"
              stroke-linecap="round"
            />
          </svg>
          <span>{{ copied ? '已复制' : '复制结果' }}</span>
        </button>
      </div>
    </div>

    <div
      v-if="view.notice && (view.kind === 'warn' || view.kind === 'error')"
      class="notice"
      :class="view.kind === 'error' ? 'error' : 'warn'"
    >
      <svg v-if="view.kind === 'error'" viewBox="0 0 16 16">
        <circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.4" />
        <path d="m5.8 5.8 4.4 4.4m0-4.4-4.4 4.4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
      </svg>
      <svg v-else viewBox="0 0 16 16">
        <path d="M8 2.2 14 13H2L8 2.2Z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" />
        <path d="M8 6.2v3.2M8 11.2v.2" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
      </svg>
      <strong>{{ view.kind === 'error' ? '无法解析' : '告警' }}</strong>
      <span>{{ view.notice }}</span>
    </div>

    <div v-if="viewMode === 'raw'" class="raw-wrap">
      <pre class="raw-pre selectable">{{ result.text }}</pre>
    </div>
    <QuickResultFields v-else :segments="view.segments" :groups="view.groups" />
  </article>
</template>

<style scoped>
.result-card {
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
  animation: rise 0.18s ease both;
}

@keyframes rise {
  from {
    opacity: 0;
    transform: translateY(4px);
  }
  to {
    opacity: 1;
    transform: none;
  }
}

.result-head {
  display: flex;
  align-items: center;
  gap: 11px;
  padding: 14px 18px;
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.result-badge {
  width: 34px;
  height: 34px;
  flex: none;
  border-radius: var(--radius-panel);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.result-badge svg {
  width: 18px;
  height: 18px;
}

.kind-normal .result-badge {
  background: var(--color-success-soft);
  color: var(--color-success);
}

.kind-dup .result-badge {
  background: var(--color-accent-soft);
  color: var(--color-accent);
}

.kind-warn .result-badge {
  background: var(--color-warning-soft);
  color: var(--color-warning);
}

.kind-error .result-badge {
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

.result-title {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.code-line {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.result-code {
  font-family: var(--font-mono);
  font-size: var(--font-size-xl);
  font-weight: var(--font-weight-bold);
  letter-spacing: 0.5px;
  color: var(--color-text);
  line-height: 1.25;
  word-break: break-all;
}

.kind-tag {
  display: inline-flex;
  align-items: center;
  height: 21px;
  padding: 0 7px;
  border-radius: var(--radius-sm);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-medium);
  flex: none;
}

.kind-tag.normal {
  background: var(--color-success-soft);
  color: var(--color-success);
}

.kind-tag.dup {
  background: var(--color-accent-soft);
  color: var(--color-accent);
}

.kind-tag.warn {
  background: var(--color-warning-soft);
  color: var(--color-warning);
}

.kind-tag.error {
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

.part-name {
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.part-name strong {
  color: var(--color-text);
  font-weight: var(--font-weight-semibold);
}

.result-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
  flex: none;
}

.seg {
  display: inline-flex;
  height: 28px;
  padding: 2px;
  border-radius: var(--radius-md);
  background: var(--color-surface-muted);
}

.seg-btn {
  border: none;
  background: transparent;
  color: var(--color-text-muted);
  padding: 0 10px;
  border-radius: var(--radius-sm);
  font: inherit;
  font-size: var(--font-size-xs);
  cursor: pointer;
  transition:
    background var(--transition-fast),
    color var(--transition-fast),
    box-shadow var(--transition-fast);
}

.seg-btn:hover {
  color: var(--color-text);
}

.seg-btn.on {
  background: var(--color-surface);
  color: var(--color-text);
  font-weight: var(--font-weight-semibold);
  box-shadow: var(--shadow-sm);
}

.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  border: 1px solid var(--color-border);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font: inherit;
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background var(--transition-fast),
    border-color var(--transition-fast),
    color var(--transition-fast);
}

.btn:hover:not(:disabled) {
  border-color: var(--color-border-strong);
  background: var(--color-surface-hover);
  color: var(--color-text);
}

.btn:disabled {
  opacity: 0.48;
  cursor: default;
}

.btn.sm {
  height: var(--control-h-lg);
  padding: 0 10px;
  font-size: var(--font-size-xs);
  border-radius: var(--radius-sm);
}

.btn.sm svg {
  width: 13px;
  height: 13px;
  flex: none;
}

.btn.copied {
  border-color: color-mix(in srgb, var(--color-success) 30%, var(--color-border));
  background: var(--color-success-soft);
  color: var(--color-success);
  opacity: 1;
}

.notice {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  margin: 12px 18px 0;
  padding: 9px 11px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  font-size: var(--font-size-sm);
  line-height: 1.55;
}

.notice svg {
  width: 15px;
  height: 15px;
  flex: none;
  margin-top: 1px;
}

.notice.warn {
  background: var(--color-warning-soft);
  border-color: color-mix(in srgb, var(--color-warning) 35%, transparent);
  color: var(--color-warning);
}

.notice.error {
  background: var(--color-danger-soft);
  border-color: color-mix(in srgb, var(--color-danger) 35%, transparent);
  color: var(--color-danger);
}

.notice strong {
  flex: none;
  font-weight: var(--font-weight-semibold);
}

.notice span {
  color: var(--color-text-secondary);
  word-break: break-word;
}

.raw-wrap {
  padding: 12px 18px 18px;
}

.raw-pre {
  margin: 0;
  padding: 12px 14px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface-subtle);
  color: var(--color-text-secondary);
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  line-height: 1.7;
  white-space: pre-wrap;
  word-break: break-all;
  user-select: text;
  max-height: 460px;
  overflow: auto;
}

@media (max-width: 860px) {
  .result-head {
    flex-wrap: wrap;
  }
  .result-actions {
    margin-left: 0;
    width: 100%;
    justify-content: flex-end;
  }
}
</style>