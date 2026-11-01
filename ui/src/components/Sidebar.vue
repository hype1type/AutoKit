<script setup lang="ts">
import { computed } from 'vue'

import { useAppStore } from '../stores/app'
import { toolGroups } from '../views/registry'

const app = useAppStore()
// 数据页是运行时注册的，所以分组要跟着注册表变
const groups = computed(() => toolGroups())
const mini = computed(() => app.sidebarMini)
</script>

<template>
  <aside class="sidebar" :class="{ mini }">
    <div class="nav scroll">
      <div v-for="group in groups" :key="group.title" class="group">
        <div class="group-title" :title="group.title">
          <span v-if="mini">{{ group.title.slice(0, 1) }}</span>
          <span v-else>{{ group.title }}</span>
        </div>
        <button
          v-for="tool in group.tools"
          :key="tool.id"
          class="item"
          :class="{ active: app.activeTool === tool.id }"
          :title="tool.title"
          @click="app.setTool(tool.id)"
        >
          <span class="icon">{{ tool.icon }}</span>
          <span v-if="!mini" class="label">{{ tool.title }}</span>
        </button>
      </div>
    </div>
    <div class="footer">
      <button class="item" :title="mini ? '展开侧栏' : '折叠侧栏'" @click="app.toggleSidebar()">
        <span class="icon">{{ mini ? '»' : '«' }}</span>
        <span v-if="!mini" class="label">折叠侧栏</span>
      </button>
      <button class="item" title="打开数据目录" @click="app.openDataDir()">
        <span class="icon">⌸</span>
        <span v-if="!mini" class="label">数据目录</span>
      </button>
    </div>
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  width: var(--sidebar-w);
  flex: none;
  background: var(--sidebar-bg);
  border-right: 1px solid var(--border);
  color: var(--sidebar-fg);
  transition: width 0.12s ease;
}

.sidebar.mini {
  width: var(--sidebar-w-mini);
}

.nav {
  flex: 1;
  padding: 8px 6px;
  min-height: 0;
}

.group + .group {
  margin-top: 10px;
}

.group-title {
  padding: 4px 10px;
  font-size: 11px;
  color: var(--sidebar-muted);
  letter-spacing: 0.3px;
}

.mini .group-title {
  text-align: center;
  padding: 4px 0;
}

.item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  height: 28px;
  padding: 0 10px;
  margin: 1px 0;
  background: transparent;
  border: none;
  border-radius: var(--radius-sm);
  color: var(--sidebar-fg);
  font-size: 12px;
  text-align: left;
}

.item:hover {
  background: var(--sidebar-hover);
}

.item.active {
  background: var(--sidebar-active-bg);
  color: var(--sidebar-active-fg);
  font-weight: 600;
}

.mini .item {
  justify-content: center;
  padding: 0;
  gap: 0;
}

.icon {
  width: 18px;
  text-align: center;
  flex: none;
  font-size: 12px;
}

.label {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.footer {
  padding: 6px;
  border-top: 1px solid var(--sidebar-sep);
}
</style>
