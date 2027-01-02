<script setup lang="ts">
/**
 * 读图中栏画布：整页概览 + 高清层 + 高亮框 + 提示条 + 小地图 + 缩放工具条。
 * 只画、只转发原始指针 / 滚轮 / 按钮事件，视图状态归父组件的 composable。
 */
import type { ComponentPublicInstance } from 'vue'

import type { PdfReaderPage } from '../../api/pdf'
import type { ReaderOccurrence } from '../../ui/pdfReader'
import {
  boxStyleFor,
  type ReaderMinimapMarker
} from '../../ui/pdfReaderDisplay'

const props = defineProps<{
  page: PdfReaderPage | null
  imageUrl: string
  detailImageUrl: string
  detailStyle: Record<string, string> | null
  layerStyle: Record<string, string>
  minimapViewport: Record<string, string> | null
  minimapMarkers: ReaderMinimapMarker[]
  selectedOccurrences: ReaderOccurrence[]
  activeOccurrence: ReaderOccurrence | null
  noTextNotice: string
  loading: boolean
  errorText: string
  dragging: boolean
  zoomLabel: string
  setViewportEl: (el: HTMLElement | null) => void
}>()

const emit = defineEmits<{
  (e: 'pick'): void
  (e: 'wheel', event: WheelEvent): void
  (e: 'contextmenu', event: MouseEvent): void
  (e: 'pointerdown', event: PointerEvent): void
  (e: 'pointermove', event: PointerEvent): void
  (e: 'pointerup', event: PointerEvent): void
  (e: 'viewport-dblclick', event: MouseEvent): void
  (e: 'minimap-click', event: MouseEvent): void
  (e: 'zoom-by', factor: number): void
  (e: 'reset-view'): void
}>()

function bindViewport(el: Element | ComponentPublicInstance | null): void {
  props.setViewportEl(el instanceof HTMLElement ? el : null)
}

function boxStyle(occurrence: ReaderOccurrence): Record<string, string> {
  return boxStyleFor(props.page, occurrence)
}

function isActiveOccurrence(occurrence: ReaderOccurrence): boolean {
  const active = props.activeOccurrence
  return !!active && active.item.id === occurrence.item.id
}
</script>

