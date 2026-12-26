<script setup lang="ts">
/** 编号查询的搜索卡片：横向紧凑布局（左标题 + 右输入与按钮），只发事件，不持有结果。 */
import { ref } from 'vue'

defineProps<{
  code: string
  busy: boolean
}>()

const emit = defineEmits<{
  'update:code': [value: string]
  lookup: []
  clear: []
}>()

const inputRef = ref<HTMLInputElement | null>(null)

function onInput(event: Event) {
  emit('update:code', (event.target as HTMLInputElement).value)
}

function clearInput() {
  emit('update:code', '')
  inputRef.value?.focus()
}

defineExpose({ focus: () => inputRef.value?.focus() })
</script>

<template>
  <section class="search-card">
    <div class="search-top">
      <div class="lead">
        <span class="lead-badge">
          <svg viewBox="0 0 16 16">
            <circle cx="7" cy="7" r="4.5" fill="none" stroke="currentColor" stroke-width="1.4" />
            <path d="m10.4 10.4 3.1 3.1" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
          </svg>
        </span>
        <div class="lead-text">
          <span class="search-title">输入零件编号</span>
          <span class="search-sub">按 Q 规则即时拆解</span>
        </div>
      </div>
      <div class="main">
        <div class="search-row">
          <div class="input-wrap">
            <span class="input-ico">
              <svg viewBox="0 0 16 16">
                <circle cx="7" cy="7" r="4.5" fill="none" stroke="currentColor" stroke-width="1.4" />
                <path d="m10.4 10.4 3.1 3.1" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
              </svg>
            </span>
            <input
              ref="inputRef"
              class="code-input"
              type="text"
              :value="code"
              placeholder="例如 HGQ32012T13F61"
              spellcheck="false"
              autocomplete="off"
              aria-label="零件编号"
              @input="onInput"
              @keydown.enter.prevent="emit('lookup')"
            />
            <button
              v-if="code.length > 0"
              class="input-clear"
              type="button"
              title="清空输入"
              aria-label="清空输入"
              @click="clearInput"
            >
              <svg width="10" height="10" viewBox="0 0 12 12">
                <path d="M2.5 2.5l7 7m0-7l-7 7" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
              </svg>
            </button>
          </div>
          <button class="btn primary search-btn" type="button" :disabled="busy" @click="emit('lookup')">
            <span v-if="busy" class="spinner" />
            <span>{{ busy ? '查询中…' : '速查' }}</span>
          </button>
          <button class="btn ghost clear-btn" type="button" title="清空当前编号与结果" @click="emit('clear')">
            <span>清空</span>
          </button>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.search-card {
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  padding: 12px 16px 11px;
  box-shadow: var(--shadow-sm);
}

.search-top {
  display: flex;
  align-items: center;
  gap: 16px;
}

.lead {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 188px;
  flex: none;
  min-width: 0;
}

.lead-badge {
  width: 34px;
  height: 34px;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-panel);
  background: var(--color-accent-soft);
  color: var(--color-accent);
}

.lead-badge svg {
  width: 17px;
  height: 17px;
}

.lead-text {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.search-title {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  white-space: nowrap;
}

.search-sub {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.main {
  flex: 1;
  min-width: 0;
}

.search-row {
  display: flex;
  align-items: center;
  gap: 7px;
}

.input-wrap {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  height: 38px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: var(--color-text-muted);
  transition:
    border-color var(--transition-fast),
    box-shadow var(--transition-fast),
    background var(--transition-fast);
}

.input-wrap:focus-within {
  border-color: var(--color-accent);
  background: var(--color-surface);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent) 12%, transparent);
}

.input-ico {
  width: 31px;
  flex: none;
  display: flex;
  justify-content: center;
  color: var(--color-text-faint);
}

.input-ico svg {
  width: 15px;
  height: 15px;
}

.code-input {
  flex: 1;
  min-width: 0;
  height: 100%;
  border: none;
  outline: none;
  background: transparent;
  font-family: var(--font-mono);
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-semibold);
  letter-spacing: 0.5px;
  color: var(--color-text);
  text-transform: uppercase;
}

.code-input::placeholder {
  font-family: var(--font-ui);
  font-weight: var(--font-weight-normal);
  font-size: var(--font-size-sm);
  letter-spacing: 0;
  color: var(--color-text-placeholder);
}

.input-clear {
  width: 24px;
  height: 24px;
  margin-right: 6px;
  flex: none;
  padding: 0;
  border: none;
  border-radius: 50%;
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition:
    background var(--transition-fast),
    color var(--transition-fast);
}

.input-clear:hover {
  background: var(--color-border);
  color: var(--color-text);
}

.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  flex: none;
  height: 38px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font: inherit;
  font-size: var(--font-size-sm);
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background var(--transition-fast),
    border-color var(--transition-fast),
    color var(--transition-fast);
}

.btn:disabled {
  opacity: 0.48;
  cursor: default;
}

.btn.primary {
  border-color: var(--color-accent);
  background: var(--color-accent);
  color: var(--color-text-on-accent);
  padding: 0 16px;
}

.btn.primary:hover:not(:disabled) {
  border-color: var(--color-accent-deep);
  background: var(--color-accent-deep);
  color: var(--color-text-on-accent);
}

.btn.ghost {
  border-color: transparent;
  background: transparent;
  color: var(--color-text-muted);
  padding: 0 8px;
}

.btn.ghost:hover:not(:disabled) {
  background: var(--color-surface-muted);
  border-color: transparent;
  color: var(--color-text);
}

.spinner {
  width: 12px;
  height: 12px;
  flex: none;
  border-radius: 50%;
  border: 2px solid color-mix(in srgb, currentColor 30%, transparent);
  border-top-color: currentColor;
  animation: spin 0.7s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

@media (max-width: 640px) {
  .search-top {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
  }
  .lead {
    width: auto;
  }
}
</style>