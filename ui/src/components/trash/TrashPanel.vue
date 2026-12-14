<script setup lang="ts">
/**
 * 回收站内容（线束 / 项目 / 图片 / 页面 / 模板 / 条目 / 解析历史 七栏）。
 *
 * 布局按「页签 + 表格」重排过：以前是一行行挤在一起的文本，字段没有列宽对齐、
 * 按钮贴在文字右侧，看久了很费眼。现在每栏是一张正经的表（列固定、hover 高亮、
 * 时间单独一列），图片那栏分「挂图移除 / 孤儿图片」两段。
 *
 * 前两栏（线束 / 项目）是后补的：删线束、删项目一直有，但东西进了 `.trash/`
 * 就只能在文件夹里手工捞 —— 现在和别的一样，能还原、能彻底删、能清空。
 *
 * 读盘与还原 / 删除 / 清空的收尾在 `composables/useTrashActions.ts`，这里只画。
 */
import { onMounted } from 'vue'
import { Delete, Refresh, RefreshLeft } from '@element-plus/icons-vue'

import { useTrashActions } from '../../composables/useTrashActions'

const emit = defineEmits<{ (e: 'changed'): void }>()

const {
  tab,
  loading,
  images,
  orphans,
  pages,
  templates,
  entries,
  historyRows,
  harnessRows,
  projectRows,
  projectLabel,
  TABS,
  currentCount,
  reload,
  restoreImage,
  purgeImage,
  restoreFile,
  purgeFile,
  restoreEntryRow,
  restoreOrphanRow,
  purgeOrphanRow,
  restoreHistoryRow,
  purgeHistoryRow,
  restoreHarnessRow,
  restoreProjectRow,
  purgeHarnessRow,
  purgeProjectRow,
  emptyTab
} = useTrashActions(() => emit('changed'))

const HINT = '还原会放回原来的位置；原编号已被占用时自动换号；「清空这一栏」不可恢复，需要先确认'

onMounted(() => void reload())
defineExpose({ reload })
</script>

