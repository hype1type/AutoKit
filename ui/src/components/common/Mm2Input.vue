<script setup lang="ts">
/**
 * 线径输入框（`mm² × 100` 的整数 ↔ 人看的 `1.5`）。
 *
 * 为什么不是一行 `el-input` + `@update:model-value`：受控回写会把「还没打完的字」
 * 冲成规范化文本，`1.` 一按小数点就没了 —— 详见 `ui/mm2Draft.ts` 顶部。
 * 这里把草稿留在组件里，数据照旧实时写回（保存、脏标记、撤销都不变）。
 */
import { computed, ref, watch } from 'vue'
import { keepMm2Draft, showMm2, typeMm2 } from '../../ui/mm2Draft'

const props = withDefaults(
  defineProps<{
    modelValue: number | null
    placeholder?: string
    disabled?: boolean
  }>(),
  { placeholder: '1.5', disabled: false }
)

const emit = defineEmits<{
  (e: 'update:modelValue', value: number | null): void
  (e: 'dirty'): void
  (e: 'checkpoint'): void
}>()

/** `null` = 没有草稿，显示按数据格式化。 */
const draft = ref<string | null>(null)

const text = computed<string>({
  get: () => showMm2(draft.value, props.modelValue),
  set: (value: string) => {
    const typed = typeMm2(value)
    draft.value = typed.draft
    if (typed.value !== props.modelValue) {
      emit('update:modelValue', typed.value)
      emit('dirty')
    }
  }
})

/** 外部改了线径（孔位同步、撤销）就把草稿作废；自己打的字引起的变更要留着。 */
watch(
  () => props.modelValue,
  (next) => {
    if (draft.value !== null && !keepMm2Draft(draft.value, next)) draft.value = null
  }
)

/** 失焦 / 回车：丢掉草稿，`1.` 这类半截字统一收成能存的数。 */
function commit(): void {
  draft.value = null
}
</script>

<template>
  <el-input
    v-model="text"
    size="small"
    :placeholder="placeholder"
    :disabled="disabled"
    @focus="emit('checkpoint')"
    @blur="commit"
    @keyup.enter="commit"
  />
</template>