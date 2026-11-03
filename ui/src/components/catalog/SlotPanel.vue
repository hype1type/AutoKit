<script setup lang="ts">
/**
 * 目录详情的图片区 —— 与旧版一致的**两栏**布局（旧版 pane.rs / state.rs）：
 *
 *   左栏：标准件
 *   右栏：技术条件 ↔ 规格（顶部切换；有图的槽位后面点一颗绿点）
 *
 * 「当前栏」（旧版 `active_pane`）用标题左侧的竖条标示：Ctrl+V 贴图、
 * +/-/0 缩放都作用在当前栏上；参考条是画布里跟着鼠标的十字带。
 *
 * 落盘动作全走 command；前端不碰文件系统（迁移文档 §1 铁律 2）。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { uiExtraGet, uiExtraSet } from '../../api/uiExtra'
import {
  CopyDocument,
  FolderOpened,
  Picture,
  Plus,
  Refresh,
  Switch
} from '@element-plus/icons-vue'

import {
  copyImageToClipboard,
  cropRectsToSlot,
  detachImage,
  openImageFolder,
  setRotation,
  slotImages,
  swapImageSlots,
  type SlotInfo
} from '../../api/image'
import { attachClipboardImage } from '../../api/clipboard'
import { undoLastImageEdit } from '../../api/imageHistory'
import { useAppStore } from '../../stores/app'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { useHotkeys } from '../../ui/hotkeys'
import AttachDialog from './AttachDialog.vue'
import ImageCanvas, { type CropMark } from '../ImageCanvas.vue'

const props = defineProps<{ code: string }>()
const emit = defineEmits<{
  (e: 'changed'): void
  (e: 'preview', paths: string[], start: number): void
  /** 「PDF 取图…」：开独立窗口是目录页的事，这里只把意图传上去。 */
  (e: 'pdf'): void
}>()

const app = useAppStore()
const slots = ref<SlotInfo[]>([])
const loading = ref(false)
/** 右栏显示哪个槽位（旧版 `right_slot`，默认规格）。 */
const rightSlot = ref('规格')
/** 当前栏：0 = 左（标准件），1 = 右（技术条件 / 规格）。 */
const activePane = ref(0)

const leftCanvas = ref<InstanceType<typeof ImageCanvas> | null>(null)
const rightCanvas = ref<InstanceType<typeof ImageCanvas> | null>(null)

/** 待挂的文件（打开「导入图片」对话框用）。 */
const pending = ref<{ slot: SlotInfo; source: string } | null>(null)

/**
 * 左栏（标准件）占的宽度比例。
 *
 * 为什么要存：<br>
 * - 标准件图多是竖长条、技术条件/规格常是宽表格，不同编号两者的宽度需求差别很大；
 * - 比例存在 `carre/data/ui_extra.json`（core 的 UiState 会丢未知字段）。
 */
const split = ref(0.5)
const SPLIT_KEY = 'slotSplit'
const dragging = ref(false)

/** 读回上次的比例（没有就用 0.5）。 */
async function loadSplit() {
  try {
    const saved = await uiExtraGet<number>(SPLIT_KEY)
    if (typeof saved === 'number' && saved > 0.15 && saved < 0.85) split.value = saved
  } catch {
    /* 读不到就用默认值，不算错误 */
  }
}

/** 拖分割条：按容器宽度算比例，夹在 0.2~0.8（两边都别窄到看不见）。 */
function startSplitDrag(event: PointerEvent) {
  const grid = (event.currentTarget as HTMLElement).parentElement
  if (!grid) return
  event.preventDefault()
  dragging.value = true
  const rect = grid.getBoundingClientRect()
  const move = (moveEvent: PointerEvent) => {
    const ratio = (moveEvent.clientX - rect.left) / rect.width
    split.value = Math.min(0.8, Math.max(0.2, ratio))
  }
  const up = () => {
    dragging.value = false
    window.removeEventListener('pointermove', move)
    window.removeEventListener('pointerup', up)
    void uiExtraSet(SPLIT_KEY, Number(split.value.toFixed(3)))
  }
  window.addEventListener('pointermove', move)
  window.addEventListener('pointerup', up)
}
const SLOT_NAMES = ['标准件', '技术条件', '规格']
/** 三个槽位的标记色：框、徽章、组标签都用它，一眼看出这块要挂哪。 */
const SLOT_COLORS: Record<string, string> = {
  标准件: '#4a69bd',
  技术条件: '#2f9e6f',
  规格: '#c8863c'
}

