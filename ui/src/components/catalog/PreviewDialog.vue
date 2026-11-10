<script setup lang="ts">
/**
 * 看大图（旧版 catalog/preview.rs）。
 *
 * 现在是**整窗的一层**（`Teleport` 到 body、盖满窗口、自带标题条与工具条），
 * 不再是小 `el-dialog`：
 *  - 它常常是从另一个弹窗（检查单 / 编辑条目）里点开的，套在里面会被裁成一小块；
 *  - 看大图就是「专心看这一张」，占满窗口才够看清细节。
 *
 * 一个图片块 / 一条编号常常挂好几张图，所以 ← → 在**这一组**里换图；
 * Esc 关掉这一层。
 *
 * 十字参考条和标准件目录的图片栏是同一套（`ui/imageDraw.ts` 的 `drawCrosshair`）：
 * 跟着鼠标走的是两条半透明色带 + 定位小方框，**单击钉住**（再单击松开）。
 * 钉住的点和图片像素绑定，缩放 / 平移之后还压在原来那一点上 —— 量尺寸、对位都靠它。
 *
 * 缩放口径：1 = 整页适应窗口；百分比显示的是**真实比例**（显示像素 / 原图像素）。
 */
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { ArrowLeft, ArrowRight, Aim, ZoomIn, ZoomOut } from '@element-plus/icons-vue'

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
/** 内部倍数：1 = 整页适应窗口。 */
const zoom = ref(1)
const natural = ref({ w: 0, h: 0 })
const stage = ref<HTMLDivElement | null>(null)
const stageSize = ref({ w: 0, h: 0 })
let observer: ResizeObserver | null = null
/** 平移：放大到超过窗口时拖动看图。 */
const offset = ref({ x: 0, y: 0 })
const dragging = ref(false)
let dragFrom = { x: 0, y: 0 }
let dragOrigin = { x: 0, y: 0 }
/** 这次按下累计移动了多少像素（用来区分「拖动平移」和「单击钉十字」）。 */
let dragDist = 0

/** 鼠标在舞台里的位置（屏幕坐标，舞台左上角为原点）。 */
const pointer = ref<{ x: number; y: number } | null>(null)
/** 钉住的点：**图片归一化坐标**（0..1），缩放平移后仍压在同一个像素上。 */
const pin = ref<{ u: number; v: number } | null>(null)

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
/** 图片在舞台里「适应窗口」时的显示尺寸（缩放前）。 */
const layoutBox = computed(() => {
  const { w, h } = natural.value
  const fit = fitScale.value
  return { w: w * fit, h: h * fit }
})

/** 图片中心在舞台里的位置（拖动平移是在这个点上叠加）。 */
const imageCenter = computed(() => ({
  x: stageSize.value.w / 2 + offset.value.x,
  y: stageSize.value.h / 2 + offset.value.y
}))

/** 钉住点换算回舞台坐标。 */
const pinnedAt = computed(() => {
  const at = pin.value
  if (!at) return null
  const box = layoutBox.value
  const center = imageCenter.value
  return {
    x: center.x + (at.u - 0.5) * box.w * zoom.value,
    y: center.y + (at.v - 0.5) * box.h * zoom.value
  }
})

/**
 * 十字参考条画在哪儿：钉住优先，否则跟鼠标。
 * `pinned` 决定画法（钉住时颜色变提醒色 + 带四个小刻度）。
 */
const guide = computed(() => {
  const at = pinnedAt.value ?? pointer.value
  if (!at) return null
  return { x: at.x, y: at.y, pinned: pinnedAt.value !== null }
})

function measure() {
  const el = stage.value
  if (!el) return
  const rect = el.getBoundingClientRect()
  stageSize.value = { w: Math.max(1, rect.width), h: Math.max(1, rect.height) }
}

function localPoint(event: MouseEvent) {
  const rect = stage.value?.getBoundingClientRect()
  return { x: event.clientX - (rect?.left ?? 0), y: event.clientY - (rect?.top ?? 0) }
}

function onMove(event: MouseEvent) {
  const at = localPoint(event)
  pointer.value = at
  if (!dragging.value) return
  dragDist += Math.abs(event.movementX) + Math.abs(event.movementY)
  offset.value = {
    x: dragOrigin.x + (event.clientX - dragFrom.x),
    y: dragOrigin.y + (event.clientY - dragFrom.y)
  }
}

