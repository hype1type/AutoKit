<script setup lang="ts">
/**
 * 设置 → 线束颜色：管理导线色、线束图纸、图框标题栏与回路图配色。
 *
 * 颜色是图纸语义，不跟界面主题令牌混在一起：
 * - 导线颜色：改一个色名，导线表、线束图、回路图一起生效；不自定义时深色纸自动用提亮版；
 * - 线束图纸 / 图框 / 回路图：浅色纸、深色纸分开配，改完即时落 `ui_extra`。
 *
 * 配置持久化与默认值归一化都在 `ui/domainColors.ts`，这里只做「展示 + 改值」。
 */
import { computed, onMounted, ref } from 'vue'

import { confirmAction, toastError } from '../../ui/feedback'
import {
  domainColors,
  loadDomainColors,
  persistDomainColors,
  resetDomainColors,
  wireColorHex
} from '../../ui/domainColors'
import {
  DEFAULT_DOMAIN_COLORS,
  WIRE_COLOR_NAMES,
  cloneDomainDefaults,
  type ColorThemeKey
} from '../../ui/domainColorDefaults'
import {
  BOARD_COLOR_FIELDS,
  CHROME_COLOR_FIELDS,
  HARNESS_COLOR_TABS,
  SCHEMATIC_COLOR_FIELDS,
  type ColorFieldMeta,
  type HarnessColorTab
} from '../../ui/domainColorMeta'
import { wireColorLabel } from '../../ui/harnessWire'
import SettingGroup from './SettingGroup.vue'

interface RowItem extends ColorFieldMeta {
  value: string
  changed: boolean
}

const tab = ref<HarnessColorTab>('wire')
const theme = ref<ColorThemeKey>('light')
const saving = ref(false)

const activeTab = computed(() => HARNESS_COLOR_TABS.find((item) => item.value === tab.value) ?? HARNESS_COLOR_TABS[0])

const headTitle = computed(() => {
  if (tab.value === 'wire') return '导线颜色'
  const themeLabel = theme.value === 'dark' ? '深色纸' : '浅色纸'
  return `${activeTab.value.label} · ${themeLabel}`
})

const headDesc = computed(() => {
  if (tab.value === 'wire') {
    return '导线表色点、线束图与回路图共用这一套色名；未自定义时深色纸自动使用提亮后的默认色，自定义后浅 / 深纸统一使用自定义值。'
  }
  return activeTab.value.desc
})

function paletteOf(tabValue: 'board' | 'chrome' | 'schematic', themeValue: ColorThemeKey): Record<string, string> {
  return domainColors[tabValue][themeValue] as unknown as Record<string, string>
}

function defaultsOf(tabValue: 'board' | 'chrome' | 'schematic', themeValue: ColorThemeKey): Record<string, string> {
  return DEFAULT_DOMAIN_COLORS[tabValue][themeValue] as unknown as Record<string, string>
}

const rows = computed<RowItem[]>(() => {
  if (tab.value === 'wire') {
    return WIRE_COLOR_NAMES.map((name) => ({
      key: name,
      label: wireColorLabel(name),
      desc: '',
      value: domainColors.wires[name] || wireColorHex(name, false),
      changed: Boolean(domainColors.wires[name])
    }))
  }
  const meta =
    tab.value === 'board'
      ? BOARD_COLOR_FIELDS
      : tab.value === 'chrome'
        ? CHROME_COLOR_FIELDS
        : SCHEMATIC_COLOR_FIELDS
  const current = paletteOf(tab.value, theme.value)
  const defaults = defaultsOf(tab.value, theme.value)
  return meta.map((field) => ({
    key: field.key,
    label: field.label,
    desc: field.desc,
    value: current[field.key] ?? defaults[field.key] ?? '',
    changed: current[field.key] !== defaults[field.key]
  }))
})

const hasChanges = computed(() => {
  if (tab.value === 'wire') return Object.keys(domainColors.wires).length > 0
  return rows.value.some((row) => row.changed)
})

const anyChanges = computed(() => {
  if (Object.keys(domainColors.wires).length > 0) return true
  const keys: Array<'board' | 'chrome' | 'schematic'> = ['board', 'chrome', 'schematic']
  return keys.some((group) =>
    (['light', 'dark'] as ColorThemeKey[]).some((themeKey) =>
      Object.keys(domainColors[group][themeKey]).some(
        (key) =>
          (domainColors[group][themeKey] as unknown as Record<string, string>)[key] !==
          (DEFAULT_DOMAIN_COLORS[group][themeKey] as unknown as Record<string, string>)[key]
      )
    )
  )
})

async function save(): Promise<void> {
  saving.value = true
  try {
    await persistDomainColors()
  } catch (err) {
    toastError(err, '保存线束颜色失败')
  } finally {
    saving.value = false
  }
}

function setRow(item: RowItem, value: string): void {
  const text = value.trim()
  if (!text) return
  if (tab.value === 'wire') {
    domainColors.wires[item.key] = text
  } else {
    paletteOf(tab.value, theme.value)[item.key] = text
  }
  void save()
}

function resetRow(item: RowItem): void {
  if (tab.value === 'wire') {
    delete domainColors.wires[item.key]
  } else {
    const fallback = defaultsOf(tab.value, theme.value)[item.key] ?? ''
    paletteOf(tab.value, theme.value)[item.key] = fallback
  }
  void save()
}