/** 裁剪会话里的一块（坐标是**转正后**源图的像素，后端按同一坐标系裁）。 */
interface CropBox {
  id: number
  /** 这块来自哪个槽位的那张图（技术条件 / 规格可以一起裁）。 */
  srcSlot: string
  /** 目标组号。 */
  group: number
  x: number
  y: number
  w: number
  h: number
}

interface CropGroup {
  id: number
  /** 这一组挂到哪个槽位。 */
  slot: string
}

const cropOn = ref(false)
const cropBoxes = ref<CropBox[]>([])
const cropGroups = ref<CropGroup[]>([])
const activeGroup = ref(1)
const cropBusy = ref(false)
let boxSeed = 0

/**
 * 图片「重新读盘」的信号。
 *
 * 裁剪 / 撤回之后文件名不变（同一个 `-裁剪.png` 被覆盖），只传路径的话 canvas 不会重读，
 * 界面上就还是老图。每次 reload 都加一，两个 canvas 监听这个数字重新解码。
 */
const revision = ref(0)

const IMAGE_FILTERS = [
  { name: '图片', extensions: ['png', 'jpg', 'jpeg', 'bmp', 'gif', 'webp', 'tif', 'tiff'] }
]

const leftSlot = computed(() => slots.value.find((slot) => slot.slot === '标准件') ?? null)
const rightSlotInfo = computed(
  () => slots.value.find((slot) => slot.slot === rightSlot.value) ?? null
)
const filled = computed(() => slots.value.filter((slot) => slot.path).length)
const activeSlotInfo = computed(() =>
  activePane.value === 0 ? leftSlot.value : rightSlotInfo.value
)
const allPaths = computed(() =>
  slots.value.map((slot) => slot.path).filter((p): p is string => !!p)
)

function slotHas(name: string): boolean {
  return Boolean(slots.value.find((slot) => slot.slot === name)?.path)
}

/** 当前这一栏显示的是哪个槽位的图（裁剪时用来判断「这块来自哪张图」）。 */
const activeSlotName = computed(() => activeSlotInfo.value?.slot ?? '标准件')

function colorOf(slot: string): string {
  return SLOT_COLORS[slot] ?? SLOT_COLORS['标准件']
}

function groupSlot(id: number): string {
  return cropGroups.value.find((group) => group.id === id)?.slot ?? '标准件'
}

function boxesOf(id: number): number {
  return cropBoxes.value.filter((box) => box.group === id).length
}

/** 某个槽位的图上有几块（「哪张图」标签上显示，切过去不会漏）。 */
function boxesFrom(slot: string): number {
  return cropBoxes.value.filter((box) => box.srcSlot === slot).length
}

/** 当前这张图上该画的框（别的图上的框不画，免得串位）。 */
function marksFor(slot: string): CropMark[] {
  const order = new Map(cropGroups.value.map((group, index) => [group.id, index + 1]))
  return cropBoxes.value
    .filter((box) => box.srcSlot === slot)
    .map((box) => ({
      x: box.x,
      y: box.y,
      w: box.w,
      h: box.h,
      color: colorOf(groupSlot(box.group)),
      label: String(order.get(box.group) ?? box.group)
    }))
}

async function reload() {
  if (!props.code) return
  loading.value = true
  try {
    const bundle = await slotImages(props.code)
    slots.value = bundle.slots
    // 路径可能没变、文件却是新裁的：加一，让 canvas 重新读盘
    revision.value += 1
  } catch (err) {
    toastError(err, '读取图片槽位失败')
  } finally {
    loading.value = false
  }
}

