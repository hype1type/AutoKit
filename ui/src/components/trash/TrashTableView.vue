<script setup lang="ts">
/**
 * 回收站 · 非图片 / 非资料与库分类的列表区（线束 / 项目 / 页面 / 原理图 / 模板 / 条目 / 同步覆盖 / 历史遗留 / 解析历史）。
 *
 * 面板头 + 表格 + 空态只在这里画；数据已由 `TrashPanel` 按当前搜索词筛好，
 * 行内动作只回传「哪一栏的哪一行」，具体调用仍归 `useTrashActions`。
 */
import { Delete, RefreshLeft } from '@element-plus/icons-vue'

import EmptyState from '../common/EmptyState.vue'
import type { TrashTab, HarnessTrashView } from '../../composables/useTrashActions'
import type { EntryTrashRow } from '../../api/pages'
import type { HistoryTrashRow } from '../../api/parser'
import type {
  LeftoverTrashRow,
  TrashFileRow,
  SchematicTrashRow,
  SyncTrashRow
} from '../../api/maintenance'
import type { TrashActionRow } from './trashRows'

// 资料与库三栏由 TrashDataTable 画，这里不接。
type DataTab = Exclude<TrashTab, 'images' | 'codebooks' | 'checks' | 'records'>

defineProps<{
  tab: DataTab
  label: string
  desc: string
  summary: string
  hasQuery: boolean
  harnessRows: HarnessTrashView[]
  projectRows: HarnessTrashView[]
  pages: TrashFileRow[]
  schematicRows: SchematicTrashRow[]
  templates: TrashFileRow[]
  entries: EntryTrashRow[]
  historyRows: HistoryTrashRow[]
  syncRows: SyncTrashRow[]
  leftoverRows: LeftoverTrashRow[]
  projectLabel: (id: string) => string
}>()

const emit = defineEmits<{
  (e: 'restore', target: TrashActionRow): void
  (e: 'purge', target: TrashActionRow): void
}>()

const NO_MATCH_HINT = '换个关键词试试，或清空搜索框查看全部。'
</script>

