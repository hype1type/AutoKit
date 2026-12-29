<script setup lang="ts">
/** 右侧详情检查器：没选中时看整只接插件，选中后按对象展开。 */
import { computed } from 'vue'

import type { SchematicDoc } from '../../api/schematic'
import type { SchematicProjection } from '../../ui/schematicProjection'
import {
  fallbackIssues,
  summarize,
  type SchematicEditTarget,
  type SchematicSelection
} from '../../ui/schematic'
import SchematicInspectorDetail from './SchematicInspectorDetail.vue'
import SchematicInspectorOverview from './SchematicInspectorOverview.vue'

const props = defineProps<{
  doc: SchematicDoc
  selection: SchematicSelection
  projection?: SchematicProjection | null
}>()

const emit = defineEmits<{
  select: [sel: SchematicSelection]
  drill: [connectorId: string]
  navigate: [target: SchematicEditTarget]
}>()

const issues = computed(() => fallbackIssues(props.doc))
const summary = computed(() => summarize(props.doc))
const hasSelection = computed(() => props.selection !== null)
</script>

<template>
  <aside class="inspector">
    <div class="inspector-top">
      <span class="inspector-title">详情检查器</span>
      <span class="inspector-hint">{{ hasSelection ? '选中对象' : '整只接插件' }}</span>
    </div>
    <div class="inspector-body">
      <SchematicInspectorDetail
        v-if="hasSelection"
        :doc="doc"
        :selection="selection"
        :issues="issues"
        :projection="projection"
        @select="(sel) => emit('select', sel)"
        @drill="(id) => emit('drill', id)"
        @navigate="(target) => emit('navigate', target)"
      />
      <SchematicInspectorOverview
        v-else
        :doc="doc"
        :issues="issues"
        :summary="summary"
        @select="(sel) => emit('select', sel)"
        @navigate="(target) => emit('navigate', target)"
      />
    </div>
  </aside>
</template>

<style scoped src="./inspector.css"></style>
