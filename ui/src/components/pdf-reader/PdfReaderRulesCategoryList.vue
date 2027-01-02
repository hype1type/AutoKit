<script setup lang="ts">
/**
 * 分类规则弹窗 · 分类顺序与正则列表。
 * 草稿归对话框持有，这里只按 props 画，编辑动作全部 emit 回对话框。
 */
import {
  compilePattern,
  type ReaderCategory
} from '../../ui/pdfReader'

interface CategoryPreview {
  groups: number
  total: number
  samples: string[]
}

defineProps<{
  categories: ReaderCategory[]
  textsCount: number
  previewByCat: Map<string, CategoryPreview>
}>()

const emit = defineEmits<{
  (e: 'update-name', id: string, value: string): void
  (e: 'update-patterns', id: string, value: string): void
  (e: 'move', index: number, delta: number): void
  (e: 'remove', id: string): void
}>()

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
</script>

<template>
  <div class="cat-list">
    <div
      v-for="(cat, idx) in categories"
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
          :disabled="idx === 0 || cat.kind === 'fallback' || categories[idx - 1]?.kind === 'fallback'"
          @click="emit('move', idx, -1)"
        >↑</button>
        <button
          type="button"
          class="arrow-btn"
          title="下移"
          :disabled="cat.kind === 'fallback' || categories[idx + 1]?.kind === 'fallback'"
          @click="emit('move', idx, 1)"
        >↓</button>
      </div>

      <div class="cat-main">
        <div class="cat-line">
          <input
            v-if="cat.kind === 'regex'"
            :value="cat.name"
            class="cat-name-input"
            maxlength="20"
            placeholder="分类名称"
            @input="emit('update-name', cat.id, ($event.target as HTMLInputElement).value)"
          />
          <strong v-else class="cat-name">{{ cat.name }}</strong>
          <span v-if="cat.kind === 'terminal'" class="cat-badge">正则粗筛 + 端子解析</span>
          <span v-else-if="cat.kind === 'fallback'" class="cat-badge muted">兜底（固定在最后）</span>
          <span v-else class="cat-badge muted">正则 {{ cat.patterns.length }} 条</span>
          <span
            v-if="textsCount && previewByCat.get(cat.id)"
            class="cat-hit"
            :title="`当前页命中 ${previewByCat.get(cat.id)?.groups ?? 0} 组 / ${previewByCat.get(cat.id)?.total ?? 0} 处`"
          >{{ previewByCat.get(cat.id)?.groups ?? 0 }} 组 / {{ previewByCat.get(cat.id)?.total ?? 0 }} 处</span>
          <button
            v-if="cat.kind === 'regex'"
            type="button"
            class="del-btn"
            title="删除这个分类"
            @click="emit('remove', cat.id)"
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
            @input="emit('update-patterns', cat.id, ($event.target as HTMLTextAreaElement).value)"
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
</template>

<style scoped>
.cat-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-height: min(46vh, 430px);
  overflow: auto;
  padding-right: 2px;
}
.cat-row {
  display: flex;
  gap: 8px;
  padding: 7px 8px;
  border: 1px solid var(--el-border-color-lighter, #e4e7ed);
  border-radius: var(--radius-panel);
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
  border-radius: var(--radius-micro);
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
  gap: 5px;
}
.cat-line {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 5px 6px;
}
.cat-name {
  font-size: 13px;
}
.cat-name-input {
  width: 140px;
  max-width: 100%;
  height: 26px;
  padding: 0 7px;
  border: 1px solid var(--el-border-color, #dcdfe6);
  border-radius: var(--radius-micro);
  background: var(--el-bg-color, #fff);
  color: inherit;
  font-size: 13px;
}
.cat-badge {
  font-size: 11px;
  padding: 1px 6px;
  border-radius: var(--radius-pill);
  background: var(--el-color-primary-light-9, #eaf0fb);
  color: var(--el-color-primary, #34509b);
  white-space: nowrap;
}
.cat-badge.muted {
  background: var(--el-fill-color, #f0f2f5);
  color: var(--el-text-color-secondary, #697589);
}
.cat-hit {
  font-size: 11px;
  padding: 1px 6px;
  border-radius: var(--radius-pill);
  background: var(--el-fill-color, #f0f2f5);
  color: var(--el-text-color-regular, #3b4557);
  white-space: nowrap;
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
  min-height: 40px;
  padding: 5px 7px;
  border: 1px solid var(--el-border-color, #dcdfe6);
  border-radius: var(--radius-control);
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
  font-size: 11px;
  color: var(--el-text-color-secondary, #697589);
  line-height: 1.45;
}
.cat-note code {
  font-family: var(--dw-mono, Consolas, monospace);
  padding: 0 3px;
  border-radius: var(--radius-micro);
  background: var(--el-fill-color, #f0f2f5);
}
</style>
