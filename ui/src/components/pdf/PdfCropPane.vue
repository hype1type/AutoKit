<script setup lang="ts">
/**
 * PDF 取图面板（镜像旧版 gpui 的 `pdf_window/`）。
 *
 * 这里只做三件事：把后端渲染出来的 PNG 画到 canvas、让人在页面上拖出若干块、
 * 把**页面比例矩形**（0~1，不是像素）交给 `pdf_attach_rects`。
 * 用比例而不是像素：屏幕上缩放 / 平移成什么样都不影响裁剪结果 —— 后端还会按
 * 2.6 倍重渲染再裁，裁出来的图比屏幕上看到的更清晰。
 *
 * 这个组件跑在**独立窗口**（`label = "pdf"`）里，**不依赖应用外壳**（不读 store、
 * 不 import 视图层）：编号 / 名称 / 页次从 `pdfWindowContext()` 问，主窗口换编号时
 * 后端广播 `carre:pdf-code`，收到后重新问一次上下文（名称和页次跟着换）。
 *
 * 一个标准的「零件图 + 技术条件」常常分在两页上，所以框允许跨页：每块自带
 * `page`，同一个槽位的几块由后端上下拼成一张图，不用翻回去重框。
 */
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'

import { pdfLast } from '../../api/pdf'
import { usePdfAttach } from '../../composables/usePdfAttach'
import { usePdfDocument } from '../../composables/usePdfDocument'
import { usePdfViewport } from '../../composables/usePdfViewport'
import { usePdfWindowContext } from '../../composables/usePdfWindowContext'
import { toastError } from '../../ui/feedback'
import { clampToPage, rectBetween, type Point } from '../../ui/pdfGeometry'
import { isTypingTarget, pdfCommand } from '../../ui/pdfKeys'
import { SLOT_COLORS, type BatchRect, type CropBadge, type SlotName } from '../../ui/pdfSlots'
import {
  fileNameOf,
  hintText as hintTextOf,
  noteText,
  pageLineText,
  titleText
} from '../../ui/pdfStatus'
import CropCanvas from './CropCanvas.vue'
import CropPanel from './CropPanel.vue'
import CropToolbar from './CropToolbar.vue'

/** 后端裁剪的下限：比例乘回位图像素后小于这个数，它会直接报「框选区域太小」。 */
const MIN_CROP_PX = 6

/** 一块裁剪框：`page` 是 0-based 页下标，其余是**页面比例**（0~1，左上原点）。 */
type CropRect = BatchRect

// ---------------------------------------------------------------------------
// 状态
// ---------------------------------------------------------------------------

/** 手册印的页次（0 = 没录）。面板持有：`usePdfDocument` 和窗口上下文读的是同一个。 */
const pageNo = ref(0)
const slot = ref<SlotName>('标准件')

/** 状态栏那句话：框选和打开/翻页共用一条（用户只看得见一条进度）。 */
const status = ref('正在打开 PDF…')

const rects = ref<CropRect[]>([])

/** 光标在画布里的位置（CSS 像素），状态栏显示「页内坐标」用。 */
const pointer = ref<Point | null>(null)

type DragMode = 'none' | 'crop' | 'pan'
const dragMode = ref<DragMode>('none')
/** 拖动中的框：起点 / 终点都是页面比例，松手立刻清空（它当场变成实心框）。 */
const cropFrom = ref<Point | null>(null)
const cropTo = ref<Point | null>(null)
/** 右键平移的起点快照。 */
const panFrom = reactive({ x: 0, y: 0, panX: 0, panY: 0 })

// ---------------------------------------------------------------------------
// 文档：打开 / 渲染 / 翻页 / 页次校准
// ---------------------------------------------------------------------------
// 状态和动作都在 `composables/usePdfDocument` 里；这里只把两边共用的那几样接过去
// （状态栏、页次、裁剪框的作废、重画）。它持有位图，所以下面所有几何计算读的都是
// 它那一份。

const {
  path,
  pages,
  index,
  offset,
  loading,
  rendering,
  errorMessage,
  bitmap,
  loadPdf,
  pickPdf,
  gotoPage,
  go,
  jumpToPageNo,
  calibrate,
  nudgeOffset,
  pageNoIndexOf,
  dispose
} = usePdfDocument({
  status,
  pageNo,
  // 框是照着上一页 / 上一份 PDF 框的，留着就会挂错
  resetRects: () => {
    rects.value = []
    cropFrom.value = null
    cropTo.value = null
  },
  refit: () => fitPage(),
  scheduleDraw: () => scheduleDraw(),
  pageLine: () => pageLine.value,
  fileName: () => fileName.value
})