<template>
  <section class="rd-stage">
    <div v-if="!page" class="rd-empty">
      <div class="empty-title">导入矢量 PDF 开始读图</div>
      <p>读取 AutoCAD SHX 批注里的文字和框选位置，自动裁掉图纸四周空白；不修改原 PDF。</p>
      <button type="button" class="rd-btn primary" :disabled="loading" @click="emit('pick')">
        选择 PDF 文件
      </button>
      <p v-if="errorText" class="empty-error">{{ errorText }}</p>
    </div>

    <div
      v-else
      :ref="bindViewport"
      class="rd-viewport"
      :class="{ dragging }"
      @wheel.prevent="emit('wheel', $event)"
      @contextmenu="emit('contextmenu', $event)"
      @pointerdown="emit('pointerdown', $event)"
      @pointermove="emit('pointermove', $event)"
      @pointerup="emit('pointerup', $event)"
      @pointercancel="emit('pointerup', $event)"
      @dblclick="emit('viewport-dblclick', $event)"
    >
      <div class="rd-layer" :style="layerStyle">
        <img
          v-if="imageUrl"
          class="rd-page-img"
          :src="imageUrl"
          alt="PDF 图纸页面"
          draggable="false"
        />
        <img
          v-if="detailImageUrl && detailStyle"
          class="rd-page-detail"
          :style="detailStyle"
          :src="detailImageUrl"
          alt=""
          draggable="false"
        />
        <div
          v-for="occ in selectedOccurrences"
          :key="`${occ.item.id}-${occ.item.text}`"
          class="rd-box"
          :class="{ active: isActiveOccurrence(occ) }"
          :style="boxStyle(occ)"
        >
          <span v-if="isActiveOccurrence(occ)" class="rd-box-label">{{ occ.item.text }}</span>
        </div>
      </div>

      <div v-if="noTextNotice" class="rd-notice-banner" role="status">
        <strong>未读到可分类的 SHX 批注</strong>
        <span>{{ noTextNotice }}</span>
      </div>

      <div
        v-if="page && imageUrl"
        class="rd-minimap"
        title="点击定位视野 · 快捷键：+ / - 缩放，0 适应，← / → 切换同名位置，双击画布放大"
        @pointerdown.stop
        @wheel.stop.prevent
        @contextmenu.stop
        @click.stop="emit('minimap-click', $event)"
      >
        <img :src="imageUrl" alt="" draggable="false" />
        <span v-if="minimapViewport" class="rd-mini-view" :style="minimapViewport" />
        <span
          v-for="mark in minimapMarkers"
          :key="mark.id"
          class="rd-mini-dot"
          :class="{ active: mark.active }"
          :style="{ left: mark.left, top: mark.top }"
        />
      </div>

      <div v-if="loading || !imageUrl" class="rd-loading">
        <span class="spinner" />
        {{ loading ? '正在读取 PDF…' : '正在渲染图纸…' }}
      </div>

      <div class="rd-zoom" @pointerdown.stop @wheel.stop.prevent @contextmenu.stop>
        <button type="button" title="缩小（-）" @click="emit('zoom-by', 1 / 1.25)">−</button>
        <span class="zoom-val" title="当前缩放">{{ zoomLabel }}</span>
        <button type="button" title="放大（+）" @click="emit('zoom-by', 1.25)">＋</button>
        <button type="button" class="fit-btn" title="适应窗口（0）" @click="emit('reset-view')">适应</button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.rd-stage {
  flex: 1;
  min-width: 0;
  min-height: 0;
  position: relative;
  background:
    radial-gradient(circle, rgba(120, 135, 160, 0.16) 1px, transparent 1px) 0 0 / 18px 18px,
    var(--rd-bg);
}
.rd-empty {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 24px;
  text-align: center;
  color: var(--rd-muted);
}
.empty-title {
  font-size: 16px;
  font-weight: var(--font-weight-semibold);
  color: var(--rd-text);
}
.rd-empty p {
  margin: 0;
  max-width: 460px;
  font-size: 12px;
  line-height: 1.7;
}
.empty-error {
  color: #d24a41;
}
.rd-btn {
  height: 28px;
  padding: 0 11px;
  border: 1px solid var(--rd-line);
  border-radius: var(--radius-control);
  background: var(--rd-panel);
  color: var(--rd-text2);
  font-size: 12px;
  cursor: pointer;
  white-space: nowrap;
}
.rd-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.rd-btn.primary {
  background: var(--rd-accent);
  border-color: var(--rd-accent);
  color: #fff;
}
.rd-btn.primary:hover:not(:disabled) {
  filter: brightness(1.04);
}
.rd-viewport {
  position: absolute;
  inset: 0;
  overflow: hidden;
  cursor: grab;
  touch-action: none;
  user-select: none;
}
.rd-viewport.dragging {
  cursor: grabbing;
}
.rd-layer {
  position: absolute;
  background: #fff;
  box-shadow: 0 12px 30px rgba(25, 35, 55, 0.14);
  box-sizing: border-box;
}
.rd-page-img {
  width: 100%;
  height: 100%;
  display: block;
  pointer-events: none;
  user-select: none;
  -webkit-user-drag: none;
}
/* 当前可见区按矢量内容重渲染的高清层：绝对定位盖在概览图对应子区域上 */
.rd-page-detail {
  position: absolute;
  max-width: none;
  display: block;
  pointer-events: none;
  user-select: none;
  -webkit-user-drag: none;
  image-rendering: auto;
}
.rd-box {
  position: absolute;
  box-sizing: border-box;
  border: 1.5px dashed rgba(232, 121, 47, 0.78);
  background: rgba(232, 121, 47, 0.08);
  border-radius: var(--radius-micro);
  pointer-events: none;
}
.rd-box.active {
  border: 2px solid #e5452f;
  background: rgba(229, 69, 47, 0.18);
  box-shadow:
    0 0 0 2px rgba(255, 255, 255, 0.8),
    0 0 12px rgba(229, 69, 47, 0.45);
}
.rd-box-label {
  position: absolute;
  left: 0;
  bottom: 100%;
  margin-bottom: 2px;
  max-width: 220px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  padding: 1px 5px;
  border-radius: var(--radius-micro);
  background: #e5452f;
  color: #fff;
  font-size: 11px;
  line-height: 1.5;
}
.rd-notice-banner {
  position: absolute;
  left: 50%;
  top: 14px;
  transform: translateX(-50%);
  z-index: 4;
  max-width: min(560px, calc(100% - 32px));
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 8px 12px;
  border: 1px solid #ecd7ac;
  border-radius: var(--radius-panel);
  background: var(--rd-warn-soft);
  color: var(--rd-warn);
  font-size: 12px;
  line-height: 1.5;
  box-shadow: 0 4px 14px rgba(25, 35, 55, 0.08);
  pointer-events: none;
}
.rd-notice-banner span {
  color: var(--rd-muted);
  font-size: 11px;
}
.rd-loading {
  position: absolute;
  left: 50%;
  top: 50%;
  transform: translate(-50%, -50%);
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 14px;
  border: 1px solid var(--rd-line);
  border-radius: var(--radius-panel);
  background: var(--rd-panel);
  color: var(--rd-muted);
  font-size: 12px;
  box-shadow: 0 4px 14px rgba(25, 35, 55, 0.08);
  pointer-events: none;
}
.spinner {
  width: 14px;
  height: 14px;
  border: 2px solid var(--rd-line);
  border-top-color: var(--rd-accent);
  border-radius: 50%;
  animation: rd-spin 0.9s linear infinite;
}
@keyframes rd-spin {
  to {
    transform: rotate(360deg);
  }
}
.rd-minimap {
  position: absolute;
  left: 14px;
  bottom: 14px;
  z-index: 3;
  width: clamp(120px, 18vw, 190px);
  border: 1px solid var(--rd-line);
  border-radius: var(--radius-control);
  background: #fff;
  box-shadow: 0 4px 14px rgba(25, 35, 55, 0.12);
  overflow: hidden;
  cursor: crosshair;
}
.rd-minimap img {
  display: block;
  width: 100%;
  height: auto;
  pointer-events: none;
  user-select: none;
}
.rd-mini-view {
  position: absolute;
  box-sizing: border-box;
  border: 1.5px solid var(--rd-accent);
  border-radius: var(--radius-micro);
  background: rgba(74, 105, 189, 0.12);
  box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.65);
  pointer-events: none;
}
.rd-mini-dot {
  position: absolute;
  width: 5px;
  height: 5px;
  box-sizing: border-box;
  border-radius: 50%;
  background: rgba(232, 121, 47, 0.5);
  box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.85);
  transform: translate(-50%, -50%);
  pointer-events: none;
}
.rd-mini-dot.active {
  width: 7px;
  height: 7px;
  background: #e5452f;
  box-shadow:
    0 0 0 1px #fff,
    0 0 4px rgba(229, 69, 47, 0.55);
  z-index: 1;
}
.rd-zoom {
  position: absolute;
  right: 14px;
  bottom: 14px;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 3px;
  border: 1px solid var(--rd-line);
  border-radius: var(--radius-panel);
  background: color-mix(in srgb, var(--rd-panel) 92%, transparent);
  box-shadow: 0 4px 14px rgba(25, 35, 55, 0.1);
  z-index: 2;
}
.rd-zoom button {
  min-width: 26px;
  height: 26px;
  padding: 0 6px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--rd-text2);
  font-size: 14px;
  cursor: pointer;
}
.rd-zoom button:hover {
  background: var(--rd-hover);
}
.rd-zoom .fit-btn {
  font-size: 11px;
}
.zoom-val {
  min-width: 42px;
  text-align: center;
  font-size: 11px;
  color: var(--rd-muted);
  font-variant-numeric: tabular-nums;
}
</style>
