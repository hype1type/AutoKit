<script setup lang="ts">
/** 外观与布局：主题/窗口开关 + 布局比例滑杆 + 实时预览（只发事件，状态在 SettingsView）。 */
import { computed } from 'vue'

import type { Limits, UiPatch, UiState } from '../../api/settings'
import {
  COLOR_SCHEMES,
  normalizeColorScheme,
  schemeCardStyle,
  schemeById
} from '../../ui/colorSchemes'
import { pct, px } from '../../ui/settingsForm'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'

const props = defineProps<{
  ui?: UiState
  limits?: Limits
  topmost: boolean
  followCursor: boolean
}>()

const emit = defineEmits<{
  patch: [patch: UiPatch]
  toggleTopmost: []
  toggleFollowCursor: []
}>()

function clampNum(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value))
}

const activeScheme = computed(() => normalizeColorScheme(props.ui?.colorScheme))
const activeSchemeName = computed(() => schemeById(activeScheme.value).name)

const catalogPct = computed(() => clampNum(Math.round((props.ui?.catalogSplit ?? 0.42) * 100), 15, 85))
const pickPct = computed(() => clampNum(Math.round((props.ui?.pickRatio ?? 0.28) * 100), 10, 60))
const parserPreviewPct = computed(() => {
  const width = props.ui?.parserInputWidth ?? 360
  return clampNum(Math.round(28 + ((width - 240) / 660) * 36), 28, 64)
})
</script>

