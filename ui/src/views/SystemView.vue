<script setup lang="ts">
/** 阶段 0 的自检页：证明「窗口 → invoke → Rust → core → 前端」这条链路是通的。 */
import { computed } from 'vue'

import { useAppStore } from '../stores/app'

const app = useAppStore()
const rows = computed(() => {
  const info = app.info
  return [
    { label: '窗口标题', value: info?.title ?? '—' },
    { label: '版本', value: info?.version ?? '—' },
    { label: '后端连通（invoke ping）', value: app.ready ? 'pong' : '未连通' },
    { label: '项目根（paths::base_dir）', value: info?.baseDir ?? '—' },
    { label: '数据目录（paths::data_dir）', value: info?.dataDir ?? '—' },
    { label: '日志目录（paths::logs_dir）', value: info?.logsDir ?? '—' },
    { label: '备份目录（paths::backups_dir）', value: info?.backupsDir ?? '—' }
  ]
})
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <strong>自检 / 关于</strong>
      <span class="sep" />
      <span class="hint">迁移阶段 0：骨架可运行</span>
      <span class="fill" />
      <button @click="app.openDataDir()">打开数据目录</button>
    </div>
    <div class="body scroll">
      <div class="panel card">
        <div v-for="row in rows" :key="row.label" class="row-item">
          <span class="label">{{ row.label }}</span>
          <span class="value mono selectable">{{ row.value }}</span>
        </div>
      </div>
      <p class="hint">
        数据目录布局与旧版完全兼容（迁移文档 §4）：配置在 <code>carre/config/</code>，内容在
        <code>carre/data/</code>，全部由 <code>carre-core::paths</code> 解析。
      </p>
    </div>
  </div>
</template>

<style scoped>
.view {
  display: flex;
  flex-direction: column;
  height: 100%;
}

.body {
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.card {
  padding: 4px 0;
}

.row-item {
  display: flex;
  gap: 12px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--border);
}

.row-item:last-child {
  border-bottom: none;
}

.label {
  width: 210px;
  flex: none;
  color: var(--muted);
}

.value {
  flex: 1;
  word-break: break-all;
}

.fill {
  flex: 1;
}
</style>