// ---------------------------------------------------------------------------
// 视口：缩放 / 平移 / 旋转 / 几何 / 绘制
// ---------------------------------------------------------------------------
// 整块在 `composables/usePdfViewport`：它只管「这一页画在屏幕上的哪儿」，
// 读的是位图，和「框选」「挂图」没有耦合。框存的是页面比例，所以视口怎么变
// 都不影响裁剪结果 —— 这也是它敢单独拎出来的原因。
//
// 传 getter 而不是值：框归本组件管（`pageRects` / `liveRect` 在下面才定义）。

const {
  view,
  fitMode,
  geometry,
  pan,
  ch,
  overflow,
  pageToScreen,
  screenToPage,
  clampPan,
  fitPage,
  zoomAt,
  zoomStep,
  turn,
  scheduleDraw
} = usePdfViewport({
  bitmap: () => bitmap.value,
  rects: () => pageRects.value,
  live: () => liveRect.value
})

/** 画布元素：指针要拿它算相对位置、抓指针。 */
const canvas = computed(() => view.value?.canvas ?? null)

// ---------------------------------------------------------------------------
// 派生显示值
// ---------------------------------------------------------------------------

const pageRects = computed(() => rects.value.filter((rect) => rect.page === index.value))

/** 拖动中的虚线框（页面比例）。松手后为 null —— 不留"选中态"。 */
const liveRect = computed(() => {
  const from = cropFrom.value
  const to = cropTo.value
  if (!from || !to) return null
  return rectBetween(from, to)
})

/** 每块左上角的小徽章：点一下删掉这一块（和旧版一样，不弹确认）。 */
const badges = computed<CropBadge[]>(() => {
  if (!bitmap.value) return []
  const out: CropBadge[] = []
  for (const rect of pageRects.value) {
    const pos = pageToScreen(rect.x, rect.y)
    out.push({
      index: rects.value.indexOf(rect),
      left: pos.x,
      top: pos.y,
      label: `${rect.slot} ×`,
      color: SLOT_COLORS[rect.slot]
    })
  }
  return out
})

// 下面是状态栏 / 画布中央要显示的几句话，拼装规则在 `ui/pdfStatus`（纯函数、有单测）。
// 这里只负责「把当前状态喂进去」—— 这些字说错了不会有异常，只会显示一句不成立的话。

const title = computed(() => titleText(code.value, name.value))
const fileName = computed(() => fileNameOf(path.value))

const pageLine = computed(() =>
  pageLineText({
    pageNo: pageNo.value,
    pdfPage: index.value + 1,
    offset: offset.value,
    pages: pages.value
  })
)

const hintText = computed(() =>
  hintTextOf({
    error: errorMessage.value,
    hasBitmap: bitmap.value !== null,
    loading: loading.value,
    rendering: rendering.value,
    hasPath: path.value !== '',
    pdfPage: index.value + 1
  })
)

const note = computed(() => {
  const bmp = bitmap.value
  if (!bmp) return ''
  const p = pointer.value
  const ratio = p ? screenToPage(p.x, p.y) : null
  return noteText({
    pdfPage: index.value + 1,
    srcW: bmp.width,
    srcH: bmp.height,
    scale: geometry.value.scale,
    fit: fitMode.value,
    pointerRatio: ratio
  })
})

function percent(ratio: number): string {
  return `${(ratio * 100).toFixed(1)}%`
}

// ---------------------------------------------------------------------------
// 缩放 / 旋转
// ---------------------------------------------------------------------------

function rotate(): void {
  if (rects.value.length > 0) {
    // 框存的是比例，转完还是"对的那块"，但用户会以为框跟着画面转没了 —— 跟旧版一样先拦住
    status.value = '先清空裁剪框再旋转（转了之后框的位置就对不上了）'
    return
  }
  turn()
  status.value = '已顺着时针转 90°'
}

// ---------------------------------------------------------------------------
// 框选 / 平移
// ---------------------------------------------------------------------------

function localPoint(event: MouseEvent): Point {
  const rect = canvas.value?.getBoundingClientRect()
  if (!rect) return { x: 0, y: 0 }
  return { x: event.clientX - rect.left, y: event.clientY - rect.top }
}

function onPointerDown(event: PointerEvent): void {
  if (!bitmap.value) return
  const p = localPoint(event)
  if (event.button === 0) {
    // 左键拖 = 框一块（徽章上的 pointerdown 自己 stop，不会走到这儿）
    dragMode.value = 'crop'
    const start = clampToPage(screenToPage(p.x, p.y))
    cropFrom.value = start
    cropTo.value = start
  } else if (event.button === 2) {
    // 右键拖 = 移动画面（左键被框选占了，旧版也是这个分工）
    dragMode.value = 'pan'
    panFrom.x = p.x
    panFrom.y = p.y
    panFrom.panX = pan.x
    panFrom.panY = pan.y
  } else {
    return
  }
  canvas.value?.setPointerCapture(event.pointerId)
}

