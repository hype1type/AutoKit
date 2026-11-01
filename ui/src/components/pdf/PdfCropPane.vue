<script setup lang="ts">
/**
 * PDF 取图面板（旧版 pdf_window/）。
 *
 * 渲染在 Rust 侧（core 的 hayro），这里只做三件事：把 PNG 画到 canvas、
 * 让人拖一个框、把**页面比例矩形**回传（`pdf_crop_to_slot`）。
 * 用比例而不是像素：屏幕上缩放多少都不影响裁剪结果，后端还会按 2.6 倍重渲染
 * 再裁，所以裁出来的图比屏幕上看到的更清晰。
 *
 * 这个组件跑在**独立窗口**里（`?window=pdf`），不是侧栏工具页；窗口由
 * 目录页的「PDF 取图…」按钮开出来，编号从 URL 带进来。挂完图广播
 * `carre:image-attached`，目录页收到后自动刷新挂图状态（旧版也是这样）。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { emit, listen, type UnlistenFn } from '@tauri-apps/api/event'
import { ArrowLeft, ArrowRight, Crop, Document } from '@element-plus/icons-vue'

import { pdfCropToSlot, pdfLast, pdfOpen, pdfRender, pdfSetOffset, type PageRect } from '../../api/pdf'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  /** 从目录页带进来的编号（窗口 URL 的 code 参数）。 */
  code?: string
  /** 默认槽位（目录页传当前激活的那一栏）。 */
  slot?: string
}>()

const emitLocal = defineEmits<{
  (e: 'attached', payload: { code: string; slot: string; name: string }): void
}>()

const host = ref<HTMLDivElement | null>(null)
const canvas = ref<HTMLCanvasElement | null>(null)
let ctx: CanvasRenderingContext2D | null = null
let bitmap: ImageBitmap | null = null
let observer: ResizeObserver | null = null
let unlisten: UnlistenFn | null = null

const path = ref('')
const pages = ref(0)
const index = ref(0)
const scale = ref(1.2)
const offset = ref(0)
const loading = ref(false)
const rendering = ref(false)

const code = ref((props.code ?? '').toUpperCase())
const slot = ref(props.slot || '标准件')
const note = ref('')
const slots = ['标准件', '技术条件', '规格']

const dragging = ref(false)
const start = ref<{ x: number; y: number } | null>(null)
const end = ref<{ x: number; y: number } | null>(null)

const cw = ref(1)
const ch = ref(1)

/** 页面在画布上的绘制矩形（用于把 CSS 坐标换算成页面比例）。 */
const frame = computed(() => {
  if (!bitmap) return { x: 0, y: 0, w: 0, h: 0, scale: 1 }
  const fit = Math.min(cw.value / bitmap.width, ch.value / bitmap.height)
  const w = bitmap.width * fit
  const h = bitmap.height * fit
  return { x: (cw.value - w) / 2, y: (ch.value - h) / 2, w, h, scale: fit }
})

const selection = computed(() => {
  const a = start.value
  const b = end.value
  if (!a || !b) return null
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    w: Math.abs(a.x - b.x),
    h: Math.abs(a.y - b.y)
  }
})

/** 画布坐标 → 页面比例（0~1）。 */
function toPageRect(rect: { x: number; y: number; w: number; h: number }): PageRect {
  const f = frame.value
  if (f.w <= 0 || f.h <= 0) return { x: 0, y: 0, w: 0, h: 0 }
  const clamp = (value: number) => Math.min(1, Math.max(0, value))
  const x = clamp((rect.x - f.x) / f.w)
  const y = clamp((rect.y - f.y) / f.h)
  return {
    x,
    y,
    w: clamp((rect.x + rect.w - f.x) / f.w) - x,
    h: clamp((rect.y + rect.h - f.y) / f.h) - y
  }
}

const pageRectText = computed(() => {
  const rect = selection.value
  if (!rect) return '未框选（直接点「整页挂图」也行）'
  const page = toPageRect(rect)
  return `选区 ${(page.w * 100).toFixed(1)}% × ${(page.h * 100).toFixed(1)}% · 起点 ${(page.x * 100).toFixed(1)}%, ${(page.y * 100).toFixed(1)}%`
})

function scheduleDraw() {
  requestAnimationFrame(draw)
}

function draw() {
  if (!canvas.value || !ctx) return
  const dpr = window.devicePixelRatio || 1
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
  ctx.clearRect(0, 0, cw.value, ch.value)
  ctx.fillStyle = getComputedStyle(document.documentElement).getPropertyValue('--sheet-bg') || '#fbfcfd'
  ctx.fillRect(0, 0, cw.value, ch.value)
  if (!bitmap) return
  const f = frame.value
  ctx.imageSmoothingEnabled = true
  ctx.drawImage(bitmap, f.x, f.y, f.w, f.h)

  // 页边框：白纸压在浅底上，没有边框看不出来
  ctx.strokeStyle = 'rgba(0,0,0,0.25)'
  ctx.lineWidth = 1
  ctx.strokeRect(f.x + 0.5, f.y + 0.5, f.w, f.h)

  const rect = selection.value
  if (rect) {
    ctx.fillStyle = 'rgba(74,105,189,0.14)'
    ctx.fillRect(rect.x, rect.y, rect.w, rect.h)
    ctx.strokeStyle = '#4a69bd'
    ctx.setLineDash([5, 3])
    ctx.strokeRect(rect.x + 0.5, rect.y + 0.5, rect.w, rect.h)
    ctx.setLineDash([])
  }
}