/** 在资源管理器里打开这个编号的图片文件夹（旧版图片工具条的「打开文件夹」）。 */
async function openFolder() {
  try {
    const dir = await openImageFolder(props.code, activeSlotInfo.value?.slot)
    app.setStatus(`已打开 ${dir}`, 'ok')
  } catch (err) {
    toastError(err, '打开图片文件夹失败')
  }
}

/** 选文件 → 打开「导入图片」对话框（旧版流程：先选图，再填文件名/页次/说明）。 */
async function pickFile(slot: SlotInfo | null) {
  if (!slot) return
  try {
    const picked = await open({
      multiple: false,
      filters: IMAGE_FILTERS,
      title: `给 ${props.code} 挂「${slot.slot}」图`
    })
    if (!picked || Array.isArray(picked)) return
    pending.value = { slot, source: picked }
  } catch (err) {
    toastError(err, '选图失败')
  }
}

/** 把剪贴板里的图贴到**当前栏**（旧版 Ctrl+V）。读剪贴板交给后端，见 api/clipboard.ts。 */
async function pasteToActive() {
  const slot = activeSlotInfo.value
  if (!slot) return
  try {
    const name = await attachClipboardImage(props.code, slot.slot)
    toastOk(`${props.code} · ${slot.slot} 已粘贴挂图：${name}`)
    await reload()
    emit('changed')
  } catch (err) {
    toastError(err, '粘贴挂图失败')
  }
}

async function rotate(slot: SlotInfo, degrees: number) {
  if (!slot.path) return
  try {
    await setRotation(slot.path, degrees)
    await reload()
  } catch (err) {
    toastError(err, '保存旋转角失败')
  }
}

// ---- 裁剪会话（旧版 tools/catalog/crop.rs）----
//
// 旧版不是「拖一下立刻裁一张」：进裁剪模式后可以**框很多块**，每块归一个「组」，
// 组再指派到槽位；最后按一次「生成并挂图」，同一个槽位的几块**上下拼成一张**。
// 技术条件和规格可以一起裁（两块各来自各的图，各挂各的槽位）。

/** 进 / 出裁剪模式。默认裁当前栏；那栏是空的就自动挪到有图的那栏。 */
function toggleCrop() {
  if (cropOn.value) {
    cropOn.value = false
    cropBoxes.value = []
    cropGroups.value = []
    app.setStatus('已退出裁剪模式')
    return
  }
  if (!activeSlotInfo.value?.path) {
    const other = slots.value.find((slot) => slot.path)
    if (!other) {
      app.setStatus('两张图都还没挂，先挂图再裁', 'error')
      return
    }
    if (other.slot === '标准件') {
      activePane.value = 0
    } else {
      rightSlot.value = other.slot
      activePane.value = 1
    }
  }
  cropOn.value = true
  cropBoxes.value = []
  cropGroups.value = [{ id: 1, slot: activeSlotName.value }]
  activeGroup.value = 1
  app.setStatus(`裁剪模式：在「${activeSlotName.value}」上左键拖出要裁的区域，可以拖很多块`)
}

/** 拖完一块：按当前组号记下来（组号由「＋ 新组」推进）。 */
function addCropRect(slot: string, rect: { x: number; y: number; w: number; h: number }) {
  if (!slots.value.find((item) => item.slot === slot)?.path) return
  cropBoxes.value.push({
    id: ++boxSeed,
    srcSlot: slot,
    group: activeGroup.value,
    ...rect
  })
  app.setStatus(
    `第 ${cropBoxes.value.length} 块 → 组 ${activeGroup.value}（${groupSlot(activeGroup.value)}）· ` +
      `${Math.round(rect.w)}×${Math.round(rect.h)} · 同一槽位的多块会上下拼成一张`
  )
}

function newCropGroup() {
  const id = cropGroups.value.reduce((max, group) => Math.max(max, group.id), 0) + 1
  // 新组的默认槽位跟上一组错开，少改一次下拉
  const previous = groupSlot(activeGroup.value)
  const slot = previous === '技术条件' ? '规格' : '技术条件'
  cropGroups.value.push({ id, slot })
  activeGroup.value = id
  app.setStatus(`新组 ${id} → ${slot}（之后画的框归这一组）`)
}

