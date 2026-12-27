<script setup lang="ts">
/** 双端同步 · 同步前备份与恢复卡片：只展示，状态与动作都在 SyncPane。 */
import { FolderOpened, Refresh } from '@element-plus/icons-vue'

import type { BackupRow } from '../../api/maintenance'
import SettingGroup from './SettingGroup.vue'

defineProps<{
  backups: BackupRow[]
  backupBusy: boolean
  canReveal: boolean
}>()

const emit = defineEmits<{
  (e: 'reveal'): void
  (e: 'refresh'): void
  (e: 'backup'): void
  (e: 'restore', row: BackupRow): void
  (e: 'delete', row: BackupRow): void
}>()
</script>

<template>
  <SettingGroup
    title="同步前备份与恢复"
    desc="每次同步或还原前都会自动做一次整库备份，出问题可在这里回退；不再重复备份汽车标准件图片（约 300 MB）。"
  >
    <template #icon>
      <svg viewBox="0 0 16 16">
        <path d="M3 3.5h7.2L13 6.3v6.2c0 .6-.5 1.1-1.1 1.1H4.1c-.6 0-1.1-.5-1.1-1.1V4.6c0-.6.5-1.1 1.1-1.1Z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" />
        <path d="M5 8.5h6M5 10.8h4M9.8 3.8v2.4h2.4" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" />
      </svg>
    </template>
    <template #actions>
      <el-button v-if="canReveal" size="small" :icon="FolderOpened" @click="emit('reveal')">打开目录</el-button>
      <el-button size="small" :icon="Refresh" :loading="backupBusy" @click="emit('refresh')">刷新</el-button>
      <el-button size="small" type="primary" plain :loading="backupBusy" @click="emit('backup')">
        立即备份
      </el-button>
    </template>

    <div v-if="backups.length" class="backup-list">
      <div v-for="row in backups" :key="row.name" class="backup-item">
        <div class="backup-main">
          <b>{{ row.name }}</b>
          <small>{{ row.summary }}</small>
        </div>
        <div class="backup-actions">
          <el-button size="small" plain :disabled="backupBusy" @click="emit('restore', row)">还原</el-button>
          <el-button size="small" plain type="danger" :disabled="backupBusy" @click="emit('delete', row)">删除</el-button>
        </div>
      </div>
    </div>
    <div v-else class="backup-empty">暂无备份。点击右上角「立即备份」，或执行一次同步后会自动生成「同步前」备份。</div>

    <template #foot>
      备份保存在数据目录下的 <code>carre/backups/</code>，还原前会自动再做一次安全备份；「删除」会彻底移走这份备份（不影响当前数据）。
    </template>
  </SettingGroup>
</template>

<style scoped>
.backup-list {
  display: flex;
  flex-direction: column;
  max-height: 340px;
  overflow: auto;
}
.backup-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 16px;
}
.backup-item + .backup-item {
  border-top: 1px solid var(--color-border-subtle);
}
.backup-actions {
  display: flex;
  flex: none;
  gap: 6px;
}
.backup-main {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}
.backup-main b {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-medium);
  color: var(--color-text);
  word-break: break-all;
}
.backup-main small {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}
.backup-empty {
  padding: 14px 16px;
  font-size: var(--font-size-sm);
  line-height: 1.65;
  color: var(--color-text-muted);
}
</style>