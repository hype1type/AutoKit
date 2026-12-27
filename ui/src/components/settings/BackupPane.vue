<script setup lang="ts">
/**
 * 设置里的「备份与还原」页签：整库备份列表、立即备份、还原，以及清空数据入口。
 *
 * 抽成独立组件是为了让 `SettingsView.vue` 不再继续膨胀（它有 900 行软上限）；
 * 备份/还原/清空都是重活，统一走 `runJob` 进度条。
 */
import { onMounted, ref } from 'vue'
import { FolderOpened } from '@element-plus/icons-vue'

import {
  deleteBackup,
  listBackups,
  makeBackup,
  openDir,
  restoreBackup,
  type BackupRow
} from '../../api/maintenance'
import { isCancelled } from '../../api/jobs'
import { runJob } from '../../composables/useJob'
import { useAppStore } from '../../stores/app'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import ClearDataGroup from './ClearDataGroup.vue'
import SettingGroup from './SettingGroup.vue'

defineProps<{ folderReveal: boolean }>()
const emit = defineEmits<{ restored: [] }>()
const app = useAppStore()

const backups = ref<BackupRow[]>([])
const busy = ref(false)

async function reloadBackups() {
  backups.value = await listBackups().catch(() => [])
}

async function doBackup() {
  busy.value = true
  try {
    const row = await runJob('backup', '正在备份整库…', (id) => makeBackup(id, '手动'))
    await reloadBackups()
    toastOk(`备份完成：${row.name}（${row.summary}）`)
  } catch (err) {
    if (!isCancelled(err)) toastError(err, '备份失败')
  } finally {
    busy.value = false
  }
}

async function doRestore(row: BackupRow) {
  const ok = await confirmAction(
    `还原备份「${row.name}」？\n\n当前的数据会被备份内容覆盖（建议先做一次新备份）。`,
    { title: '还原备份', danger: true, confirmText: '还原' }
  )
  if (!ok) return
  busy.value = true
  try {
    const result = await runJob('restore', '正在还原…', (id) => restoreBackup(row.name, id))
    await app.boot()
    await reloadBackups()
    emit('restored')
    toastOk(`已还原 ${result.files} 个文件 → ${result.dir}`)
  } catch (err) {
    if (isCancelled(err)) app.setStatus('已取消还原', 'info')
    else toastError(err, '还原失败')
  } finally {
    busy.value = false
  }
}

async function doDelete(row: BackupRow) {
  const ok = await confirmAction(
    `彻底删除备份「${row.name}」？\n\n删除后无法再用这份备份还原，但不会影响当前数据。`,
    { title: '删除备份', danger: true, confirmText: '删除备份' }
  )
  if (!ok) return
  busy.value = true
  try {
    await deleteBackup(row.name)
    await reloadBackups()
    toastOk(`已删除备份：${row.name}`)
  } catch (err) {
    toastError(err, '删除备份失败')
  } finally {
    busy.value = false
  }
}

onMounted(reloadBackups)
</script>

<template>
  <SettingGroup
    title="备份与还原"
    desc="备份数据目录（不含回收站与汽车标准件图片，约 300 MB）；还原会用备份内容合并覆盖当前数据。"
  >
    <template #icon>
      <svg viewBox="0 0 16 16">
        <path d="M3 5.2c0-1 2.2-1.8 5-1.8s5 .8 5 1.8-2.2 1.8-5 1.8-5-.8-5-1.8Z" fill="none" stroke="currentColor" stroke-width="1.35" />
        <path d="M3 5.2v5.4c0 1 2.2 1.8 5 1.8s5-.8 5-1.8V5.2M3 8c0 1 2.2 1.8 5 1.8s5-.8 5-1.8" fill="none" stroke="currentColor" stroke-width="1.35" />
      </svg>
    </template>
    <template #actions>
      <el-button v-if="folderReveal" size="small" :icon="FolderOpened" @click="openDir('backups')">打开备份目录</el-button>
      <el-button size="small" type="primary" :loading="busy" @click="doBackup">立即备份</el-button>
    </template>
    <el-table :data="backups" size="small" height="320" empty-text="还没有备份">
      <el-table-column prop="name" label="备份" min-width="200" />
      <el-table-column prop="summary" label="大小" width="160" />
      <el-table-column width="150" align="right">
        <template #default="{ row }">
          <el-button size="small" :disabled="busy" @click="doRestore(row)">还原</el-button>
          <el-button size="small" type="danger" plain :disabled="busy" @click="doDelete(row)">删除</el-button>
        </template>
      </el-table-column>
    </el-table>
    <template #foot>
      共 {{ backups.length }} 份，放在 <code>carre/backups/&lt;时间戳&gt;/</code>。
      还原前建议先做一次新备份。
    </template>
  </SettingGroup>

  <ClearDataGroup :can-restore="true" @cleared="reloadBackups" />
</template>