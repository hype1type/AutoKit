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
  compilePattern,
  defaultReaderConfig,
  splitPatterns,
  validateReaderConfig,
  type ReaderCategory,
  type ReaderConfig
} from '../../ui/pdfReader'

const props = defineProps<{
  modelValue: boolean
  config: ReaderConfig
  /** 当前端子代号册名（没有自定义册时就是内置 DIN）。 */
  bookLabel: string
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

function patternErrors(cat: ReaderCategory): string[] {
  const errors: string[] = []
  cat.patterns.forEach((pattern, idx) => {
    if (!pattern.trim()) {
      errors.push(`第 ${idx + 1} 条为空表达式`)
      return
    }
    const res = compilePattern(pattern.trim())
    if (!res.ok) errors.push(`第 ${idx + 1} 条：${res.error}`)
  })
  return errors
}

function setPatterns(cat: ReaderCategory, text: string): void {
  cat.patterns = splitPatterns(text)
}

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

function removeCategory(cat: ReaderCategory): void {
  if (cat.kind !== 'regex') return
  draft.value.categories = draft.value.categories.filter((item) => item.id !== cat.id)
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
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    title="读图 · 分类规则"
    width="720px"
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

      <div class="cat-head">
        <span class="block-title">分类顺序与正则</span>
        <button type="button" class="mini-btn" @click="addCategory">＋ 添加分类</button>
      </div>

      <div class="cat-list">
        <div
          v-for="(cat, idx) in draft.categories"
          :key="cat.id"
          class="cat-row"
          :class="{ fallback: cat.kind === 'fallback', terminal: cat.kind === 'terminal' }"
        >
          <div class="cat-order">
            <span class="order-num">{{ idx + 1 }}</span>
            <button
              type="button"
              class="arrow-btn"
              title="上移"
              :disabled="idx === 0 || cat.kind === 'fallback' || draft.categories[idx - 1]?.kind === 'fallback'"
              @click="moveCategory(idx, -1)"
            >↑</button>
            <button
              type="button"
              class="arrow-btn"
              title="下移"
              :disabled="cat.kind === 'fallback' || draft.categories[idx + 1]?.kind === 'fallback'"
              @click="moveCategory(idx, 1)"
            >↓</button>
          </div>

          <div class="cat-main">
            <div class="cat-line">
              <input
                v-if="cat.kind === 'regex'"
                v-model="cat.name"
                class="cat-name-input"
                maxlength="20"
                placeholder="分类名称"
              />
              <strong v-else class="cat-name">{{ cat.name }}</strong>
              <span v-if="cat.kind === 'terminal'" class="cat-badge">正则粗筛 + 端子解析</span>
              <span v-else-if="cat.kind === 'fallback'" class="cat-badge muted">兜底（固定在最后）</span>
              <span v-else class="cat-badge muted">正则 {{ cat.patterns.length }} 条</span>
              <button
                v-if="cat.kind === 'regex'"
                type="button"
                class="del-btn"
                title="删除这个分类"
                @click="removeCategory(cat)"
              >删除</button>
            </div>

            <template v-if="cat.kind !== 'fallback'">
              <textarea
                class="pattern-input"
                rows="2"
                spellcheck="false"
                :placeholder="
                  cat.kind === 'terminal'
                    ? '端子号粗筛正则（每行一条，OR 关系），过了正则再查端子代号册'
                    : '每行一条正则（多条为 OR 关系），例如：^左前|右后$'
                "
                :value="cat.patterns.join('\n')"
                @input="setPatterns(cat, ($event.target as HTMLTextAreaElement).value)"
              />
              <div v-if="patternErrors(cat).length" class="pattern-error">
                {{ patternErrors(cat)[0] }}
              </div>
            </template>
            <p v-if="cat.kind === 'terminal'" class="cat-note">
              先用上面的正则粗筛端子号（不命中就不做端子解析），再用设置里的端子代号册解析：
              全匹配优先；开启前缀匹配时，图里的 <code>12345</code> 可按 <code>12</code> +
              流水号 <code>345</code> 认出。
            </p>
            <p v-else-if="cat.kind === 'fallback'" class="cat-note">
              未命中上面任何分类的文字都会集中在这里。
            </p>
          </div>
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
  gap: 12px;
  color: var(--el-text-color-primary, #1d2433);
}
.rules-tip {
  margin: 0;
  font-size: 12px;
  color: var(--el-text-color-secondary, #697589);
  line-height: 1.6;
}
.block-title {
  font-size: 13px;
  font-weight: 600;
}
.mode-block {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 12px;
  border: 1px solid var(--el-border-color-lighter, #e4e7ed);
  border-radius: 8px;
  background: var(--el-fill-color-lighter, #fafafa);
}
.mode-options {
  display: flex;
  gap: 10px;
  flex-wrap: wrap;
}
.mode-card {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  flex: 1 1 260px;
  padding: 8px 10px;
  border: 1px solid var(--el-border-color, #dcdfe6);
  border-radius: 6px;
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
}
.cat-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-height: 320px;
  overflow: auto;
  padding-right: 2px;
}
.cat-row {
  display: flex;
  gap: 10px;
  padding: 8px 10px;
  border: 1px solid var(--el-border-color-lighter, #e4e7ed);
  border-radius: 8px;
  background: var(--el-bg-color, #fff);
}
.cat-row.fallback {
  background: var(--el-fill-color-light, #f5f7fa);
}
.cat-order {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  width: 24px;
  flex: none;
}
.order-num {
  font-size: 11px;
  color: var(--el-text-color-secondary, #909399);
}
.arrow-btn {
  width: 22px;
  height: 20px;
  padding: 0;
  border: 1px solid var(--el-border-color, #dcdfe6);
  border-radius: 4px;
  background: var(--el-bg-color, #fff);
  color: var(--el-text-color-regular, #3b4557);
  cursor: pointer;
  line-height: 1;
}
.arrow-btn:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}
.cat-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.cat-line {
  display: flex;
  align-items: center;
  gap: 8px;
}
.cat-name {
  font-size: 13px;
}
.cat-name-input {
  width: 160px;
  height: 26px;
  padding: 0 8px;
  border: 1px solid var(--el-border-color, #dcdfe6);
  border-radius: 4px;
  background: var(--el-bg-color, #fff);
  color: inherit;
  font-size: 13px;
}
.cat-badge {
  font-size: 11px;
  padding: 1px 6px;
  border-radius: 999px;
  background: var(--el-color-primary-light-9, #eaf0fb);
  color: var(--el-color-primary, #34509b);
  white-space: nowrap;
}
.cat-badge.muted {
  background: var(--el-fill-color, #f0f2f5);
  color: var(--el-text-color-secondary, #697589);
}
.del-btn {
  margin-left: auto;
  border: 0;
  background: transparent;
  color: var(--el-color-danger, #d24a41);
  font-size: 12px;
  cursor: pointer;
}
.pattern-input {
  width: 100%;
  box-sizing: border-box;
  resize: vertical;
  min-height: 46px;
  padding: 6px 8px;
  border: 1px solid var(--el-border-color, #dcdfe6);
  border-radius: 5px;
  background: var(--el-bg-color, #fff);
  color: inherit;
  font-family: var(--dw-mono, Consolas, monospace);
  font-size: 12px;
  line-height: 1.5;
}
.pattern-error {
  font-size: 11px;
  color: var(--el-color-danger, #d24a41);
}
.cat-note {
  margin: 0;
  font-size: 12px;
  color: var(--el-text-color-secondary, #697589);
  line-height: 1.55;
}
.cat-note code {
  font-family: var(--dw-mono, Consolas, monospace);
  padding: 0 3px;
  border-radius: 3px;
  background: var(--el-fill-color, #f0f2f5);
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
  border-radius: 4px;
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
  border-radius: 6px;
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
</style>