function focusCropGroup(id: number) {
  activeGroup.value = id
  app.setStatus(`之后画的框归组 ${id}（${groupSlot(id)}）`)
}

function setCropGroupSlot(id: number, slot: string) {
  const group = cropGroups.value.find((item) => item.id === id)
  if (!group) return
  group.slot = slot
  app.setStatus(`组 ${id} → ${slot}`)
}

/** 点框上的组号徽章：在几组之间循环（区域归错组时不用重画）。 */
function cycleCropBox(index: number) {
  const box = cropBoxes.value[index]
  if (!box || cropGroups.value.length < 2) return
  const ids = cropGroups.value.map((group) => group.id)
  const next = ids[(ids.indexOf(box.group) + 1) % ids.length]
  box.group = next
  app.setStatus(`第 ${index + 1} 块 → 组 ${next}（${groupSlot(next)}）`)
}

function undoCropBox() {
  const removed = cropBoxes.value.pop()
  app.setStatus(removed ? `已撤回最后一块（${removed.srcSlot}）` : '还没有框过区域')
}

function clearCropBoxes() {
  cropBoxes.value = []
  app.setStatus('已清空裁剪框')
}

/** 把框出来的区域合并成图，挂到各自的槽位（旧版 apply_crops）。 */
async function applyCrops() {
  if (cropBoxes.value.length === 0) {
    app.setStatus('还没有框任何区域：在图上拖一下', 'error')
    return
  }
  cropBusy.value = true
  try {
    // 按**目标槽位**合并（不是按组）：同一个槽位的几组本来就该拼成一张；
    // 同一组内按画框顺序，组与组之间按组号顺序 —— 和旧版一致。
    const bySlot = new Map<string, CropBox[]>()
    for (const box of [...cropBoxes.value].sort((a, b) => a.group - b.group)) {
      const slot = groupSlot(box.group)
      const list = bySlot.get(slot) ?? []
      list.push(box)
      bySlot.set(slot, list)
    }
    const done: string[] = []
    for (const [slot, boxes] of bySlot) {
      const rects = boxes.map((box) => {
        const source = slots.value.find((item) => item.slot === box.srcSlot)
        return {
          source: source?.path ?? '',
          rotation: source?.rotation ?? 0,
          x: box.x,
          y: box.y,
          w: box.w,
          h: box.h
        }
      })
      const name = await cropRectsToSlot(props.code, slot, rects)
      done.push(`${slot} ← ${name}（${boxes.length} 块）`)
    }
    toastOk(`裁剪完成：${done.join(' · ')}`)
    cropOn.value = false
    cropBoxes.value = []
    cropGroups.value = []
    await reload()
    emit('changed')
  } catch (err) {
    toastError(err, '裁剪挂图失败')
  } finally {
    cropBusy.value = false
  }
}

/** 把某张图切到右栏来接着框（旁边写着那张图上已有几块）。 */
function switchCropSource(slot: string) {
  rightSlot.value = slot
  activePane.value = 1
}

async function detach(slot: SlotInfo) {
  if (!slot.path) return
  const ok = await confirmAction(`把「${slot.slot}」的图摘下来放进回收站？`, {
    title: '摘图',
    danger: true,
    confirmText: '摘图'
  })
  if (!ok) return
  try {
    await detachImage(props.code, slot.slot)
    toastOk(`${props.code} · ${slot.slot} 已摘图（文件在回收站，Ctrl+Z 可撤销）`)
    await reload()
    emit('changed')
  } catch (err) {
    toastError(err, '摘图失败')
  }
}

