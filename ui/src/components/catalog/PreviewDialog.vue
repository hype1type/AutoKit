<script setup lang="ts">
/**
 * 看大图（旧版 catalog/preview.rs）。
 *
 * 一个图片块 / 一条编号常常挂好几张图，所以 ← → 在**这一组**里换图；
 * Esc 只关这一层（它盖在历史 / 回收站上面，先关它）。
 *
 * 缩放口径（旧版 `preview.zoom` 是「相对整页适应的倍数」）：
 *  - 适应窗口 = zoom 1（图片按窗口等比铺满）；
 *  - 1:1      = 让**图上 1 个像素对屏幕上 1 个像素**，所以 zoom 要反算成 1/适应比例；
 *  - 百分比显示的是**真实比例**（显示像素 / 原图像素），不是内部 zoom。
 *
 * 旧版大图没有「旋转」按钮（旋转角是图片本身的属性，在图片栏里转），所以这里也去掉了
 * —— 之前那个「复位」和「旋转」点了效果一样，就是因为两个按钮都在重置 zoom/offset。
 */
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { ArrowLeft, ArrowRight, ZoomIn, ZoomOut } from '@element-plus/icons-vue'

import { imageBytes } from '../../api/image'
import { toastError } from '../../ui/feedback'
import { makeBlobUrl, releaseBlobUrl } from '../../ui/blobUrl'
import { useHotkeys } from '../../ui/hotkeys'

const props = defineProps<{
  modelValue: boolean
  /** 要看的图（绝对路径），按顺序左右切换。 */
  paths: string[]
  start?: number
  title?: string
}>()

const emit = defineEmits<{ (e: 'update:modelValue', value: boolean): void }>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const index = ref(props.start ?? 0)
const url = ref('')
/** 内部倍数：1 = 整页适应窗口（和旧版同一个口径）。 */
const zoom = ref(1)
const natural = ref({ w: 0, h: 0 })
const stage = ref<HTMLDivElement | null>(null)
const stageSize = ref({ w: 0, h: 0 })
let observer: ResizeObserver | null = null
/** 平移（旧版 preview_drag）：放大到超过窗口时拖动看图。 */
const offset = ref({ x: 0, y: 0 })
const dragging = ref(false)
let dragFrom = { x: 0, y: 0 }
let dragOrigin = { x: 0, y: 0 }

/** 整页适应时「原图 1 像素 = 屏幕多少像素」的比例。 */
const fitScale = computed(() => {
  const { w, h } = natural.value
  const box = stageSize.value
  if (w <= 0 || h <= 0 || box.w <= 0 || box.h <= 0) return 1
  return Math.min(box.w / w, box.h / h, 1)
})

/** 屏幕上真实的显示比例（1 = 原始大小）。 */
const displayScale = computed(() => fitScale.value * zoom.value)
const percentText = computed(() => `${Math.round(displayScale.value * 100)}%`)

function measure() {
  const el = stage.value
  if (!el) return
  const rect = el.getBoundingClientRect()
  stageSize.value = { w: Math.max(1, rect.width), h: Math.max(1, rect.height) }
}

function startDrag(event: MouseEvent) {
  dragging.value = true
  dragFrom = { x: event.clientX, y: event.clientY }
  dragOrigin = { ...offset.value }
}

function onDrag(event: MouseEvent) {
  if (!dragging.value) return
  offset.value = {
    x: dragOrigin.x + (event.clientX - dragFrom.x),
    y: dragOrigin.y + (event.clientY - dragFrom.y)
  }
}

function endDrag() {
  dragging.value = false
}

/** 1:1：图上 1 像素对屏幕 1 像素（旧版 preview_actual 反推 zoom 的做法）。 */
function actualSize() {
  const fit = fitScale.value
  zoom.value = fit > 0 && fit < 1 ? 1 / fit : 1
  offset.value = { x: 0, y: 0 }
}

/** 适应窗口（旧版 preview_fit）。 */
function fitWindow() {
  zoom.value = 1
  offset.value = { x: 0, y: 0 }
}

/** 滚轮 / 按钮缩放：按倍数走，以窗口中心为基准。 */
function zoomBy(factor: number) {
  zoom.value = Math.min(16, Math.max(0.1, zoom.value * factor))
}

