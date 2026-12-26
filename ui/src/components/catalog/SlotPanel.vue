<script setup lang="ts">
/**
 * 标准件目录中间的图片区 —— 方案 B「看图优先」的单张大画布。
 *
 *   顶上一排槽位页签：标准件 / 技术条件 / 规格，各带挂图圆点 + 已挂 / 缺图；
 *   中间一张大画布（就是当前槽位的图，HUD 在画布底部）；
 *   底下一排三张缩略图卡（点一下切槽位）。
 *
 * 以前是「左标准件 + 右技术条件↔规格」两栏对看，现在同一时刻只放一张大的；
 * 裁剪、贴图、旋转、撤销、交换、摘图、PDF 取图这些动作都作用在**当前槽位**上。
 * 落盘动作全走 command；前端不碰文件系统（迁移文档 §1 铁律 2）。
 *
 * 这个面板只负责组装：读槽位、当前槽位、画布、裁剪条、快捷键、换编号时清会话。
 * 一栏的模板在 `SlotPane.vue`，缩略图卡在 `SlotThumb.vue`，裁剪条在 `CropBar.vue`，
 * 裁剪会话在 `useSlotCrop`（块 / 组 / 挂在哪个槽位），换算规则在 `ui/slotCrop.ts`。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { Picture } from '@element-plus/icons-vue'

import {
  copyImageToClipboard,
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
import { useSlotCrop } from '../../composables/useSlotCrop'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { useHotkeys } from '../../ui/hotkeys'
import { marksFor } from '../../ui/slotCrop'
import AttachDialog from './AttachDialog.vue'
import CropBar from './CropBar.vue'
import SlotPane from './SlotPane.vue'
import SlotThumb from './SlotThumb.vue'
import type { CropMark } from '../../ui/imageDraw'

const props = withDefaults(
  defineProps<{
    code: string
    /** Android 隐藏「框选裁剪」：false 时不进裁剪模式，也不给画布显示裁剪按钮。 */
    canCrop?: boolean
  }>(),
  { canCrop: true }
)
const emit = defineEmits<{
  (e: 'changed'): void
  (e: 'preview', paths: string[], start: number): void
  /** 「PDF 取图…」：开独立窗口是目录页的事，这里只把意图传上去。 */
  (e: 'pdf'): void
}>()

const app = useAppStore()
const canPreview = computed(() => app.capabilities.multiWindow)
const canRevealFolder = computed(() => app.capabilities.folderReveal)
const canClipboardImage = computed(() => app.capabilities.clipboardImage)
const slots = ref<SlotInfo[]>([])
const loading = ref(false)
/** 当前画布看的是哪个槽位（默认标准件，和旧版左栏一致）。 */
const currentSlot = ref('标准件')

const pane = ref<InstanceType<typeof SlotPane> | null>(null)

/** 待挂的文件（打开「导入图片」对话框用）。 */
const pending = ref<{ slot: SlotInfo; source: string } | null>(null)

/**
 * 图片「重新读盘」的信号。
 *
 * 裁剪 / 撤回之后文件名不变（同一个 `-裁剪.png` 被覆盖），只传路径的话 canvas 与缩略图
 * 都不会重读，界面上就还是老图。每次 reload 都加一，它们监听到这个数字重新解码。
 */
const revision = ref(0)

const IMAGE_FILTERS = [
  { name: '图片', extensions: ['png', 'jpg', 'jpeg', 'bmp', 'gif', 'webp', 'tif', 'tiff'] }
]

const currentInfo = computed(
  () => slots.value.find((slot) => slot.slot === currentSlot.value) ?? null
)
const filled = computed(() => slots.value.filter((slot) => slot.path).length)
const allPaths = computed(() =>
  slots.value.map((slot) => slot.path).filter((p): p is string => !!p)
)

const crop = useSlotCrop({
  code: () => props.code,
  slots: () => slots.value,
  reload,
  changed: () => emit('changed')
})
// 包里那几个 ref 提到顶层：模板里的嵌套 ref 不会自动解包
const cropOn = crop.on
const cropBoxes = crop.boxes
const cropGroups = crop.groups
const cropActiveGroup = crop.activeGroup
const cropBusy = crop.busy

