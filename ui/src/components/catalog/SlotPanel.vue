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
 *
 * 这个面板只剩「组装」：读槽位、两栏的画布、工具栏、分割条、快捷键、换编号时清会话。
 * 一栏的模板在 `SlotPane.vue`，裁剪条在 `CropBar.vue`，裁剪会话在 `useSlotCrop`
 * （块 / 组 / 挂在哪个槽位），换算规则在 `ui/slotCrop.ts`。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { uiExtraGet, uiExtraSet } from '../../api/uiExtra'
import { FolderOpened, Refresh, Switch } from '@element-plus/icons-vue'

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
import type { CropMark } from '../../ui/imageDraw'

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

const leftPane = ref<InstanceType<typeof SlotPane> | null>(null)
const rightPane = ref<InstanceType<typeof SlotPane> | null>(null)

/** 待挂的文件（打开「导入图片」对话框用）。 */
const pending = ref<{ slot: SlotInfo; source: string } | null>(null)

/**
 * 左栏（标准件）占的宽度比例。
 *
 * 为什么要存：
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
    // 路径可能没变、文件却是新裁的：加一，让 canvas 重新读盘
    revision.value += 1
  } catch (err) {
    toastError(err, '读取图片槽位失败')
  } finally {
    loading.value = false
  }
}

/** 进 / 出裁剪模式。默认裁当前栏；那栏是空的就自动挪到有图的那栏。 */
function toggleCrop() {
  if (cropOn.value) {
    crop.stop()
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
  crop.start(activeSlotName.value)
}

/** 把某张图切到右栏来接着框（旁边写着那张图上已有几块）。 */
function switchCropSource(slot: string) {
  rightSlot.value = slot
  activePane.value = 1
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

/** 当前栏的画布（快捷键作用对象）。 */
function activeCanvas(): InstanceType<typeof SlotPane> | null {
  return activePane.value === 0 ? leftPane.value : rightPane.value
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
    crop.reset()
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
    <CropBar
      v-if="cropOn"
      :boxes="cropBoxes"
      :groups="cropGroups"
      :active-group="cropActiveGroup"
      :busy="cropBusy"
      :active-pane="activePane"
      :right-slot="rightSlot"
      @new-group="crop.newGroup"
      @undo-box="crop.undoBox"
      @clear="crop.clearBoxes"
      @apply="crop.apply"
      @exit="toggleCrop"
      @focus-group="crop.focusGroup"
      @set-slot="crop.setGroupSlot"
      @switch-source="switchCropSource"
    />

    <div class="grid">
      <!-- 左栏：标准件（宽度按 split 比例，可拖动中间的分割条调） -->
      <SlotPane
        ref="leftPane"
        class="left"
        :style="{ flex: `0 0 ${(split * 100).toFixed(2)}%` }"
        :slot="leftSlot"
        fallback-name="标准件"
        :active="activePane === 0"
        :crop-on="cropOn"
        :crop-marks="marksOf('标准件')"
        :revision="revision"
        :code="code"
        @focus="setActive(0)"
        @preview="previewSlot(leftSlot)"
        @rotate="leftSlot && rotate(leftSlot, $event)"
        @crop="crop.addRect('标准件', $event)"
        @crop-badge="crop.cycleBox"
        @toggle-crop="toggleCrop"
        @pick="pickFile(leftSlot)"
        @paste="pasteToActive"
        @copy="leftSlot && copyImage(leftSlot)"
        @detach="leftSlot && detach(leftSlot)"
        @status="app.setStatus($event, 'ok')"
        @error="app.setStatus($event, 'error')"
      >
        <template #head>
          <span class="label">标准件</span>
          <i v-if="leftSlot?.path" class="dot ok" title="已挂图" />
        </template>
      </SlotPane>

      <!-- 中间分割条：拖动改左右比例（松手记进 ui_extra.json） -->
      <div
        class="v-split"
        :class="{ dragging }"
        title="拖动调整左右宽度（会记住）"
        @pointerdown="startSplitDrag"
        @dblclick="split = 0.5"
      />

      <!-- 右栏：技术条件 ↔ 规格 切换 -->
      <SlotPane
        ref="rightPane"
        :slot="rightSlotInfo"
        :fallback-name="rightSlot"
        :active="activePane === 1"
        :crop-on="cropOn"
        :crop-marks="marksOf(rightSlot)"
        :revision="revision"
        :code="code"
        @focus="setActive(1)"
        @preview="previewSlot(rightSlotInfo)"
        @rotate="rightSlotInfo && rotate(rightSlotInfo, $event)"
        @crop="crop.addRect(rightSlot, $event)"
        @crop-badge="crop.cycleBox"
        @toggle-crop="toggleCrop"
        @pick="pickFile(rightSlotInfo)"
        @paste="pasteToActive"
        @copy="rightSlotInfo && copyImage(rightSlotInfo)"
        @detach="rightSlotInfo && detach(rightSlotInfo)"
        @status="app.setStatus($event, 'ok')"
        @error="app.setStatus($event, 'error')"
      >
        <template #head>
          <el-radio-group v-model="rightSlot" size="small" class="switch" @change="setActive(1)">
            <el-radio-button value="技术条件">
              技术条件<i v-if="slotHas('技术条件')" class="dot ok inline" />
            </el-radio-button>
            <el-radio-button value="规格">
              规格<i v-if="slotHas('规格')" class="dot ok inline" />
            </el-radio-button>
          </el-radio-group>
        </template>
      </SlotPane>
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

/* 左栏宽度由 split 决定（内联 style），这里只保底 */
.grid :deep(.left) {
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

.switch :deep(.el-radio-button__inner) {
  padding: 2px 10px;
}

/* 右栏标题里的绿点（左栏那个在 SlotPane 自己的样式里） */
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

.label {
  font-size: 12px;
  font-weight: 700;
  color: var(--text);
}

.fill {
  flex: 1;
}
</style>
