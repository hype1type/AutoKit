<script setup lang="ts">
/**
 * PDF 取图的画布区：一张 canvas + 每块的删除徽章 + 中央提示。
 *
 * 这里**只负责 DOM**：指针事件原样往上抛，坐标换算、拖框、缩放都在父组件里
 * （那些状态和右侧清单、状态栏是同一份，放两处必然对不上）。抽出来的理由是
 * 这块的样式（高分屏位图、徽章定位、平移光标）和父组件的业务逻辑没有关系。
 */
import { ref } from 'vue'

import type { CropBadge } from '../../ui/pdfSlots'

defineProps<{
  badges: CropBadge[]
  /** 画布中间压的一句话（加载中 / 报错 / 还没打开 PDF）。 */
  hint: string
  /** 正在右键拖动画面：光标换成抓手。 */
  panning: boolean
}>()

const emit = defineEmits<{
  pointerDown: [event: PointerEvent]
  pointerMove: [event: PointerEvent]
  pointerUp: [event: PointerEvent]
  pointerCancel: []
  pointerLeave: []
  wheel: [event: WheelEvent]
  removeBadge: [index: number]
}>()

const host = ref<HTMLDivElement | null>(null)
const canvas = ref<HTMLCanvasElement | null>(null)

/** 父组件要拿这两个元素去测量尺寸、读鼠标相对位置、抓指针。 */
defineExpose({ host, canvas })
</script>

<template>
  <div ref="host" class="canvas-host" :class="{ panning }">
    <canvas
      ref="canvas"
      @pointerdown="emit('pointerDown', $event)"
      @pointermove="emit('pointerMove', $event)"
      @pointerup="emit('pointerUp', $event)"
      @pointercancel="emit('pointerCancel')"
      @pointerleave="emit('pointerLeave')"
      @wheel.prevent="emit('wheel', $event)"
      @contextmenu.prevent
    />
    <!-- 每块的左上角徽章：点一下就删掉这一块 -->
    <button
      v-for="badge in badges"
      :key="badge.index"
      type="button"
      class="badge"
      :style="{
        left: `${badge.left}px`,
        top: `${badge.top}px`,
        background: badge.color
      }"
      :title="`删掉这块（${badge.label}）`"
      @pointerdown.stop
      @click.stop="emit('removeBadge', badge.index)"
    >{{ badge.label }}</button>
    <div v-if="hint" class="canvas-hint">{{ hint }}</div>
  </div>
</template>

<style scoped>
.canvas-host {
  position: relative;
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  margin: 8px;
  background: var(--toolbar-bg);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  cursor: crosshair;
}

.canvas-host.panning {
  cursor: grabbing;
}

canvas {
  position: absolute;
  inset: 0;
  display: block;
  /* canvas 是「替换元素」：只写 inset 不会像 div 那样被撑开（auto 宽高会退回 300×150），
     所以这里必须把 CSS 尺寸显式给成 100%，位图分辨率交给 JS 按 dpr 设。 */
  width: 100%;
  height: 100%;
  /* 触屏 / 触控笔拖动交给 pointer 事件自己处理，别被系统的滚动手势抢走 */
  touch-action: none;
}

/* 徽章固定在框的左上角（跟旧版一样）；超出画布的部分被 overflow 裁掉 */
.badge {
  position: absolute;
  display: flex;
  align-items: center;
  height: 16px;
  padding: 0 4px;
  font-family: inherit;
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-bold);
  line-height: 16px;
  color: var(--text-on-accent);
  white-space: nowrap;
  cursor: pointer;
  border: 0;
  border-radius: var(--radius-sm);
  opacity: 0.92;
}

.badge:hover {
  opacity: 1;
}

.canvas-hint {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 0 24px;
  font-size: var(--font-size-sm);
  line-height: 1.7;
  color: var(--muted);
  text-align: center;
  pointer-events: none;
}
</style>