async function resetCurrent(): Promise<void> {
  const ok = await confirmAction(`把「${activeTab.value.label}」恢复成默认颜色？`, {
    title: '恢复默认颜色',
    confirmText: '恢复'
  })
  if (!ok) return
  try {
    if (tab.value === 'wire') {
      domainColors.wires = {}
    } else if (tab.value === 'board') {
      domainColors.board = cloneDomainDefaults().board
    } else if (tab.value === 'chrome') {
      domainColors.chrome = cloneDomainDefaults().chrome
    } else {
      domainColors.schematic = cloneDomainDefaults().schematic
    }
    await persistDomainColors()
  } catch (err) {
    toastError(err, '恢复默认颜色失败')
  }
}

async function resetAll(): Promise<void> {
  const ok = await confirmAction('把线束领域的所有自定义颜色恢复默认？（界面配色主题不受影响）', {
    title: '全部恢复默认',
    confirmText: '全部恢复'
  })
  if (!ok) return
  try {
    await resetDomainColors()
  } catch (err) {
    toastError(err, '恢复默认颜色失败')
  }
}

onMounted(() => {
  void loadDomainColors().catch(() => undefined)
})
</script>

<template>
  <div class="harness-colors">
    <div class="hc-tabs" role="tablist" aria-label="线束颜色分类">
      <button
        v-for="item in HARNESS_COLOR_TABS"
        :key="item.value"
        type="button"
        class="hc-tab"
        :class="{ active: tab === item.value }"
        role="tab"
        :aria-selected="tab === item.value"
        :data-color-tab="item.value"
        @click="tab = item.value"
      >
        <b>{{ item.label }}</b>
        <span>{{ item.desc }}</span>
      </button>
    </div>

    <SettingGroup :title="headTitle" :desc="headDesc">
      <template #actions>
        <div v-if="tab !== 'wire'" class="theme-switch" role="group" aria-label="纸面主题">
          <button
            type="button"
            :class="{ active: theme === 'light' }"
            data-paper="light"
            @click="theme = 'light'"
          >
            浅色纸
          </button>
          <button
            type="button"
            :class="{ active: theme === 'dark' }"
            data-paper="dark"
            @click="theme = 'dark'"
          >
            深色纸
          </button>
        </div>
        <el-button size="small" :disabled="!hasChanges || saving" @click="resetCurrent">恢复本组默认</el-button>
        <el-button size="small" :disabled="!anyChanges || saving" @click="resetAll">全部恢复默认</el-button>
      </template>

      <div class="color-grid">
        <div v-for="item in rows" :key="item.key" class="s-row color-row">
          <div class="meta">
            <span class="label">{{ item.label }}</span>
            <span v-if="item.desc" class="desc">{{ item.desc }}</span>
          </div>
          <div class="control">
            <span class="swatch" :style="{ background: item.value }" aria-hidden="true" />
            <el-color-picker
              :model-value="item.value"
              size="small"
              show-alpha
              @change="(value: string | null) => value && setRow(item, value)"
            />
            <button
              type="button"
              class="reset-link"
              :disabled="!item.changed"
              title="恢复这一项默认"
              @click="resetRow(item)"
            >
              默认
            </button>
          </div>
        </div>
      </div>

      <template #foot>
        <template v-if="tab === 'wire'">
          颜色按色名存储：修改「红」后，导线表色点、线束图、回路图都会一起变红；深色纸默认自动提亮，自定义后两个纸面共用同一个值。
        </template>
        <template v-else>
          这些颜色只影响图纸绘制与导出，不会改界面按钮 / 面板的主题色；保存后重新打开对应图纸或独立窗口即可看到新颜色。
        </template>
      </template>
    </SettingGroup>
  </div>
</template>

<style scoped>
.harness-colors {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.hc-tabs {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
}

.hc-tab {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 3px;
  padding: 9px 11px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-muted);
  text-align: left;
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s, color 0.15s;
}

.hc-tab b {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.hc-tab span {
  font-size: var(--font-size-xs);
  line-height: 1.45;
}

.hc-tab:hover {
  border-color: var(--color-border-strong);
}

.hc-tab.active {
  border-color: var(--color-accent-border);
  background: var(--color-accent-soft);
  color: var(--color-text-secondary);
}

.hc-tab.active b {
  color: var(--color-accent);
}

.theme-switch {
  display: inline-flex;
  padding: 2px;
  border-radius: var(--radius-control);
  background: var(--color-surface-muted);
}

.theme-switch button {
  border: 0;
  border-radius: var(--radius-control);
  padding: 4px 9px;
  background: transparent;
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
  cursor: pointer;
}

.theme-switch button.active {
  background: var(--color-surface);
  color: var(--color-accent);
  box-shadow: var(--shadow-sm);
}

.color-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}

.color-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 9px 14px;
  border-top: 1px solid var(--color-border-subtle);
}

.color-row:nth-child(odd) {
  border-right: 1px solid var(--color-border-subtle);
}

.color-row:nth-child(-n + 2) {
  border-top: 0;
}

.color-row .meta {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.color-row .label {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-medium);
  color: var(--color-text);
}

.color-row .desc {
  font-size: var(--font-size-xs);
  line-height: 1.45;
  color: var(--color-text-muted);
}

.color-row .control {
  flex: none;
  display: flex;
  align-items: center;
  gap: 5px;
}

.swatch {
  width: 20px;
  height: 20px;
  border: 1px solid var(--color-border-strong);
  border-radius: var(--radius-control);
  box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.35);
}

.reset-link {
  border: 0;
  padding: 2px 3px;
  background: transparent;
  color: var(--color-accent);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.reset-link:disabled {
  color: var(--color-text-faint);
  cursor: default;
}

@media (max-width: 860px) {
  .hc-tabs {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .color-grid {
    grid-template-columns: 1fr;
  }

  .color-row:nth-child(odd) {
    border-right: 0;
  }

  .color-row:nth-child(2) {
    border-top: 1px solid var(--color-border-subtle);
  }
}
</style>