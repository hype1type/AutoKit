<script setup lang="ts">
/**
 * 看大图（旧版 catalog/preview.rs）。
 *
 * 一个图片块 / 一条编号常常挂好几张图，所以 ← → 在**这一组**里换图；
 * Esc 只关这一层（它盖在历史 / 回收站上面，先关它）。
 */
import { computed, ref, watch } from 'vue'
import { ArrowLeft, ArrowRight, ZoomIn, ZoomOut } from '@element-plus/icons-vue'

import { imageBytes } from '../../api/image'
import { toastError } from '../../ui/feedback'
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
const zoom = ref(1)
const rotate = ref(0)
/** 平移（旧版 preview_drag）：放大到超过窗口时拖动看图。 */
const offset = ref({ x: 0, y: 0 })
const dragging = ref(false)
let dragFrom = { x: 0, y: 0 }
let dragOrigin = { x: 0, y: 0 }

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

/** 1:1（旧版 preview_actual）。 */
function actualSize() {
  zoom.value = 1
  offset.value = { x: 0, y: 0 }
}

/** 适应窗口（旧版 preview_fit）。 */
function fitWindow() {
  zoom.value = 1
  offset.value = { x: 0, y: 0 }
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
    if (url.value) URL.revokeObjectURL(url.value)
    url.value = URL.createObjectURL(new Blob([bytes]))
    zoom.value = 1
    rotate.value = 0
    offset.value = { x: 0, y: 0 }
  } catch (err) {
    toastError(err, '读取大图失败')
  }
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
  }
})
watch(index, () => void load())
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
    <div class="stage">
      <img
        v-if="url"
        :src="url"
        :class="{ dragging }"
        :style="{
          transform: `translate(${offset.x}px, ${offset.y}px) scale(${zoom}) rotate(${rotate}deg)`
        }"
        alt=""
        @mousedown.prevent="startDrag"
        @mousemove="onDrag"
        @mouseup="endDrag"
        @mouseleave="endDrag"
        @wheel.prevent="
          zoom = Math.min(6, Math.max(0.2, zoom + (($event as WheelEvent).deltaY < 0 ? 0.15 : -0.15)))
        "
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
        <el-button :icon="ZoomOut" @click="zoom = Math.max(0.2, zoom - 0.2)" />
        <span class="zoom mono">{{ Math.round(zoom * 100) }}%</span>
        <el-button :icon="ZoomIn" @click="zoom = Math.min(6, zoom + 0.2)" />
        <el-button @click="rotate = (rotate + 90) % 360">旋转 90°</el-button>
        <el-button @click="actualSize">1:1</el-button>
        <el-button @click="fitWindow">适应窗口</el-button>
        <el-button @click="rotate = (rotate + 90) % 360; offset = { x: 0, y: 0 }">复位</el-button>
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
