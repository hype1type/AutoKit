<script setup lang="ts">
/**
 * 目录详情的三栏图片区（标准件 / 技术条件 / 规格）。
 *
 * 每个槽位一张 ImageCanvas，共用下面这套操作：
 *  挂图（选文件）· 粘贴（剪贴板）· 复制到剪贴板 · 摘图 · 交换 · 裁剪
 * 所有落盘动作都走 command，前端不碰文件系统（迁移文档 §1 铁律 2）。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'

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
import { errorText } from '../../api/ipc'
import { useAppStore } from '../../stores/app'
import ImageCanvas from '../ImageCanvas.vue'

const props = defineProps<{ code: string }>()
const emit = defineEmits<{ (e: 'changed'): void }>()

const app = useAppStore()
const slots = ref<SlotInfo[]>([])
const loading = ref(false)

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
    app.fail(err, '读取图片槽位失败')
  } finally {
    loading.value = false
  }
}

const filled = computed(() => slots.value.filter((slot) => slot.path).length)

async function pickFile(slot: SlotInfo) {
  try {
    const picked = await open({ multiple: false, filters: IMAGE_FILTERS, title: `给 ${props.code} 挂「${slot.slot}」图` })
    if (!picked || Array.isArray(picked)) return
    const name = await attachImageFile(props.code, slot.slot, picked)
    app.setStatus(`${props.code} · ${slot.slot} 已挂图：${name}`, 'ok')
    await reload()
    emit('changed')
  } catch (err) {
    app.fail(err, '挂图失败')
  }
}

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
    app.setStatus(`${props.code} · ${slot.slot} 已粘贴挂图：${name}`, 'ok')
    await reload()
    emit('changed')
  } catch (err) {
    app.fail(err, '粘贴挂图失败')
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

async function rotate(slot: SlotInfo, degrees: number) {
  if (!slot.path) return
  try {
    await setRotation(slot.path, degrees)
    await reload()
  } catch (err) {
    app.fail(err, '保存旋转角失败')
  }
}

async function crop(slot: SlotInfo, rect: { x: number; y: number; w: number; h: number }) {
  if (!slot.path) return
  try {
    const name = await cropToSlot(props.code, slot.slot, slot.path, rect, slot.rotation)
    app.setStatus(`裁剪完成并挂图：${name}`, 'ok')
    await reload()
    emit('changed')
  } catch (err) {
    app.fail(err, '裁剪失败')
  }
}

async function detach(slot: SlotInfo) {
  if (!slot.path) return
  if (!window.confirm(`把「${slot.slot}」的图摘下来放进回收站？`)) return
  try {
    await detachImage(props.code, slot.slot)
    app.setStatus(`${props.code} · ${slot.slot} 已摘图（文件在回收站）`, 'ok')
    await reload()
    emit('changed')
  } catch (err) {
    app.fail(err, '摘图失败')
  }
}

async function copyImage(slot: SlotInfo) {
  if (!slot.path) return
  // 优先前端写图片：Chromium 只接受 image/png，所以先看文件头，不是 PNG
  // 就直接走后面那个 CF_DIB 兜底（后端什么格式都能转）。
  try {
    const { imageBytes } = await import('../../api/image')
    const bytes = await imageBytes(slot.path)
    const head = new Uint8Array(bytes, 0, 4)
    const isPng = head[0] === 0x89 && head[1] === 0x50 && head[2] === 0x4e
    if (!isPng) throw new Error('不是 PNG')
    const blob = new Blob([bytes], { type: 'image/png' })
    await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })])
    app.setStatus(`已复制「${slot.slot}」图片到剪贴板`, 'ok')
  } catch {
    try {
      await copyImageToClipboard(slot.path)
      app.setStatus(`已复制「${slot.slot}」图片到剪贴板（后端写入）`, 'ok')
    } catch (err) {
      app.fail(err, '复制图片失败')
    }
  }
}

async function swap(a: SlotInfo, b: SlotInfo) {
  try {
    const changed = await swapImageSlots(props.code, a.slot, b.slot)
    app.setStatus(changed ? `已交换「${a.slot}」与「${b.slot}」` : '两个槽位都没有图，没什么可换的', changed ? 'ok' : 'info')
    await reload()
    emit('changed')
  } catch (err) {
    app.fail(err, '交换槽位失败')
  }
}

onMounted(() => void reload())
watch(() => props.code, () => void reload())
</script>

<template>
  <div class="slots">
    <div class="head">
      <span class="hint">图片 {{ filled }} / {{ slots.length }}</span>
      <span class="fill" />
      <button class="mini" :disabled="!slots[0] || !slots[2]" title="技术条件和规格挂反了时对调" @click="swap(slots[1], slots[2])">
        交换 技术条件 ↔ 规格
      </button>
      <button class="mini" @click="reload()">刷新</button>
    </div>
    <div class="grid">
      <div v-for="slot in slots" :key="slot.slot" class="cell">
        <ImageCanvas
          :src="slot.path"
          :rotation="slot.rotation"
          :title="slot.note ? `${slot.slot} · ${slot.note}` : slot.slot"
          @rotate="rotate(slot, $event)"
          @crop="crop(slot, $event)"
          @error="app.setStatus($event, 'error')"
        >
          <template #empty>
            <div class="empty-actions">
              <button class="mini" @click="pickFile(slot)">选文件挂图</button>
              <button class="mini" @click="pasteImage(slot)">粘贴</button>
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

.mini {
  font-size: 11px;
  padding: 1px 7px;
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