async function copyImage(slot: SlotInfo) {
  if (!slot.path) return
  try {
    const { imageBytes } = await import('../../api/image')
    const bytes = await imageBytes(slot.path)
    const head = new Uint8Array(bytes, 0, 4)
    const isPng = head[0] === 0x89 && head[1] === 0x50 && head[2] === 0x4e
    if (!isPng) throw new Error('不是 PNG')
    const blob = new Blob([bytes], { type: 'image/png' })
    await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })])
    toastOk(`已复制「${slot.slot}」图片到剪贴板`)
  } catch {
    try {
      await copyImageToClipboard(slot.path)
      toastOk(`已复制「${slot.slot}」图片到剪贴板（后端写入）`)
    } catch (err) {
      toastError(err, '复制图片失败')
    }
  }
}

async function swap() {
  try {
    const changed = await swapImageSlots(props.code, '技术条件', '规格')
    toastOk(changed ? '已交换「技术条件」与「规格」' : '两个槽位都没有图，没什么可换的')
    await reload()
    emit('changed')
  } catch (err) {
    toastError(err, '交换槽位失败')
  }
}

async function undo() {
  try {
    const summary = await undoLastImageEdit()
    if (!summary) {
      app.setStatus('没有可撤销的图片操作', 'error')
      return
    }
    toastOk(`已撤销：${summary}`)
    await reload()
    emit('changed')
  } catch (err) {
    toastError(err, '撤销失败')
  }
}

function previewSlot(slot: SlotInfo | null) {
  if (!slot) return
  const index = allPaths.value.indexOf(slot.path ?? '')
  emit('preview', allPaths.value, Math.max(0, index))
}

function setActive(pane: number) {
  activePane.value = pane
}

/** 当前栏的 canvas（快捷键作用对象）。 */
function activeCanvas(): InstanceType<typeof ImageCanvas> | null {
  return activePane.value === 0 ? leftCanvas.value : rightCanvas.value
}

// 旧版目录专用按键：R 旋转 / +-= 放大 / - 缩小 / 0 适应
// （H/V/C 的「参考线」已按需求去掉，只保留画布里跟着鼠标的十字参考条）
useHotkeys(() => [
  { key: 'r', handler: () => activeCanvas()?.rotateBy(90) },
  { key: '=', handler: () => activeCanvas()?.zoomBy(1) },
  { key: '+', handler: () => activeCanvas()?.zoomBy(1) },
  { key: '-', handler: () => activeCanvas()?.zoomBy(-1) },
  { key: '0', handler: () => activeCanvas()?.fit() }
])

onMounted(() => {
  void reload()
  void loadSplit()
})
watch(
  () => props.code,
  async () => {
    // 换了一条编号：裁剪框是上一件的，留着只会挂错地方
    cropOn.value = false
    cropBoxes.value = []
    cropGroups.value = []
    await reload()
    await nextTick()
  }
)
onBeforeUnmount(() => {
  pending.value = null
})

defineExpose({
  pasteToActive,
  undo,
  toggleCrop,
  /** 让目录页在「撤销 / 历史回滚 / 回收站还原」之后强制重读图片。 */
  refresh: reload,
  paths: () => allPaths.value
})
</script>

