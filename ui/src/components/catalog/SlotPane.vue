<script setup lang="ts">
/**
 * 目录图片区的**一栏**（左 = 标准件，右 = 技术条件 / 规格 二选一）。
 *
 * 两栏除了标题行以外完全一样：画布、空态挂图按钮、hover 工具条、借用提示、当前栏竖条。
 * 拆出来之后 `SlotPanel` 只写两遍 `<SlotPane>`，标题行各自用 `#head` 插槽给。
 *
 * 画布的对外接口（`rotateBy` / `zoomBy` / `fit`）由这里 `defineExpose` 透出去，
 * 面板的快捷键才知道该转哪一栏。
 */
import { computed, ref } from 'vue'
import { CopyDocument, Picture, Plus } from '@element-plus/icons-vue'

import type { SlotInfo } from '../../api/image'
import ImageCanvas from '../ImageCanvas.vue'
import type { CropMark } from '../../ui/imageDraw'

const props = withDefaults(defineProps<{
  slot: SlotInfo | null
  /** 这个槽位还没读到信息时，标题用这个名字（右栏是「技术条件 / 规格」里的当前那个）。 */
  fallbackName: string
  active: boolean
  cropOn: boolean
  cropMarks: CropMark[]
  /** 每次重新读盘都加一：路径没变、文件被覆盖时靠它让 canvas 重新解码。 */
  revision: number
  code: string
  /**
   * 方案 B 的单画布模式：标题条由外面的槽位页签承担，这里只留画布本身，
   * 并把自己包成一张圆角卡片（`SlotPanel` 传 true）。
   */
  bare?: boolean
  /** Android 没有独立大图窗口：false 时隐藏「看大图」并忽略双击预览。 */
  allowPreview?: boolean
  /** Android 暂不支持 Win32 剪贴板图片：false 时隐藏粘贴 / 复制图片入口。 */
  allowClipboardImage?: boolean
  /** Android 隐藏框选裁剪：false 时 HUD 不显示裁剪按钮，也不响应裁剪事件。 */
  allowCrop?: boolean
}>(), { allowPreview: true, allowClipboardImage: true, allowCrop: true })

const emit = defineEmits<{
  (e: 'focus'): void
  (e: 'preview'): void
  (e: 'rotate', degrees: number): void
  (e: 'crop', rect: { x: number; y: number; w: number; h: number }): void
  (e: 'crop-badge', index: number): void
  (e: 'toggle-crop'): void
  (e: 'pick'): void
  (e: 'paste'): void
  (e: 'copy'): void
  (e: 'detach'): void
  (e: 'status', text: string): void
  (e: 'error', text: string): void
}>()

const canvas = ref<InstanceType<typeof ImageCanvas> | null>(null)

const name = computed(() => props.slot?.slot ?? props.fallbackName)
const title = computed(() => (props.slot?.note ? `${name.value} · ${props.slot.note}` : name.value))

defineExpose({
  rotateBy: (degrees: number) => canvas.value?.rotateBy(degrees),
  zoomBy: (step: number) => canvas.value?.zoomBy(step),
  fit: () => canvas.value?.fit()
})
</script>

<template>
  <div class="cell" :class="{ active, bare }" @click="emit('focus')">
    <div v-if="!bare" class="pane-head">
      <span class="bar" />
      <slot name="head">
        <span class="label">{{ name }}</span>
      </slot>
      <span class="fill" />
      <el-button
        v-if="allowPreview !== false"
        size="small"
        text
        :icon="Picture"
        :disabled="!slot?.path"
        @click.stop="emit('preview')"
      >
        看大图
      </el-button>
    </div>
    <ImageCanvas
      ref="canvas"
      :src="slot?.path ?? null"
      :rotation="slot?.rotation ?? 0"
      :title="title"
      :crop-mode="cropOn"
      :crop-marks="cropMarks"
      :revision="revision"
      :state-key="`${code}/${name}`"
      :allow-crop="allowCrop !== false"
      @rotate="emit('rotate', $event)"
      @crop="emit('crop', $event)"
      @crop-badge="emit('crop-badge', $event)"
      @toggle-crop="emit('toggle-crop')"
      @preview="allowPreview !== false && emit('preview')"
      @status="emit('status', $event)"
      @error="emit('error', $event)"
    >
      <template #empty>
        <div class="empty-actions">
          <el-button size="small" type="primary" plain :icon="Plus" @click.stop="emit('pick')">
            选文件挂图
          </el-button>
          <el-button
            v-if="allowClipboardImage !== false"
            size="small"
            :icon="CopyDocument"
            @click.stop="emit('paste')"
          >
            粘贴
          </el-button>
        </div>
      </template>
      <template #tools>
        <button
          v-if="allowClipboardImage !== false"
          class="hbtn"
          title="复制这张图到剪贴板"
          :disabled="!slot?.path"
          @click.stop="emit('copy')"
        >
          ⧉
        </button>
        <button class="hbtn" title="换一张（选文件）" @click.stop="emit('pick')">＋</button>
        <button class="hbtn danger" title="摘图（进回收站）" :disabled="!slot?.path" @click.stop="emit('detach')">
          －
        </button>
      </template>
    </ImageCanvas>
    <div v-if="slot?.owner && slot.owner !== code" class="borrow hint">
      借用 {{ slot.owner }} 的图
    </div>
  </div>
</template>

<style scoped>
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

/* 方案 B：单画布卡片（槽位页签在画布外面，不再自己画标题条） */
.cell.bare {
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface);
  overflow: hidden;
  min-height: 0;
  margin: 8px 0;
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
  border-radius: var(--radius-micro);
  background: var(--border);
  flex: none;
}

.cell.active .bar {
  background: var(--accent);
}

.label {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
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

.borrow {
  flex: none;
  padding: 2px 6px;
  font-size: var(--font-size-2xs);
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
  font-size: var(--font-size-xs);
  line-height: 1;
  border-radius: var(--radius-micro);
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
