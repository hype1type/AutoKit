<script setup lang="ts">
/**
 * 器件概览的电源核算徽标：保险丝 / 配电盒 / 接地点器件绑定到电源分配对象后，
 * 汇总这些对象命中的核算问题并支持点击跳转。
 */
import { computed, onMounted } from 'vue'
import type { CalcIssueRow } from '../../api/harness'
import { jumpToCalcIssue } from '../../composables/useCalcJump'
import { usePowerCalcBadges } from '../../composables/usePowerCalcBadges'

const props = defineProps<{
  fuseId?: string
  boxId?: string
  groundId?: string
}>()

const { calcDoc, ensureCalcDoc } = usePowerCalcBadges()
onMounted(ensureCalcDoc)

const issues = computed<CalcIssueRow[]>(() => {
  const fuseId = (props.fuseId ?? '').trim()
  const boxId = (props.boxId ?? '').trim()
  const groundId = (props.groundId ?? '').trim()
  if (!fuseId && !boxId && !groundId) return []
  return (calcDoc.value?.issues ?? []).filter((item) => {
    if (fuseId && item.fuseId === fuseId) return true
    if (boxId && item.boxId === boxId) return true
    if (groundId && item.groundId === groundId) return true
    return false
  })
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
    class="calc-device-badge"
    :class="tone"
    :title="title"
    @click.stop="jump"
  >
    核算问题 {{ issues.length }}
  </button>
</template>

<style scoped>
.calc-device-badge {
  display: inline-flex;
  align-items: center;
  height: 20px;
  margin-right: 6px;
  padding: 0 8px;
  border: 1px solid transparent;
  border-radius: var(--radius-pill);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
}

.calc-device-badge.warn {
  color: var(--color-warning);
  background: var(--color-warning-soft);
  border-color: var(--color-warning-soft);
}

.calc-device-badge.error {
  color: var(--color-danger);
  background: var(--color-danger-soft);
  border-color: var(--color-danger-soft);
}
</style>
