<script setup lang="ts">
/**
 * 回收站内容（旧版 history/trash.rs 的 4 个页签）：图片 / 页面 / 模板 / 条目。
 *
 * 抽成组件是为了两处复用：侧栏的**全局回收站**页，以及（历史遗留的）弹窗形态。
 * 逻辑只有一份，别在两个地方各写一遍还原 / 清空。
 */
import { ref, onMounted } from 'vue'
import { Delete, Refresh, RefreshLeft } from '@element-plus/icons-vue'

import { imageTrash, purgeTrashedImage, restoreTrashedImage, type TrashRow } from '../../api/image'
import {
  entryTrash,
  purgeEntryTrash,
  restoreEntry,
  type EntryTrashRow
} from '../../api/pages'
import {
  historyTrash,
  purgeAllHistoryTrash,
  purgeHistoryTrash,
  restoreHistoryTrash,
  type HistoryTrashRow
} from '../../api/parser'
import {
  orphanTrash,
  pageTrash,
  purgeAllPageTrash,
  purgeAllTemplateTrash,
  purgeOrphanTrash,
  purgePageTrash,
  purgeTemplateTrash,
  restoreOrphanTrash,
  restorePageTrash,
  restoreTemplateTrash,
  templateTrash,
  type OrphanTrashRow,
  type TrashFileRow
} from '../../api/maintenance'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'

type Tab = 'images' | 'pages' | 'templates' | 'entries' | 'history'

const emit = defineEmits<{ (e: 'changed'): void }>()

const tab = ref<Tab>('images')
const loading = ref(false)
const images = ref<TrashRow[]>([])
const pages = ref<TrashFileRow[]>([])
const templates = ref<TrashFileRow[]>([])
const entries = ref<EntryTrashRow[]>([])
const historyRows = ref<HistoryTrashRow[]>([])
/** 孤儿图片（清理面板挪进 `images/.trash` / `media/.trash` 的那种）。 */
const orphans = ref<OrphanTrashRow[]>([])

const TABS: { id: Tab; label: string; count: () => number }[] = [
  { id: 'images', label: '图片', count: () => images.value.length + orphans.value.length },
  { id: 'pages', label: '页面', count: () => pages.value.length },
  { id: 'templates', label: '模板', count: () => templates.value.length },
  { id: 'entries', label: '条目', count: () => entries.value.length },
  { id: 'history', label: '解析历史', count: () => historyRows.value.length }
]

async function reload() {
  loading.value = true
  try {
    const [img, orph, pg, tpl, ent, hist] = await Promise.all([
      imageTrash().catch(() => []),
      orphanTrash().catch(() => []),
      pageTrash().catch(() => []),
      templateTrash().catch(() => []),
      entryTrash().catch(() => []),
      historyTrash().catch(() => [])
    ])
    images.value = img
    orphans.value = orph
    pages.value = pg
    templates.value = tpl
    entries.value = ent
    historyRows.value = hist
  } catch (err) {
    toastError(err, '读取回收站失败')
  } finally {
    loading.value = false
  }
}

async function restoreImage(row: TrashRow) {
  try {
    await restoreTrashedImage(row.file)
    await reload()
    emit('changed')
    toastOk(`已挂回：${row.code} · ${row.slot}`)
  } catch (err) {
    toastError(err, '挂回失败')
  }
}

