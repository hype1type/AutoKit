<script setup lang="ts">
/** 编号查询（旧版 tools/quicklook）：单条即时拆解，只查看、不查重、不写历史库。 */
import { ref } from 'vue'
import { CopyDocument, Delete, Search } from '@element-plus/icons-vue'

import { quickLookup, type QuickResult } from '../api/parser'
import { copyText } from '../api/clipboard'
import { toast, toastError, toastOk } from '../ui/feedback'
import { useHotkeys } from '../ui/hotkeys'

const code = ref('HGQ32012T13F61')
const result = ref<QuickResult | null>(null)
const busy = ref(false)

const KIND_TAG: Record<string, { text: string; type: 'success' | 'warning' | 'danger' | 'info' }> = {
  normal: { text: '正常', type: 'success' },
  warn: { text: '告警', type: 'warning' },
  dup: { text: '重复', type: 'info' },
  error: { text: '错误', type: 'danger' }
}

async function lookup() {
  if (busy.value) return
  busy.value = true
  try {
    result.value = await quickLookup(code.value)
    const kind = result.value.kind
    toast(
      kind === 'error'
        ? `无法解析：${result.value.code}`
        : kind === 'warn'
          ? `已解析（有告警）：${result.value.code}`
          : `已解析：${result.value.code}`,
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
    toastOk('已复制解析结果')
  } catch (err) {
    toastError(err, '复制失败')
  }
}

function clear() {
  code.value = ''
  result.value = null
  toast('已清空')
}

useHotkeys(() => [
  { key: 'enter', ctrl: true, inEditable: true, handler: () => void lookup() }
])
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <span class="hint">编号</span>
      <el-input
        v-model="code"
        class="input mono"
        placeholder="例如 HGQ32012T13F61"
        clearable
        :prefix-icon="Search"
        @keydown.enter="lookup()"
      />
      <el-button type="primary" :loading="busy" @click="lookup">速查</el-button>
      <el-button :icon="Delete" @click="clear">清空</el-button>
      <el-button :icon="CopyDocument" :disabled="!result" @click="copyResult">复制结果</el-button>
      <span class="fill" />
      <span class="hint">（只查看；不查重、不写历史库）Ctrl+Enter 速查</span>
    </div>

    <div class="body">
      <el-card shadow="never" class="result">
        <template #header>
          <div class="head">
            <span>解析结果</span>
            <span v-if="result" class="mono code">{{ result.code }}</span>
            <span class="fill" />
            <el-tag
              v-if="result"
              size="small"
              :type="KIND_TAG[result.kind]?.type ?? 'info'"
              effect="plain"
            >
              {{ KIND_TAG[result.kind]?.text ?? result.kind }}
            </el-tag>
          </div>
        </template>
        <pre v-if="result" class="text mono selectable">{{ result.text }}</pre>
        <el-empty
          v-else
          description="还没有查询结果：在上方输入编号，点「速查」或按回车"
          :image-size="80"
        />
      </el-card>
    </div>
  </div>
</template>

<style scoped>
.input {
  width: 320px;
  flex: none;
}

.input :deep(.el-input__inner) {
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

.result :deep(.el-card__body) {
  flex: 1;
  min-height: 0;
  display: flex;
  padding: 0;
}

/* 卡片体是 flex 容器，`el-empty` 不写 flex 就按内容宽收缩，整块贴在左边。
   撑满之后它自己的 flex 居中才真的居中（以前看着像「文字没对齐」）。 */
.result :deep(.el-empty) {
  flex: 1;
  min-width: 0;
}

.head {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 12px;
}

.code {
  color: var(--accent-deep);
  font-weight: 600;
}

.text {
  flex: 1;
  margin: 0;
  padding: 10px 14px;
  overflow: auto;
  font-size: 12px;
  line-height: 1.65;
  white-space: pre-wrap;
  word-break: break-all;
}

.fill {
  flex: 1;
}
</style>
