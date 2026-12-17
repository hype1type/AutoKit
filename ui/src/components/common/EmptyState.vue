<script setup lang="ts">
/**
 * 公共空态：统一图标位、标题、说明和操作区。
 * 默认是普通空态；`compact` 用于表格、列表内的单行空态。
 */
withDefaults(
  defineProps<{
    title?: string
    description?: string
    compact?: boolean
  }>(),
  {
    title: '暂无内容',
    description: '',
    compact: false
  }
)
</script>

<template>
  <div class="ui-empty" :class="{ 'ui-empty--compact': compact }">
    <div class="ui-empty__title">{{ title }}</div>
    <div v-if="description" class="ui-empty__desc">{{ description }}</div>
    <slot />
  </div>
</template>

<style scoped>
.ui-empty--compact {
  padding: var(--space-5) var(--space-4);
}
</style>