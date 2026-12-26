<!--
  「复制」块：模板里勾选要复制哪些块，条目里点一下把它们的内容拷走。

  条目里可以**单独改**这一条要复制哪些块（值存在条目的 `{复制: [...]}` 里），
  这样同一套模板下「A 条复制三块、B 条只复制一块」不用建两个模板。

  默认格式：一个块一行，只复制值、不带「块名：」前缀。
-->
<script setup lang="ts">
import { computed, ref } from 'vue'
import { DocumentCopy } from '@element-plus/icons-vue'

import { copyText } from '../../api/clipboard'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  /** 模板里勾的块键（条目没覆盖时用这一份） */
  keys: string[]
  /** 条目里的覆盖值（`{复制: [键…]}`） */
  override?: unknown
  /** 可选的块键（条目里改指向时的候选；不含本块自己） */
  candidates?: string[]
  /** 覆盖值变化时回写条目 */
  onOverride?: (value: unknown) => void
  /** 取块当前值 */
  valueOf: (key: string) => string
  /** 块键 → 显示名（提示里用，读不到就用键） */
  labelOf: (key: string) => string
  readonly?: boolean
}>()

const busy = ref(false)

/** 条目里覆盖过的那份（没有就是 null）。 */
const overridden = computed<string[] | null>(() => {
  const raw = props.override
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return null
  const list = (raw as Record<string, unknown>).复制
  if (!Array.isArray(list)) return null
  return list.map((item) => String(item)).filter(Boolean)
})

/** 实际复制哪些块：条目覆盖优先。 */
const picked = computed(() => overridden.value ?? props.keys)

/** 拼出来的文本（也显示在块里，方便看清楚会拷什么） */
const text = computed(() =>
  picked.value
    .map((key) => {
      const value = props.valueOf(key).trim()
      if (!value) return ''
      // 只复制值，不带「块名：」前缀（用户要求）
      return value
    })
    .filter(Boolean)
    .join('\n')
)

/** 在条目里改这一条要复制哪些块（不影响别的条目）。 */
function pickKeys(list: string[]) {
  props.onOverride?.({ 复制: list })
}

/** 回到模板里的配置（删掉条目上的覆盖值）。 */
function resetToTemplate() {
  props.onOverride?.(null)
}

async function doCopy() {
  if (!text.value) {
    toastError(new Error('勾选的块都还没有内容'), '没东西可复制')
    return
  }
  busy.value = true
  try {
    await copyText(text.value)
    toastOk(`已复制 ${picked.value.length} 个块`)
  } catch (err) {
    toastError(err, '复制失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="copy">
    <div class="head">
      <!-- 编辑态：条目里可以直接改指向；查看态只显示结果 -->
      <el-select
        v-if="!readonly && candidates && candidates.length"
        :model-value="picked"
        multiple
        collapse-tags
        collapse-tags-tooltip
        size="small"
        filterable
        placeholder="选要复制的块"
        class="block-pick"
        @update:model-value="pickKeys(($event as string[]) ?? [])"
      >
        <el-option v-for="key in candidates" :key="key" :label="labelOf(key)" :value="key" />
      </el-select>
      <span v-else class="hint">
        复制：{{ picked.map(labelOf).join(' / ') || '（模板里没勾块）' }}
      </span>
      <el-button
        v-if="!readonly && overridden"
        size="small"
        text
        title="丢掉这一条的单独设置，回到模板里的配置"
        @click="resetToTemplate"
      >
        恢复模板
      </el-button>
      <span class="fill" />
      <el-button size="small" :icon="DocumentCopy" :loading="busy" @click="doCopy">
        复制
      </el-button>
    </div>
    <pre v-if="text" class="preview mono selectable">{{ text }}</pre>
  </div>
</template>

<style scoped>
.copy {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex-wrap: wrap;
}

.block-pick {
  min-width: 190px;
  max-width: 320px;
}

.fill {
  flex: 1;
}

.preview {
  margin: 0;
  padding: 6px 10px;
  border: 1px dashed var(--line);
  border-radius: var(--radius-control);
  font-size: var(--font-size-sm);
  color: var(--muted);
  max-height: 120px;
  overflow: auto;
  white-space: pre-wrap;
  user-select: text;
}
</style>
