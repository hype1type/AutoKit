<script setup lang="ts">
/**
 * 接插件物料的类别示意图形。
 *
 * 纯展示：类别决定轮廓（护套 / 端子 / 防水栓 / 盲堵），护套按孔数画小方孔。
 * 不参与数据判断，也不从件号反推任何字段 —— 那套规则在后端 `carre_core::connector_library`。
 */
import { computed } from 'vue'

import { kindChipClass } from '../../ui/connectorLibraryForm'

const props = defineProps<{
  kind: string
  cavities?: number | null
  size?: 'sm' | 'md'
}>()

const tone = computed(() => kindChipClass(props.kind))

/** 最多画 6 个孔位点，再多也用同样示意，不把图形挤成马赛克。 */
const cavityDots = computed(() => {
  if (props.kind !== '护套') return []
  const count = Math.max(1, Math.min(6, Number(props.cavities) || 1))
  const cols = count <= 2 ? count : Math.ceil(count / 2)
  const rows = count <= 2 ? 1 : 2
  const dots: { x: number; y: number }[] = []
  for (let i = 0; i < count; i += 1) {
    const col = i % cols
    const row = Math.floor(i / cols)
    dots.push({
      x: 32 - ((cols - 1) * 7) / 2 + col * 7,
      y: 25 - ((rows - 1) * 7) / 2 + row * 7
    })
  }
  return dots
})
</script>

<template>
  <span class="glyph" :class="[tone, size === 'sm' ? 'sm' : '']">
    <svg width="64" height="48" viewBox="0 0 64 48" aria-hidden="true">
      <template v-if="kind === '护套'">
        <rect x="12" y="12" width="40" height="26" rx="5" fill="currentColor" fill-opacity=".07" stroke="currentColor" stroke-width="1.6" />
        <path d="M18 12v-4h8v4M38 12v-4h8v4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
        <rect
          v-for="(dot, at) in cavityDots"
          :key="at"
          :x="dot.x - 2.2"
          :y="dot.y - 2.2"
          width="4.4"
          height="4.4"
          rx="1"
          fill="none"
          stroke="currentColor"
          stroke-width="1.2"
        />
      </template>
      <template v-else-if="kind === '端子'">
        <path d="M12 25h17l6-7h17v14H35l-6-7H12z" fill="currentColor" fill-opacity=".07" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" />
        <rect x="15" y="20.5" width="15" height="9" rx="2" fill="none" stroke="currentColor" stroke-width="1.2" stroke-dasharray="2 2" />
        <path d="M43 20h5v10h-5" fill="none" stroke="currentColor" stroke-width="1.3" />
      </template>
      <template v-else-if="kind === '防水栓'">
        <circle cx="32" cy="25" r="13" fill="currentColor" fill-opacity=".06" stroke="currentColor" stroke-width="1.6" />
        <circle cx="32" cy="25" r="8" fill="none" stroke="currentColor" stroke-width="1.3" />
        <circle cx="32" cy="25" r="3.2" fill="none" stroke="currentColor" stroke-width="1.2" />
        <path d="M12 25h4M48 25h4" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
      </template>
      <template v-else-if="kind === '盲堵'">
        <rect x="14" y="14" width="36" height="22" rx="6" fill="currentColor" fill-opacity=".07" stroke="currentColor" stroke-width="1.6" />
        <path d="M20 20h24M20 25h24M20 30h24" stroke="currentColor" stroke-width="1.1" opacity=".55" />
        <path d="M27 14v-4h10v4" fill="none" stroke="currentColor" stroke-width="1.3" />
      </template>
      <template v-else>
        <rect x="14" y="13" width="36" height="22" rx="4" fill="currentColor" fill-opacity=".07" stroke="currentColor" stroke-width="1.6" />
        <path d="M22 22l10-5 10 5-10 5-10-5zm0 5v5l10 5 10-5v-5" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" />
      </template>
    </svg>
  </span>
</template>

<style scoped>
.glyph {
  width: 48px;
  height: 40px;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-panel);
  border: 1px solid var(--kind-border, var(--border));
  background: var(--kind-bg, var(--panel-2));
  color: var(--kind-fg, var(--accent));
}

.glyph.sm {
  width: 34px;
  height: 29px;
  border-radius: var(--radius-control);
}

.glyph.sm svg {
  width: 32px;
  height: 24px;
}

.glyph svg {
  width: 48px;
  height: 36px;
}

.k-shield {
  --kind-fg: var(--kind-shield-fg);
  --kind-bg: var(--kind-shield-bg);
  --kind-border: var(--kind-shield-fg);
}

.k-term {
  --kind-fg: var(--kind-term-fg);
  --kind-bg: var(--kind-term-bg);
  --kind-border: var(--kind-term-fg);
}

.k-seal {
  --kind-fg: var(--kind-seal-fg);
  --kind-bg: var(--kind-seal-bg);
  --kind-border: var(--kind-seal-fg);
}

.k-plug {
  --kind-fg: var(--kind-plug-fg);
  --kind-bg: var(--kind-plug-bg);
  --kind-border: var(--kind-plug-fg);
}
</style>