<script setup lang="ts">
/**
 * 符号库矢量图元（24×24）的内联渲染。
 *
 * 用于器件页选择器 / 映射图、符号库与原理图节点 —— 同一份 SymbolDef，同一套
 * symbolInner 画法，不在各页面再抄一套 SVG。
 */
import { computed } from 'vue'

import { symbolInner, type SymbolDef } from '../../ui/symbolLibrary'

const props = withDefaults(
  defineProps<{
    sym: SymbolDef
    size?: number
    x?: number
    y?: number
  }>(),
  { size: 24, x: 0, y: 0 }
)

const inner = computed(() => symbolInner(props.sym))
</script>

<template>
  <svg
    class="sym-glyph"
    :x="x"
    :y="y"
    :width="size"
    :height="size"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.4"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <!-- eslint-disable-next-line vue/no-v-html -->
    <g v-html="inner" />
  </svg>
</template>

<style scoped>
.sym-glyph {
  display: block;
  flex: 0 0 auto;
  overflow: visible;
}
</style>