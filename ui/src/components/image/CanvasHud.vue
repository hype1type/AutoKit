<script setup lang="ts">
/**
 * 图片底部的 HUD 条：标题 / 缩放比例 / 光标读数 / 一排小按钮。
 *
 * 从 `ImageCanvas.vue` 拆出来的：那一条只吃几个数、只发几个事件，和画布本体
 * （指针、缩放、裁剪）没有关系 —— 但样式占了几十行，混在画布组件里读不下去。
 * 父组件用 `#tools` 插槽往里加自己的按钮（图片区那边挂的是「借用 / 换图」之类）。
 */
withDefaults(defineProps<{
  title: string
  /** 已格式化的缩放比例（`78%`）。 */
  zoom: string
  /** 光标在源图上的读数；空串 = 不显示。 */
  readout: string
  /** 有图才能点旋转 / 适应 / 1:1。 */
  hasImage: boolean
  cropMode: boolean
  /** Android 隐藏「框选裁剪」：只有显式为 false 才不显示那颗按钮。 */
  allowCrop?: boolean
}>(), { allowCrop: true })

const emit = defineEmits<{
  (e: 'rotate', degrees: number): void
  (e: 'fit'): void
  (e: 'actual-size'): void
  (e: 'preview'): void
  (e: 'toggle-crop'): void
}>()
</script>

<template>
  <div class="hud">
    <span class="tag">{{ title }}</span>
    <span class="zoom mono">{{ zoom }}</span>
    <span v-if="readout" class="zoom mono readout">{{ readout }}</span>
    <span class="fill" />
    <button class="hbtn" title="逆时针转 90°" :disabled="!hasImage" @click="emit('rotate', -90)">
      ↺
    </button>
    <button class="hbtn" title="顺时针转 90°" :disabled="!hasImage" @click="emit('rotate', 90)">
      ↻
    </button>
    <button class="hbtn" title="适应窗口" :disabled="!hasImage" @click="emit('fit')">⤢</button>
    <button class="hbtn" title="看大图" :disabled="!hasImage" @click="emit('preview')">⤡</button>
    <button class="hbtn" title="原始大小 100%" :disabled="!hasImage" @click="emit('actual-size')">
      1:1
    </button>
    <button
      v-if="allowCrop !== false"
      class="hbtn"
      :class="{ on: cropMode }"
      title="框选裁剪：进裁剪模式后拖几块，再「生成并挂图」"
      :disabled="!hasImage"
      @click="emit('toggle-crop')"
    >
      ⛶
    </button>
    <slot name="tools" />
  </div>
</template>

<style scoped>
.hud {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 26px;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 0 6px;
  background: color-mix(in srgb, var(--panel) 82%, transparent);
  border-top: 1px solid var(--border);
  font-size: var(--font-size-xs);
}

.tag {
  color: var(--muted);
  max-width: 40%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.zoom {
  color: var(--accent-deep);
}

.fill {
  flex: 1;
}

.hbtn {
  height: 18px;
  min-width: 22px;
  padding: 0 4px;
  font-size: var(--font-size-xs);
  line-height: 1;
  border-radius: var(--radius-micro);
  background: transparent;
  border: 1px solid transparent;
  color: var(--muted);
}

.hbtn:hover:not(:disabled) {
  border-color: var(--border);
  background: var(--panel);
}

.hbtn.on {
  background: var(--accent-soft);
  color: var(--accent-deep);
  border-color: var(--accent);
}
</style>