<template>
  <div class="panel-bar">
    <b>{{ label }}</b>
    <span class="hint">{{ desc }}</span>
    <span class="fill" />
    <span class="summary">{{ summary }}</span>
  </div>

  <div class="table-wrap">
    <!-- 线束：跨项目平铺，删掉的整目录快照 -->
    <template v-if="tab === 'harnesses'">
      <el-table v-if="harnessRows.length" :data="harnessRows" size="small" height="100%">
        <el-table-column label="线束号" min-width="150" show-overflow-tooltip>
          <template #default="{ row }">
            <span class="mono strong">{{ row.code || '（未填代号）' }}</span>
            <span class="sub"> · {{ row.id }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="name" label="名称" min-width="180" show-overflow-tooltip />
        <el-table-column label="所属项目" min-width="200" show-overflow-tooltip>
          <template #default="{ row }">
            <span class="sub">{{ projectLabel(row.project) }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="sizeText" label="大小" width="90" align="right" />
        <el-table-column prop="time" label="删除时间" width="150" />
        <el-table-column label="" width="176" align="right">
          <template #default="{ row }">
            <div class="row-actions">
              <el-button
                link
                type="primary"
                :icon="RefreshLeft"
                @click="emit('restore', { kind: 'harnesses', row })"
              >
                还原
              </el-button>
              <el-button
                link
                type="danger"
                :icon="Delete"
                @click="emit('purge', { kind: 'harnesses', row })"
              >
                彻底删除
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
      <div v-else class="empty-wrap">
        <EmptyState
          compact
          :title="hasQuery ? '没有匹配的线束' : '没有删掉的线束'"
          :description="hasQuery ? NO_MATCH_HINT : ''"
        />
      </div>
    </template>

    <!-- 项目：整个目录（含它的线束、器件）一起进来 -->
    <template v-else-if="tab === 'projects'">
      <el-table v-if="projectRows.length" :data="projectRows" size="small" height="100%">
        <el-table-column label="代号" min-width="130" show-overflow-tooltip>
          <template #default="{ row }">
            <span class="mono strong">{{ row.code || '（未填代号）' }}</span>
            <span class="sub"> · {{ row.id }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="name" label="名称" min-width="180" show-overflow-tooltip />
        <el-table-column label="线束" width="80" align="right">
          <template #default="{ row }">{{ row.harnesses }} 条</template>
        </el-table-column>
        <el-table-column prop="sizeText" label="大小" width="90" align="right" />
        <el-table-column prop="time" label="删除时间" width="150" />
        <el-table-column label="" width="176" align="right">
          <template #default="{ row }">
            <div class="row-actions">
              <el-button
                link
                type="primary"
                :icon="RefreshLeft"
                @click="emit('restore', { kind: 'projects', row })"
              >
                还原
              </el-button>
              <el-button
                link
                type="danger"
                :icon="Delete"
                @click="emit('purge', { kind: 'projects', row })"
              >
                彻底删除
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
      <div v-else class="empty-wrap">
        <EmptyState
          compact
          :title="hasQuery ? '没有匹配的项目' : '没有删掉的项目'"
          :description="hasQuery ? NO_MATCH_HINT : ''"
        />
      </div>
    </template>

    <!-- 页面 -->
    <template v-else-if="tab === 'pages'">
      <el-table v-if="pages.length" :data="pages" size="small" height="100%">
        <el-table-column label="页面" min-width="200" show-overflow-tooltip>
          <template #default="{ row }">
            <span class="mono strong">{{ row.name }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="note" label="说明" min-width="240" show-overflow-tooltip />
        <el-table-column prop="sizeText" label="大小" width="90" align="right" />
        <el-table-column prop="time" label="删除时间" width="150" />
        <el-table-column label="" width="176" align="right">
          <template #default="{ row }">
            <div class="row-actions">
              <el-button
                link
                type="primary"
                :icon="RefreshLeft"
                @click="emit('restore', { kind: 'pages', row })"
              >
                还原
              </el-button>
              <el-button
                link
                type="danger"
                :icon="Delete"
                @click="emit('purge', { kind: 'pages', row })"
              >
                彻底删除
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
      <div v-else class="empty-wrap">
        <EmptyState
          compact
          :title="hasQuery ? '没有匹配的页面' : '页面回收站是空的'"
          :description="hasQuery ? NO_MATCH_HINT : ''"
        />
      </div>
    </template>

    <!-- 原理图：绘制模式删除的图纸 -->
    <template v-else-if="tab === 'schematics'">
      <el-table v-if="schematicRows.length" :data="schematicRows" size="small" height="100%">
        <el-table-column label="图纸" min-width="180" show-overflow-tooltip>
          <template #default="{ row }">
            <span class="strong">{{ row.name || '未命名原理图' }}</span>
            <span class="sub"> · {{ row.id }}</span>
          </template>
        </el-table-column>
        <el-table-column label="所属项目" min-width="200" show-overflow-tooltip>
          <template #default="{ row }">
            <span class="sub">{{ projectLabel(row.project) }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="sizeText" label="大小" width="90" align="right" />
        <el-table-column prop="time" label="删除时间" width="150" />
        <el-table-column label="" width="176" align="right">
          <template #default="{ row }">
            <div class="row-actions">
              <el-button
                link
                type="primary"
                :icon="RefreshLeft"
                @click="emit('restore', { kind: 'schematics', row })"
              >
                还原
              </el-button>
              <el-button
                link
                type="danger"
                :icon="Delete"
                @click="emit('purge', { kind: 'schematics', row })"
              >
                彻底删除
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
      <div v-else class="empty-wrap">
        <EmptyState
          compact
          :title="hasQuery ? '没有匹配的原理图' : '原理图回收站是空的'"
          :description="hasQuery ? NO_MATCH_HINT : ''"
        />
      </div>
    </template>

    <!-- 模板 -->
    <template v-else-if="tab === 'templates'">
      <el-table v-if="templates.length" :data="templates" size="small" height="100%">
        <el-table-column label="模板" min-width="200" show-overflow-tooltip>
          <template #default="{ row }">
            <span class="mono strong">{{ row.name }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="note" label="说明" min-width="240" show-overflow-tooltip />
        <el-table-column prop="sizeText" label="大小" width="90" align="right" />
        <el-table-column prop="time" label="删除时间" width="150" />
        <el-table-column label="" width="176" align="right">
          <template #default="{ row }">
            <div class="row-actions">
              <el-button
                link
                type="primary"
                :icon="RefreshLeft"
                @click="emit('restore', { kind: 'templates', row })"
              >
                还原
              </el-button>
              <el-button
                link
                type="danger"
                :icon="Delete"
                @click="emit('purge', { kind: 'templates', row })"
              >
                彻底删除
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
      <div v-else class="empty-wrap">
        <EmptyState
          compact
          :title="hasQuery ? '没有匹配的模板' : '模板回收站是空的'"
          :description="hasQuery ? NO_MATCH_HINT : ''"
        />
      </div>
    </template>

    <!-- 条目：可单条还原或彻底删除 -->
    <template v-else-if="tab === 'entries'">
      <el-table v-if="entries.length" :data="entries" size="small" height="100%">
        <el-table-column label="条目文件" min-width="200" show-overflow-tooltip>
          <template #default="{ row }">
            <span class="mono strong">{{ row.file }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="note" label="来自哪一页" min-width="240" show-overflow-tooltip />
        <el-table-column prop="sizeText" label="大小" width="90" align="right" />
        <el-table-column prop="time" label="删除时间" width="150" />
        <el-table-column label="" width="176" align="right">
          <template #default="{ row }">
            <div class="row-actions">
              <el-button
                link
                type="primary"
                :icon="RefreshLeft"
                @click="emit('restore', { kind: 'entries', row })"
              >
                还原
              </el-button>
              <el-button
                link
                type="danger"
                :icon="Delete"
                @click="emit('purge', { kind: 'entries', row })"
              >
                彻底删除
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
      <div v-else class="empty-wrap">
        <EmptyState
          compact
          :title="hasQuery ? '没有匹配的条目' : '条目回收站是空的'"
          :description="hasQuery ? NO_MATCH_HINT : ''"
        />
      </div>
    </template>

    <!-- 同步覆盖：覆盖同步前被移出的本机旧文件快照 -->
    <template v-else-if="tab === 'sync'">
      <el-table v-if="syncRows.length" :data="syncRows" size="small" height="100%">
        <el-table-column type="expand" width="36">
          <template #default="{ row }">
            <div class="sync-files">
              <div class="sync-files-head">
                覆盖前从本机独有的路径移出的旧文件（按相对 <code>data/</code> 的路径列出，共 {{ row.files }} 份）
              </div>
              <div v-for="path in row.paths" :key="path" class="sync-file mono">{{ path }}</div>
              <div v-if="row.files > row.paths.length" class="sync-file-more">
                …仅列出前 {{ row.paths.length }} 份，其余同在此快照目录中
              </div>
            </div>
          </template>
        </el-table-column>
        <el-table-column label="同步方式" width="120">
          <template #default="{ row }">
            <span class="strong">{{ row.mode }}</span>
          </template>
        </el-table-column>
        <el-table-column label="快照目录" min-width="280" show-overflow-tooltip>
          <template #default="{ row }">
            <span class="mono">{{ row.dir }}</span>
          </template>
        </el-table-column>
        <el-table-column label="文件" width="90" align="right">
          <template #default="{ row }">{{ row.files }} 份</template>
        </el-table-column>
        <el-table-column prop="sizeText" label="大小" width="90" align="right" />
        <el-table-column label="同步时间" width="150">
          <template #default="{ row }">{{ row.time || '—' }}</template>
        </el-table-column>
        <el-table-column label="" width="176" align="right">
          <template #default="{ row }">
            <div class="row-actions">
              <el-button
                link
                type="primary"
                :icon="RefreshLeft"
                @click="emit('restore', { kind: 'sync', row })"
              >
                还原
              </el-button>
              <el-button
                link
                type="danger"
                :icon="Delete"
                @click="emit('purge', { kind: 'sync', row })"
              >
                彻底删除
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
      <div v-else class="empty-wrap">
        <EmptyState
          compact
          :title="hasQuery ? '没有匹配的同步覆盖快照' : '没有同步覆盖留下的旧文件'"
          :description="hasQuery ? NO_MATCH_HINT : ''"
        />
      </div>
    </template>

    <!-- 历史遗留：`.trash` 根部未被其他分类接管的迁移/恢复条目 -->
    <template v-else-if="tab === 'leftovers'">
      <el-table v-if="leftoverRows.length" :data="leftoverRows" size="small" height="100%">
        <el-table-column type="expand" width="36">
          <template #default="{ row }">
            <div class="sync-files">
              <div class="sync-files-head">
                条目内共 {{ row.files }} 份文件（按相对该条目的路径列出，这些条目不参与同步）
              </div>
              <div v-for="path in row.paths" :key="path" class="sync-file mono">{{ path }}</div>
              <div v-if="row.files > row.paths.length" class="sync-file-more">
                …仅列出前 {{ row.paths.length }} 份，其余同在此条目目录中
              </div>
            </div>
          </template>
        </el-table-column>
        <el-table-column label="类别" width="150">
          <template #default="{ row }">
            <span class="strong">{{ row.label }}</span>
          </template>
        </el-table-column>
        <el-table-column label="条目" min-width="260" show-overflow-tooltip>
          <template #default="{ row }">
            <span class="mono">{{ row.name }}</span>
          </template>
        </el-table-column>
        <el-table-column label="文件" width="90" align="right">
          <template #default="{ row }">{{ row.files }} 份</template>
        </el-table-column>
        <el-table-column prop="sizeText" label="大小" width="90" align="right" />
        <el-table-column label="时间" width="150">
          <template #default="{ row }">{{ row.time || '—' }}</template>
        </el-table-column>
        <el-table-column label="" width="120" align="right">
          <template #default="{ row }">
            <div class="row-actions">
              <el-button
                link
                type="danger"
                :icon="Delete"
                @click="emit('purge', { kind: 'leftovers', row })"
              >
                彻底删除
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
      <div v-else class="empty-wrap">
        <EmptyState
          compact
          :title="hasQuery ? '没有匹配的历史遗留条目' : '没有历史遗留文件'"
          :description="hasQuery ? NO_MATCH_HINT : 'data/.trash 里除了同步覆盖快照和原理图回收站，没有其他遗留条目。'"
        />
      </div>
    </template>

    <!-- 解析历史 -->
    <template v-else>
      <el-table v-if="historyRows.length" :data="historyRows" size="small" height="100%">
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
        <el-table-column label="" width="176" align="right">
          <template #default="{ row }">
            <div class="row-actions">
              <el-button
                link
                type="primary"
                :icon="RefreshLeft"
                @click="emit('restore', { kind: 'history', row })"
              >
                还原
              </el-button>
              <el-button
                link
                type="danger"
                :icon="Delete"
                @click="emit('purge', { kind: 'history', row })"
              >
                彻底删除
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
      <div v-else class="empty-wrap">
        <EmptyState
          compact
          :title="hasQuery ? '没有匹配的解析历史' : '解析历史回收站是空的'"
          :description="hasQuery ? NO_MATCH_HINT : ''"
        />
      </div>
    </template>
  </div>
</template>

<style scoped>
.panel-bar {
  flex: none;
  min-height: 36px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 12px;
  background: var(--color-surface-subtle);
  border-bottom: 1px solid var(--color-border-subtle);
}

.panel-bar b {
  flex: none;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.panel-bar .hint {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.fill {
  flex: 1;
}

.summary {
  flex: none;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  font-variant-numeric: tabular-nums;
}

.table-wrap {
  flex: 1;
  min-height: 0;
  overflow: hidden;
}

.empty-wrap {
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
}

.empty-wrap :deep(.ui-empty) {
  width: 100%;
  max-width: 360px;
}

:deep(.el-table) {
  --el-table-border-color: var(--color-border-subtle);
  --el-table-header-bg-color: var(--color-surface-subtle);
  --el-table-row-hover-bg-color: var(--color-row-hover);
  font-size: var(--font-size-sm);
}

:deep(.el-table th.el-table__cell) {
  padding: 6px 0;
  font-weight: var(--font-weight-semibold);
}

:deep(.el-table td.el-table__cell) {
  padding: 7px 0;
}

:deep(.el-table .cell) {
  line-height: 1.5;
}

.mono {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
}

.strong {
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.sub {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.sync-files {
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 4px 16px 8px 48px;
}
.sync-files-head {
  margin-bottom: 4px;
  font-size: var(--font-size-xs);
  line-height: 1.5;
  color: var(--color-text-muted);
}
.sync-file {
  font-size: var(--font-size-xs);
  line-height: 1.5;
  color: var(--color-text);
  word-break: break-all;
}
.sync-file-more {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.row-actions {
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  gap: 4px;
}

.row-actions :deep(.el-button) {
  height: 24px;
  padding: 0 5px;
  font-size: var(--font-size-sm);
}

.row-actions :deep(.el-button + .el-button) {
  margin-left: 0;
}
</style>