async function renderPage() {
  if (!path.value) return
  rendering.value = true
  try {
    const bytes = await pdfRender(path.value, index.value, scale.value)
    if (bitmap) bitmap.close()
    bitmap = await createImageBitmap(new Blob([bytes]))
    start.value = null
    end.value = null
    scheduleDraw()
  } catch (err) {
    bitmap = null
    toastError(err, 'PDF 渲染失败')
    scheduleDraw()
  } finally {
    rendering.value = false
  }
}

async function pickPdf() {
  try {
    const picked = await open({
      multiple: false,
      filters: [{ name: 'PDF', extensions: ['pdf'] }]
    })
    if (!picked || Array.isArray(picked)) return
    await loadPdf(picked)
  } catch (err) {
    toastError(err, '打开 PDF 失败')
  }
}

async function loadPdf(target: string) {
  loading.value = true
  try {
    const info = await pdfOpen(target)
    path.value = info.path
    pages.value = info.pages
    offset.value = info.offset
    index.value = 0
    await renderPage()
    toastOk(`已打开 PDF：${info.path}（${info.pages} 页）`)
  } catch (err) {
    toastError(err, '打开 PDF 失败')
  } finally {
    loading.value = false
  }
}

function go(delta: number) {
  const next = index.value + delta
  if (next < 0 || next >= pages.value) return
  index.value = next
  void renderPage()
}

function jump(target: number) {
  const next = Math.min(Math.max(0, target), Math.max(0, pages.value - 1))
  if (next === index.value) return
  index.value = next
  void renderPage()
}

async function applyOffset(value: number) {
  if (!path.value) return
  try {
    offset.value = await pdfSetOffset(path.value, value)
    toastOk(`页码偏移已记为 ${offset.value}`)
  } catch (err) {
    toastError(err, '保存页码偏移失败')
  }
}

async function doCrop(full = false) {
  if (!path.value || !bitmap) {
    toastError('先打开一份 PDF', '打开 PDF')
    return
  }
  const target = code.value.trim().toUpperCase()
  if (!target) {
    toastError('编号不能为空', '裁剪挂图')
    return
  }
  const rect: PageRect = full
    ? { x: 0, y: 0, w: 1, h: 1 }
    : selection.value
      ? toPageRect(selection.value)
      : { x: 0, y: 0, w: 1, h: 1 }
  if (rect.w < 0.002 || rect.h < 0.002) {
    toastError('框选区域太小了', '裁剪挂图')
    return
  }
  try {
    const name = await pdfCropToSlot({
      code: target,
      slot: slot.value,
      path: path.value,
      index: index.value,
      rect,
      note: note.value.trim() || undefined
    })
    code.value = target
    toastOk(`${target} · ${slot.value} 已挂图：${name}`)
    emitLocal('attached', { code: target, slot: slot.value, name })
    // 广播给目录窗口，它收到后重新读这一条的挂图状态
    void emit('carre:image-attached', { code: target, slot: slot.value, name })
  } catch (err) {
    toastError(err, '裁剪挂图失败')
  }
}

function localPoint(event: PointerEvent) {
  const rect = canvas.value?.getBoundingClientRect()
  return { x: event.clientX - (rect?.left ?? 0), y: event.clientY - (rect?.top ?? 0) }
}

function onDown(event: PointerEvent) {
  if (!bitmap) return
  dragging.value = true
  start.value = localPoint(event)
  end.value = start.value
  canvas.value?.setPointerCapture(event.pointerId)
}

function onMove(event: PointerEvent) {
  if (!dragging.value) return
  end.value = localPoint(event)
  scheduleDraw()
}

function onUp(event: PointerEvent) {
  if (!dragging.value) return
  dragging.value = false
  end.value = localPoint(event)
  canvas.value?.releasePointerCapture(event.pointerId)
  const rect = selection.value
  if (!rect || rect.w < 4 || rect.h < 4) {
    start.value = null
    end.value = null
  }
  scheduleDraw()
}

function resize() {
  const el = host.value
  const cv = canvas.value
  if (!el || !cv) return
  const rect = el.getBoundingClientRect()
  cw.value = Math.max(1, Math.floor(rect.width))
  ch.value = Math.max(1, Math.floor(rect.height))
  const dpr = window.devicePixelRatio || 1
  cv.width = Math.floor(cw.value * dpr)
  cv.height = Math.floor(ch.value * dpr)
  cv.style.width = `${cw.value}px`
  cv.style.height = `${ch.value}px`
  scheduleDraw()
}

