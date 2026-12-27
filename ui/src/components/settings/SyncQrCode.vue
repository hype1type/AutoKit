<script setup lang="ts">
/** 把后端给的二维码模块矩阵画成 SVG；固定白底黑块，深色主题下也能被手机扫出来。 */
import { computed } from 'vue'

const props = defineProps<{
  matrix: boolean[][]
}>()

const side = computed(() => props.matrix.length)

/** 把每一行相邻黑块合并成一段横条，路径比逐格 rect 短很多。 */
const path = computed(() => {
  const parts: string[] = []
  for (let y = 0; y < props.matrix.length; y++) {
    const row = props.matrix[y] || []
    let x = 0
    while (x < row.length) {
      if (!row[x]) {
        x++
        continue
      }
      const start = x
      while (x < row.length && row[x]) x++
      const run = x - start
      parts.push(`M${start} ${y}h${run}v1h-${run}z`)
    }
  }
  return parts.join('')
})
</script>

<template>
  <svg
    v-if="side > 0"
    class="qr-svg"
    :viewBox="`-4 -4 ${side + 8} ${side + 8}`"
    shape-rendering="crispEdges"
    role="img"
    aria-label="局域网同步二维码"
  >
    <rect :x="-4" :y="-4" :width="side + 8" :height="side + 8" fill="#ffffff" />
    <path :d="path" fill="#111111" />
  </svg>
</template>

<style scoped>
.qr-svg {
  display: block;
  width: 100%;
  height: 100%;
}
</style>