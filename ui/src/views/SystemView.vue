<script setup lang="ts">
/** 自检 / 关于（阶段 0 的连通性自检保留在这里）。 */
import { computed } from 'vue'
import { FolderOpened, Refresh } from '@element-plus/icons-vue'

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
      <el-button :icon="FolderOpened" @click="app.openDataDir()">打开数据目录</el-button>
      <el-button :icon="Refresh" @click="app.boot()">重新连接</el-button>
      <span class="fill" />
      <span class="hint">F1 看快捷键</span>
    </div>

    <div class="body scroll">
      <el-card shadow="never">
        <el-descriptions :column="1" border size="small">
          <el-descriptions-item v-for="row in rows" :key="row.label" :label="row.label">
            <span class="mono selectable">{{ row.value }}</span>
          </el-descriptions-item>
        </el-descriptions>
      </el-card>

      <el-alert type="info" :closable="false" show-icon>
        数据目录布局与旧版完全兼容（迁移文档 §4）：配置在 <code>carre/config/</code>，内容在
        <code>carre/data/</code>，全部由 <code>carre-core::paths</code> 解析。
      </el-alert>
    </div>
  </div>
</template>

<style scoped>
.body {
  flex: 1;
  padding: 10px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  overflow: auto;
}

code {
  font-family: var(--font-mono);
  font-size: 11.5px;
}

.fill {
  flex: 1;
}
</style>
