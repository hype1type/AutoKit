<script setup lang="ts">
/**
 * 器件符号选择器：默认走符号库（内置 + 项目自定义）。
 *
 * 器件只记 `symbolId`；留空 = 按功能 / 类别自动匹配。符号库里新建 / 改图形
 * 走「打开符号库」入口，器件页不再造第二套绘图器。
 */
import { computed, ref } from 'vue'
import { CirclePlus, WarningFilled } from '@element-plus/icons-vue'

import type { DeviceRow } from '../../api/harness'
import { autoSymbolId, pickerSymbols, resolveDeviceSymbol } from '../../ui/deviceSymbols'
import { symbolLabel } from '../../ui/schematicSymbols'
import type { SymbolDef } from '../../ui/symbolLibrary'
import SymbolGlyph from '../symbols/SymbolGlyph.vue'

const props = defineProps<{
  symbols: SymbolDef[]
  device: DeviceRow
}>()

const emit = defineEmits<{
  (e: 'open-library'): void
}>()

const model = defineModel<string>({ default: '' })

const resolution = computed(() => resolveDeviceSymbol(model.value, props.device, props.symbols))
const options = computed(() => pickerSymbols(props.symbols))
// 符号库有 90 个内置符号，每一项都带一个 SymbolGlyph。下拉收起时只需要渲染
// 当前选中的那一项，否则每次进器件页 / 切回概览都要白挂 90 个 SVG 选项。
const optionsOpen = ref(false)
const selectedOption = computed(
  () => options.value.find((item) => item.id === model.value) ?? null
)
const visibleOptions = computed(() => {
  if (optionsOpen.value) return options.value
  return selectedOption.value ? [selectedOption.value] : []
})
const autoName = computed(() => {
  const kind = autoSymbolId(props.device)
  return symbolLabel(kind as Parameters<typeof symbolLabel>[0]) || kind
})
const statusText = computed(() => {
  const r = resolution.value
  if (r.missing) return '原符号已从符号库删除，当前按类别自动匹配'
  if (r.disabled) return `符号「${r.requested?.name ?? ''}」已停用，当前按类别自动匹配`
  if (r.auto) return `自动匹配 · ${autoName.value}`
  return `${r.symbol?.source === '内置' ? '内置符号' : '项目自定义'} · ${r.symbol?.name ?? ''}`
})
const statusWarn = computed(() => resolution.value.missing || resolution.value.disabled)

function pick(value: unknown): void {
  model.value = typeof value === 'string' ? value : ''
}
</script>

<template>
  <div class="sym-picker">
    <div class="sym-preview" :class="{ warn: statusWarn }">
      <span class="sym-art">
        <SymbolGlyph v-if="resolution.symbol" :sym="resolution.symbol" :size="38" />
        <span v-else class="sym-empty">?</span>
      </span>
      <div class="sym-copy">
        <div class="sym-name">
          <span>{{ resolution.symbol?.name ?? '未找到符号' }}</span>
          <span v-if="statusWarn" class="sym-flag">
            <el-icon><WarningFilled /></el-icon>
            回退
          </span>
          <span v-else-if="resolution.auto" class="sym-flag auto">自动</span>
        </div>
        <div class="sym-status" :class="{ warn: statusWarn }">{{ statusText }}</div>
        <div class="sym-hint">符号只存引用，图形以符号库为准；不选就按功能 / 类别自动匹配。</div>
      </div>
    </div>

    <div class="sym-controls">
      <el-select
        :model-value="model"
        filterable
        clearable
        placeholder="自动（按功能 / 类别）"
        class="sym-select"
        @update:model-value="pick"
        @visible-change="optionsOpen = $event"
      >
        <el-option label="自动匹配（按功能 / 类别）" value="" />
        <el-option
          v-for="item in visibleOptions"
          :key="item.id"
          :value="item.id"
          :label="`${item.name} · ${item.category}`"
        >
          <span class="sym-option">
            <SymbolGlyph :sym="item" :size="22" />
            <span class="sym-option-name">{{ item.name }}</span>
            <span class="sym-option-meta">{{ item.source === '内置' ? item.standard : '自定义' }}</span>
          </span>
        </el-option>
      </el-select>
      <el-button class="sym-lib-btn" :icon="CirclePlus" @click="emit('open-library')">
        打开符号库
      </el-button>
    </div>
  </div>
</template>

<style scoped>
.sym-picker {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.sym-preview {
  display: flex;
  gap: 10px;
  align-items: center;
  padding: 8px 10px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  background: var(--color-surface-subtle);
  min-height: 62px;
  box-sizing: border-box;
}
.sym-preview.warn {
  border-color: color-mix(in srgb, var(--color-warning) 45%, var(--color-border));
  background: var(--color-warning-soft);
}
.sym-art {
  width: 46px;
  height: 46px;
  flex: 0 0 auto;
  display: grid;
  place-items: center;
  border-radius: var(--radius-md);
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  color: var(--color-text);
}
.sym-empty {
  color: var(--color-text-faint);
  font-size: var(--font-size-xl);
}
.sym-copy {
  min-width: 0;
  flex: 1;
}
.sym-name {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: var(--font-size-md);
  font-weight: 650;
  color: var(--color-text);
}
.sym-flag {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 1px 6px;
  border-radius: var(--radius-pill);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  color: var(--color-warning);
  background: var(--color-warning-soft);
  border: 1px solid color-mix(in srgb, var(--color-warning) 30%, transparent);
}
.sym-flag.auto {
  color: var(--color-accent-deep);
  background: var(--color-accent-soft);
  border-color: var(--color-accent-border);
}
.sym-status {
  margin-top: 2px;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
}
.sym-status.warn {
  color: var(--color-warning);
}
.sym-hint {
  margin-top: 2px;
  font-size: var(--font-size-xs);
  line-height: 1.5;
  color: var(--color-text-faint);
}
.sym-controls {
  display: flex;
  gap: 8px;
  align-items: center;
}
.sym-select {
  flex: 1;
  min-width: 0;
}
.sym-select :deep(.el-select__wrapper) {
  min-height: 29px;
  font-size: var(--font-size-sm);
  border-radius: var(--radius-control);
  box-shadow: 0 0 0 1px var(--color-border) inset;
}
.sym-lib-btn {
  height: 29px;
  font-size: var(--font-size-sm);
  border-radius: var(--radius-control);
}
.sym-option {
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--color-text);
}
.sym-option-name {
  flex: 1;
  min-width: 0;
}
.sym-option-meta {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}
</style>