function onPointerMove(event: PointerEvent): void {
  const p = localPoint(event)
  pointer.value = p
  if (dragMode.value === 'crop') {
    cropTo.value = clampToPage(screenToPage(p.x, p.y))
    scheduleDraw()
    return
  }
  if (dragMode.value === 'pan') {
    pan.x = panFrom.panX + (p.x - panFrom.x)
    pan.y = panFrom.panY + (p.y - panFrom.y)
    clampPan()
    scheduleDraw()
  }
}

function endCapture(pointerId: number): void {
  const cv = canvas.value
  if (cv?.hasPointerCapture(pointerId)) cv.releasePointerCapture(pointerId)
}

function onPointerUp(event: PointerEvent): void {
  const mode = dragMode.value
  dragMode.value = 'none'
  endCapture(event.pointerId)
  if (mode !== 'crop') return
  const live = liveRect.value
  // 松手立刻收掉虚线框：它当场变成下面那块实心框，不留任何"选中态"
  cropFrom.value = null
  cropTo.value = null
  if (live) commitRect(live)
  scheduleDraw()
}

/** 指针被系统收走（切窗口、触摸被抢）：按取消处理，别留一个跟手的半拉框。 */
function cancelDrag(): void {
  dragMode.value = 'none'
  cropFrom.value = null
  cropTo.value = null
  scheduleDraw()
}

function onPointerLeave(): void {
  pointer.value = null
}

function commitRect(rect: { x: number; y: number; w: number; h: number }): void {
  const bmp = bitmap.value
  if (!bmp) return
  // 位图就是后端 2.6 倍渲染出来的那一张：比例乘回去就是它要裁的像素数
  if (rect.w * bmp.width < MIN_CROP_PX || rect.h * bmp.height < MIN_CROP_PX) return
  rects.value.push({ page: index.value, ...rect, slot: slot.value })
  const size = `${percent(rect.w)}×${percent(rect.h)}`
  status.value = `第 ${rects.value.length} 块 → ${slot.value}（${size}）· 同一槽位的多块会上下拼成一张`
}

function onWheel(event: WheelEvent): void {
  if (!bitmap.value) return
  if (event.ctrlKey || event.metaKey) {
    // Ctrl + 滚轮 = 缩放：以光标为锚点，跟图片查看器手感一致
    const p = localPoint(event)
    if (event.deltaY !== 0) zoomAt(event.deltaY > 0 ? 0.87 : 1.15, p.x, p.y)
    return
  }
  // 滚轮 = 上下滚动这一页（跟右侧图片查看器同一手感），不再翻页 —— 翻页交给 ← / →。
  const span = overflow.value
  if (span.x <= 0 && span.y <= 0) {
    // 整页模式下页面本来就全在视野里，滚也没得滚：说一声，省得以为滚轮坏了
    status.value = '整页已经都看得见，没有可滚的部分；Ctrl+滚轮或 ＋ 放大之后就能滚'
    return
  }
  // deltaMode 1 = 「行」（部分鼠标 / 触控板），2 = 「页」，统一折算成像素
  const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? ch.value : 1
  pan.x = Math.min(span.x, Math.max(-span.x, pan.x - event.deltaX * unit))
  pan.y = Math.min(span.y, Math.max(-span.y, pan.y - event.deltaY * unit))
  scheduleDraw()
}

// ---------------------------------------------------------------------------
// 槽位 / 清单 / 挂图
// ---------------------------------------------------------------------------

function selectSlot(next: SlotName): void {
  slot.value = next
  status.value = `之后框的区域归到「${next}」`
}

function removeRect(globalIndex: number): void {
  if (globalIndex < 0 || globalIndex >= rects.value.length) return
  rects.value.splice(globalIndex, 1)
  status.value = `已删掉第 ${globalIndex + 1} 块`
  scheduleDraw()
}

function undoRect(): void {
  const removed = rects.value.pop()
  status.value = removed ? `已撤回一块（${removed.slot}）` : '还没有框过区域'
  scheduleDraw()
}

function clearRects(): void {
  rects.value = []
  status.value = '已清空裁剪框'
  scheduleDraw()
}

// ---------------------------------------------------------------------------
// 挂图 / 上下文
// ---------------------------------------------------------------------------
// 挂图是唯一写盘的一段，在 `composables/usePdfAttach`；编号 / 名称 / 页次和
// 「换编号就作废旧框」在 `composables/usePdfWindowContext`。两段都不需要知道
// 画布怎么画，只往状态栏写一句话。