<template>
  <SettingGroup title="配色主题" desc="选一套强调色，侧栏选中态、按钮、开关和提示色会整套联动；深色主题同样适配。">
    <template #icon>
      <svg viewBox="0 0 16 16">
        <path d="M8 1.8a6.2 6.2 0 1 0 0 12.4c.9 0 1.3-.5 1.3-1.1 0-.7-.5-1.1-.5-1.7s.5-.9 1.1-.9h1.4c1.7 0 3-1.4 3-3.1C14.3 4.2 11.5 1.8 8 1.8Z" fill="none" stroke="currentColor" stroke-width="1.35" />
        <circle cx="5" cy="6.2" r="1" fill="currentColor" />
        <circle cx="8.2" cy="4.4" r="1" fill="currentColor" />
        <circle cx="11.2" cy="6.3" r="1" fill="currentColor" />
      </svg>
    </template>
    <div class="scheme-body">
      <div class="scheme-grid" role="radiogroup" aria-label="配色主题">
        <button
          v-for="item in COLOR_SCHEMES"
          :key="item.id"
          type="button"
          class="scheme-card"
          :class="{ active: item.id === activeScheme }"
          role="radio"
          :aria-checked="item.id === activeScheme"
          :aria-label="item.name"
          :style="schemeCardStyle(item)"
          @click="emit('patch', { colorScheme: item.id })"
        >
          <span class="sc-thumb" aria-hidden="true">
            <span class="sc-side">
              <i class="sc-dot" />
              <i class="sc-line" />
              <i class="sc-line on" />
              <i class="sc-line" />
              <i class="sc-line short" />
            </span>
            <span class="sc-main">
              <span class="sc-bar"><i /><i class="w24" /><i class="w12" /></span>
              <span class="sc-row">
                <span class="sc-tile"><i /><i /><i class="w60" /></span>
                <span class="sc-tile"><i /><i /><i class="w45" /></span>
              </span>
            </span>
          </span>
          <span class="sc-meta">
            <span class="sc-name-row">
              <span class="sc-name">{{ item.name }}</span>
              <span class="sc-tag">{{ item.tag }}</span>
              <span class="sc-check">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round">
                  <path d="m5 12 4.5 4.5L19 7" />
                </svg>
              </span>
            </span>
            <span class="sc-swatches">
              <i v-for="(color, idx) in item.swatches" :key="idx" class="sw" :class="{ main: idx === 0 }" :style="{ background: color }" />
              <span class="code">{{ item.code }}</span>
            </span>
          </span>
        </button>
      </div>
      <p class="scheme-foot">当前使用：<b>{{ activeSchemeName }}</b>（深色模式下自动切换为同色系的夜间版本）</p>
    </div>
  </SettingGroup>

  <SettingGroup title="主题与窗口" desc="配色和窗口行为，只改界面，不动数据。">
    <template #icon>
      <svg viewBox="0 0 16 16">
        <rect x="2.2" y="2.8" width="11.6" height="10.4" rx="2" fill="none" stroke="currentColor" stroke-width="1.4" />
        <path d="M2.2 6h11.6" stroke="currentColor" stroke-width="1.3" />
        <circle cx="4.5" cy="4.4" r=".7" fill="currentColor" />
      </svg>
    </template>
    <SettingRow label="深色主题" desc="深色配色，夜里对着零件屏幕看图纸不刺眼">
      <el-switch :model-value="ui?.themeDark" @change="emit('patch', { themeDark: Boolean($event) })" />
    </SettingRow>
    <SettingRow label="窗口置顶" desc="总浮在别的程序前面，方便对着 CATIA 抄参数（Ctrl+T 也能切）">
      <!-- 绑 store 而不是 `ui`：`ui` 是进页面时的快照，Ctrl+T 或侧栏按钮改完之后
           它不会更新，开关就停在未选中 —— 看起来像「置顶没生效」。 -->
      <el-switch :model-value="topmost" @change="emit('toggleTopmost')" />
    </SettingRow>
    <SettingRow
      label="启动时跟随鼠标屏幕"
      desc="开在哪块屏，就看启动时鼠标在哪块屏（窗口居中）。关掉则记住上次关闭时的位置"
    >
      <!-- 同样绑 store：这个值只在下次启动生效，改完开关要立刻反映出来 -->
      <el-switch :model-value="followCursor" @change="emit('toggleFollowCursor')" />
    </SettingRow>
    <SettingRow label="监听剪贴板里的编号" desc="复制一段编号就自动填进查询框，省一次粘贴">
      <el-switch
        :model-value="ui?.clipboardWatch"
        @change="emit('patch', { clipboardWatch: Boolean($event) })"
      />
    </SettingRow>
  </SettingGroup>

  <SettingGroup title="布局比例" desc="窗口里几块区域各占多宽。直接拖分隔条也行，这里显示的就是当前值。">
    <template #icon>
      <svg viewBox="0 0 16 16">
        <rect x="2" y="2.5" width="12" height="11" rx="2" fill="none" stroke="currentColor" stroke-width="1.4" />
        <path d="M6.2 2.5v11M2 7h12" stroke="currentColor" stroke-width="1.3" />
      </svg>
    </template>
    <SettingRow label="目录两栏比例" desc="目录页左栏（清单）占整页的宽度">
      <el-slider
        class="slider"
        :model-value="ui?.catalogSplit"
        :min="limits?.splitMin ?? 0.15"
        :max="limits?.splitMax ?? 0.85"
        :step="0.01"
        @change="emit('patch', { catalogSplit: Number($event) })"
      />
      <span class="val mono">{{ pct(ui?.catalogSplit) }}</span>
    </SettingRow>
    <SettingRow label="选型夹占左栏" desc="目录页左栏里，选型夹（上面那块）占的高度">
      <el-slider
        class="slider"
        :model-value="ui?.pickRatio"
        :min="limits?.pickMin ?? 0.1"
        :max="limits?.pickMax ?? 0.6"
        :step="0.01"
        @change="emit('patch', { pickRatio: Number($event) })"
      />
      <span class="val mono">{{ pct(ui?.pickRatio) }}</span>
    </SettingRow>
    <SettingRow label="解析输入栏宽度" desc="解析页左边输入栏的宽度，右边结果区自动占剩下的">
      <el-slider
        class="slider"
        :model-value="ui?.parserInputWidth"
        :min="limits?.inputMin ?? 240"
        :max="limits?.inputMax ?? 900"
        :step="10"
        @change="emit('patch', { parserInputWidth: Number($event) })"
      />
      <span class="val mono">{{ px(ui?.parserInputWidth) }}</span>
    </SettingRow>
    <div class="preview-box">
      <div class="preview-item">
        <div class="preview-cap"><span>目录页 · 左栏占比</span><span>{{ pct(ui?.catalogSplit) }}</span></div>
        <div class="mini-frame">
          <div class="mini-catalog-left" :style="{ width: catalogPct + '%' }">
            <div class="mini-pane mini-pick" :style="{ height: pickPct + '%' }" />
            <div class="mini-pane mini-list" />
          </div>
          <div class="mini-catalog-right" />
        </div>
      </div>
      <div class="preview-item">
        <div class="preview-cap"><span>解析页 · 输入栏宽度</span><span>{{ px(ui?.parserInputWidth) }}</span></div>
        <div class="mini-frame">
          <div class="mini-pane mini-parser-left" :style="{ width: parserPreviewPct + '%' }" />
          <div class="mini-parser-right" />
        </div>
      </div>
    </div>
  </SettingGroup>
</template>

<style scoped>
.scheme-body {
  padding: 12px 16px 13px;
}

.scheme-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
}

