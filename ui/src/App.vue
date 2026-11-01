<script setup lang="ts">
import { computed, onMounted } from 'vue'

import Sidebar from './components/Sidebar.vue'
import TitleBar from './components/TitleBar.vue'
import { useAppStore } from './stores/app'
import { findTool } from './views/registry'

const app = useAppStore()
const current = computed(() => findTool(app.activeTool) ?? null)

onMounted(() => void app.boot())
</script>

<template>
  <div class="shell">
    <TitleBar />
    <div class="body">
      <Sidebar />
      <main class="content">
        <component
          :is="current.component"
          v-if="current"
          :key="app.activeTool"
          v-bind="current.props ?? {}"
        />
        <div v-else class="empty">这个工具还没实现</div>
      </main>
    </div>
    <footer class="statusbar" :class="app.statusKind">
      <span class="text">{{ app.status }}</span>
      <span class="fill" />
      <span v-if="app.info" class="hint mono">{{ app.info.dataDir }}</span>
    </footer>
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  flex-direction: column;
  height: 100%;
  background: var(--bg);
}

.body {
  display: flex;
  flex: 1;
  min-height: 0;
}

.content {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.empty {
  margin: auto;
  color: var(--muted);
}

.statusbar {
  height: 24px;
  flex: none;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 10px;
  font-size: 11px;
  color: var(--muted);
  background: var(--toolbar-bg);
  border-top: 1px solid var(--border);
}

.statusbar.ok .text {
  color: var(--spec-ok);
}

.statusbar.error .text {
  color: var(--danger);
}

.fill {
  flex: 1;
}

.text {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
</style>
