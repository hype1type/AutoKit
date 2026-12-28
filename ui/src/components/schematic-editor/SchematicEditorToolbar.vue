<script setup lang="ts">
/** 原理图绘制顶部工具栏：工具切换、撤销重做、旋转镜像删除、导出、保存与回写入口。 */
defineProps<{
  title: string
  dirty: boolean
  target: string
  tool: 'select' | 'wire' | 'junction'
  canUndo: boolean
  canRedo: boolean
  hasCurrent: boolean
  hasSelection: boolean
  hasNode: boolean
  mobile: boolean
  saving: boolean
  writebackBusy: boolean
}>()

const emit = defineEmits<{
  'pick-tool': [tool: 'select' | 'wire' | 'junction']
  undo: []
  redo: []
  rotate: []
  mirror: []
  delete: []
  'toggle-left': []
  'toggle-right': []
  'export-svg': []
  'export-png': []
  save: []
  writeback: []
}>()
</script>

<template>
  <header class="ed-bar">
    <div class="ed-title">
      <b>{{ title }}</b>
      <i v-if="dirty" class="dot" title="有未保存改动"></i>
      <span v-if="hasCurrent" class="target">{{ target }}</span>
    </div>
    <div class="ed-tools">
      <button type="button" class="tool-btn" :class="{ active: tool === 'select' }" @click="emit('pick-tool', 'select')">选择</button>
      <button type="button" class="tool-btn" :class="{ active: tool === 'wire' }" @click="emit('pick-tool', 'wire')">连线</button>
      <button type="button" class="tool-btn" :class="{ active: tool === 'junction' }" @click="emit('pick-tool', 'junction')">连接点</button>
      <span class="sep"></span>
      <button type="button" class="tool-btn" :disabled="!canUndo" title="撤销 Ctrl+Z" @click="emit('undo')">撤销</button>
      <button type="button" class="tool-btn" :disabled="!canRedo" title="重做 Ctrl+Y" @click="emit('redo')">重做</button>
      <button type="button" class="tool-btn" :disabled="!hasNode" title="旋转 R" @click="hasNode && emit('rotate')">旋转</button>
      <button type="button" class="tool-btn" :disabled="!hasNode" title="镜像 M" @click="hasNode && emit('mirror')">镜像</button>
      <button type="button" class="tool-btn danger" :disabled="!hasSelection" @click="emit('delete')">删除</button>
      <span class="sep"></span>
      <button v-if="mobile" type="button" class="tool-btn" @click="emit('toggle-left')">符号</button>
      <button v-if="mobile" type="button" class="tool-btn" @click="emit('toggle-right')">属性</button>
      <button type="button" class="tool-btn" @click="emit('export-svg')">SVG</button>
      <button type="button" class="tool-btn" @click="emit('export-png')">PNG</button>
      <button type="button" class="tool-btn primary" :disabled="!hasCurrent || saving" @click="emit('save')">保存</button>
      <button type="button" class="tool-btn primary" :disabled="!hasCurrent || writebackBusy" @click="emit('writeback')">回写数据</button>
    </div>
  </header>
</template>

<style scoped>
.ed-bar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 7px 10px;
  border-bottom: 1px solid var(--border, #d6dce6);
  background: var(--panel, #fff);
  flex: 0 0 auto;
  flex-wrap: wrap;
}
.ed-title {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  flex: 1 1 180px;
}
.ed-title b {
  max-width: 240px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 13.5px;
}
.ed-title .dot {
  width: 7px;
  height: 7px;
  flex: 0 0 auto;
  border-radius: 50%;
  background: #e08a2e;
}
.ed-title .target {
  max-width: 170px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
  color: var(--muted, #6b7280);
}
.ed-tools {
  display: flex;
  align-items: center;
  gap: 5px;
  flex-wrap: wrap;
}
.sep {
  width: 1px;
  height: 18px;
  margin: 0 2px;
  background: var(--border, #d6dce6);
}
.tool-btn {
  height: 27px;
  padding: 0 9px;
  border: 1px solid var(--border, #d6dce6);
  border-radius: 6px;
  background: #fff;
  color: var(--text, #1f2937);
  font: inherit;
  font-size: 11.5px;
  white-space: nowrap;
  cursor: pointer;
}
.tool-btn:hover:not(:disabled) {
  border-color: var(--accent, #3b6ea5);
  color: var(--accent, #3b6ea5);
}
.tool-btn.active {
  border-color: var(--accent, #3b6ea5);
  background: #eef4fb;
  color: var(--accent, #3b6ea5);
  font-weight: 700;
}
.tool-btn.primary {
  border-color: var(--accent, #3b6ea5);
  color: var(--accent, #3b6ea5);
}
.tool-btn.danger:not(:disabled) {
  color: #b91c1c;
}
.tool-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
</style>
