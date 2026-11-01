<script setup lang="ts">
/** 编号查询（旧版 tools/quicklook）：单条即时拆解，只查看、不查重、不写历史库。 */
import { ref } from 'vue'

import { quickLookup, type QuickResult } from '../api/parser'
import { useAppStore } from '../stores/app'

const app = useAppStore()
const code = ref('HGQ32012T13F61')
const result = ref<QuickResult | null>(null)
const busy = ref(false)

async function lookup() {
  if (busy.value) return
  busy.value = true
  try {
    result.value = await quickLookup(code.value)
    const kind = result.value.kind
    app.setStatus(
      kind === 'error'
        ? `无法解析：${result.value.code}`
        : kind === 'warn'
          ? `已解析（有告警）：${result.value.code}`
          : `已解析：${result.value.code}`,
      kind === 'error' ? 'error' : 'ok'
    )
  } catch (err) {
    result.value = null
    app.fail(err, '速查失败')
  } finally {
    busy.value = false
  }
}

async function copyResult() {
  if (!result.value?.text.trim()) {
    app.setStatus('还没有解析结果，先点「速查」', 'error')
    return
  }
  try {
    await navigator.clipboard.writeText(result.value.text.trim())
    app.setStatus('已复制解析结果', 'ok')
  } catch (err) {
    app.fail(err, '复制失败')
  }
}

function clear() {
  code.value = ''
  result.value = null
  app.setStatus('已清空')
}
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <span class="hint">编号</span>
      <input
        v-model="code"
        class="input mono"
        spellcheck="false"
        placeholder="例如 HGQ32012T13F61"
        @keydown.enter.prevent="lookup"
      />
      <button class="primary" :disabled="busy" @click="lookup">速查</button>
      <button @click="clear">清空</button>
      <button :disabled="!result" @click="copyResult">复制结果</button>
      <span class="fill" />
      <span class="hint">（只查看；不查重、不写历史库）</span>
    </div>
    <div class="body">
      <div class="panel result">
        <div class="head">
          <span class="hint">解析结果</span>
          <span class="fill" />
          <span v-if="result" class="badge" :class="result.kind">{{ result.kind === 'normal' ? '正常' : result.kind === 'warn' ? '告警' : result.kind === 'dup' ? '重复' : '错误' }}</span>
        </div>
        <pre v-if="result" class="text selectable">{{ result.text }}</pre>
        <div v-else class="empty hint">
          <div>还没有查询结果</div>
          <div>在上方输入编号，点「速查」或按回车</div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.view {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

.input {
  width: 300px;
  font-family: var(--font-mono);
}

.body {
  flex: 1;
  min-height: 0;
  padding: 8px;
  display: flex;
}

.result {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 8px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.text {
  flex: 1;
  margin: 0;
  padding: 10px 12px;
  overflow: auto;
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-all;
}

.empty {
  margin: auto;
  text-align: center;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.badge {
  font-size: 11px;
  padding: 0 7px;
  border-radius: 9px;
  border: 1px solid var(--border);
  color: var(--muted);
}

.badge.normal {
  color: var(--spec-ok);
  border-color: var(--card-marked);
}

.badge.warn {
  color: var(--spec-attention);
  border-color: var(--card-warn);
}

.badge.error {
  color: var(--danger);
  border-color: var(--card-duplicate);
}

.fill {
  flex: 1;
}
</style>
