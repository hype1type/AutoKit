<script setup lang="ts">
/**
 * 带本地草稿的输入框：`:model-value` 是数据算出来的**规范文本**，这里只负责别让
 * 还没打完的字被规范文本顶回去。
 *
 * 为什么需要它：Element Plus 的 `el-input` 在每次 `input` 事件后都会 `nextTick`
 * 把原生输入框的值重置成 `props.modelValue`。如果父组件在 `@update:model-value`
 * 里立刻把输入解析、规范化回同一个值（`"0."` → `0` → 显示 `"0"`），小数点 / 分隔符
 * 这类**中间态**就会被当场抹掉，接着敲的字符直接接在前一位后面（`0.5` 变成 `05`）。
 *
 * 做法：输入期间显示本地草稿（用户原文），同时照常把原文抛给父组件解析；
 * 失焦后回到父组件给的规范文本，外部改值（撤销、切条目）自动跟上。
 */
import { nextTick, ref, watch } from 'vue'

const props = defineProps<{ modelValue: string }>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: string): void
  (e: 'focus', event: FocusEvent): void
  (e: 'blur', event: FocusEvent): void
}>()

const draft = ref(props.modelValue)

/** 本次输入引起的父级回写不算「外部改值」，别拿规范文本把草稿冲掉。 */
let selfTyping = false

watch(
  () => props.modelValue,
  (next) => {
    if (!selfTyping) draft.value = next
  }
)

function onInput(value: string): void {
  draft.value = String(value ?? '')
  selfTyping = true
  emit('update:modelValue', draft.value)
  void nextTick(() => {
    selfTyping = false
  })
}

function onFocus(event: FocusEvent): void {
  emit('focus', event)
}

function onBlur(event: FocusEvent): void {
  draft.value = props.modelValue
  selfTyping = false
  emit('blur', event)
}
</script>

<template>
  <el-input
    :model-value="draft"
    @update:model-value="onInput"
    @focus="onFocus"
    @blur="onBlur"
  />
</template>