<template>
  <div class="trash">
    <!-- 页签：胶囊 + 数量徽标 -->
    <div class="tabs">
      <button
        v-for="item in TABS"
        :key="item.id"
        class="tab"
        :class="{ on: tab === item.id, hollow: item.count() === 0 }"
        @click="tab = item.id"
      >
        <span>{{ item.label }}</span>
        <span class="badge">{{ item.count() }}</span>
      </button>
      <span class="fill" />
      <el-button size="small" :icon="Refresh" :loading="loading" @click="reload">刷新</el-button>
      <el-button size="small" type="danger" plain :disabled="currentCount === 0" @click="emptyTab">
        清空这一栏
      </el-button>
    </div>

    <div class="hint-line">{{ HINT }}</div>

    <div class="body">
      <!-- 线束：跨项目平铺，删掉的整目录快照 -->
      <template v-if="tab === 'harnesses'">
        <el-table v-if="harnessRows.length" :data="harnessRows" size="small">
          <el-table-column label="线束号" min-width="150" show-overflow-tooltip>
            <template #default="{ row }">
              <span class="mono strong">{{ row.code || '（未填代号）' }}</span>
              <span class="hint"> · {{ row.id }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="name" label="名称" min-width="180" show-overflow-tooltip />
          <el-table-column label="所属项目" min-width="200" show-overflow-tooltip>
            <template #default="{ row }">
              <span class="hint">{{ projectLabel(row.project) }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="sizeText" label="大小" width="90" align="right" />
          <el-table-column prop="time" label="删除时间" width="150" />
          <el-table-column label="" width="150" align="right">
            <template #default="{ row }">
              <el-button size="small" :icon="RefreshLeft" @click="restoreHarnessRow(row)">
                还原
              </el-button>
              <el-button
                size="small"
                text
                type="danger"
                :icon="Delete"
                title="彻底删除"
                @click="purgeHarnessRow(row)"
              />
            </template>
          </el-table-column>
        </el-table>
        <div v-else class="empty-line">没有删掉的线束</div>
      </template>

      <!-- 项目：整个目录（含它的线束、器件）一起进来 -->
      <template v-else-if="tab === 'projects'">
        <el-table v-if="projectRows.length" :data="projectRows" size="small">
          <el-table-column label="代号" min-width="130" show-overflow-tooltip>
            <template #default="{ row }">
              <span class="mono strong">{{ row.code || '（未填代号）' }}</span>
              <span class="hint"> · {{ row.id }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="name" label="名称" min-width="180" show-overflow-tooltip />
          <el-table-column label="线束" width="80" align="right">
            <template #default="{ row }">{{ row.harnesses }} 条</template>
          </el-table-column>
          <el-table-column prop="sizeText" label="大小" width="90" align="right" />
          <el-table-column prop="time" label="删除时间" width="150" />
          <el-table-column label="" width="150" align="right">
            <template #default="{ row }">
              <el-button size="small" :icon="RefreshLeft" @click="restoreProjectRow(row)">
                还原
              </el-button>
              <el-button
                size="small"
                text
                type="danger"
                :icon="Delete"
                title="彻底删除"
                @click="purgeProjectRow(row)"
              />
            </template>
          </el-table-column>
        </el-table>
        <div v-else class="empty-line">没有删掉的项目</div>
      </template>

      <!-- 图片：挂图移除的（能「挂回」）+ 清理面板挪进来的孤儿图（放回原处） -->
      <template v-else-if="tab === 'images'">
        <section class="group">
          <header>
            <span class="group-title">挂图移除</span>
            <span class="count">{{ images.length }}</span>
            <span class="hint">从槽位上摘下来、还能挂回去的图</span>
          </header>
          <el-table v-if="images.length" :data="images" size="small">
            <el-table-column label="编号 · 槽位" min-width="150">
              <template #default="{ row }">
                <span class="mono strong">{{ row.code }}</span>
                <span class="hint"> · {{ row.slot }}</span>
              </template>
            </el-table-column>
            <el-table-column prop="original" label="原文件名" min-width="200" show-overflow-tooltip />
            <el-table-column prop="sizeText" label="大小" width="90" align="right" />
            <el-table-column prop="time" label="移除时间" width="150" />
            <el-table-column label="" width="150" align="right">
              <template #default="{ row }">
                <el-button
                  size="small"
                  :icon="RefreshLeft"
                  :disabled="!row.canRestore"
                  @click="restoreImage(row)"
                >
                  挂回
                </el-button>
                <el-button
                  size="small"
                  text
                  type="danger"
                  :icon="Delete"
                  title="彻底删除"
                  @click="purgeImage(row)"
                />
              </template>
            </el-table-column>
          </el-table>
          <div v-else class="empty-line">没有「挂图移除」的图片</div>
        </section>

        <section class="group">
          <header>
            <span class="group-title">孤儿图片</span>
            <span class="count">{{ orphans.length }}</span>
            <span class="hint">清理时从页面 / 规格目录挪进来的，还原会放回原处</span>
          </header>
          <el-table v-if="orphans.length" :data="orphans" size="small">
            <el-table-column label="文件名" min-width="200" show-overflow-tooltip>
              <template #default="{ row }">
                <span class="mono">{{ row.name }}</span>
              </template>
            </el-table-column>
            <el-table-column label="原位置" min-width="200" show-overflow-tooltip>
              <template #default="{ row }">
                <span class="hint">{{ row.original || '原位置未知' }}</span>
              </template>
            </el-table-column>
            <el-table-column prop="sizeText" label="大小" width="90" align="right" />
            <el-table-column prop="at" label="移入时间" width="150" />
            <el-table-column label="" width="150" align="right">
              <template #default="{ row }">
                <el-button size="small" :icon="RefreshLeft" @click="restoreOrphanRow(row)">
                  还原
                </el-button>
                <el-button
                  size="small"
                  text
                  type="danger"
                  :icon="Delete"
                  title="彻底删除"
                  @click="purgeOrphanRow(row)"
                />
              </template>
            </el-table-column>
          </el-table>
          <div v-else class="empty-line">没有孤儿图片</div>
        </section>
      </template>

      <!-- 页面 -->
      <template v-else-if="tab === 'pages'">
        <el-table v-if="pages.length" :data="pages" size="small">
          <el-table-column label="页面" min-width="200" show-overflow-tooltip>
            <template #default="{ row }">
              <span class="mono strong">{{ row.name }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="note" label="说明" min-width="240" show-overflow-tooltip />
          <el-table-column prop="sizeText" label="大小" width="90" align="right" />
          <el-table-column prop="time" label="删除时间" width="150" />
          <el-table-column label="" width="150" align="right">
            <template #default="{ row }">
              <el-button size="small" :icon="RefreshLeft" @click="restoreFile('pages', row)">
                还原
              </el-button>
              <el-button
                size="small"
                text
                type="danger"
                :icon="Delete"
                title="彻底删除"
                @click="purgeFile('pages', row)"
              />
            </template>
          </el-table-column>
        </el-table>
        <div v-else class="empty-line">页面回收站是空的</div>
      </template>

      <!-- 模板 -->
      <template v-else-if="tab === 'templates'">
        <el-table v-if="templates.length" :data="templates" size="small">
          <el-table-column label="模板" min-width="200" show-overflow-tooltip>
            <template #default="{ row }">
              <span class="mono strong">{{ row.name }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="note" label="说明" min-width="240" show-overflow-tooltip />
          <el-table-column prop="sizeText" label="大小" width="90" align="right" />
          <el-table-column prop="time" label="删除时间" width="150" />
          <el-table-column label="" width="150" align="right">
            <template #default="{ row }">
              <el-button size="small" :icon="RefreshLeft" @click="restoreFile('templates', row)">
                还原
              </el-button>
              <el-button
                size="small"
                text
                type="danger"
                :icon="Delete"
                title="彻底删除"
                @click="purgeFile('templates', row)"
              />
            </template>
          </el-table-column>
        </el-table>
        <div v-else class="empty-line">模板回收站是空的</div>
      </template>

      <!-- 条目 -->
      <template v-else-if="tab === 'entries'">
        <el-table v-if="entries.length" :data="entries" size="small">
          <el-table-column label="条目文件" min-width="200" show-overflow-tooltip>
            <template #default="{ row }">
              <span class="mono strong">{{ row.file }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="note" label="来自哪一页" min-width="240" show-overflow-tooltip />
          <el-table-column prop="sizeText" label="大小" width="90" align="right" />
          <el-table-column prop="time" label="删除时间" width="150" />
          <el-table-column label="" width="110" align="right">
            <template #default="{ row }">
              <el-button size="small" :icon="RefreshLeft" @click="restoreEntryRow(row)">
                还原
              </el-button>
            </template>
          </el-table-column>
        </el-table>
        <div v-else class="empty-line">条目回收站是空的</div>
      </template>

      <!-- 解析历史 -->
      <template v-else>
        <el-table v-if="historyRows.length" :data="historyRows" size="small">
          <el-table-column label="编号" min-width="160">
            <template #default="{ row }">
              <span class="mono strong">{{ row.code }}</span>
            </template>
          </el-table-column>
          <el-table-column label="录入次数" width="110" align="right">
            <template #default="{ row }">{{ row.count }} 次</template>
          </el-table-column>
          <el-table-column label="首次录入" width="150">
            <template #default="{ row }">{{ row.first || '—' }}</template>
          </el-table-column>
          <el-table-column prop="at" label="删除时间" width="150" />
          <el-table-column label="" width="150" align="right">
            <template #default="{ row }">
              <el-button size="small" :icon="RefreshLeft" @click="restoreHistoryRow(row)">
                还原
              </el-button>
              <el-button
                size="small"
                text
                type="danger"
                :icon="Delete"
                title="彻底删除"
                @click="purgeHistoryRow(row)"
              />
            </template>
          </el-table-column>
        </el-table>
        <div v-else class="empty-line">解析历史回收站是空的</div>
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
  gap: 10px;
  padding: 2px 0 0;
}

/* ---- 页签：胶囊 + 数量徽标 ---- */
.tabs {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.tab {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--border);
  border-radius: 14px;
  background: transparent;
  color: var(--text);
  font-size: 12px;
  cursor: pointer;
  transition: background-color 0.12s linear, border-color 0.12s linear, color 0.12s linear;
}

.tab:hover {
  border-color: color-mix(in srgb, var(--accent) 45%, var(--border));
}

.tab.on {
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  border-color: color-mix(in srgb, var(--accent) 55%, transparent);
  color: var(--accent-deep, var(--accent));
  font-weight: 600;
}

.badge {
  min-width: 18px;
  padding: 0 5px;
  border-radius: 9px;
  background: color-mix(in srgb, var(--accent) 16%, transparent);
  color: var(--accent-deep, var(--accent));
  font-size: 11px;
  line-height: 16px;
  text-align: center;
  font-variant-numeric: tabular-nums;
}

.tab.hollow .badge {
  background: color-mix(in srgb, var(--text) 8%, transparent);
  color: var(--hint-text);
}

.fill {
  flex: 1;
}

.hint-line {
  flex: none;
  font-size: 11px;
  color: var(--hint-text);
}

/* ---- 内容区 ---- */
.body {
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.group {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.group header {
  display: flex;
  align-items: baseline;
  gap: 8px;
}

.group-title {
  font-size: 12px;
  font-weight: 600;
  color: var(--text);
}

.count {
  font-size: 11px;
  color: var(--hint-text);
  font-variant-numeric: tabular-nums;
}

.count::before {
  content: '(';
}

.count::after {
  content: ')';
}

.empty-line {
  padding: 18px 0;
  text-align: center;
  font-size: 12px;
  color: var(--hint-text);
  border: 1px dashed var(--border);
  border-radius: var(--radius-sm);
}

.strong {
  font-weight: 600;
  color: var(--accent-deep, var(--accent));
}

/* 表格：行高放松一点，别挤成一坨 */
.body :deep(.el-table) {
  --el-table-border-color: var(--border);
  --el-table-header-bg-color: color-mix(in srgb, var(--text) 4%, transparent);
  --el-table-row-hover-bg-color: color-mix(in srgb, var(--accent) 7%, transparent);
  font-size: 12px;
}

.body :deep(.el-table th.el-table__cell) {
  padding: 6px 0;
  font-weight: 600;
}

.body :deep(.el-table td.el-table__cell) {
  padding: 7px 0;
}

.body :deep(.el-table .cell) {
  line-height: 1.5;
}
</style>