.scheme-card {
  position: relative;
  display: block;
  width: 100%;
  padding: 0;
  border: 1.5px solid var(--color-border-subtle);
  border-radius: 10px;
  background: var(--color-surface);
  text-align: left;
  overflow: hidden;
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.scheme-card:hover {
  border-color: var(--sc-accent);
  box-shadow: var(--shadow-sm);
}

.scheme-card.active {
  border-color: var(--sc-accent);
  box-shadow: 0 0 0 3px var(--sc-ring);
}

.sc-thumb {
  height: 58px;
  display: flex;
  gap: 4px;
  padding: 6px;
  background: var(--sc-bg);
  border-bottom: 1px solid var(--color-border-subtle);
}

.sc-side {
  width: 24%;
  flex: none;
  border-radius: 4px;
  background: var(--sc-side);
  border: 1px solid var(--sc-line);
  padding: 4px 3px;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.sc-dot {
  width: 7px;
  height: 7px;
  border-radius: 2px;
  background: var(--sc-accent);
  margin-bottom: 1px;
}

.sc-line {
  display: block;
  height: 3px;
  border-radius: 2px;
  background: var(--sc-line);
}

.sc-line.on {
  height: 6px;
  background: var(--sc-soft);
}

.sc-line.short {
  width: 70%;
}

.sc-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.sc-bar {
  height: 12px;
  border-radius: 4px;
  background: var(--sc-surface);
  border: 1px solid var(--sc-line);
  display: flex;
  align-items: center;
  gap: 3px;
  padding: 0 4px;
}

.sc-bar i,
.sc-tile i {
  display: block;
  height: 4px;
  border-radius: 2px;
  background: var(--sc-line);
}

.sc-bar i:first-child {
  width: 16px;
  background: var(--sc-accent);
}

.sc-bar .w24 {
  width: 24px;
}

.sc-bar .w12 {
  width: 12px;
}

.sc-row {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 4px;
}

.sc-tile {
  flex: 1;
  border-radius: 4px;
  background: var(--sc-surface);
  border: 1px solid var(--sc-line);
  padding: 4px;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.sc-tile i {
  height: 3px;
}

.sc-tile i:first-child {
  width: 55%;
  background: var(--sc-accent);
  opacity: 0.85;
}

.sc-tile .w60 {
  width: 60%;
}

.sc-tile .w45 {
  width: 45%;
}

.sc-meta {
  display: block;
  padding: 8px 10px 9px;
}

.sc-name-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.sc-name {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--color-text);
}

.sc-tag {
  font-size: 9.5px;
  padding: 0 5px;
  height: 16px;
  line-height: 16px;
  border-radius: 5px;
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
}

.sc-check {
  margin-left: auto;
  width: 17px;
  height: 17px;
  flex: none;
  border-radius: 50%;
  border: 1.5px solid var(--color-border);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  color: transparent;
}

.sc-check svg {
  width: 10px;
  height: 10px;
}

.scheme-card.active .sc-check {
  background: var(--sc-accent);
  border-color: var(--sc-accent);
  color: #fff;
}

.sc-swatches {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-top: 6px;
}

.sc-swatches .sw {
  width: 11px;
  height: 11px;
  border-radius: 50%;
  border: 1px solid rgba(0, 0, 0, 0.06);
}

.sc-swatches .sw.main {
  width: 13px;
  height: 13px;
}

.sc-swatches .code {
  margin-left: auto;
  font-family: var(--font-mono);
  font-size: 9.5px;
  color: var(--color-text-faint);
}

.scheme-foot {
  margin: 10px 0 0;
  font-size: 11.5px;
  color: var(--color-text-muted);
}

.scheme-foot b {
  color: var(--color-accent);
  font-weight: 600;
}

@media (max-width: 900px) {
  .scheme-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

.slider {
  width: 226px;
}

.val {
  width: 56px;
  height: 26px;
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  padding: 0 7px;
  border: 1px solid var(--color-border-subtle);
  border-radius: 7px;
  background: var(--color-surface-subtle);
  color: var(--color-text-secondary);
  font-size: 11.5px;
}

.preview-box {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
  padding: 12px 16px 14px;
  border-top: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.preview-item {
  min-width: 0;
}

.preview-cap {
  display: flex;
  justify-content: space-between;
  margin-bottom: 6px;
  font-size: 10.5px;
  color: var(--color-text-faint);
}

.mini-frame {
  height: 54px;
  display: flex;
  gap: 3px;
  padding: 3px;
  border: 1px solid var(--color-border-subtle);
  border-radius: 8px;
  background: var(--color-surface);
}

.mini-pane {
  background: var(--color-accent-soft-subtle);
  border: 1px solid var(--color-accent-border);
  border-radius: 4px;
}

.mini-catalog-left {
  display: flex;
  flex-direction: column;
  gap: 3px;
  transition: width var(--transition-fast);
}

.mini-pick {
  background: var(--color-accent-soft);
  transition: height var(--transition-fast);
}

.mini-list {
  flex: 1;
}

.mini-catalog-right {
  flex: 1;
  background: var(--color-surface-muted);
  border-radius: 4px;
}

.mini-parser-left {
  transition: width var(--transition-fast);
}

.mini-parser-right {
  flex: 1;
  background: var(--color-surface-muted);
  border-radius: 4px;
}

@media (max-width: 920px) {
  .preview-box {
    grid-template-columns: 1fr;
  }
}
</style>