<template>
  <div class="slots">
    <div class="head">
      <span class="hint nowrap">图片 {{ filled }} / {{ slots.length }}</span>
      <span class="sep" />
      <!-- 旧版的图片工具条：裁剪 / PDF 取图 / 交换 / 刷新 都在这一排 -->
      <el-button size="small" :type="cropOn ? 'primary' : 'default'" @click="toggleCrop">
        {{ cropOn ? '退出裁剪' : '框选裁剪' }}
      </el-button>
      <el-button size="small" @click="emit('pdf')">PDF 取图…</el-button>
      <el-button size="small" :icon="Switch" title="技术条件和规格挂反了时对调" @click="swap">
        交换
      </el-button>
      <el-button
        size="small"
        :icon="FolderOpened"
        title="在资源管理器里打开这个编号的图片文件夹"
        @click="openFolder"
      >
        打开文件夹
      </el-button>
      <el-button size="small" :icon="Refresh" :loading="loading" @click="reload">刷新</el-button>
      <span class="fill" />
      <span
        class="hint nowrap"
        title="鼠标移过图片有一条半透明十字参考条（单击钉住 / 再点松开）；R 旋转 · +/- 缩放 · 0 适应窗口"
      >
        十字参考条 · R 旋转 · +/- 缩放 · 0 适应窗口
      </span>
    </div>

    <!-- 裁剪条：旧版放在工具栏下面（弹窗会挡住要框的区域，所以不做弹窗） -->
    <div v-if="cropOn" class="crop-bar">
      <div class="crop-row">
        <span class="crop-hint">
          左键拖出区域（可拖多块）· 点框左上角组号换组 · 同一槽位的多块会上下拼成一张
        </span>
        <span class="fill" />
        <span class="crop-count">已框 {{ cropBoxes.length }} 块</span>
        <el-button size="small" @click="newCropGroup">＋ 新组</el-button>
        <el-button size="small" :disabled="cropBoxes.length === 0" @click="undoCropBox">
          撤回一块
        </el-button>
        <el-button size="small" :disabled="cropBoxes.length === 0" @click="clearCropBoxes">
          清空
        </el-button>
        <el-button
          size="small"
          type="primary"
          :loading="cropBusy"
          :disabled="cropBoxes.length === 0"
          @click="applyCrops"
        >
          生成并挂图
        </el-button>
        <el-button size="small" text @click="toggleCrop">退出裁剪</el-button>
      </div>
      <div class="crop-row">
        <span class="crop-sub">组</span>
        <div
          v-for="group in cropGroups"
          :key="group.id"
          class="group-chip"
          :class="{ on: group.id === activeGroup }"
          :style="{ borderColor: group.id === activeGroup ? colorOf(group.slot) : undefined }"
          @click="focusCropGroup(group.id)"
        >
          <i class="group-dot" :style="{ background: colorOf(group.slot) }" />
          <span class="group-name">组 {{ group.id }}</span>
          <span class="group-count">{{ boxesOf(group.id) }} 块</span>
          <el-select
            :model-value="group.slot"
            size="small"
            class="group-slot"
            @update:model-value="(value: string) => setCropGroupSlot(group.id, value)"
            @click.stop
          >
            <el-option v-for="name in SLOT_NAMES" :key="name" :label="name" :value="name" />
          </el-select>
        </div>
        <span class="fill" />
        <span class="crop-sub">哪张图</span>
        <el-button
          v-for="name in ['技术条件', '规格']"
          :key="name"
          size="small"
          :type="activePane === 1 && rightSlot === name ? 'primary' : 'default'"
          @click="switchCropSource(name)"
        >
          {{ name }}<span v-if="boxesFrom(name)"> {{ boxesFrom(name) }}</span>
        </el-button>
      </div>
    </div>

    <div class="grid">
      <!-- 左栏：标准件（宽度按 split 比例，可拖动中间的分割条调） -->
      <div
        class="cell left"
        :class="{ active: activePane === 0 }"
        :style="{ flex: `0 0 ${(split * 100).toFixed(2)}%` }"
        @click="setActive(0)"
      >
        <div class="pane-head">
          <span class="bar" />
          <span class="label">标准件</span>
          <i v-if="leftSlot?.path" class="dot ok" title="已挂图" />
          <span class="fill" />
          <el-button
            size="small"
            text
            :icon="Picture"
            :disabled="!leftSlot?.path"
            @click.stop="previewSlot(leftSlot)"
          >
            看大图
          </el-button>
        </div>
        <ImageCanvas
          ref="leftCanvas"
          :src="leftSlot?.path ?? null"
          :rotation="leftSlot?.rotation ?? 0"
          :title="leftSlot?.note ? `标准件 · ${leftSlot.note}` : '标准件'"
          :crop-mode="cropOn"
          :crop-marks="marksFor('标准件')"
          :revision="revision"
          @rotate="leftSlot && rotate(leftSlot, $event)"
          @crop="addCropRect('标准件', $event)"
          @crop-badge="cycleCropBox"
          @toggle-crop="toggleCrop"
          @preview="previewSlot(leftSlot)"
          @status="app.setStatus($event, 'ok')"
          @error="app.setStatus($event, 'error')"
        >
          <template #empty>
            <div class="empty-actions">
              <el-button size="small" type="primary" plain :icon="Plus" @click.stop="pickFile(leftSlot)">
                选文件挂图
              </el-button>
              <el-button size="small" :icon="CopyDocument" @click.stop="pasteToActive">粘贴</el-button>
            </div>
          </template>
          <template #tools>
            <button
              class="hbtn"
              title="复制这张图到剪贴板"
              :disabled="!leftSlot?.path"
              @click.stop="leftSlot && copyImage(leftSlot)"
            >
              ⧉
            </button>
            <button class="hbtn" title="换一张（选文件）" @click.stop="pickFile(leftSlot)">＋</button>
            <button
              class="hbtn danger"
              title="摘图（进回收站）"
              :disabled="!leftSlot?.path"
              @click.stop="leftSlot && detach(leftSlot)"
            >
              －
            </button>
          </template>
        </ImageCanvas>
        <div v-if="leftSlot?.owner && leftSlot.owner !== code" class="borrow hint">
          借用 {{ leftSlot.owner }} 的图
        </div>
      </div>

      <!-- 中间分割条：拖动改左右比例（松手记进 ui_extra.json） -->
      <div
        class="v-split"
        :class="{ dragging }"
        title="拖动调整左右宽度（会记住）"
        @pointerdown="startSplitDrag"
        @dblclick="split = 0.5"
      />

      <!-- 右栏：技术条件 ↔ 规格 切换 -->
      <div class="cell" :class="{ active: activePane === 1 }" @click="setActive(1)">
        <div class="pane-head">
          <span class="bar" />
          <el-radio-group v-model="rightSlot" size="small" class="switch" @change="setActive(1)">
            <el-radio-button value="技术条件">
              技术条件<i v-if="slotHas('技术条件')" class="dot ok inline" />
            </el-radio-button>
            <el-radio-button value="规格">
              规格<i v-if="slotHas('规格')" class="dot ok inline" />
            </el-radio-button>
          </el-radio-group>
          <span class="fill" />
          <el-button
            size="small"
            text
            :icon="Picture"
            :disabled="!rightSlotInfo?.path"
            @click.stop="previewSlot(rightSlotInfo)"
          >
            看大图
          </el-button>
        </div>
        <ImageCanvas
          ref="rightCanvas"
          :src="rightSlotInfo?.path ?? null"
          :rotation="rightSlotInfo?.rotation ?? 0"
          :title="rightSlotInfo?.note ? `${rightSlotInfo.slot} · ${rightSlotInfo.note}` : rightSlot"
          :crop-mode="cropOn"
          :crop-marks="marksFor(rightSlot)"
          :revision="revision"
          @rotate="rightSlotInfo && rotate(rightSlotInfo, $event)"
          @crop="addCropRect(rightSlot, $event)"
          @crop-badge="cycleCropBox"
          @toggle-crop="toggleCrop"
          @preview="previewSlot(rightSlotInfo)"
          @status="app.setStatus($event, 'ok')"
          @error="app.setStatus($event, 'error')"
        >
          <template #empty>
            <div class="empty-actions">
              <el-button size="small" type="primary" plain :icon="Plus" @click.stop="pickFile(rightSlotInfo)">
                选文件挂图
              </el-button>
              <el-button size="small" :icon="CopyDocument" @click.stop="pasteToActive">粘贴</el-button>
            </div>
          </template>
          <template #tools>
            <button
              class="hbtn"
              title="复制这张图到剪贴板"
              :disabled="!rightSlotInfo?.path"
              @click.stop="rightSlotInfo && copyImage(rightSlotInfo)"
            >
              ⧉
            </button>
            <button class="hbtn" title="换一张（选文件）" @click.stop="pickFile(rightSlotInfo)">＋</button>
            <button
              class="hbtn danger"
              title="摘图（进回收站）"
              :disabled="!rightSlotInfo?.path"
              @click.stop="rightSlotInfo && detach(rightSlotInfo)"
            >
              －
            </button>
          </template>
        </ImageCanvas>
        <div v-if="rightSlotInfo?.owner && rightSlotInfo.owner !== code" class="borrow hint">
          借用 {{ rightSlotInfo.owner }} 的图
        </div>
      </div>
    </div>

    <AttachDialog
      v-if="pending"
      :model-value="true"
      :code="code"
      :slot="pending.slot.slot"
      :source="pending.source"
      :current-page="pending.slot.page"
      :current-note="pending.slot.note"
      @update:model-value="(open: boolean) => !open && (pending = null)"
      @done="
        () => {
          pending = null
          reload()
          emit('changed')
        }
      "
    />
  </div>