function startDrag(event: MouseEvent) {
  if ((event.target as HTMLElement).closest('.no-drag')) return
  dragging.value = true
  dragDist = 0
  dragFrom = { x: event.clientX, y: event.clientY }
  dragOrigin = { ...offset.value }
}

function endDrag() {
  dragging.value = false
}

/** 单击：钉住 / 松开十字。点在图片外就松开。 */
function onClick(event: MouseEvent) {
  if (dragDist >= 4) return
  if (pin.value) {
    pin.value = null
    return
  }
  const box = layoutBox.value
  const center = imageCenter.value
  if (box.w <= 0 || box.h <= 0) return
  const at = localPoint(event)
  const u = (at.x - center.x) / (box.w * zoom.value) + 0.5
  const v = (at.y - center.y) / (box.h * zoom.value) + 0.5
  if (u < 0 || u > 1 || v < 0 || v > 1) return
  pin.value = { u, v }
}

function onLeave() {
  pointer.value = null
}

/** 离开舞台：收起跟随的参考条，顺便结束拖动（鼠标在窗口外松开也算）。 */
function leave() {
  endDrag()
  onLeave()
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

/** 以某个舞台坐标为锚缩放：锚点下面那个像素不动（和图片栏一致）。 */
function zoomAt(factor: number, at: { x: number; y: number }) {
  const box = layoutBox.value
  const center = imageCenter.value
  const next = Math.min(16, Math.max(0.1, zoom.value * factor))
  if (box.w <= 0 || box.h <= 0) {
    zoom.value = next
    return
  }
  // 锚点在图片上的位置（相对中心、按缩放前的量算）
  const dx = (at.x - center.x) / zoom.value
  const dy = (at.y - center.y) / zoom.value
  zoom.value = next
  offset.value = {
    x: at.x - stageSize.value.w / 2 - dx * next,
    y: at.y - stageSize.value.h / 2 - dy * next
  }
}

/** 滚轮 / 按钮缩放：按倍数走，以鼠标位置（没有就用窗口中心）为基准。 */
function zoomBy(factor: number) {
  const at = pointer.value ?? { x: stageSize.value.w / 2, y: stageSize.value.h / 2 }
  zoomAt(factor, at)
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
    pin.value = null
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

function close() {
  visible.value = false
}

useHotkeys(() => [
  { key: 'arrowleft', inEditable: true, handler: () => (visible.value ? step(-1) : undefined) },
  { key: 'arrowright', inEditable: true, handler: () => (visible.value ? step(1) : undefined) },
  { key: 'escape', inEditable: true, handler: () => (visible.value ? close() : undefined) }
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
    pin.value = null
    pointer.value = null
  }
})

onBeforeUnmount(() => {
  observer?.disconnect()
  releaseBlobUrl(url.value)
})
</script>

<template>
  <Teleport to="body">
    <div v-if="visible" class="pic-layer">
      <header class="bar no-drag">
        <span class="title">{{ title ?? '看大图' }}</span>
        <span v-if="counter" class="counter mono">{{ counter }}</span>
        <span class="hint mono path" :title="current">{{ current }}</span>
        <span class="fill" />
        <span class="hint tip">单击钉住十字 · 再单击松开 · 滚轮缩放 · 拖动平移 · ← → 换图</span>
        <el-button size="small" @click="close">关闭（Esc）</el-button>
      </header>

      <div
        ref="stage"
        class="stage"
        :class="{ dragging, pinned: pin !== null }"
        @mousemove="onMove"
        @mousedown.prevent="startDrag"
        @mouseup="endDrag"
        @mouseleave="leave"
        @wheel.prevent="zoomBy($event.deltaY < 0 ? 1.15 : 1 / 1.15)"
        @dblclick="actualSize()"
        @click="onClick"
      >
        <img
          v-if="url"
          :src="url"
          class="pic"
          :style="{
            width: `${layoutBox.w}px`,
            height: `${layoutBox.h}px`,
            transform: `translate(${offset.x}px, ${offset.y}px) scale(${zoom})`
          }"
          alt=""
          draggable="false"
          @load="onImageLoad"
        />
        <div v-else class="hint empty">没有图</div>

        <!-- 十字参考条：两条半透明色带 + 中间定位方框（钉住时换色并带四角刻度） -->
        <template v-if="guide">
          <div class="band h" :class="{ on: guide.pinned }" :style="{ top: `${guide.y}px` }" />
          <div class="band v" :class="{ on: guide.pinned }" :style="{ left: `${guide.x}px` }" />
          <div
            class="locator"
            :class="{ on: guide.pinned }"
            :style="{ left: `${guide.x}px`, top: `${guide.y}px` }"
          />
        </template>
      </div>

      <footer class="bar foot">
        <el-button :icon="ArrowLeft" :disabled="paths.length <= 1" @click="step(-1)">
          上一张
        </el-button>
        <el-button :icon="ArrowRight" :disabled="paths.length <= 1" @click="step(1)">
          下一张
        </el-button>
        <span class="sep" />
        <el-button :icon="ZoomOut" @click="zoomBy(1 / 1.25)" />
        <span class="zoom mono">{{ percentText }}</span>
        <el-button :icon="ZoomIn" @click="zoomBy(1.25)" />
        <el-button @click="actualSize">1:1</el-button>
        <el-button @click="fitWindow">适应窗口</el-button>
        <span class="sep" />
        <el-button
          :icon="Aim"
          :type="pin ? 'primary' : 'default'"
          :plain="!!pin"
          :title="pin ? '点一下松开钉住的十字' : '在图片上单击即可钉住十字'"
          @click="pin = null"
        >
          {{ pin ? '松开十字' : '未钉十字' }}
        </el-button>
        <span class="fill" />
      </footer>
    </div>
  </Teleport>