async function purgeImage(row: TrashRow) {
  const ok = await confirmAction(`彻底删除「${row.original}」？不可恢复。`, {
    title: '彻底删除',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  try {
    await purgeTrashedImage(row.file)
    await reload()
    toastOk('已彻底删除')
  } catch (err) {
    toastError(err, '删除失败')
  }
}

async function restoreFile(kind: 'pages' | 'templates', row: TrashFileRow) {
  try {
    const text =
      kind === 'pages' ? await restorePageTrash(row.path) : await restoreTemplateTrash(row.path)
    await reload()
    emit('changed')
    toastOk(`已还原：${text}`)
  } catch (err) {
    toastError(err, '还原失败')
  }
}

async function purgeFile(kind: 'pages' | 'templates', row: TrashFileRow) {
  const ok = await confirmAction(`彻底删除「${row.name}」？不可恢复。`, {
    title: '彻底删除',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  try {
    if (kind === 'pages') await purgePageTrash(row.path)
    else await purgeTemplateTrash(row.path)
    await reload()
    toastOk('已彻底删除')
  } catch (err) {
    toastError(err, '删除失败')
  }
}

async function restoreEntryRow(row: EntryTrashRow) {
  try {
    const text = await restoreEntry(row.file)
    await reload()
    emit('changed')
    toastOk(`已还原条目：${text}`)
  } catch (err) {
    toastError(err, '还原条目失败')
  }
}

async function restoreOrphanRow(row: OrphanTrashRow) {
  try {
    const landed = await restoreOrphanTrash(row.file)
    await reload()
    emit('changed')
    toastOk(`已还原：${landed}`)
  } catch (err) {
    toastError(err, '还原失败')
  }
}

async function purgeOrphanRow(row: OrphanTrashRow) {
  const ok = await confirmAction(`彻底删除「${row.name}」？不可恢复。`, {
    title: '彻底删除',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  try {
    await purgeOrphanTrash(row.file)
    await reload()
    toastOk('已彻底删除')
  } catch (err) {
    toastError(err, '删除失败')
  }
}

async function restoreHistoryRow(row: HistoryTrashRow) {  try {
    await restoreHistoryTrash(row.code)
    await reload()
    emit('changed')
    toastOk(`已还原历史记录：${row.code}（${row.count} 次）`)
  } catch (err) {
    toastError(err, '还原历史记录失败')
  }
}

async function purgeHistoryRow(row: HistoryTrashRow) {
  const ok = await confirmAction(`彻底删除历史记录「${row.code}」？不可恢复。`, {
    title: '彻底删除',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  try {
    await purgeHistoryTrash(row.code)
    await reload()
    toastOk('已彻底删除')
  } catch (err) {
    toastError(err, '删除失败')
  }
}

async function emptyTab() {
  const labels: Record<Tab, string> = {
    images: '全部图片',
    pages: '全部页面',
    templates: '全部模板',
    entries: '全部条目',
    history: '全部解析历史'
  }
  const ok = await confirmAction(`清空${labels[tab.value]}？不可恢复。`, {
    title: '清空回收站',
    danger: true,
    confirmText: '清空'
  })
  if (!ok) return
  try {
    if (tab.value === 'images') {
      for (const row of images.value) await purgeTrashedImage(row.file)
      for (const row of orphans.value) await purgeOrphanTrash(row.file)
    } else if (tab.value === 'pages') {
      await purgeAllPageTrash()
    } else if (tab.value === 'templates') {
      await purgeAllTemplateTrash()
    } else if (tab.value === 'entries') {
      await purgeEntryTrash()
    } else {
      await purgeAllHistoryTrash()
    }
    toastOk('已清空这一栏')
  } catch (err) {
    // 删了一半也会走到这里（文件被占用），列表照样得刷 ——
    // 否则用户看到"失败"却仍是一堆已经不在的条目
    toastError(err, '清空失败')
  } finally {
    await reload()
    emit('changed')
  }
}

onMounted(() => void reload())
defineExpose({ reload })
</script>

<template>
  <div class="trash">
    <div class="bar">
      <el-radio-group v-model="tab" size="small">
        <el-radio-button v-for="item in TABS" :key="item.id" :value="item.id">
          {{ item.label }} {{ item.count() }}
        </el-radio-button>
      </el-radio-group>
      <span class="hint">还原会放回原来的位置；「清空这一栏」不可恢复</span>
      <span class="fill" />
      <el-button size="small" :icon="Refresh" :loading="loading" @click="reload">刷新</el-button>
      <el-button size="small" type="danger" plain @click="emptyTab">清空这一栏</el-button>
    </div>

    <div class="body scroll">
      <!-- 图片：挂图移除的（能「挂回」）+ 清理面板挪进来的孤儿图（放回原处） -->
      <template v-if="tab === 'images'">
        <div v-for="row in images" :key="row.file" class="row">
          <span class="mono main">{{ row.code }} · {{ row.slot }}</span>
          <span class="hint">{{ row.original }}</span>
          <span class="hint">{{ row.sizeText }} · {{ row.time }}</span>
          <span class="fill" />
          <el-button size="small" :icon="RefreshLeft" :disabled="!row.canRestore" @click="restoreImage(row)">
            挂回
          </el-button>
          <el-button size="small" text type="danger" :icon="Delete" @click="purgeImage(row)" />
        </div>
        <div v-for="row in orphans" :key="row.file" class="row">
          <span class="main">孤儿图片</span>
          <span class="hint mono">{{ row.name }}</span>
          <span class="hint" :title="row.original || row.file">
            {{ row.original ? `原在 ${row.original}` : '原位置未知' }}
          </span>
          <span class="hint">{{ row.sizeText }}<template v-if="row.at"> · {{ row.at }}</template></span>
          <span class="fill" />
          <el-button size="small" :icon="RefreshLeft" @click="restoreOrphanRow(row)">还原</el-button>
          <el-button size="small" text type="danger" :icon="Delete" @click="purgeOrphanRow(row)" />
        </div>
        <el-empty
          v-if="images.length === 0 && orphans.length === 0"
          description="图片回收站是空的"
          :image-size="60"
        />
      </template>

      <!-- 页面 -->
      <template v-else-if="tab === 'pages'">
        <div v-for="row in pages" :key="row.path" class="row">
          <span class="mono main">{{ row.name }}</span>
          <span class="hint">{{ row.note }}</span>
          <span class="hint">{{ row.sizeText }} · {{ row.time }}</span>
          <span class="fill" />
          <el-button size="small" :icon="RefreshLeft" @click="restoreFile('pages', row)">还原</el-button>
          <el-button size="small" text type="danger" :icon="Delete" @click="purgeFile('pages', row)" />
        </div>
        <el-empty v-if="pages.length === 0" description="页面回收站是空的" :image-size="60" />
      </template>

      <!-- 模板 -->
      <template v-else-if="tab === 'templates'">
        <div v-for="row in templates" :key="row.path" class="row">
          <span class="mono main">{{ row.name }}</span>
          <span class="hint">{{ row.note }}</span>
          <span class="hint">{{ row.sizeText }} · {{ row.time }}</span>
          <span class="fill" />
          <el-button size="small" :icon="RefreshLeft" @click="restoreFile('templates', row)">还原</el-button>
          <el-button size="small" text type="danger" :icon="Delete" @click="purgeFile('templates', row)" />
        </div>
        <el-empty v-if="templates.length === 0" description="模板回收站是空的" :image-size="60" />
      </template>

      <!-- 条目 -->
      <template v-else-if="tab === 'entries'">
        <div v-for="row in entries" :key="row.path" class="row">
          <span class="mono main">{{ row.file }}</span>
          <span class="hint">{{ row.note }}</span>
          <span class="hint">{{ row.sizeText }} · {{ row.time }}</span>
          <span class="fill" />
          <el-button size="small" :icon="RefreshLeft" @click="restoreEntryRow(row)">还原</el-button>
        </div>
        <el-empty v-if="entries.length === 0" description="条目回收站是空的" :image-size="60" />
      </template>

      <!-- 解析历史 -->
      <template v-else>
        <div v-for="row in historyRows" :key="row.code" class="row">
          <span class="mono main">{{ row.code }}</span>
          <span class="hint">{{ row.count }} 次 · 首次 {{ row.first || '—' }}</span>
          <span class="hint">删于 {{ row.at }}</span>
          <span class="fill" />
          <el-button size="small" :icon="RefreshLeft" @click="restoreHistoryRow(row)">还原</el-button>
          <el-button size="small" text type="danger" :icon="Delete" @click="purgeHistoryRow(row)" />
        </div>
        <el-empty v-if="historyRows.length === 0" description="解析历史回收站是空的" :image-size="60" />
      </template>
    </div>
  </div>
</template>

<style scoped>
.trash {
  display: flex;
  flex-direction: column;
  min-height: 0;
  flex: 1;
  gap: 8px;
}

.bar {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  row-gap: 4px;
}

.body {
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 5px 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--sheet-bg);
  font-size: 12px;
}

.main {
  flex: none;
  min-width: 150px;
  color: var(--accent-deep);
  font-weight: 600;
}

.fill {
  flex: 1;
}
</style>
