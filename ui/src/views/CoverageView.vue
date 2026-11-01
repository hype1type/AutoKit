<script setup lang="ts">
/**
 * 挂图进度（旧版 TOOL_COVERAGE）：三栏覆盖率 + 分组进度卡片。
 *
 * 统计口径全在 core（`standards::coverage_of_effective`）：同一个编号在
 * 「标准件 / 技术条件 / 规格」三栏里各自算不算有图，含同组借用。
 */
import { computed, onMounted, ref } from 'vue'
import { Refresh, Upload } from '@element-plus/icons-vue'
import { save as saveDialog } from '@tauri-apps/plugin-dialog'

import { coverageBoard, exportMissingList, type CoverageBoard } from '../api/parser'
import { clearGroup, mergeGroup, splitGroup } from '../api/catalogGroup'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { matchesQuery, parseQuery } from '../ui/query'

const app = useAppStore()
const board = ref<CoverageBoard | null>(null)
const loading = ref(false)
const onlyMissing = ref(false)
const keyword = ref('')

const groups = computed(() => {
  const list = board.value?.groups ?? []
  // 空格 = 且，中文逗号 = 或（和目录/全库搜索同一套规则）
  const query = parseQuery(keyword.value)
  return list.filter((group) => {
    if (onlyMissing.value && group.missing === 0) return false
    if (query.length === 0) return true
    return matchesQuery(`${group.title} ${group.codes.join(' ')}`, query)
  })
})

const percent = (have: number, total: number) => (total === 0 ? 0 : Math.round((have / total) * 100))

async function reload() {
  loading.value = true
  try {
    board.value = await coverageBoard()
    app.setStatus(
      `挂图进度：${board.value.any}/${board.value.total} 条至少有图（${Math.round(board.value.ratio * 100)}%）`,
      'ok'
    )
  } catch (err) {
    toastError(err, '读取挂图进度失败')
  } finally {
    loading.value = false
  }
}

/** 导出缺图清单（旧版 coverage.rs 的「导出缺图清单」）。 */
async function doExportMissing() {
  try {
    const path = await saveDialog({
      defaultPath: '缺图清单.txt',
      filters: [{ name: '文本文件', extensions: ['txt'] }]
    })
    if (!path) return
    const count = await exportMissingList(path)
    toastOk(`已导出 ${count} 条缺图清单：${path}`)
  } catch (err) {
    toastError(err, '导出缺图清单失败')
  }
}

/** 看板里直接改组（旧版 coverage_group_actions）。 */
async function groupAction(codes: string[], kind: 'merge' | 'split' | 'auto') {
  if (codes.length === 0) return
  const label = kind === 'merge' ? '并成一组' : kind === 'split' ? '各自独立' : '恢复自动分组'
  const ok = await confirmAction(`对 ${codes.length} 个编号「${label}」？`, {
    title: label,
    confirmText: label
  })
  if (!ok) return
  try {
    if (kind === 'merge') await mergeGroup(codes)
    else if (kind === 'split') await splitGroup(codes)
    else await clearGroup(codes)
    await reload()
    toastOk(`已${label}：${codes.join('、')}`)
  } catch (err) {
    toastError(err, `${label}失败`)
  }
}

