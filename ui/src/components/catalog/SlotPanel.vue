<script setup lang="ts">
/**
 * 目录详情的三栏图片区（标准件 / 技术条件 / 规格）。
 *
 * 每个槽位一张 ImageCanvas，共用下面这套操作：
 *  挂图（选文件）· 粘贴（剪贴板）· 复制到剪贴板 · 摘图 · 交换 · 裁剪 · 看大图
 * 所有落盘动作都走 command，前端不碰文件系统（迁移文档 §1 铁律 2）。
 *
 * 右键菜单（旧版 pane.rs 的图片栏右键）：粘贴 / 换图 / 复制图片 / 看大图 / 撤销 / 摘图。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { CopyDocument, Plus, Refresh, Switch } from '@element-plus/icons-vue'

import {
  attachImageData,
  attachImageFile,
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
import ImageCanvas from '../ImageCanvas.vue'

const props = defineProps<{ code: string }>()
const emit = defineEmits<{
  (e: 'changed'): void
  (e: 'preview', paths: string[], start: number): void
}>()

const app = useAppStore()
const slots = ref<SlotInfo[]>([])
const loading = ref(false)
/** 当前槽位（Ctrl+V 贴图贴到哪儿，旧版的 active_pane） */
const activeSlot = ref(0)

const IMAGE_FILTERS = [
  { name: '图片', extensions: ['png', 'jpg', 'jpeg', 'bmp', 'gif', 'webp', 'tif', 'tiff'] }
]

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

const filled = computed(() => slots.value.filter((slot) => slot.path).length)
const allPaths = computed(() =>
  slots.value.map((slot) => slot.path).filter((p): p is string => !!p)
)

async function pickFile(slot: SlotInfo) {
  try {
    const picked = await open({
      multiple: false,
      filters: IMAGE_FILTERS,
      title: `给 ${props.code} 挂「${slot.slot}」图`
    })
    if (!picked || Array.isArray(picked)) return
    const name = await attachImageFile(props.code, slot.slot, picked)
    toastOk(`${props.code} · ${slot.slot} 已挂图：${name}`)
    await reload()
    emit('changed')
  } catch (err) {
    toastError(err, '挂图失败')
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

/** 把剪贴板里的图贴到某个槽位（旧版 Ctrl+V / 右键「粘贴图片」）。 */
async function pasteImage(slot: SlotInfo) {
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
  // Chromium 只接受 image/png：不是 PNG 就直接走后端 CF_DIB 兜底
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

// ---- 右键菜单（图片栏） ----
const menu = ref<{ slot: SlotInfo; x: number; y: number } | null>(null)

function onContextMenu(slot: SlotInfo, event: MouseEvent) {
  activeSlot.value = slots.value.indexOf(slot)
  menu.value = { slot, x: event.clientX, y: event.clientY }
}

function closeMenu() {
  menu.value = null
}

function previewSlot(slot: SlotInfo) {
  const index = allPaths.value.indexOf(slot.path ?? '')
  emit('preview', allPaths.value, Math.max(0, index))
}

async function act(kind: 'paste' | 'pick' | 'copy' | 'detach' | 'preview' | 'undo') {
  const target = menu.value
  menu.value = null
  if (!target) return
  switch (kind) {
    case 'paste':
      await pasteImage(target.slot)
      break
    case 'pick':
      await pickFile(target.slot)
      break
    case 'copy':
      await copyImage(target.slot)
      break
    case 'detach':
      await detach(target.slot)
      break
    case 'preview':
      previewSlot(target.slot)
      break
    case 'undo':
      await undo()
      break
  }
}

/** 供父组件调用的「贴图到当前槽位」（Ctrl+V）。 */
async function pasteToActive() {
  const slot = slots.value[activeSlot.value]
  if (slot) await pasteImage(slot)
}

/** 三个槽位里有图的绝对路径（大图预览用）。 */
function paths(): string[] {
  return allPaths.value
}

defineExpose({ pasteToActive, undo, paths })

onMounted(() => void reload())
watch(() => props.code, () => void reload())
onBeforeUnmount(() => closeMenu())
</script>

<template>
  <div class="slots">
    <div class="head">
      <span class="hint">图片 {{ filled }} / {{ slots.length }}</span>
      <span class="fill" />
      <el-button size="small" :icon="Switch" title="技术条件和规格挂反了时对调" @click="swap">
        交换 技术条件 ↔ 规格
      </el-button>
      <el-button size="small" :icon="Refresh" :loading="loading" @click="reload">刷新</el-button>
    </div>

    <div class="grid" @click="closeMenu">
      <div
        v-for="slot in slots"
        :key="slot.slot"
        class="cell"
        @contextmenu.prevent="onContextMenu(slot, $event)"
      >
        <ImageCanvas
          :src="slot.path"
          :rotation="slot.rotation"
          :title="slot.note ? `${slot.slot} · ${slot.note}` : slot.slot"
          @rotate="rotate(slot, $event)"
          @crop="crop(slot, $event)"
          @preview="previewSlot(slot)"
          @error="app.setStatus($event, 'error')"
        >
          <template #empty>
            <div class="empty-actions">
              <el-button size="small" type="primary" plain :icon="Plus" @click="pickFile(slot)">
                选文件挂图
              </el-button>
              <el-button size="small" :icon="CopyDocument" @click="pasteImage(slot)">粘贴</el-button>
            </div>
          </template>
          <template #tools>
            <button class="hbtn" title="复制这张图到剪贴板" :disabled="!slot.path" @click="copyImage(slot)">⧉</button>
            <button class="hbtn" title="换一张（选文件）" @click="pickFile(slot)">＋</button>
            <button class="hbtn danger" title="摘图（进回收站）" :disabled="!slot.path" @click="detach(slot)">－</button>
          </template>
        </ImageCanvas>
        <div v-if="slot.owner && slot.owner !== code" class="borrow hint">借用 {{ slot.owner }} 的图</div>
      </div>
    </div>

    <teleport to="body">
      <div v-if="menu" class="ctx-mask" @click="closeMenu" @contextmenu.prevent="closeMenu" />
      <ul v-if="menu" class="ctx" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }">
        <li @click="act('paste')">粘贴图片（剪贴板）</li>
        <li @click="act('pick')">换一张（选文件）…</li>
        <li @click="act('copy')">复制这张图</li>
        <li class="sep" />
        <li :class="{ disabled: !menu.slot.path }" @click="act('preview')">看大图</li>
        <li class="sep" />
        <li @click="act('undo')">撤销上一步图片操作</li>
        <li class="danger" :class="{ disabled: !menu.slot.path }" @click="act('detach')">
          摘掉这张图（进回收站）
        </li>
      </ul>
    </teleport>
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
  gap: 6px;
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

.ctx-mask {
  position: fixed;
  inset: 0;
  z-index: 4000;
}

.ctx {
  position: fixed;
  z-index: 4001;
  margin: 0;
  padding: 4px;
  min-width: 186px;
  list-style: none;
  background: var(--el-bg-color-overlay);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  box-shadow: var(--el-box-shadow);
  font-size: 12.5px;
}

.ctx li {
  padding: 6px 10px;
  border-radius: 3px;
  cursor: pointer;
  color: var(--text);
}

.ctx li:hover {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.ctx li.disabled {
  opacity: 0.4;
  pointer-events: none;
}

.ctx li.sep {
  height: 1px;
  padding: 0;
  margin: 3px 6px;
  background: var(--border);
  cursor: default;
}

.ctx li.danger {
  color: var(--danger);
}

.ctx li.danger:hover {
  background: var(--card-bg-duplicate);
}

.fill {
  flex: 1;
}
</style>
