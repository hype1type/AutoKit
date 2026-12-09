<script setup lang="ts">
/**
 * 就地编辑的一行文字：平时是文字，点一下变输入框。
 *
 * 「平时是文字」有代价 —— 看不出能改。所以做了三件事补：
 *
 * 1. 空值时显示灰色 placeholder，形状上像「缺了一块」，比一行空输入框更提示人补；
 * 2. hover 时浮出一条虚线底边，`title` 写「点击修改」；
 * 3. 编辑中和不编辑时占同一条基线，切换不跳行。
 *
 * **只在 blur / Enter 时提交，值没变就不 emit**。否则「点进去看一眼」也会把草稿
 * 标成未保存 —— 那个标记一出现，人就再也分不清哪些是真的改了。
 */
import { nextTick, ref } from 'vue'

const props = withDefaults(
  defineProps<{
    modelValue: string
    placeholder?: string
    /** 等宽字体（编号、图号这类要能逐字对齐的）。 */
    mono?: boolean
  }>(),
  { placeholder: '未填', mono: false }
)

const emit = defineEmits<{ (e: 'update:modelValue', value: string): void }>()

const editing = ref(false)
const draft = ref('')
const input = ref<HTMLInputElement | null>(null)

async function start(): Promise<void> {
  draft.value = props.modelValue
  editing.value = true
  await nextTick()
  input.value?.focus()
  input.value?.select()
}

/** 提交：**空串也照样提交**（清空是一个正当操作，只是显示回 placeholder）。 */
function commit(): void {
  if (!editing.value) return
  editing.value = false
  const value = draft.value.trim()
  if (value !== props.modelValue) emit('update:modelValue', value)
}

/** Esc 放弃：`editing` 先落回 false，blur 再触发也不会提交。 */
function cancel(): void {
  editing.value = false
}
</script>

<template>
  <input
    v-if="editing"
    ref="input"
    v-model="draft"
    class="inline"
    :class="{ mono }"
    @blur="commit"
    @keyup.enter="commit"
    @keyup.esc="cancel"
  />
  <span
    v-else
    class="inline-text"
    :class="{ mono, empty: !modelValue }"
    title="点击修改"
    @click="start"
  >{{ modelValue || placeholder }}</span>
</template>

<style scoped>
.inline,
.inline-text {
  min-width: 0;
  padding: 1px 3px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  font-size: inherit;
  line-height: inherit;
  color: var(--text);
}

.inline-text {
  cursor: text;
  border-bottom-color: transparent;
}

.inline-text:hover {
  border-bottom-color: var(--border);
}

.inline-text.empty {
  color: var(--hint-text);
}

.inline {
  width: 100%;
  background: var(--panel);
  border-color: var(--accent);
  outline: none;
}

.mono {
  font-family: var(--font-mono);
}
</style>