</template>

<style scoped>
.pic-layer {
  position: fixed;
  inset: 0;
  z-index: 4000;
  display: flex;
  flex-direction: column;
  background: var(--bg);
}

.bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  background: var(--panel);
  border-bottom: 1px solid var(--border);
  flex: none;
}

.foot {
  border-bottom: none;
  border-top: 1px solid var(--border);
}

.title {
  font-weight: 600;
  font-size: 13px;
  max-width: 26%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.counter,
.zoom {
  font-size: 12px;
  color: var(--muted);
  min-width: 44px;
  text-align: center;
}

.path {
  font-size: 11px;
  max-width: 30%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.tip {
  font-size: 11px;
}

.fill {
  flex: 1;
}

.sep {
  width: 1px;
  height: 18px;
  background: var(--border);
  margin: 0 4px;
}

.stage {
  position: relative;
  flex: 1;
  min-height: 0;
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--sheet-bg);
  cursor: grab;
  user-select: none;
}

.stage.dragging {
  cursor: grabbing;
}

.stage.pinned {
  cursor: crosshair;
}

.pic {
  flex: none;
  transform-origin: center center;
  background: #fff;
  box-shadow: 0 2px 16px rgb(0 0 0 / 18%);
  pointer-events: none;
}

.empty {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
}

/* 参考带：与图片栏同宽同透明度（那里的 18px / 12%），一眼看得出是同一套 */
.band {
  position: absolute;
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  pointer-events: none;
}

.band.h {
  left: 0;
  right: 0;
  height: 18px;
  transform: translateY(-9px);
}

.band.v {
  top: 0;
  bottom: 0;
  width: 18px;
  transform: translateX(-9px);
}

.band.on {
  background: color-mix(in srgb, var(--card-warn, #e6a23c) 16%, transparent);
}

.locator {
  position: absolute;
  width: 22px;
  height: 22px;
  margin: -11px 0 0 -11px;
  border: 1px solid color-mix(in srgb, var(--accent) 70%, transparent);
  pointer-events: none;
}

.locator.on {
  border-color: var(--card-warn, #e6a23c);
  border-width: 2px;
}

/* 钉住时四个方向各一小段刻度：一眼看出「这条已经固定住了」 */
.locator.on::before,
.locator.on::after {
  content: '';
  position: absolute;
  background: var(--card-warn, #e6a23c);
}

.locator.on::before {
  left: 9px;
  top: -7px;
  width: 2px;
  height: 36px;
}

.locator.on::after {
  top: 9px;
  left: -7px;
  height: 2px;
  width: 36px;
}
</style>
