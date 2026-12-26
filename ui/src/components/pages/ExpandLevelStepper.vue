<!--
  结构树的「展开级别」步进控件（方案 C）：− / 层级点 / + + 当前层级标签。

  BOM 清单与三维线束共用；组件只发 `update:level`，不持有状态。
  层级点从 1 排到 maxLevel，点击可直接跳到对应层级，− / + 逐级调节。
-->
<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{
  /** 当前层级（根为第 1 层）。 */
  level: number
  /** 这棵树最多展开到第几层（至少 1）。 */
  maxLevel: number
  /** 右侧当前状态文字，如「层级 2 · 多分支」。 */
  caption: string
  /** 可选的层级名（索引 0 留空），用来拼层级点的悬停提示。 */
  levelNames?: readonly string[]
  disabled?: boolean
}>()

const emit = defineEmits<{
  'update:level': [level: number]
}>()

const levels = computed(() =>
  Array.from({ length: Math.max(1, Math.trunc(props.maxLevel)) }, (_, index) => index + 1)
)

const atMin = computed(() => props.disabled === true || props.level <= 1)
const atMax = computed(() => props.disabled === true || props.level >= props.maxLevel)

function setLevel(next: number) {
  if (props.disabled) return
  const clamped = Math.min(Math.max(1, Math.trunc(next)), Math.max(1, Math.trunc(props.maxLevel)))
  // 点当前层级也要发一次：树里可能被手动展开过，父组件需要借这次点击重置折叠状态。
  emit('update:level', clamped)
}

function levelTitle(value: number): string {
  const name = (props.levelNames?.[value] ?? '').trim()
  return name ? `展开到层级 ${value} · ${name}` : `展开到层级 ${value}`
}
</script>

<template>
  <div class="expand-level" role="group" aria-label="树展开级别">
    <span class="ctrl-label">展开级别</span>
    <div class="level-stepper">
      <button
        type="button"
        class="step-btn"
        title="减少一层"
        aria-label="减少展开层级"
        :disabled="atMin"
        @click="setLevel(level - 1)"
      >−</button>
      <span class="level-dots">
        <button
          v-for="value in levels"
          :key="value"
          type="button"
          :class="{ active: value === level, done: value < level }"
          :title="levelTitle(value)"
          :aria-label="levelTitle(value)"
          :aria-pressed="value === level"
          @click="setLevel(value)"
        ></button>
      </span>
      <button
        type="button"
        class="step-btn"
        title="增加一层"
        aria-label="增加展开层级"
        :disabled="atMax"
        @click="setLevel(level + 1)"
      >+</button>
      <span class="step-caption" :title="caption">{{ caption }}</span>
    </div>
  </div>
</template>

<style scoped>
.expand-level {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  min-width: 0;
}

.ctrl-label {
  font-size: var(--font-size-xs);
  color: var(--muted, #7a8494);
  white-space: nowrap;
}

.level-stepper {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 2px 4px 2px 2px;
  border: 1px solid var(--color-border-subtle, #e6e8ee);
  border-radius: var(--radius-pill);
  background: var(--color-surface-subtle, #f8f9fb);
}

.step-btn {
  width: 24px;
  height: 24px;
  padding: 0 0 2px;
  border-radius: 50%;
  border: 1px solid var(--color-border-subtle, #e6e8ee);
  background: var(--color-surface, #fff);
  color: var(--color-text-muted, #697386);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 15px;
  line-height: 1;
  cursor: pointer;
  transition: border-color var(--transition-fast), color var(--transition-fast), background var(--transition-fast);
}

.step-btn:hover:not(:disabled) {
  border-color: var(--color-accent, #4a69bd);
  color: var(--color-accent, #4a69bd);
}

.step-btn:focus-visible,
.level-dots button:focus-visible {
  outline: 2px solid color-mix(in srgb, var(--color-accent, #4a69bd) 38%, transparent);
  outline-offset: 1px;
}

.step-btn:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}

.level-dots {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 0 2px;
}

.level-dots button {
  width: 16px;
  height: 16px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.level-dots button::before {
  content: "";
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--color-border-strong, #d3d8e2);
  transition: width 0.15s ease, height 0.15s ease, background 0.15s ease, box-shadow 0.15s ease;
}

.level-dots button.done::before {
  background: color-mix(in srgb, var(--color-accent, #4a69bd) 55%, var(--color-surface, #fff));
}

.level-dots button.active::before {
  width: 8px;
  height: 8px;
  background: var(--color-accent, #4a69bd);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent, #4a69bd) 18%, transparent);
}

.level-dots button:hover::before {
  transform: scale(1.15);
}

.step-caption {
  min-width: 42px;
  padding-right: 5px;
  text-align: center;
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary, var(--text, #4b5565));
  white-space: nowrap;
}
</style>