const { code, name, refresh: refreshContext } = usePdfWindowContext({
  status,
  pages,
  pageNo,
  pageLine: () => pageLine.value,
  gotoPage,
  pageNoIndexOf,
  scheduleDraw,
  // 框是照着旧编号那页框出来的：换编号就作废，别把 A 的框挂到 B 上
  resetCrops: () => {
    rects.value = []
    cropFrom.value = null
    cropTo.value = null
  },
  applySlot: (next) => {
    slot.value = next
  }
})

const { attaching, attach } = usePdfAttach({ code, path, pageNo, rects, status, scheduleDraw })

async function closeWindow(): Promise<void> {
  try {
    await getCurrentWindow().close()
  } catch (err) {
    toastError(err, '关闭窗口失败')
  }
}

function onKeyDown(event: KeyboardEvent): void {
  // 输入框里敲 0 / r 是打字，不是快捷键
  if (isTypingTarget(event.target)) return
  const command = pdfCommand(event.key, event.ctrlKey || event.metaKey)
  if (!command) return

  // 这两个不抢默认行为：Esc 是关窗用的，r 不带修饰键才转
  if (command === 'escape') {
    // 有框先清框（再按一次才关窗）：框了十几块误按一下就全没了
    if (rects.value.length > 0) {
      rects.value = []
      scheduleDraw()
      status.value = '已清空裁剪框（再按一次 Esc 关窗口）'
    } else {
      void closeWindow()
    }
    return
  }
  if (command === 'rotate') {
    rotate()
    return
  }

  event.preventDefault()
  switch (command) {
    case 'prev':
      go(-1)
      break
    case 'next':
      go(1)
      break
    case 'prev-5':
      go(-5)
      break
    case 'next-5':
      go(5)
      break
    case 'fit':
      fitPage()
      break
    case 'zoom-in':
      zoomStep(1)
      break
    case 'zoom-out':
      zoomStep(-1)
      break
    default:
      break
  }
}

onMounted(async () => {
  window.addEventListener('keydown', onKeyDown)

  // 画布尺寸与绘制由 `usePdfViewport` 自己的 onMounted 接管（它先注册，先跑）
  await refreshContext()
  // 上次打开过哪份 PDF 就接着用（旧版也是这个行为，进来就能框）
  try {
    const last = await pdfLast()
    if (last) {
      await loadPdf(last)
    } else {
      status.value = '还没有打开 PDF：点上面「打开 PDF…」选一份标准手册'
    }
  } catch {
    status.value = '还没有打开 PDF：点上面「打开 PDF…」选一份标准手册'
  }
  scheduleDraw()
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeyDown)
  dispose()
})
</script>

<template>
  <div class="pane">
    <CropToolbar
      :title="title"
      :file-name="fileName"
      :path="path"
      :pages="pages"
      :index="index"
      :fit-mode="fitMode"
      :page-line="pageLine"
      @pick="pickPdf"
      @close="closeWindow"
      @prev="go(-1)"
      @next="go(1)"
      @jump="jumpToPageNo"
      @calibrate="calibrate"
      @nudge="nudgeOffset"
      @fit="fitPage"
      @zoom-step="zoomStep"
      @rotate="rotate"
    />

    <div class="body">
      <!-- 画布：左键拖框 / 右键拖平移 / 滚轮上下滚动或缩放 -->
      <CropCanvas
        ref="view"
        :badges="badges"
        :hint="hintText"
        :panning="dragMode === 'pan'"
        @pointer-down="onPointerDown"
        @pointer-move="onPointerMove"
        @pointer-up="onPointerUp"
        @pointer-cancel="cancelDrag"
        @pointer-leave="onPointerLeave"
        @wheel="onWheel"
        @remove-badge="removeRect"
      />

      <!-- 右侧面板：槽位 + 已框清单 + 生成并挂图 -->
      <CropPanel
        :rects="rects"
        :slot="slot"
        :attaching="attaching"
        @select-slot="selectSlot"
        @remove="removeRect"
        @attach="attach"
        @undo="undoRect"
        @clear="clearRects"
      />
    </div>

    <!-- 底部：状态 + 缩放 / 页内坐标 -->
    <footer class="status">
      <span class="status-text">{{ status }}</span>
      <span class="fill" />
      <span class="note">{{ note }}</span>
    </footer>
  </div>
</template>

<style scoped>
.pane {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;
  background: var(--bg);
  color: var(--text);
  font-size: var(--font-size-md);
}

/* ---------- 主体：画布 + 右侧面板 ---------- */

.body {
  display: flex;
  flex: 1;
  min-height: 0;
}

/* ---------- 状态栏 ---------- */

.status {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 4px 12px;
  font-size: var(--font-size-xs);
  color: var(--muted);
  background: var(--panel);
  border-top: 1px solid var(--border);
}

.status-text {
  flex: none;
  max-width: 62%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.note {
  flex: none;
  font-family: var(--font-mono);
  white-space: nowrap;
}
</style>
