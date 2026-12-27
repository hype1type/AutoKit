<script setup lang="ts">
/**
 * 设置里的「清空数据」：危险操作，点击先弹确认框。
 *
 * 清空前由后端把整份 `carre/data/` 挪进一份备份（移动即备份），再建空库；
 * 清空后重新 boot 一次，让页面清单、电气项目、目录/规格快照全部回到新库状态。
 */
import { ref } from 'vue'
import { Delete } from '@element-plus/icons-vue'

import { clearData } from '../../api/maintenance'
import { runJob } from '../../composables/useJob'
import { useAppStore } from '../../stores/app'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'

const props = withDefaults(defineProps<{ canRestore?: boolean }>(), { canRestore: true })
const emit = defineEmits<{ cleared: [] }>()
const app = useAppStore()
const busy = ref(false)

async function onClear() {
  const backupHint = props.canRestore
    ? '清空前会自动把旧数据整份移入备份，之后可在「备份与还原」里一键恢复。'
    : '清空前会自动把旧数据整份移入备份目录，不会直接删除。'
  const ok = await confirmAction(
    `将清空当前全部业务数据：\n· 数据页与模板\n· 线束项目、器件与图纸\n· 标准件库修改、电器件库、代号册\n· 规格图片、检查表、脚本与宏\n\n保留：注册信息、界面设置、标准件基础对照表。\n${backupHint}`,
    { title: '清空数据', danger: true, confirmText: '确认清空', preformatted: true }
  )
  if (!ok) return
  busy.value = true
  try {
    const result = await runJob('clear', '正在清空数据并生成备份…', (id) => clearData(id))
    await app.boot()
    emit('cleared')
    const tail = result.stoppedSharing ? '；局域网共享已停止' : ''
    toastOk(`已清空数据，旧数据已备份为 ${result.backupName}${tail}`)
  } catch (err) {
    toastError(err, '清空数据失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <SettingGroup
    title="清空数据"
    desc="清空全部业务数据并重建空白数据库；旧数据会先整份移入备份，不会直接删除。"
  >
    <template #icon>
      <svg viewBox="0 0 16 16">
        <path
          d="M2.8 4.6h10.4M6 4.6V3.2h4v1.4M4.3 4.6l.5 8.2h6.4l.5-8.2M6.7 7v3.4M9.3 7v3.4"
          fill="none"
          stroke="currentColor"
          stroke-width="1.35"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
    </template>
    <SettingRow
      label="清空全部业务数据"
      desc="清空页面、模板、线束项目、器件、代号册、规格图片、检查表、脚本与宏；保留注册信息、界面设置和标准件基础对照表。"
    >
      <el-button type="danger" plain :icon="Delete" :loading="busy" @click="onClear">
        清空数据
      </el-button>
    </SettingRow>
    <template #foot>
      {{ props.canRestore
        ? '清空前会自动备份到 carre/backups/清空数据前-<时间>/，可在「备份与还原」中还原。'
        : '清空前会自动备份到 carre/backups/清空数据前-<时间>/。' }}
    </template>
  </SettingGroup>
</template>