function marksOf(slot: string): CropMark[] {
  return marksFor(cropBoxes.value, cropGroups.value, slot)
}

async function reload() {
  if (!props.code) return
  loading.value = true
  try {
    const bundle = await slotImages(props.code)
    slots.value = bundle.slots
    // 当前槽位（换编号后可能没有这个槽位名）保底落回第一格
    if (bundle.slots.length > 0 && !bundle.slots.some((s) => s.slot === currentSlot.value)) {
      currentSlot.value = bundle.slots[0].slot
    }
    // 路径可能没变、文件却是新裁的：加一，让 canvas / 缩略图重新读盘
    revision.value += 1
  } catch (err) {
    toastError(err, '读取图片槽位失败')
  } finally {
    loading.value = false
  }
}

/** 切槽位：页签和缩略图卡都走这里。 */
function setSlot(name: string) {
  currentSlot.value = name
}

/** 进 / 出裁剪模式。默认裁当前槽位；那槽是空的就自动挪到有图的那槽。 */
function toggleCrop() {
  if (!props.canCrop) return
  if (cropOn.value) {
    crop.stop()
    return
  }
  if (!currentInfo.value?.path) {
    const other = slots.value.find((slot) => slot.path)
    if (!other) {
      app.setStatus('三个槽位都还没挂图，先挂图再裁', 'error')
      return
    }
    currentSlot.value = other.slot
  }
  crop.start(currentSlot.value)
}

/** 裁剪条上点「哪张图」：直接把它切到画布上接着框。 */
function switchCropSource(slot: string) {
  currentSlot.value = slot
}