</template>

<style scoped>
.slots {
  display: flex;
  flex-direction: column;
  min-height: 0;
  flex: 1;
  border-top: 1px solid var(--border);
}

.head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 8px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
  /* 右栏可能被拖得很窄：这一排不折行，放不下的提示直接裁掉（按钮不能被挤成两行） */
  flex-wrap: nowrap;
  overflow: hidden;
}

.head .nowrap {
  white-space: nowrap;
  flex: none;
}

.head :deep(.el-button) {
  flex: none;
}

.grid {
  flex: 1;
  display: flex;
  min-height: 0;
}
/* 裁剪条 */
.crop-bar {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 4px 8px;
  background: var(--accent-soft);
  border-bottom: 1px solid var(--border);
}

.crop-row {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  row-gap: 4px;
}

.crop-hint,
.crop-sub {
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
}

.crop-count {
  font-size: 11px;
  color: var(--accent-deep);
  font-weight: 600;
  white-space: nowrap;
}

.group-chip {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 1px 6px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--panel);
  font-size: 11px;
  cursor: pointer;
}

.group-chip.on {
  background: var(--accent-soft);
}

.group-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex: none;
}

.group-name {
  font-weight: 600;
  color: var(--text);
}

.group-count {
  color: var(--hint-text);
}