onMounted(() => void reload())
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <el-button :icon="Refresh" :loading="loading" @click="reload">刷新</el-button>
      <el-input
        v-model="keyword"
        size="small"
        placeholder="按编号 / 名称筛分组（空格=且，中文逗号=或）"
        clearable
        class="search"
      />
      <el-checkbox v-model="onlyMissing">只看有缺口的组</el-checkbox>
      <el-button :icon="Upload" @click="doExportMissing">导出缺图清单</el-button>
      <span class="fill" />
      <span class="hint">{{ groups.length }} 个分组</span>
    </div>

    <el-skeleton v-if="!board" :rows="4" animated class="pad" />
    <div v-else class="content scroll">
      <el-card shadow="never" class="summary">
        <div class="stats">
          <div class="stat">
            <span class="num">{{ board.total }}</span>
            <span class="label">目录编号</span>
          </div>
          <div class="stat">
            <span class="num ok">{{ board.any }}</span>
            <span class="label">至少有一张图</span>
          </div>
          <div class="stat">
            <span class="num warn">{{ board.missing }}</span>
            <span class="label">一张都没有</span>
          </div>
          <div class="stat">
            <span class="num">{{ Math.round(board.ratio * 100) }}%</span>
            <span class="label">三栏完成度</span>
          </div>
        </div>
        <div class="slots">
          <div v-for="(slot, i) in board.slotNames" :key="slot" class="slot">
            <span class="slot-name">{{ slot }}</span>
            <el-progress
              :percentage="percent(board.slotHave[i], board.total)"
              :stroke-width="8"
              :show-text="false"
              class="bar"
            />
            <span class="slot-num mono">{{ board.slotHave[i] }} / {{ board.total }}</span>
          </div>
        </div>
      </el-card>

      <div class="grid">
        <el-card v-for="group in groups" :key="group.key" shadow="hover" class="card">
          <div class="card-head">
            <span class="key mono">P{{ group.page || '—' }}</span>
            <span class="title">{{ group.title }}</span>
            <span class="fill" />
            <el-tag v-if="group.missing > 0" size="small" type="warning" effect="plain">
              缺 {{ group.missing }}
            </el-tag>
            <el-tag v-else size="small" type="success" effect="plain">齐了</el-tag>
          </div>
          <div class="group-actions">
            <el-button
              size="small"
              text
              :disabled="group.codes.length < 2"
              @click="groupAction(group.codes, 'merge')"
            >
              并成一组
            </el-button>
            <el-button size="small" text @click="groupAction(group.codes, 'split')">
              各自独立
            </el-button>
            <el-button size="small" text @click="groupAction(group.codes, 'auto')">
              恢复自动
            </el-button>
          </div>
          <div class="codes mono">
            {{ group.codes.slice(0, 6).join(' ') }}{{ group.codes.length > 6 ? ' …' : '' }}
          </div>
          <div class="slots compact">
            <div v-for="(slot, i) in board.slotNames" :key="slot" class="slot">
              <span class="slot-name">{{ slot }}</span>
              <el-progress
                :percentage="percent(group.slotHave[i], group.total)"
                :stroke-width="6"
                :show-text="false"
                class="bar"
              />
              <span class="slot-num mono">{{ group.slotHave[i] }}/{{ group.total }}</span>
            </div>
          </div>
        </el-card>
      </div>
      <el-empty v-if="groups.length === 0" description="没有符合条件的分组" :image-size="70" />
    </div>
  </div>
</template>

<style scoped>
.search {
  width: 220px;
}

.pad {
  padding: 16px;
}

.content {
  flex: 1;
  padding: 10px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

/* 汇总卡片不能被下面的分组网格挤扁（flex 列里的 auto 项会 shrink 到 0） */
.summary {
  flex: none;
}

.summary :deep(.el-card__body) {
  display: flex;
  align-items: center;
  gap: 24px;
  flex-wrap: wrap;
  padding: 10px 14px;
}

.stats {
  display: flex;
  gap: 22px;
}

.stat {
  display: flex;
  flex-direction: column;
}

.stat .num {
  font-size: 20px;
  font-weight: 700;
  color: var(--accent-deep);
}

.stat .num.ok {
  color: var(--spec-ok);
}

.stat .num.warn {
  color: var(--card-warn);
}

.stat .label {
  font-size: 11px;
  color: var(--muted);
}

.slots {
  flex: 1;
  min-width: 260px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.slots.compact {
  gap: 3px;
  min-width: 0;
}

.slot {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 11px;
}

.slot-name {
  width: 56px;
  flex: none;
  color: var(--muted);
}

.bar {
  flex: 1;
}

.slot-num {
  width: 74px;
  flex: none;
  text-align: right;
  color: var(--muted);
}

.grid {
  flex: none;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(310px, 1fr));
  gap: 8px;
}

.card :deep(.el-card__body) {
  padding: 8px 10px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.group-actions {
  display: flex;
  gap: 2px;
  margin: -4px 0 2px;
}

.group-actions :deep(.el-button) {
  font-size: 11px;
  padding: 0 4px;
  color: var(--muted);
}

.group-actions :deep(.el-button:not(:disabled):hover) {
  color: var(--accent-deep);
}

.card-head {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
}

.key {
  color: var(--hint-text);
  font-size: 11px;
}

.title {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.codes {
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.fill {
  flex: 1;
}
</style>
