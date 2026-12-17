<script setup lang="ts">
/** 编号查询（旧版 tools/quicklook）：单条即时拆解，只查看、不查重、不写历史库。 */
import { nextTick, onBeforeUnmount, ref } from 'vue'

import { quickLookup, type QuickResult } from '../api/parser'
import { copyText } from '../api/clipboard'
import QuickLookSearch from '../components/quicklook/QuickLookSearch.vue'
import QuickResultCard from '../components/quicklook/QuickResultCard.vue'
import { toast, toastError, toastOk } from '../ui/feedback'
import { useHotkeys } from '../ui/hotkeys'

const code = ref('HGQ32012T13F61')
const result = ref<QuickResult | null>(null)
const busy = ref(false)
/** 结果展示方式：结构化字段 / 后端原始文本。 */
const viewMode = ref<'structured' | 'raw'>('structured')
/** 最近一次成功查询的编号（给示例按钮标选中态；手动改输入就取消高亮）。 */
const searchedCode = ref('')
const copied = ref(false)
const searchRef = ref<InstanceType<typeof QuickLookSearch> | null>(null)

let copyTimer: number | undefined

async function lookup() {
  if (busy.value) return
  const nextCode = code.value.trim().toUpperCase()
  code.value = nextCode
  if (!nextCode) {
    toast('请输入一个编号，例如：HGQ32012T13F61', 'error')
    searchRef.value?.focus()
    return
  }
  busy.value = true
  result.value = null
  copied.value = false
  viewMode.value = 'structured'
  try {
    const next = await quickLookup(nextCode)
    result.value = next
    searchedCode.value = next.code.trim().toUpperCase()
    const kind = next.kind
    toast(
      kind === 'error'
        ? `无法解析：${next.code}`
        : kind === 'warn'
          ? `已解析（有告警）：${next.code}`
          : `已解析：${next.code}`,
      kind === 'error' ? 'error' : 'ok'
    )
  } catch (err) {
    result.value = null
    toastError(err, '速查失败')
  } finally {
    busy.value = false
  }
}

async function copyResult() {
  if (!result.value?.text.trim()) {
    toast('还没有解析结果，先点「速查」', 'error')
    return
  }
  try {
    await copyText(result.value.text.trim())
    copied.value = true
    toastOk('已复制解析结果')
    window.clearTimeout(copyTimer)
    copyTimer = window.setTimeout(() => {
      copied.value = false
    }, 1600)
  } catch (err) {
    toastError(err, '复制失败')
  }
}

function clear() {
  code.value = ''
  result.value = null
  busy.value = false
  copied.value = false
  viewMode.value = 'structured'
  searchedCode.value = ''
  toast('已清空')
  void nextTick(() => searchRef.value?.focus())
}

function onInput() {
  searchedCode.value = ''
}

function pickSample(sample: string) {
  code.value = sample
  void lookup()
}

useHotkeys(() => [
  { key: 'enter', ctrl: true, inEditable: true, handler: () => void lookup() }
])

onBeforeUnmount(() => window.clearTimeout(copyTimer))
</script>

