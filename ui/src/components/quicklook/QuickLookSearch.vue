<script setup lang="ts">
/** 编号查询的搜索卡片：输入编号、速查、清空与示例按钮（只发事件，不持有结果）。 */
import { ref } from 'vue'

const SAMPLES = [
  { code: 'HGQ32012T13F61', dot: '' },
  { code: 'Q1840616T32F39', dot: '' },
  { code: 'Q32012T13F61', dot: '' },
  { code: 'YQ1B212', dot: 'warn' },
  { code: 'X123', dot: 'error' }
]

defineProps<{
  code: string
  busy: boolean
  /** 最近一次成功查询的编号，用来给示例按钮标选中态。 */
  activeCode: string
}>()

const emit = defineEmits<{
  'update:code': [value: string]
  input: []
  lookup: []
  clear: []
  sample: [code: string]
}>()

const inputRef = ref<HTMLInputElement | null>(null)

function onInput(event: Event) {
  emit('update:code', (event.target as HTMLInputElement).value)
  emit('input')
}

function clearInput() {
  emit('update:code', '')
  emit('input')
  inputRef.value?.focus()
}

defineExpose({ focus: () => inputRef.value?.focus() })
</script>

<template>
  <section class="search-card">
    <div class="search-head">
      <span class="search-title">输入零件编号</span>
      <span class="search-sub">按 Q 汽车标准件编号规则即时拆解，支持企业代号前缀</span>
    </div>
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
          <svg width="11" height="11" viewBox="0 0 12 12">
            <path d="M2.5 2.5l7 7m0-7l-7 7" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
          </svg>
        </button>
      </div>
      <button class="btn primary search-btn" type="button" :disabled="busy" @click="emit('lookup')">
        <span v-if="busy" class="spinner" />
        <svg v-else viewBox="0 0 16 16">
          <circle cx="7" cy="7" r="4.3" fill="none" stroke="currentColor" stroke-width="1.5" />
          <path d="m10.2 10.2 3 3" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
        </svg>
        <span>{{ busy ? '查询中…' : '速查' }}</span>
      </button>
      <button class="btn ghost clear-btn" type="button" title="清空当前编号与结果" @click="emit('clear')">
        <svg viewBox="0 0 16 16">
          <path
            d="M3 4.5h10M6.2 4.5V3.2h3.6v1.3M4.4 4.5l.5 8h6.2l.5-8M6.7 6.8v3.6M9.3 6.8v3.6"
            fill="none"
            stroke="currentColor"
            stroke-width="1.2"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </svg>
        <span>清空</span>
      </button>
    </div>
    <div class="samples">
      <span class="samples-label">示例</span>
      <button
        v-for="sample in SAMPLES"
        :key="sample.code"
        class="sample"
        :class="{ active: activeCode === sample.code }"
        type="button"
        @click="emit('sample', sample.code)"
      >
        <span class="sample-dot" :class="sample.dot" />
        <span>{{ sample.code }}</span>
      </button>
    </div>
  </section>
</template>

<style scoped>
.search-card {
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: 12px;
  padding: 16px 18px 14px;
  box-shadow: var(--shadow-sm);
}

.search-head {
  display: flex;
  align-items: baseline;
  gap: 8px;
  margin-bottom: 10px;
}

.search-title {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.search-sub {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.search-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.input-wrap {
  flex: 1;
  min-width: 0;
  position: relative;
  display: flex;
  align-items: center;
  height: 42px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-lg);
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
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent) 14%, transparent);
}

.input-ico {
  width: 38px;
  flex: none;
  display: flex;
  justify-content: center;
  color: var(--color-text-faint);
}

.input-ico svg {
  width: 17px;
  height: 17px;
}

.code-input {
  flex: 1;
  min-width: 0;
  height: 100%;
  border: none;
  outline: none;
  background: transparent;
  font-family: var(--font-mono);
  font-size: 16px;
  font-weight: var(--font-weight-semibold);
  letter-spacing: 0.6px;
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
  width: 26px;
  height: 26px;
  margin-right: 10px;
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
  height: var(--control-h-xl);
  padding: 0 14px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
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
    color var(--transition-fast),
    box-shadow var(--transition-fast);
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

.btn svg {
  width: 14px;
  height: 14px;
  flex: none;
}

.btn.primary {
  border-color: var(--color-accent);
  background: var(--color-accent);
  color: var(--color-text-on-accent);
  padding: 0 18px;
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
  padding: 0 10px;
}

.btn.ghost:hover:not(:disabled) {
  background: var(--color-surface-muted);
  border-color: transparent;
  color: var(--color-text);
}

.search-btn {
  height: 42px;
  padding: 0 22px;
  border-radius: var(--radius-lg);
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
}

.clear-btn {
  height: 42px;
  border-radius: var(--radius-lg);
  padding: 0 12px;
}

.spinner {
  width: 13px;
  height: 13px;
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

.samples {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  margin-top: 11px;
  padding-top: 10px;
  border-top: 1px dashed var(--color-border-subtle);
}

.samples-label {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  margin-right: 2px;
}

.sample {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 23px;
  padding: 0 9px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-pill);
  background: var(--color-surface-subtle);
  color: var(--color-text-secondary);
  font: inherit;
  font-size: var(--font-size-xs);
  font-family: var(--font-mono);
  cursor: pointer;
  transition:
    border-color var(--transition-fast),
    background var(--transition-fast),
    color var(--transition-fast);
}

.sample:hover {
  border-color: var(--color-accent-border);
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
}

.sample.active {
  border-color: var(--color-accent-border);
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
}

.sample-dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--color-success);
}

.sample-dot.warn {
  background: var(--color-warning);
}

.sample-dot.error {
  background: var(--color-danger);
}

@media (max-width: 640px) {
  .search-row {
    flex-wrap: wrap;
  }
  .input-wrap {
    flex-basis: 100%;
  }
  .clear-btn {
    margin-left: auto;
  }
}
</style>