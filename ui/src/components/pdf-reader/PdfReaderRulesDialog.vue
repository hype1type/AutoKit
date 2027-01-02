<script setup lang="ts">
/**
 * PDF 读图 · 分类规则对话框。
 *
 * 左侧分类按这个顺序匹配，**先命中先归类、命中后不再进入后面的分类**；
 * 线号分类先写正则粗筛端子号，再用设置里的端子代号册解析（全匹配优先 / 仅全匹配可选）；
 * 「其他」永远兜底并固定在最后。
 */
import { computed, ref, watch } from 'vue'
import { ElMessage } from 'element-plus'

import {
  READER_MATCH_MODES,
  classifyReaderTexts,
  compilePattern,
  defaultReaderConfig,
  splitPatterns,
  validateReaderConfig,
  type ReaderCategory,
  type ReaderConfig
} from '../../ui/pdfReader'
import type { PdfReaderText } from '../../api/pdf'
import type { SignalRule } from '../../ui/signalRules'
import PdfReaderRulesCategoryList from './PdfReaderRulesCategoryList.vue'
import PdfReaderRulesPreview from './PdfReaderRulesPreview.vue'

const props = defineProps<{
  modelValue: boolean
  config: ReaderConfig
  /** 当前端子代号册名（没有自定义册时就是内置 DIN）。 */
  bookLabel: string
  /** 当前页批注文字：规则弹窗里实时试跑用。 */
  texts: PdfReaderText[]
  /** 当前生效的端子代号册规则。 */
  terminalRules: SignalRule[]
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'save', value: ReaderConfig): void
}>()

const draft = ref<ReaderConfig>(defaultReaderConfig())

function cloneConfig(source: ReaderConfig): ReaderConfig {
  return {
    matchMode: source.matchMode,
    marginMm: source.marginMm,
    categories: source.categories.map((cat) => ({ ...cat, patterns: [...cat.patterns] }))
  }
}

watch(
  () => props.modelValue,
  (open) => {
    if (open) draft.value = cloneConfig(props.config)
  },
  { immediate: true }
)

function close(): void {
  emit('update:modelValue', false)
}

const editableCategories = computed(() =>
  draft.value.categories.filter((cat) => cat.kind === 'regex')
)

function moveCategory(index: number, delta: number): void {
  const list = draft.value.categories
  const target = index + delta
  if (target < 0 || target >= list.length) return
  // 兜底项固定在最后，不能移动或被越过去
  if (list[index].kind === 'fallback' || list[target].kind === 'fallback') return
  const tmp = list[index]
  list[index] = list[target]
  list[target] = tmp
}

function removeCategoryById(id: string): void {
  const cat = draft.value.categories.find((item) => item.id === id)
  if (!cat || cat.kind !== 'regex') return
  draft.value.categories = draft.value.categories.filter((item) => item.id !== id)
}

function updateName(id: string, value: string): void {
  const cat = draft.value.categories.find((item) => item.id === id)
  if (cat) cat.name = value
}

function updatePatterns(id: string, value: string): void {
  const cat = draft.value.categories.find((item) => item.id === id)
  if (cat) cat.patterns = splitPatterns(value)
}

function addCategory(): void {
  let seq = 1
  while (draft.value.categories.some((c) => c.id === `custom-${seq}`)) seq += 1
  const fallbackIndex = draft.value.categories.findIndex((c) => c.kind === 'fallback')
  const item: ReaderCategory = {
    id: `custom-${seq}`,
    name: `分类 ${editableCategories.value.length + 1}`,
    kind: 'regex',
    patterns: []
  }
  if (fallbackIndex >= 0) draft.value.categories.splice(fallbackIndex, 0, item)
  else draft.value.categories.push(item)
}

function resetDefaults(): void {
  draft.value = defaultReaderConfig()
}

function save(): void {
  const cleaned: ReaderConfig = {
    matchMode: draft.value.matchMode,
    marginMm: Number(draft.value.marginMm),
    categories: draft.value.categories.map((cat) => ({
      ...cat,
      name: cat.name.trim(),
      patterns:
        cat.kind === 'fallback' ? [] : cat.patterns.map((p) => p.trim()).filter(Boolean)
    }))
  }
  const errors = validateReaderConfig(cleaned)
  if (errors.length) {
    ElMessage.warning(errors[0])
    return
  }
  emit('save', cleaned)
  close()
}

const invalidCount = computed(() => {
  let n = 0
  for (const cat of draft.value.categories) {
    if (cat.kind === 'fallback') continue
    for (const pattern of cat.patterns) {
      if (!pattern.trim() || !compilePattern(pattern.trim()).ok) n += 1
    }
  }
  return n
})

/** 按当前草稿规则（哪怕还没保存）试跑当前页全部批注文字。 */
const previewBuckets = computed(() => {
  if (!props.modelValue || !props.texts.length) return []
  return classifyReaderTexts(
    props.texts,
    draft.value.categories,
    props.terminalRules,
    draft.value.matchMode
  )
})

