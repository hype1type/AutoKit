<script setup lang="ts">
/**
 * 分类规则弹窗 · 即时试跑区。
 * 用对话框当前草稿规则实时统计当前页每类命中数量、样例，并支持单条文字试跑。
 */
import { computed, ref } from 'vue'

import type { PdfReaderText } from '../../api/pdf'
import {
  classifyReaderTexts,
  type ReaderCategory,
  type ReaderCategoryBucket
} from '../../ui/pdfReader'
import type { SignalMatchMode, SignalRule } from '../../ui/signalRules'

const props = defineProps<{
  texts: PdfReaderText[]
  buckets: ReaderCategoryBucket[]
  categories: ReaderCategory[]
  matchMode: SignalMatchMode
  terminalRules: SignalRule[]
}>()

const testText = ref('')

const testResult = computed(() => {
  const text = testText.value.trim()
  if (!text) return null
  const fake: PdfReaderText = {
    id: -1,
    text,
    rect: { x: 0, y: 0, w: 1, h: 1 },
    rotation: 0,
    subtype: 'preview'
  }
  const buckets = classifyReaderTexts([fake], props.categories, props.terminalRules, props.matchMode)
  for (const bucket of buckets) {
    const group = bucket.groups[0]
    if (group) {
      return {
        categoryName: bucket.category.name,
        terminal: group.terminal
      }
    }
  }
  return null
})
</script>

<template>
  <div class="preview-block">
    <div class="cat-head">
      <span class="block-title">即时试跑（当前草稿规则，未保存也生效）</span>
      <span v-if="texts.length" class="preview-sub">当前页 {{ texts.length }} 条批注</span>
    </div>
    <div v-if="!texts.length" class="preview-hint">
      打开 PDF 后，这里会按当前规则实时显示每类命中数量和样例。
    </div>
    <template v-else>
      <div class="preview-cats">
        <div v-for="bucket in buckets" :key="bucket.category.id" class="preview-cat">
          <div class="preview-cat-head">
            <strong>{{ bucket.category.name }}</strong>
            <span>{{ bucket.groups.length }} 组 / {{ bucket.total }} 处</span>
          </div>
          <div v-if="bucket.groups.length" class="preview-samples">
            <span
              v-for="group in bucket.groups.slice(0, 3)"
              :key="group.key"
              class="preview-sample"
              :title="group.text"
            >{{ group.text }}</span>
            <span v-if="bucket.groups.length > 3" class="preview-more">
              … 还有 {{ bucket.groups.length - 3 }} 组
            </span>
          </div>
          <div v-else class="preview-empty">无命中</div>
        </div>
      </div>
      <div class="test-row">
        <input
          v-model="testText"
          class="test-input"
          type="text"
          spellcheck="false"
          placeholder="输入一段文字，单独试它落在哪个分类"
        />
        <span v-if="testText.trim()" class="test-result">
          → <b>{{ testResult?.categoryName || '—' }}</b>
          <template v-if="testResult?.terminal">
            · {{ testResult.terminal.mode === 'prefix' ? '前缀匹配' : '全匹配' }}
            <template v-if="testResult.terminal.mode === 'prefix'">
              （{{ testResult.terminal.prefix }} + 流水号 {{ testResult.terminal.serial }}）
            </template>
          </template>
        </span>
      </div>
    </template>
  </div>
</template>

<style scoped>
.preview-block {
  display: flex;
  flex-direction: column;
  gap: 6px;
  height: 100%;
  box-sizing: border-box;
  padding: 8px 10px;
  border: 1px solid var(--el-border-color-lighter, #e4e7ed);
  border-radius: var(--radius-panel);
  background: var(--el-fill-color-lighter, #fafafa);
}
.cat-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.block-title {
  font-size: 12px;
  font-weight: var(--font-weight-semibold);
}
.preview-sub {
  font-size: 11px;
  color: var(--el-text-color-secondary, #697589);
}
.preview-hint {
  font-size: 11px;
  line-height: 1.5;
  color: var(--el-text-color-secondary, #697589);
}
.preview-cats {
  display: flex;
  flex-direction: column;
  gap: 5px;
  max-height: min(36vh, 300px);
  overflow: auto;
}
.preview-cat {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.preview-cat-head {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
}
.preview-cat-head span {
  color: var(--el-text-color-secondary, #697589);
  font-size: 11px;
}
.preview-samples {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  align-items: center;
}
.preview-sample {
  max-width: 120px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  padding: 1px 5px;
  border-radius: var(--radius-micro);
  background: var(--el-bg-color, #fff);
  border: 1px solid var(--el-border-color-lighter, #e4e7ed);
  font-size: 11px;
}
.preview-more,
.preview-empty {
  font-size: 11px;
  color: var(--el-text-color-secondary, #909399);
}
.test-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.test-input {
  flex: 1 1 160px;
  min-width: 0;
  height: 28px;
  padding: 0 7px;
  border: 1px solid var(--el-border-color, #dcdfe6);
  border-radius: var(--radius-control);
  background: var(--el-bg-color, #fff);
  color: inherit;
  font-size: 12px;
}
.test-result {
  font-size: 12px;
  color: var(--el-text-color-regular, #3b4557);
}
</style>
