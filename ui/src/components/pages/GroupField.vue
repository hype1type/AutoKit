<script setup lang="ts">
/**
 * 「组合块」：一张卡片里的若干子字段。
 *
 * 值是一个对象 `{子键: 值}`，子字段的形状来自模板（`block.子块`）。所以这个组件
 * 只做两件事：把子字段按两列排开、把每次改动拼回一个新对象交给外面。
 *
 * **为什么不复用 `EntryField.vue`**：那一个靠 `blockKinds` 的注册表分派，组再回去
 * 引用它就成环（blockKinds → GroupField → EntryField → blockKinds）。这里只画
 * 组里允许的那几种录入型字段，代码短，也没有环。
 *
 * 子字段的控件故意做得比主表单朴素：卡片里字号小一档、间距紧一点，
 * 一张卡是「一眼看完的一组参数」，不是又一张表单。
 */
import { computed } from 'vue'

import type { BlockDef } from '../../api/pages'
import { widthOf } from '../../ui/blockWidth'
import AttachField from './AttachField.vue'
import DraftInput from '../common/DraftInput.vue'
import TagsField from './TagsField.vue'

const props = defineProps<{
  block: BlockDef
  /** 组的值：`{子键: 值}`。空 = 还没填过。 */
  modelValue?: Record<string, unknown> | null
  readonly: boolean
  /** 当前工具页名（附件块复制文件时要用）。 */
  pageName: string
  /** 写回整组的值（父组件负责标脏）。 */
  onChange: (value: Record<string, unknown>) => void
}>()

const subs = computed<BlockDef[]>(() => props.block.子块 ?? [])
const data = computed<Record<string, unknown>>(() => props.modelValue ?? {})

/** 子字段读成一行文字：数字 / 布尔 / 数组都当好文字看（和 core 的 `as_text` 一致）。 */
function textOf(key: string): string {
  const raw = data.value[key]
  if (raw === null || raw === undefined) return ''
  if (Array.isArray(raw)) return raw.map((item) => String(item ?? '')).filter(Boolean).join('、')
  if (typeof raw === 'object') return ''
  return String(raw)
}

/** 列表型的子字段（标签 / 附件）按数组存，其余按字符串存。 */
function listOf(key: string): string[] {
  const raw = data.value[key]
  return Array.isArray(raw) ? raw.map((item) => String(item ?? '')) : []
}

function set(key: string, value: unknown) {
  props.onChange({ ...data.value, [key]: value })
}

/** 空值不写进对象：卡片里空着一片 `""` 会让导出稿以为「填了空白」。 */
function setText(key: string, text: string) {
  if (text === '') {
    const next = { ...data.value }
    delete next[key]
    props.onChange(next)
    return
  }
  set(key, text)
}

function setNumber(key: string, text: string) {
  if (text.trim() === '') {
    const next = { ...data.value }
    delete next[key]
    props.onChange(next)
    return
  }
  const value = Number(text)
  set(key, Number.isFinite(value) ? value : text)
}
</script>

<template>
  <div class="group" :class="{ readonly }">
    <div
      v-for="sub in subs"
      :key="sub.键"
      class="sub"
      :style="{ gridColumn: `span ${widthOf(sub)}` }"
    >
      <label class="sub-label">
        {{ sub.显示名 || sub.键 }}
        <span v-if="sub.必填" class="req">*</span>
        <span v-if="sub.单位" class="unit">（{{ sub.单位 }}）</span>
      </label>

      <span v-if="readonly" class="sub-value" :class="{ pre: sub.类型 === '长文本' }">
        {{ textOf(sub.键) || '—' }}
      </span>

      <!-- 标签 / 附件有现成组件，直接用：它们的「只读」本来就是可点的 -->
      <TagsField
        v-else-if="sub.类型 === '标签'"
        :value="textOf(sub.键)"
        :readonly="readonly || undefined"
        :on-change="(text: string) => setText(sub.键, text)"
      />

      <AttachField
        v-else-if="sub.类型 === '附件'"
        :paths="listOf(sub.键)"
        :mode="(sub.选项 ?? [])[0] || '链接'"
        :readonly="readonly || undefined"
        :page-name="pageName"
        :on-change="(list: string[]) => set(sub.键, list)"
      />

      <el-select
        v-else-if="sub.类型 === '下拉'"
        :model-value="textOf(sub.键)"
        size="small"
        clearable
        filterable
        placeholder="（未选）"
        @update:model-value="(value: unknown) => setText(sub.键, String(value ?? ''))"
      >
        <el-option v-for="option in sub.选项" :key="option" :label="option" :value="option" />
      </el-select>

      <el-input
        v-else-if="sub.类型 === '长文本'"
        :model-value="textOf(sub.键)"
        size="small"
        type="textarea"
        :autosize="{ minRows: 2, maxRows: 6 }"
        @update:model-value="(value: string) => setText(sub.键, String(value ?? ''))"
      />

      <DraftInput
        v-else-if="sub.类型 === '数值'"
        :model-value="textOf(sub.键)"
        size="small"
        inputmode="decimal"
        @update:model-value="(value: string) => setNumber(sub.键, value)"
      />

      <el-date-picker
        v-else-if="sub.类型 === '日期'"
        :model-value="textOf(sub.键)"
        size="small"
        type="date"
        value-format="YYYY-MM-DD"
        placeholder="选日期"
        @update:model-value="(value: string) => setText(sub.键, String(value ?? ''))"
      />

      <el-input
        v-else
        :model-value="textOf(sub.键)"
        size="small"
        :placeholder="sub.说明 || (sub.类型 === '链接' ? 'https://… 或本地路径' : '')"
        @update:model-value="(value: string) => setText(sub.键, String(value ?? ''))"
      />
    </div>
  </div>
</template>

<style scoped>
.group {
  display: grid;
  /* 和主表单同一套 12 栏栅格：子字段的 `占宽` 语义与顶层块一致 */
  grid-template-columns: repeat(12, minmax(0, 1fr));
  gap: 8px 14px;
  padding: 8px 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius-micro);
  background: var(--panel-2, transparent);
}

/* 查看态不要那圈框：纸上和只读视图里，卡片的边线很多余 */
.group.readonly {
  border-color: transparent;
  background: transparent;
  padding: 0;
}

.sub {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.sub-label {
  font-size: var(--font-size-xs);
  color: var(--muted);
  display: flex;
  align-items: center;
  gap: 3px;
}

.req {
  color: var(--danger);
}

.unit {
  color: var(--hint-text);
}

.sub-value {
  font-size: var(--font-size-md);
  color: var(--text);
  word-break: break-word;
}

.sub-value.pre {
  white-space: pre-wrap;
}

.sub-hint {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
  line-height: 1.4;
}

.group :deep(.el-select),
.group :deep(.el-input),
.group :deep(.el-date-editor) {
  width: 100%;
}
</style>