const current = computed(() => props.paths[index.value] ?? '')
const counter = computed(() =>
  props.paths.length > 1 ? `${index.value + 1} / ${props.paths.length}` : ''
)

async function load() {
  if (!current.value) {
    url.value = ''
    return
  }
  try {
    const bytes = await imageBytes(current.value)
    releaseBlobUrl(url.value)
    url.value = makeBlobUrl(bytes)
    zoom.value = 1
    offset.value = { x: 0, y: 0 }
  } catch (err) {
    toastError(err, '读取大图失败')
  }
}

function onImageLoad(event: Event) {
  const img = event.target as HTMLImageElement
  natural.value = { w: img.naturalWidth || 1, h: img.naturalHeight || 1 }
  measure()
}

function step(delta: number) {
  if (props.paths.length <= 1) return
  index.value = (index.value + delta + props.paths.length) % props.paths.length
}

useHotkeys(() => [
  { key: 'arrowleft', inEditable: true, handler: () => (visible.value ? step(-1) : undefined) },
  { key: 'arrowright', inEditable: true, handler: () => (visible.value ? step(1) : undefined) },
  {
    key: 'escape',
    inEditable: true,
    handler: () => {
      if (visible.value) visible.value = false
    }
  }
])

watch([visible, () => props.paths, () => props.start], () => {
  if (visible.value) {
    index.value = props.start ?? 0
    void load()
    void nextTick(measure)
  }
})
watch(index, () => void load())

watch(visible, (open) => {
  if (open) {
    observer = new ResizeObserver(measure)
    void nextTick(() => {
      if (stage.value) observer?.observe(stage.value)
      measure()
    })
  } else {
    observer?.disconnect()
    observer = null
  }
})

onBeforeUnmount(() => {
  observer?.disconnect()
  releaseBlobUrl(url.value)
})
</script>

<template>
  <el-dialog
    v-model="visible"
    :title="title ?? '看大图'"
    width="86%"
    top="4vh"
    align-center
    append-to-body
    destroy-on-close
    class="preview-dialog"
  >
    <div ref="stage" class="stage">
      <img
        v-if="url"
        :src="url"
        :class="{ dragging }"
        :style="{
          transform: `translate(${offset.x}px, ${offset.y}px) scale(${zoom})`
        }"
        alt=""
        @load="onImageLoad"
        @mousedown.prevent="startDrag"
        @mousemove="onDrag"
        @mouseup="endDrag"
        @mouseleave="endDrag"
        @wheel.prevent="zoomBy(($event as WheelEvent).deltaY < 0 ? 1.15 : 1 / 1.15)"
        @dblclick="actualSize()"
      />
      <div v-else class="hint">没有图</div>
    </div>

    <template #footer>
      <div class="foot">
        <el-button :icon="ArrowLeft" :disabled="paths.length <= 1" @click="step(-1)">
          上一张
        </el-button>
        <span class="counter mono">{{ counter }}</span>
        <el-button :icon="ArrowRight" :disabled="paths.length <= 1" @click="step(1)">
          下一张
        </el-button>
        <span class="sep" />
        <el-button :icon="ZoomOut" @click="zoomBy(1 / 1.25)" />
        <span class="zoom mono">{{ percentText }}</span>
        <el-button :icon="ZoomIn" @click="zoomBy(1.25)" />
        <el-button @click="actualSize">1:1</el-button>
        <el-button @click="fitWindow">适应窗口</el-button>
        <span class="fill" />
        <span class="hint mono path">{{ current }}</span>
        <el-button type="primary" @click="visible = false">关闭（Esc）</el-button>
      </div>
    </template>
  </el-dialog>
</template>

<style scoped>
.stage {
  height: 62vh;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: auto;
  background: var(--sheet-bg);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.stage img {
  max-width: 100%;
  max-height: 100%;
  transition: transform 0.08s ease-out;
  background: #fff;
  user-select: none;
  cursor: grab;
}

.stage img.dragging {
  cursor: grabbing;
  transition: none;
}

.foot {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.counter,
.zoom {
  font-size: 12px;
  color: var(--muted);
  min-width: 48px;
  text-align: center;
}

.path {
  max-width: 32%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.sep {
  width: 1px;
  height: 18px;
  background: var(--border);
  margin: 0 4px;
}

.fill {
  flex: 1;
}
</style>
