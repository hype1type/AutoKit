<script setup lang="ts">
/**
 * 目录详情的图片区 —— 与旧版一致的**两栏**布局（旧版 pane.rs / state.rs）：
 *
 *   左栏：标准件
 *   右栏：技术条件 ↔ 规格（顶部切换；有图的槽位后面点一颗绿点）
 *
 * 「当前栏」（旧版 `active_pane`）用标题左侧的竖条标示：Ctrl+V 贴图、
 * H/V/C 参考线、+/-/0 缩放都作用在当前栏上。
 *
 * 落盘动作全走 command；前端不碰文件系统（迁移文档 §1 铁律 2）。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { CopyDocument, Picture, Plus, Refresh, Switch } from '@element-plus/icons-vue'

import {
  attachImageData,
  copyImageToClipboard,
  cropToSlot,
  detachImage,
  setRotation,
  slotImages,
  swapImageSlots,
  type SlotInfo
} from '../../api/image'
import { undoLastImageEdit } from '../../api/imageHistory'
import { useAppStore } from '../../stores/app'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { useHotkeys } from '../../ui/hotkeys'
import AttachDialog from './AttachDialog.vue'
import ImageCanvas from '../ImageCanvas.vue'

const props = defineProps<{ code: string }>()
const emit = defineEmits<{
  (e: 'changed'): void
  (e: 'preview', paths: string[], start: number): void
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

async function reload() {
  if (!props.code) return
  loading.value = true
  try {
    const bundle = await slotImages(props.code)
    slots.value = bundle.slots
  } catch (err) {
    toastError(err, '读取图片槽位失败')
  } finally {
    loading.value = false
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

function blobToBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => {
      const text = String(reader.result ?? '')
      resolve(text.slice(text.indexOf(',') + 1))
    }
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(blob)
  })
}

/** 把剪贴板里的图贴到**当前栏**（旧版 Ctrl+V）。 */
async function pasteToActive() {
  const slot = activeSlotInfo.value
  if (!slot) return
  try {
    const items = await navigator.clipboard.read()
    const item = items.find((entry) => entry.types.includes('image/png'))
    if (!item) {
      app.setStatus('剪贴板里没有图片', 'error')
      return
    }
    const blob = await item.getType('image/png')
    const base64 = await blobToBase64(blob)
    const name = await attachImageData(props.code, slot.slot, base64)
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

async function crop(slot: SlotInfo, rect: { x: number; y: number; w: number; h: number }) {
  if (!slot.path) return
  try {
    const name = await cropToSlot(props.code, slot.slot, slot.path, rect, slot.rotation)
    toastOk(`裁剪完成并挂图：${name}`)
    await reload()
    emit('changed')
  } catch (err) {
    toastError(err, '裁剪失败')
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

/** 当前栏的 canvas（快捷键作用对象）。 */
function activeCanvas(): InstanceType<typeof ImageCanvas> | null {
  return activePane.value === 0 ? leftCanvas.value : rightCanvas.value
}

// 旧版目录专用按键：H 横线 / V 竖线 / C 清线 / R 旋转 / +-= 放大 / - 缩小 / 0 适应
useHotkeys(() => [
  { key: 'h', handler: () => activeCanvas()?.addGuide(true) },
  { key: 'v', handler: () => activeCanvas()?.addGuide(false) },
  { key: 'c', handler: () => activeCanvas()?.clearGuides() },
  { key: 'r', handler: () => activeCanvas()?.rotateBy(90) },
  { key: '=', handler: () => activeCanvas()?.zoomBy(1) },
  { key: '+', handler: () => activeCanvas()?.zoomBy(1) },
  { key: '-', handler: () => activeCanvas()?.zoomBy(-1) },
  { key: '0', handler: () => activeCanvas()?.fit() }
])

onMounted(() => void reload())
watch(
  () => props.code,
  async () => {
    await reload()
    await nextTick()
  }
)
onBeforeUnmount(() => {
  pending.value = null
})

defineExpose({ pasteToActive, undo, paths: () => allPaths.value })
</script>

<template>
  <div class="slots">
    <div class="head">
      <span class="hint">图片 {{ filled }} / {{ slots.length }}</span>
      <span class="sep" />
      <span class="hint">H/V 参考线 · C 清除 · R 旋转 · +/- 缩放 · 0 适应窗口</span>
      <span class="fill" />
      <el-button size="small" :icon="Switch" title="技术条件和规格挂反了时对调" @click="swap">
        交换 技术条件 ↔ 规格
      </el-button>
      <el-button size="small" :icon="Refresh" :loading="loading" @click="reload">刷新</el-button>
    </div>

    <div class="grid">
      <!-- 左栏：标准件 -->
      <div class="cell" :class="{ active: activePane === 0 }" @click="setActive(0)">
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
          @rotate="leftSlot && rotate(leftSlot, $event)"
          @crop="leftSlot && crop(leftSlot, $event)"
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
          @rotate="rightSlotInfo && rotate(rightSlotInfo, $event)"
          @crop="rightSlotInfo && crop(rightSlotInfo, $event)"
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
}

.grid {
  flex: 1;
  display: flex;
  min-height: 0;
}

.cell {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  border-right: 1px solid var(--border);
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
