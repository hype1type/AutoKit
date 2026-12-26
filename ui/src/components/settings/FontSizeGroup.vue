<script setup lang="ts">
/**
 * 设置 → 外观与布局：字体大小。
 *
 * 一个全局默认字号 + 按页面覆盖；改动直接进 store（那里负责落 `ui_extra` 和回滚），
 * 页面内容区通过 `contentZoom` / `benchZoom` 立即跟着缩放。
 */
import { computed, ref, watch } from 'vue'

import { useAppStore } from '../../stores/app'
import {
  FONT_PAGES,
  FONT_SIZE_DEFAULT,
  FONT_SIZE_MAX,
  FONT_SIZE_MIN,
  effectiveFontPx,
  type FontPageDef
} from '../../ui/fontSize'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'

const app = useAppStore()

const sizeOptions = Array.from(
  { length: FONT_SIZE_MAX - FONT_SIZE_MIN + 1 },
  (_, index) => FONT_SIZE_MIN + index
)

const dirty = computed(() => {
  const settings = app.fontSettings
  return settings.default !== FONT_SIZE_DEFAULT || Object.keys(settings.pages).length > 0
})

/**
 * 滑块拖动期间用本地值显示，松手（change）才落盘。
 *
 * 不能只绑 `:model-value` + `@change`：Element Plus 的 change 事件回传的是
 * 还没更新的 `props.modelValue`（旧字号），store 看到值没变就直接 return 了，
 * 表现出来就是「默认字号滑块怎么拖都没反应」。
 */
const defaultDraft = ref(app.fontSettings.default)
watch(
  () => app.fontSettings.default,
  (value) => {
    defaultDraft.value = value
  }
)

function onDefaultInput(value: number | number[]) {
  const next = Array.isArray(value) ? value[0] : value
  defaultDraft.value = Number(next)
}

function onDefaultCommit() {
  void app.setDefaultFontSize(defaultDraft.value)
}

function selectValue(key: string): string {
  const own = app.fontSettings.pages[key]
  return typeof own === 'number' ? String(own) : 'default'
}

function isOverridden(key: string): boolean {
  return typeof app.fontSettings.pages[key] === 'number'
}

/** 页面按 FONT_PAGES 里的分组聚成几块，保持原有顺序。 */
const pageGroups = computed(() => {
  const groups: { name: string; pages: FontPageDef[]; overridden: number }[] = []
  for (const page of FONT_PAGES) {
    let group = groups.find((item) => item.name === page.group)
    if (!group) {
      group = { name: page.group, pages: [], overridden: 0 }
      groups.push(group)
    }
    group.pages.push(page)
    if (isOverridden(page.key)) group.overridden += 1
  }
  return groups
})

/** 「跟随 XXX」的文案：有父项就说清跟随父项当前的实际字号。 */
function defaultOptionLabel(page: FontPageDef): string {
  if (!page.follow) return `跟随默认（${app.fontSettings.default}px）`
  const parent = FONT_PAGES.find((item) => item.key === page.follow)
  if (!parent) return `跟随默认（${app.fontSettings.default}px）`
  return `跟随${parent.label}（${effectiveFontPx(app.fontSettings, parent.key)}px）`
}

function onPageChange(key: string, value: unknown) {
  if (value === 'default' || value === null || value === undefined) {
    void app.setPageFontSize(key, null)
    return
  }
  void app.setPageFontSize(key, Number(value))
}

</script>

