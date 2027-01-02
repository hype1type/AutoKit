<script setup lang="ts">
/** 导线表最右的告警列：导线规则告警 + 电源核算徽标。 */
import CalcWireBadge from '../power/CalcWireBadge.vue'

defineProps<{
  wireId: string
  count: number
  bad: boolean
  title: string
}>()
</script>

<template>
  <td class="c-flag" :title="title || undefined" :aria-label="title || undefined">
    <span v-if="count > 0" class="flag" :class="bad ? 'bad' : 'warn'">
      !{{ count > 1 ? count : '' }}
    </span>
    <CalcWireBadge :wire-id="wireId" />
  </td>
</template>

<style scoped>
td {
  box-sizing: border-box;
  height: 30px;
  padding: 1px 4px;
  border-bottom: 1px solid var(--row-hover);
  vertical-align: middle;
  white-space: nowrap;
  overflow: hidden;
}

.c-flag {
  width: 52px;
  text-align: center;
  white-space: nowrap;
}

.flag {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 15px;
  height: 15px;
  padding: 0 3px;
  border-radius: var(--radius-control);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-bold);
  font-style: normal;
  line-height: 1;
  vertical-align: middle;
}

.flag.bad {
  background: var(--card-bg-error);
  color: var(--danger);
}

.flag.warn {
  background: var(--card-bg-warn);
  color: var(--card-title-warn);
}

.flag + :deep(.calc-wire-badge) {
  margin-left: 2px;
  vertical-align: middle;
}
</style>
