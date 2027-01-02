<script setup lang="ts">
/**
 * 导线行里的电源核算徽标：和导线规则告警分开显示，
 * 点击直接跳到对应保险丝 / 接地点 / 导线 / 孔位。
 */
import { computed, onMounted } from 'vue'
import type { CalcIssueRow } from '../../api/harness'
import { jumpToCalcIssue } from '../../composables/useCalcJump'
import { usePowerCalcBadges } from '../../composables/usePowerCalcBadges'

const props = defineProps<{
  wireId: string
}>()

const { calcDoc, ensureCalcDoc } = usePowerCalcBadges()
onMounted(ensureCalcDoc)

const issues = computed<CalcIssueRow[]>(() => {
  const id = String(props.wireId ?? '').trim()
  if (!id) return []
  return (calcDoc.value?.issues ?? []).filter((item) => item.wireId === id)
})

const tone = computed(() => (issues.value.some((item) => item.severity === 'error') ? 'error' : 'warn'))

const title = computed(() => issues.value.map((item) => `${item.severity === 'error' ? '错误' : '提醒'}：${item.title}`).join('\n'))

function jump(): void {
  if (issues.value[0]) jumpToCalcIssue(issues.value[0])
}
</script>

<template>
  <button
    v-if="issues.length"
    type="button"
    class="calc-wire-badge"
    :class="tone"
    :title="title"
    @click.stop="jump"
  >
    {{ issues.length }}
  </button>
</template>

<style scoped>
.calc-wire-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 15px;
  height: 15px;
  padding: 0 4px;
  border: 0;
  border-radius: var(--radius-pill);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  line-height: 1;
  cursor: pointer;
}

.calc-wire-badge.warn {
  color: var(--color-warning);
  background: var(--color-warning-soft);
}

.calc-wire-badge.error {
  color: var(--color-danger);
  background: var(--color-danger-soft);
}
</style>