/** 目录页换了编号、窗口已经开着时后端会广播这个事件，这里跟着换。 */
async function listenCode() {
  try {
    unlisten = await listen<{ code?: string; slot?: string }>('carre:pdf-code', (event) => {
      const next = (event.payload?.code ?? '').trim().toUpperCase()
      if (next) code.value = next
      if (event.payload?.slot) slot.value = event.payload.slot
    })
  } catch {
    /* 事件不可用就只靠输入框 */
  }
}

onMounted(async () => {
  const cv = canvas.value
  if (cv) ctx = cv.getContext('2d')
  resize()
  observer = new ResizeObserver(resize)
  if (host.value) observer.observe(host.value)
  void listenCode()
  // 上次打开过哪份 PDF：直接接着用（旧版也是这个行为）
  try {
    const last = await pdfLast()
    if (last) await loadPdf(last)
  } catch {
    /* 首次使用没有记录，正常 */
  }
})

onBeforeUnmount(() => {
  observer?.disconnect()
  bitmap?.close()
  unlisten?.()
  unlisten = null
})

watch(scale, () => void renderPage())
watch(
  () => props.code,
  (value) => {
    const next = (value ?? '').trim().toUpperCase()
    if (next) code.value = next
  }
)
watch(
  () => props.slot,
  (value) => {
    if (value) slot.value = value
  }
)

defineExpose({ loadPdf })
</script>

<template>
  <div class="pane">
    <div class="bar wrap">
      <el-button type="primary" :icon="Document" :loading="loading" @click="pickPdf">
        打开 PDF
      </el-button>
      <span class="sep" />
      <el-button :icon="ArrowLeft" :disabled="index <= 0 || rendering" @click="go(-1)">
        上一页
      </el-button>
      <input
        class="page-input mono"
        type="number"
        :value="index + 1"
        min="1"
        :max="pages"
        @change="jump(Number(($event.target as HTMLInputElement).value) - 1)"
      />
      <span class="hint">/ {{ pages || '—' }}</span>
      <el-button :icon="ArrowRight" :disabled="index >= pages - 1 || rendering" @click="go(1)">
        下一页
      </el-button>
      <span class="sep" />
      <label class="hint">缩放</label>
      <select v-model.number="scale" class="scale">
        <option :value="0.8">80%</option>
        <option :value="1.2">120%</option>
        <option :value="1.6">160%</option>
        <option :value="2.2">220%</option>
      </select>
      <span class="sep" />
      <label class="hint">页码偏移</label>
      <input
        class="offset-input mono"
        type="number"
        :value="offset"
        @change="applyOffset(Number(($event.target as HTMLInputElement).value))"
      />
      <span class="fill" />
      <span v-if="rendering" class="hint">渲染中…</span>
    </div>

    <div class="bar wrap crop-bar">
      <label class="hint">挂到编号</label>
      <input v-model="code" class="code-input mono" placeholder="Q676B" spellcheck="false" />
      <label class="hint">槽位</label>
      <select v-model="slot" class="scale">
        <option v-for="item in slots" :key="item" :value="item">{{ item }}</option>
      </select>
      <input v-model="note" class="note-input" placeholder="说明（可空）" />
      <el-button type="primary" :icon="Crop" :disabled="!path || rendering" @click="doCrop(false)">
        裁剪并挂图
      </el-button>
      <el-button :disabled="!path || rendering" @click="doCrop(true)">整页挂图</el-button>
      <span class="fill" />
      <span class="hint">{{ pageRectText }}</span>
    </div>

    <div ref="host" class="canvas-host">
      <canvas
        ref="canvas"
        @pointerdown="onDown"
        @pointermove="onMove"
        @pointerup="onUp"
        @contextmenu.prevent
      />
      <div v-if="!path" class="empty hint">
        <div>还没有打开 PDF</div>
        <div>手册在哪儿就用「打开 PDF」选它；框一块区域，填上编号和槽位就能挂图</div>
      </div>
      <div v-else-if="loading" class="empty hint">打开中…</div>
    </div>
  </div>
</template>

<style scoped>
.pane {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

.bar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 8px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
}

.bar.wrap {
  flex-wrap: wrap;
  row-gap: 4px;
}

.crop-bar {
  background: var(--panel);
}

.page-input,
.offset-input {
  width: 66px;
}

.scale {
  width: 96px;
}

.code-input {
  width: 130px;
  font-family: var(--font-mono);
}

.note-input {
  width: 180px;
}

.canvas-host {
  position: relative;
  flex: 1;
  min-height: 0;
  overflow: hidden;
  background: var(--sheet-bg);
}

canvas {
  position: absolute;
  inset: 0;
  cursor: crosshair;
}

.empty {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 6px;
  pointer-events: none;
  text-align: center;
  line-height: 1.7;
}

.fill {
  flex: 1;
}
</style>