const previewByCat = computed(() => {
  const map = new Map<string, { groups: number; total: number; samples: string[] }>()
  for (const bucket of previewBuckets.value) {
    map.set(bucket.category.id, {
      groups: bucket.groups.length,
      total: bucket.total,
      samples: bucket.groups.slice(0, 3).map((g) => g.text)
    })
  }
  return map
})
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    title="读图 · 分类规则"
    width="min(920px, 94vw)"
    top="5vh"
    append-to-body
    destroy-on-close
    class="reader-rules-dialog"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <div class="rules-body">
      <p class="rules-tip">
        规则从上到下依次匹配，文字命中一个分类后就不会再进入后面的分类；都没命中归入「其他」。
      </p>

      <div class="mode-block">
        <div class="block-title">线号（端子代号）匹配方式</div>
        <div class="mode-options">
          <label
            v-for="item in READER_MATCH_MODES"
            :key="item.value"
            class="mode-card"
            :class="{ active: draft.matchMode === item.value }"
          >
            <input v-model="draft.matchMode" type="radio" :value="item.value" />
            <span class="mode-text">
              <strong>{{ item.label }}</strong>
              <small>{{ item.hint }}</small>
            </span>
          </label>
        </div>
        <div class="book-hint">
          当前端子代号册：<b>{{ bookLabel }}</b>（认不出时自动接内置 DIN 兜底）
        </div>
      </div>

      <div class="rules-split">
        <div class="rules-left">
          <div class="cat-head">
            <span class="block-title">分类顺序与正则</span>
            <button type="button" class="mini-btn" @click="addCategory">＋ 添加分类</button>
          </div>

          <PdfReaderRulesCategoryList
            :categories="draft.categories"
            :texts-count="texts.length"
            :preview-by-cat="previewByCat"
            @update-name="updateName"
            @update-patterns="updatePatterns"
            @move="moveCategory"
            @remove="removeCategoryById"
          />
        </div>

        <div class="rules-right">
          <PdfReaderRulesPreview
            :texts="texts"
            :buckets="previewBuckets"
            :categories="draft.categories"
            :match-mode="draft.matchMode"
            :terminal-rules="terminalRules"
          />
        </div>
      </div>

      <div class="margin-row">
        <label for="reader-margin">自动裁边留白</label>
        <input
          id="reader-margin"
          v-model.number="draft.marginMm"
          type="number"
          min="0"
          max="50"
          step="1"
          class="margin-input"
        />
        <span class="unit">mm（0 ~ 50，默认 4 mm）</span>
      </div>
    </div>

    <template #footer>
      <div class="rules-footer">
        <button type="button" class="mini-btn" @click="resetDefaults">恢复默认</button>
        <span class="footer-fill" />
        <span v-if="invalidCount" class="footer-warn">{{ invalidCount }} 条正则不合法</span>
        <button type="button" class="mini-btn" @click="close">取消</button>
        <button type="button" class="mini-btn primary" @click="save">保存规则</button>
      </div>
    </template>
  </el-dialog>
</template>

<style scoped>
.rules-body {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-height: calc(100vh - 180px);
  overflow: auto;
  color: var(--el-text-color-primary, #1d2433);
}
.rules-tip {
  margin: 0;
  font-size: 12px;
  color: var(--el-text-color-secondary, #697589);
  line-height: 1.5;
}
.block-title {
  font-size: 12px;
  font-weight: var(--font-weight-semibold);
}
.mode-block {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px 10px;
  border: 1px solid var(--el-border-color-lighter, #e4e7ed);
  border-radius: var(--radius-panel);
  background: var(--el-fill-color-lighter, #fafafa);
}
.mode-options {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}
.mode-card {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  flex: 1 1 230px;
  padding: 6px 8px;
  border: 1px solid var(--el-border-color, #dcdfe6);
  border-radius: var(--radius-control);
  background: var(--el-bg-color, #fff);
  cursor: pointer;
}
.mode-card.active {
  border-color: var(--el-color-primary, #4a69bd);
  background: var(--el-color-primary-light-9, #eef3fc);
}
.mode-card input {
  margin-top: 2px;
}
.mode-text {
  display: flex;
  flex-direction: column;
  gap: 2px;
  line-height: 1.45;
}
.mode-text strong {
  font-size: 13px;
}
.mode-text small {
  font-size: 11px;
  color: var(--el-text-color-secondary, #697589);
}
.book-hint {
  font-size: 12px;
  color: var(--el-text-color-regular, #3b4557);
}
.cat-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.rules-split {
  display: grid;
  grid-template-columns: minmax(0, 1.35fr) minmax(220px, 0.85fr);
  gap: 10px;
  align-items: start;
}
.rules-left,
.rules-right {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 7px;
}
.margin-row {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
}
.margin-input {
  width: 70px;
  height: 26px;
  padding: 0 6px;
  border: 1px solid var(--el-border-color, #dcdfe6);
  border-radius: var(--radius-micro);
  background: var(--el-bg-color, #fff);
  color: inherit;
}
.margin-row .unit {
  color: var(--el-text-color-secondary, #697589);
}
.rules-footer {
  display: flex;
  align-items: center;
  gap: 8px;
}
.footer-fill {
  flex: 1;
}
.footer-warn {
  font-size: 12px;
  color: var(--el-color-danger, #d24a41);
}
.mini-btn {
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--el-border-color, #dcdfe6);
  border-radius: var(--radius-control);
  background: var(--el-bg-color, #fff);
  color: var(--el-text-color-regular, #3b4557);
  font-size: 12px;
  cursor: pointer;
}
.mini-btn:hover {
  border-color: var(--el-color-primary, #4a69bd);
  color: var(--el-color-primary, #4a69bd);
}
.mini-btn.primary {
  background: var(--el-color-primary, #4a69bd);
  border-color: var(--el-color-primary, #4a69bd);
  color: #fff;
}
.mini-btn.primary:hover {
  opacity: 0.9;
  color: #fff;
}
@media (max-width: 640px) {
  .rules-split {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
