<script setup lang="ts">
/** 原理图绘制左右栏：桌面端常驻；Android 端收进左右抽屉。 */
import type { HarnessRow } from '../../api/harness'
import type { SchematicPage, SchematicPageSummary } from '../../api/schematicEditor'
import type { SymbolDef } from '../../ui/symbolLibrary'
import type { EditorIssue } from '../../ui/schematicEditorValidate'
import type { EditorSelection } from '../../ui/schematicEditorOps'
import DrawerPinButton from '../common/DrawerPinButton.vue'
import SchematicEditorInspector from './SchematicEditorInspector.vue'
import SchematicEditorLeft from './SchematicEditorLeft.vue'

const props = defineProps<{
  page: SchematicPage
  selection: EditorSelection | null
  symbols: SymbolDef[]
  pages: SchematicPageSummary[]
  issues: EditorIssue[]
  harnesses: HarnessRow[]
  mobile: boolean
  leftOpen: boolean
  rightOpen: boolean
  leftPinned: boolean
  rightPinned: boolean
}>()

const emit = defineEmits<{
  'update:leftOpen': [value: boolean]
  'update:rightOpen': [value: boolean]
  'toggle-left-pin': []
  'toggle-right-pin': []
  'pick-page': [id: string]
  'new-page': []
  'delete-page': [id: string]
  'place-symbol': [symbolId: string]
  'page-change': [patch: { name?: string; paper?: 'A3-landscape' | 'A3-portrait'; harnessId?: string }]
  'title-change': [payload: { key: keyof SchematicPage['titleBlock']; value: string }]
  'node-change': [payload: { id: string; patch: Partial<SchematicPage['nodes'][number]> }]
  'pin-change': [payload: { nodeId: string; pinId: string; port: string }]
  'wire-change': [payload: { id: string; patch: Partial<SchematicPage['wires'][number]> }]
  'wire-label': [payload: { wireId: string; text: string }]
  'rotate-node': [id: string]
  'mirror-node': [id: string]
  'delete-selection': []
  'clear-binding': [nodeId: string]
}>()

function pickPage(id: string): void {
  if (!props.leftPinned) emit('update:leftOpen', false)
  emit('pick-page', id)
}

function closeUnpinned(): void {
  if (props.leftOpen && !props.leftPinned) emit('update:leftOpen', false)
  if (props.rightOpen && !props.rightPinned) emit('update:rightOpen', false)
}
</script>

<template>
  <SchematicEditorLeft
    v-if="!mobile"
    :symbols="symbols"
    :pages="pages"
    :current-id="page.id"
    @pick-page="emit('pick-page', $event)"
    @new-page="emit('new-page')"
    @delete-page="emit('delete-page', $event)"
    @place-symbol="emit('place-symbol', $event)"
  />

  <SchematicEditorInspector
    v-if="!mobile"
    :page="page"
    :selection="selection"
    :symbols="symbols"
    :issues="issues"
    :harnesses="harnesses"
    @page-change="emit('page-change', $event)"
    @title-change="emit('title-change', $event)"
    @node-change="emit('node-change', $event)"
    @pin-change="emit('pin-change', $event)"
    @wire-change="emit('wire-change', $event)"
    @wire-label="emit('wire-label', $event)"
    @rotate-node="emit('rotate-node', $event)"
    @mirror-node="emit('mirror-node', $event)"
    @delete-selection="emit('delete-selection')"
    @clear-binding="emit('clear-binding', $event)"
  />

  <template v-if="mobile">
    <div
      v-if="(leftOpen && !leftPinned) || (rightOpen && !rightPinned)"
      class="ed-mask"
      @click="closeUnpinned"
    ></div>
    <aside v-if="leftOpen" class="ed-drawer left">
      <header class="drawer-head">
        <b>图纸与符号库</b>
        <span class="drawer-head-actions">
          <DrawerPinButton :pinned="leftPinned" @toggle="emit('toggle-left-pin')" />
          <button type="button" class="drawer-close" title="关闭" aria-label="关闭" @click="emit('update:leftOpen', false)">×</button>
        </span>
      </header>
      <SchematicEditorLeft
        mobile
        :symbols="symbols"
        :pages="pages"
        :current-id="page.id"
        @pick-page="pickPage"
        @new-page="emit('new-page')"
        @delete-page="emit('delete-page', $event)"
        @place-symbol="emit('place-symbol', $event)"
      />
    </aside>
    <aside v-if="rightOpen" class="ed-drawer right">
      <header class="drawer-head">
        <b>属性与检查</b>
        <span class="drawer-head-actions">
          <DrawerPinButton :pinned="rightPinned" @toggle="emit('toggle-right-pin')" />
          <button type="button" class="drawer-close" title="关闭" aria-label="关闭" @click="emit('update:rightOpen', false)">×</button>
        </span>
      </header>
      <SchematicEditorInspector
        mobile
        :page="page"
        :selection="selection"
        :symbols="symbols"
        :issues="issues"
        :harnesses="harnesses"
        @page-change="emit('page-change', $event)"
        @title-change="emit('title-change', $event)"
        @node-change="emit('node-change', $event)"
        @pin-change="emit('pin-change', $event)"
        @wire-change="emit('wire-change', $event)"
        @wire-label="emit('wire-label', $event)"
        @rotate-node="emit('rotate-node', $event)"
        @mirror-node="emit('mirror-node', $event)"
        @delete-selection="emit('delete-selection')"
        @clear-binding="emit('clear-binding', $event)"
      />
    </aside>
  </template>
</template>

<style scoped>
.ed-mask {
  position: absolute;
  inset: 0;
  z-index: 20;
  background: rgba(15, 23, 42, 0.26);
}
.ed-drawer {
  position: absolute;
  top: 0;
  bottom: 0;
  z-index: 21;
  display: flex;
  flex-direction: column;
  width: min(88vw, 330px);
  background: #fff;
  box-shadow: 0 8px 28px rgba(15, 23, 42, 0.2);
}
.ed-drawer.left {
  left: 0;
}
.ed-drawer.right {
  right: 0;
}
.drawer-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 9px 12px;
  border-bottom: 1px solid var(--border, #e1e6ee);
  font-size: 13px;
  flex: 0 0 auto;
}
.drawer-head-actions {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.drawer-close {
  width: 28px;
  height: 28px;
  border: 0;
  border-radius: 6px;
  background: #f1f5f9;
  color: #475569;
  font-size: 17px;
  cursor: pointer;
}
</style>
