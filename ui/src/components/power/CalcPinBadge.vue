<script setup lang="ts">
/**
 * 孔位表里的只读核算徽标：显示这个孔命中的电源核算问题数，
 * 点一下跳到保险丝 / 接地点 / 导线 / 孔位对应的编辑位置。
 */
import { computed, onMounted } from 'vue'
import type { CalcIssueRow } from '../../api/harness'
import { jumpToCalcIssue } from '../../composables/useCalcJump'
import { usePowerCalcBadges } from '../../composables/usePowerCalcBadges'

const props = defineProps<{
  connectorId: string
  pin: string
}>()

const { calcDoc, ensureCalcDoc } = usePowerCalcBadges()
onMounted(ensureCalcDoc)

const issues = computed<CalcIssueRow[]>(() => {
  const pin = String(props.pin ?? '').trim()
  if (!pin) return []
  return (calcDoc.value?.issues ?? []).filter(
    (item) => item.connectorId === props.connectorId && item.pin.trim() === pin
  )
})

const tone = computed(() => (issues.value.some((item) => item.severity === 'error') ? 'error' : 'warn'))

const title = computed(() =>
  issues.value.map((item) => `${item.severity === 'error' ? '错误' : '提醒'}：${item.title}`).join('\n')
)

function jump(): void {
  if (issues.value[0]) jumpToCalcIssue(issues.value[0])
}
</script>

<template>
  <button
    v-if="issues.length"
    type="button"
    class="calc-pin-badge"
    :class="tone"
    :title="title"
    @click.stop="jump"
  >
    {{ issues.length }}
  </button>
</template>

<style scoped>
.calc-pin-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 16px;
  height: 16px;
  margin-left: 4px;
  padding: 0 5px;
  border: 0;
  border-radius: var(--radius-pill);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  line-height: 1;
  cursor: pointer;
  vertical-align: middle;
}

.calc-pin-badge.warn {
  color: var(--color-warning);
  background: var(--color-warning-soft);
}

.calc-pin-badge.error {
  color: var(--color-danger);
  background: var(--color-danger-soft);
}
</style>
