<script setup lang="ts">
/**
 * 清理页：孤儿图片 + 图片回收站。
 *
 * 两块放一起是因为它们是同一件事的两头（扫出来 → 移入回收站 → 挂回 / 彻底删），
 * 用户不会只做一半。
 *
 * 还有一个理由：回收站的缩略图是 blob URL，创建和回收必须成对（§1.5）。放在这里，
 * 卸载时整表回收；从前它挂在设置页上，设置页换标签页并不会卸载，那张表就一直躺着 ——
 * 现在进出「清理」页就会走一次回收。
 */
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { Delete, Refresh } from '@element-plus/icons-vue'

import {
  scanOrphans,
  trashAllOrphans,
  trashOrphan,
  type OrphanRow
} from '../../api/maintenance'
import {
  imageTrash,
  purgeTrashedImage,
  restoreTrashedImage,
  thumbBytes,
  type TrashRow
} from '../../api/image'
import { imageHistoryUsage } from '../../api/imageHistory'
import { useAppStore } from '../../stores/app'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { isCancelled } from '../../api/jobs'
import { runJob } from '../../composables/useJob'
import { makeBlobUrl, releaseBlobUrls } from '../../ui/blobUrl'
import SettingGroup from './SettingGroup.vue'

const app = useAppStore()

const orphans = ref<OrphanRow[]>([])
const trash = ref<TrashRow[]>([])
const thumbs = ref<Record<string, string>>({})
const historyUsage = ref('')
const busy = ref(false)

onBeforeUnmount(() => releaseBlobUrls(thumbs.value))

async function reloadTrash() {
  trash.value = await imageTrash().catch(() => [])
  for (const item of trash.value) {
    if (thumbs.value[item.file] !== undefined) continue
    try {
      const bytes = await thumbBytes(item.path)
      thumbs.value[item.file] = makeBlobUrl(bytes)
    } catch {
      // 缩略图生成失败只是没预览，不影响挂回 / 删除
      thumbs.value[item.file] = ''
    }
  }
}

onMounted(async () => {
  await reloadTrash()
  historyUsage.value = await imageHistoryUsage().catch(() => '')
})

async function doScanOrphans() {
  busy.value = true
  try {
    orphans.value = await runJob('scan', '正在扫描未使用的图片…', (id) => scanOrphans(id))
    app.setStatus(`扫到 ${orphans.value.length} 个没人用的图片文件`)
  } catch (err) {
    if (!isCancelled(err)) toastError(err, '扫描失败')
  } finally {
    busy.value = false
  }
}

async function doTrashOrphan(row: OrphanRow) {
  try {
    await trashOrphan(row.path)
    orphans.value = orphans.value.filter((item) => item.path !== row.path)
    toastOk(`已移入回收站：${row.rel}`)
  } catch (err) {
    toastError(err, '移入回收站失败')
  }
}

async function doTrashAll() {
  const ok = await confirmAction(`把 ${orphans.value.length} 个孤儿图片全部移入回收站？`, {
    title: '清理孤儿图片',
    danger: true,
    confirmText: '全部移入'
  })
  if (!ok) return
  busy.value = true
  try {
    const [count, bytes] = await trashAllOrphans()
    orphans.value = []
    toastOk(`已移入回收站 ${count} 个文件（${(bytes / 1024 / 1024).toFixed(1)} MB）`)
  } catch (err) {
    toastError(err, '清理失败')
  } finally {
    busy.value = false
  }
}

async function doRestoreImage(row: TrashRow) {
  try {
    await restoreTrashedImage(row.file)
    await reloadTrash()
    toastOk(`已挂回：${row.code} · ${row.slot}`)
  } catch (err) {
    toastError(err, '挂回失败')
  }
}

async function doPurgeImage(row: TrashRow) {
  const ok = await confirmAction(`彻底删除「${row.original}」？不可恢复。`, {
    title: '彻底删除',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  try {
    await purgeTrashedImage(row.file)
    await reloadTrash()
    toastOk('已彻底删除')
  } catch (err) {
    toastError(err, '删除失败')
  }
}
</script>

<template>
  <SettingGroup
    title="孤儿图片"
    desc="没有被任何页面引用的图片文件（删条目、换版本之后留下的）。清掉不影响现有数据。"
  >
    <template #actions>
      <el-button size="small" :icon="Refresh" :loading="busy" @click="doScanOrphans">
        扫描
      </el-button>
      <el-button
        size="small"
        type="danger"
        plain
        :disabled="busy || orphans.length === 0"
        @click="doTrashAll"
      >
        全部移入回收站
      </el-button>
    </template>
    <el-table :data="orphans" size="small" height="260" empty-text="还没扫（或没有孤儿）">
      <el-table-column prop="rel" label="文件" min-width="320" />
      <el-table-column prop="sizeText" label="大小" width="100" />
      <el-table-column width="120" align="right">
        <template #default="{ row }">
          <el-button size="small" @click="doTrashOrphan(row)">移入回收站</el-button>
        </template>
      </el-table-column>
    </el-table>
    <template #foot>
      先扫描再清理：扫出来的都是当前没被引用的，误删也能从下面的回收站挂回去。
    </template>
  </SettingGroup>

  <SettingGroup title="图片回收站" desc="摘图 / 换图时留下的旧图，可以挂回去；彻底删除后不可恢复。">
    <template #actions>
      <span class="hint">图片编辑历史占用：{{ historyUsage || '—' }}</span>
      <el-button size="small" :icon="Refresh" @click="reloadTrash">刷新</el-button>
    </template>
    <div class="trash scroll">
      <div v-for="row in trash" :key="row.file" class="trash-item">
        <el-image
          v-if="thumbs[row.file]"
          :src="thumbs[row.file]"
          fit="contain"
          class="trash-img"
          :preview-src-list="[thumbs[row.file]]"
          preview-teleported
        />
        <div v-else class="thumb-empty hint">无预览</div>
        <div class="trash-info">
          <span class="mono">{{ row.code }} · {{ row.slot }}</span>
          <span class="hint">{{ row.original }}</span>
          <span class="hint">{{ row.sizeText }} · {{ row.time }}</span>
        </div>
        <div class="trash-actions">
          <el-button size="small" :disabled="!row.canRestore" @click="doRestoreImage(row)">
            挂回
          </el-button>
          <el-button size="small" type="danger" plain :icon="Delete" @click="doPurgeImage(row)">
            彻底删
          </el-button>
        </div>
      </div>
      <el-empty v-if="trash.length === 0" description="回收站是空的" :image-size="60" />
    </div>
  </SettingGroup>
</template>

<style scoped>
.trash {
  max-height: 340px;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 6px 0;
}

.trash-item {
  display: flex;
  align-items: center;
  gap: 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: 6px;
}

.trash-img {
  width: 56px;
  height: 56px;
  background: var(--color-surface);
  border: 1px solid var(--border);
}

.thumb-empty {
  width: 56px;
  height: 56px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 1px dashed var(--border);
  font-size: var(--font-size-2xs);
}

.trash-info {
  display: flex;
  flex-direction: column;
  gap: 1px;
  font-size: var(--font-size-xs);
  flex: 1;
  min-width: 0;
}

.trash-actions {
  display: flex;
  gap: 6px;
}
</style>
