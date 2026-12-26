<script setup lang="ts">
/**
 * 别名输入框（表格里的一格）：逗号分隔，模糊展示 / 提交成 `string[]`。
 *
 * 受控值必须是本地文本：每次输入都按逗号 split/join 回写会把用户刚敲的尾逗号吞掉，
 * 打字过程中光标会跳。所以屏幕上这份 `text` 归自己管，只在外部值确实变了
 * （切条目 / 切册子 / 别处改了别名）时才回填——回填前先比对 parse 结果，
 * 自己刚 emit 出去的那次更新不会被当成外部变化把正在输入的文本重置掉。
 */
import { ref, watch } from 'vue'

const props = defineProps<{ modelValue?: string[] }>()
const emit = defineEmits<{
  (e: 'update:modelValue', value: string[]): void
  (e: 'dirty'): void
}>()

function parseAliases(raw: string): string[] {
  return raw
    .split(/[,，、;；]+/)
    .map((part) => part.trim())
    .filter(Boolean)
}

function dedupe(parts: string[]): string[] {
  const out: string[] = []
  const seen = new Set<string>()
  for (const part of parts) {
    const key = String(part ?? '').toLowerCase()
    if (seen.has(key)) continue
    seen.add(key)
    out.push(part)
  }
  return out
}

function sameList(a: string[], b: string[]): boolean {
  return a.length === b.length && a.every((item, i) => item === b[i])
}

const text = ref((props.modelValue ?? []).join(', '))

watch(
  () => props.modelValue,
  (value) => {
    const next = value ?? []
    if (sameList(parseAliases(text.value), next)) return
    text.value = next.join(', ')
  },
  { deep: true }
)

function onInput(event: Event) {
  text.value = (event.target as HTMLInputElement).value
  emit('update:modelValue', dedupe(parseAliases(text.value)))
  emit('dirty')
}

function onBlur() {
  const next = dedupe(parseAliases(text.value))
  const normalized = next.join(', ')
  if (text.value !== normalized) text.value = normalized
  if (!sameList(next, props.modelValue ?? [])) {
    emit('update:modelValue', next)
    emit('dirty')
  }
}

function blurOnEnter(event: Event) {
  ;(event.target as HTMLInputElement | null)?.blur()
}
</script>

<template>
  <input
    class="cb-cell cb-alias-input"
    :value="text"
    type="text"
    placeholder="别名，逗号分隔"
    spellcheck="false"
    @input="onInput"
    @blur="onBlur"
    @keydown.enter.prevent="blurOnEnter"
  />
</template>