<template>
  <SettingGroup
    title="字体大小"
    desc="所有页面共用一个默认字号；某个页面觉得偏大或偏小，可以在下面单独覆盖。改动立即生效并自动保存。"
  >
    <template #icon>
      <svg viewBox="0 0 16 16">
        <path d="M2.2 12.6 5.9 3.4h1.5l3.7 9.2M3.4 9.7h5.1" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
        <path d="M11 12.6l1.4-3.8L13.8 12.6m-2.4-1.2h1.9" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </template>
    <template #actions>
      <el-button v-if="dirty" size="small" text @click="app.resetFontSizes()">恢复默认</el-button>
    </template>

    <SettingRow label="默认字号" desc="没单独设置的页面都用这个字号（13 px 是当前界面的基准，调大后各页等比放大）">
      <el-slider
        class="font-slider"
        :model-value="defaultDraft"
        :min="FONT_SIZE_MIN"
        :max="FONT_SIZE_MAX"
        :step="1"
        :show-tooltip="false"
        @update:model-value="onDefaultInput"
        @change="onDefaultCommit"
      />
      <span class="font-val mono">{{ defaultDraft }} px</span>
    </SettingRow>

    <SettingRow
      label="单独设置各页面"
      desc="默认全部跟随默认字号；选一个具体字号即覆盖这一项。数据模板的字段预览、字段属性默认跟随「数据模板」，数据页中间的条目默认跟随「数据页（条目页）」，都可以单独调大 / 调小；所有数据页（条目页）共用同一份配置。"
      block
    >
      <div class="font-groups">
        <section
          v-for="group in pageGroups"
          :key="group.name"
          class="font-group"
          :data-group="group.name"
        >
          <header class="group-head">
            <span class="group-name">{{ group.name }}</span>
            <span class="group-count">{{ group.pages.length }}</span>
            <span class="fill" />
            <span v-if="group.overridden" class="group-override">
              已单独设置 {{ group.overridden }} 项
            </span>
          </header>
          <div class="page-grid">
            <div
              v-for="page in group.pages"
              :key="page.key"
              class="page-item"
              :class="{ overridden: isOverridden(page.key) }"
              :data-page-key="page.key"
            >
              <div class="page-meta">
                <span class="page-dot" />
                <span class="page-name" :title="page.label">{{ page.label }}</span>
              </div>
              <el-select
                class="page-select"
                :model-value="selectValue(page.key)"
                size="small"
                :aria-label="`${page.label}字号`"
                @change="onPageChange(page.key, $event)"
              >
                <el-option value="default" :label="defaultOptionLabel(page)" />
                <el-option
                  v-for="size in sizeOptions"
                  :key="size"
                  :value="String(size)"
                  :label="`${size} px`"
                />
              </el-select>
            </div>
          </div>
        </section>
      </div>
    </SettingRow>

    <template #foot>
      设置页本身不缩放（不然调字号时面板自己跟着跳）；调完切到对应页面即可看到效果。PDF 纸面仍按固定出版版式排版。
    </template>
  </SettingGroup>
</template>

<style scoped>
.font-slider {
  width: 226px;
}

.font-val {
  width: 56px;
  height: 26px;
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  padding: 0 7px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
}

.font-groups {
  display: flex;
  flex-direction: column;
  gap: 10px;
  width: 100%;
}

.font-group {
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface-subtle);
  overflow: hidden;
}

.group-head {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 7px 11px;
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface-muted);
}

.group-name {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.group-count {
  min-width: 18px;
  height: 17px;
  padding: 0 5px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-pill);
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
  font-variant-numeric: tabular-nums;
}

.group-override {
  font-size: var(--font-size-xs);
  color: var(--color-accent-soft-fg);
  white-space: nowrap;
}

.fill {
  flex: 1;
}

.page-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
  padding: 9px;
}

.page-item {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  padding: 7px 9px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.page-item.overridden {
  border-color: color-mix(in srgb, var(--color-accent) 42%, var(--color-border-subtle));
  box-shadow: inset 2px 0 0 var(--color-accent);
}

.page-meta {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 7px;
}

.page-dot {
  width: 6px;
  height: 6px;
  flex: none;
  border-radius: 50%;
  background: var(--color-border-strong);
}

.page-item.overridden .page-dot {
  background: var(--color-accent);
}

.page-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-medium);
  color: var(--color-text);
}

.page-select {
  flex: none;
  width: 126px;
}

.page-select :deep(.el-select__wrapper) {
  border-radius: var(--radius-control);
  font-size: var(--font-size-sm);
}

@media (max-width: 900px) {
  .page-grid {
    grid-template-columns: 1fr;
  }
}
</style>