<!--
  「判断」块：比较两个块的内容是否相同，相同打 ✅、不同打 ❌。

  配置在**模板**里：`选项 = [块A, 块B]`。比较前把两边都归一化（去首尾空白、行内空白压成一个、
  数组按行拼、对象取 JSON），免得「A 后面多一个空格」被判成不一致。
-->
<script setup lang="ts">
import { computed } from 'vue'
import { Check, Close } from '@element-plus/icons-vue'

const props = defineProps<{
  /** [块A键, 块B键] */
  options: string[]
  /** 取块当前值（原文） */
  valueOf: (key: string) => string
  /** 块键 → 显示名 */
  labelOf: (key: string) => string
}>()

function normalize(text: string): string {
  return text
    .replace(/\r\n/g, '\n')
    .split('\n')
    .map((line) => line.trim().replace(/[ \t]+/g, ' '))
    .join('\n')
    .trim()
}

const leftKey = computed(() => props.options[0] ?? '')
const rightKey = computed(() => props.options[1] ?? '')
const left = computed(() => (leftKey.value ? normalize(props.valueOf(leftKey.value)) : ''))
const right = computed(() => (rightKey.value ? normalize(props.valueOf(rightKey.value)) : ''))
/** 两边都空不算「相同」（没填就没有可比性）。 */
const bothEmpty = computed(() => left.value === '' && right.value === '')
const same = computed(() => !bothEmpty.value && left.value === right.value)
</script>

<template>
  <div class="judge">
    <span class="pairs">
      <span class="mono name">{{ leftKey ? labelOf(leftKey) : '（未选）' }}</span>
      <span class="hint">vs</span>
      <span class="mono name">{{ rightKey ? labelOf(rightKey) : '（未选）' }}</span>
    </span>
    <span class="fill" />
    <el-icon v-if="same" class="mark ok" title="两个块内容相同">
      <Check />
    </el-icon>
    <el-icon v-else class="mark bad" :title="bothEmpty ? '两个块都还是空的' : '两个块内容不同'">
      <Close />
    </el-icon>
    <span class="hint verdict">
      {{ bothEmpty ? '都空' : same ? '相同' : '不同' }}
    </span>
  </div>
</template>

<style scoped>
.judge {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.pairs {
  display: flex;
  align-items: baseline;
  gap: 6px;
  min-width: 0;
  overflow: hidden;
}

.name {
  font-size: var(--font-size-sm);
  color: var(--text);
  max-width: 12em;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.fill {
  flex: 1;
}

.mark {
  font-size: 16px;
  flex: none;
}

.mark.ok {
  color: var(--color-success);
}

.mark.bad {
  color: var(--color-danger);
}

.verdict {
  font-size: var(--font-size-xs);
  flex: none;
}
</style>