<template>
  <div class="view quicklook">
    <div class="toolbar">
      <span class="page-title">编号查询</span>
      <span class="ui-tag ui-tag--accent">单条速查</span>
      <span class="sep" />
      <span class="hint">只查看 · 不查重 · 不写历史库</span>
      <span class="fill" />
      <span class="hint">按下</span>
      <span class="kbd">Ctrl</span>
      <span class="hint">+</span>
      <span class="kbd">Enter</span>
      <span class="hint">速查</span>
    </div>

    <div class="page-body scroll">
      <div class="wrap">
        <QuickLookSearch
          ref="searchRef"
          v-model:code="code"
          :busy="busy"
          :active-code="searchedCode"
          @input="onInput"
          @lookup="lookup"
          @clear="clear"
          @sample="pickSample"
        />

        <section v-if="busy" class="skeleton-card">
          <div class="sk-row">
            <div class="sk sk-badge" />
            <div>
              <div class="sk sk-code" />
              <div class="sk sk-sub" />
            </div>
          </div>
          <div class="sk-row"><div class="sk sk-seg" /></div>
          <div class="sk-groups">
            <div class="sk sk-box" />
            <div class="sk sk-box" />
          </div>
        </section>

        <section v-else-if="!result" class="empty-card">
          <span class="empty-ico">
            <svg viewBox="0 0 24 24">
              <circle cx="10.5" cy="10.5" r="6.5" fill="none" stroke="currentColor" stroke-width="1.6" />
              <path d="m15.4 15.4 4.6 4.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
              <path d="M8 10.5h5M10.5 8v5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" opacity=".55" />
            </svg>
          </span>
          <div class="empty-title">输入编号开始查询</div>
          <div class="empty-text">
            在上方输入汽车标准件编号，点「速查」或按回车。结果只在本页查看，不查重、不写入历史库。
          </div>
          <div class="empty-keys">
            <span class="kbd">Enter</span><span>速查</span><span>·</span>
            <span class="kbd">Ctrl</span><span>+</span><span class="kbd">Enter</span><span>任意位置速查</span>
          </div>
        </section>

        <QuickResultCard
          v-else
          v-model:view-mode="viewMode"
          :result="result"
          :copied="copied"
          @copy="copyResult"
        />
      </div>
    </div>
  </div>
</template>

<style scoped>
.quicklook {
  background: var(--color-surface);
}

.toolbar {
  padding: 6px 12px;
  gap: 7px;
}

.toolbar .hint {
  font-size: var(--font-size-xs);
}

.page-title {
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  white-space: nowrap;
}

.kbd {
  display: inline-flex;
  align-items: center;
  height: 19px;
  padding: 0 5px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-sm);
  background: var(--color-surface);
  color: var(--color-text-muted);
  font-size: 10px;
  font-family: var(--font-ui);
  box-shadow: 0 1px 0 var(--color-border);
}

.page-body {
  flex: 1;
  min-height: 0;
  background: var(--color-bg);
}

.wrap {
  /* 对齐 HTML 原型：宽屏下内容区收在 1080px 内，不要把搜索卡片拉成整屏宽 */
  max-width: 1080px;
  margin: 0 auto;
  padding: 10px 12px 20px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.empty-card {
  min-height: 300px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  border: 1px dashed var(--color-border-strong);
  border-radius: 12px;
  background: var(--color-surface-subtle);
  padding: 36px 20px;
  text-align: center;
}

.empty-ico {
  width: 46px;
  height: 46px;
  border-radius: 14px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent);
  margin-bottom: 2px;
}

.empty-ico svg {
  width: 22px;
  height: 22px;
}

.empty-title {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-secondary);
}

.empty-text {
  font-size: var(--font-size-sm);
  color: var(--color-text-faint);
  max-width: 420px;
  line-height: 1.6;
}

.empty-keys {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 5px;
  color: var(--color-text-faint);
  font-size: var(--font-size-xs);
}

.skeleton-card {
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: 12px;
  padding: 18px;
  box-shadow: var(--shadow-sm);
}

.sk-row {
  display: flex;
  align-items: center;
  gap: 12px;
}

.sk {
  border-radius: 6px;
  background: linear-gradient(
    90deg,
    var(--color-surface-muted) 25%,
    var(--color-surface-hover) 37%,
    var(--color-surface-muted) 63%
  );
  background-size: 400% 100%;
  animation: shimmer 1.2s ease infinite;
}

@keyframes shimmer {
  0% {
    background-position: 100% 0;
  }
  100% {
    background-position: 0 0;
  }
}

.sk-badge {
  width: 34px;
  height: 34px;
  border-radius: 10px;
}

.sk-code {
  width: 190px;
  height: 18px;
}

.sk-sub {
  width: 120px;
  height: 11px;
  margin-top: 7px;
}

.sk-seg {
  height: 46px;
  margin-top: 18px;
  flex: 1;
}

.sk-groups {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
  margin-top: 16px;
}

.sk-box {
  height: 130px;
}

@media (max-width: 640px) {
  .wrap {
    padding: 12px;
  }
}
</style>