.group-slot {
  width: 88px;
}

.group-slot :deep(.el-select__wrapper) {
  min-height: 20px;
  padding: 0 6px;
}
.cell {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  border-right: 1px solid var(--border);
}

/* 左栏宽度由 split 决定（内联 style），这里只保底 */
.cell.left {
  flex: 0 0 auto;
}

/* 竖向分割条：6px 宽的手感区，视觉上就是一条细线 */
.v-split {
  flex: 0 0 6px;
  cursor: col-resize;
  background: var(--border);
  position: relative;
  z-index: 2;
  transition: background-color 0.12s linear;
}

.v-split:hover,
.v-split.dragging {
  background: var(--accent);
}

.cell:last-child {
  border-right: none;
}

/* 当前栏：标题左侧一根竖条（旧版就是这么标的，比 ▶ 这类字符更稳） */
.pane-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  height: 26px;
  padding: 0 6px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
}

.bar {
  width: 3px;
  height: 13px;
  border-radius: 2px;
  background: var(--border);
  flex: none;
}

.cell.active .bar {
  background: var(--accent);
}

.label {
  font-size: 12px;
  font-weight: 700;
  color: var(--text);
}

.cell.active .label {
  color: var(--accent-deep);
}

.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  display: inline-block;
  background: var(--border);
}

.dot.ok {
  background: var(--spec-ok);
}

.dot.inline {
  margin-left: 4px;
  vertical-align: middle;
}

.switch :deep(.el-radio-button__inner) {
  padding: 2px 10px;
}

.borrow {
  flex: none;
  padding: 2px 6px;
  font-size: 10px;
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.empty-actions {
  display: flex;
  gap: 6px;
  pointer-events: auto;
}

.hbtn {
  height: 18px;
  min-width: 20px;
  padding: 0 3px;
  font-size: 11px;
  line-height: 1;
  border-radius: 3px;
  background: transparent;
  border: 1px solid transparent;
  color: var(--muted);
  cursor: pointer;
}

.hbtn:hover:not(:disabled) {
  border-color: var(--border);
  background: var(--panel);
}

.hbtn.danger:hover:not(:disabled) {
  color: var(--danger);
  border-color: var(--card-duplicate);
}

.fill {
  flex: 1;
}
</style>