/** 在资源管理器里打开这个编号的图片文件夹（旧版图片工具条的「打开文件夹」）。 */
async function openFolder() {
  if (!canRevealFolder.value) return
  try {
    const dir = await openImageFolder(props.code, currentInfo.value?.slot)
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

/** 把剪贴板里的图贴到**当前槽位**（旧版 Ctrl+V）。读剪贴板交给后端，见 api/clipboard.ts。 */
async function pasteToActive() {
  if (!canClipboardImage.value) return
  const slot = currentInfo.value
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
  if (!canClipboardImage.value) return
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

/** 看大图：把当前槽位那张图交给目录页开独立窗口。 */
function previewCurrent() {
  if (!canPreview.value) return
  const slot = currentInfo.value
  if (!slot) return
  const index = allPaths.value.indexOf(slot.path ?? '')
  emit('preview', allPaths.value, Math.max(0, index))
}

/** 当前画布（快捷键作用对象）。 */
function activeCanvas(): InstanceType<typeof SlotPane> | null {
  return pane.value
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
})
watch(
  () => props.code,
  async () => {
    // 换了一条编号：裁剪框是上一件的，留着只会挂错地方
    crop.reset()
    await reload()
  }
)
onBeforeUnmount(() => {
  pending.value = null
})

defineExpose({
  pasteToActive,
  undo,
  toggleCrop,
  swap,
  openFolder,
  /** 让目录页在「撤销 / 历史回滚 / 回收站还原」之后强制重读图片。 */
  refresh: reload,
  paths: () => allPaths.value
})
</script>

<template>
  <div class="slots">
    <!-- 裁剪条：裁剪模式开着时才出现（弹窗会挡住要框的区域，所以不做弹窗） -->
    <CropBar
      v-if="cropOn"
      :boxes="cropBoxes"
      :groups="cropGroups"
      :active-group="cropActiveGroup"
      :busy="cropBusy"
      :active-pane="currentSlot === '标准件' ? 0 : 1"
      :right-slot="currentSlot"
      @new-group="crop.newGroup"
      @undo-box="crop.undoBox"
      @clear="crop.clearBoxes"
      @apply="crop.apply"
      @exit="toggleCrop"
      @focus-group="crop.focusGroup"
      @set-slot="crop.setGroupSlot"
      @switch-source="switchCropSource"
    />

    <!-- 槽位页签：当前看哪个槽位 + 每个槽位挂没挂图 -->
    <div class="b-tabs">
      <div class="vtabs">
        <button
          v-for="item in slots"
          :key="item.slot"
          type="button"
          class="btab"
          :class="{ on: currentSlot === item.slot }"
          :title="`${item.slot} · ${item.path ? '已挂图' : '缺图'}`"
          @click="setSlot(item.slot)"
        >
          <i class="dot" :class="{ on: Boolean(item.path) }" />{{ item.slot
          }}<em>{{ item.path ? '已挂' : '缺图' }}</em>
        </button>
      </div>
      <span class="fill" />
      <span class="slot-count">已挂 {{ filled }} / {{ slots.length }}</span>
      <el-button
        v-if="canPreview"
        size="small"
        :icon="Picture"
        :disabled="!currentInfo?.path"
        @click="previewCurrent"
      >
        看大图
      </el-button>
    </div>

    <!-- 中间那张大画布：只显示当前槽位的图 -->
    <SlotPane
      ref="pane"
      class="stage"
      bare
      :slot="currentInfo"
      :fallback-name="currentSlot"
      :active="true"
      :crop-on="cropOn"
      :crop-marks="marksOf(currentSlot)"
      :revision="revision"
      :code="code"
      :allow-preview="canPreview"
      :allow-clipboard-image="canClipboardImage"
      :allow-crop="canCrop"
      @preview="previewCurrent"
      @rotate="currentInfo && rotate(currentInfo, $event)"
      @crop="crop.addRect(currentSlot, $event)"
      @crop-badge="crop.cycleBox"
      @toggle-crop="toggleCrop"
      @pick="pickFile(currentInfo)"
      @paste="pasteToActive"
      @copy="currentInfo && copyImage(currentInfo)"
      @detach="currentInfo && detach(currentInfo)"
      @status="app.setStatus($event, 'ok')"
      @error="app.setStatus($event, 'error')"
    />

    <!-- 底下一排缩略图卡：三槽位一眼看全，点一下切过去 -->
    <div class="b-thumbs">
      <SlotThumb
        v-for="item in slots"
        :key="item.slot"
        :slot="item"
        :fallback-name="item.slot"
        :active="currentSlot === item.slot"
        :revision="revision"
        @pick="setSlot(item.slot)"
      />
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
  min-width: 0;
  flex: 1;
  padding: 10px 12px;
  background: var(--color-bg);
}

.b-tabs {
  flex: none;
  display: flex;
  align-items: center;
  gap: 4px;
  height: 30px;
  min-width: 0;
}

html.is-android .vtabs {
  display: none;
}

.vtabs {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  min-width: 0;
  overflow-x: auto;
  scrollbar-width: none;
}

.vtabs::-webkit-scrollbar {
  display: none;
}

.btab {
  height: 28px;
  padding: 0 10px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  white-space: nowrap;
  cursor: pointer;
  flex: none;
  transition:
    background-color var(--transition-fast),
    color var(--transition-fast);
}

.btab em {
  font-style: normal;
  font-size: var(--font-size-2xs);
  opacity: 0.72;
}

.btab:hover {
  color: var(--color-text);
  background: var(--row-hover);
}

.btab.on {
  background: var(--color-surface);
  border-color: var(--color-border-subtle);
  color: var(--color-text);
  font-weight: var(--font-weight-semibold);
  box-shadow: var(--shadow-sm);
}

.dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  display: inline-block;
  background: var(--color-border);
  flex: none;
}

.dot.on {
  background: var(--color-success);
}

.slot-count {
  flex: none;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
}

.b-thumbs {
  flex: none;
  display: flex;
  gap: 8px;
  height: 62px;
  min-width: 0;
}

.fill {
  flex: 1;
}

/* 单画布撑满页签和缩略图之间的剩余高度 */
.stage {
  flex: 1;
  min-height: 0;
}
</style>