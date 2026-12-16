<script setup lang="ts">
/**
 * 回路图（线维图）三栏工作台：左接插件目录 / 中画布 / 右详情检查器。
 *
 * 这一页**只读**：图是导线表 + 孔位表的视图（`docs/harness-model.md` §22）。
 * 想改线就点详情里的「去导线表修改」跳回线束页；跨接插件下钻用返回栈回到原处。
 */
import { onMounted, ref } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import { listHarness, type HarnessRow } from '../api/harness'
import { harnessSchematic, type SchematicDoc } from '../api/schematic'
import ConnectorDirectory from '../components/schematic/ConnectorDirectory.vue'
import SchematicCanvas from '../components/schematic/SchematicCanvas.vue'
import SchematicInspector from '../components/schematic/SchematicInspector.vue'
import { useAppStore } from '../stores/app'
import { toastError } from '../ui/feedback'
import type { SchematicEditTarget, SchematicFilters, SchematicSelection } from '../ui/schematic'

const app = useAppStore()

const harnesses = ref<HarnessRow[]>([])
const harnessId = ref('')
const doc = ref<SchematicDoc | null>(null)
const connectorId = ref('')
const selection = ref<SchematicSelection>(null)
const filters = ref<SchematicFilters>({ query: '', issueOnly: false, kind: '' })
const history = ref<{ connectorId: string; code: string }[]>([])
const busy = ref(false)

function freshFilters(): SchematicFilters {
  return { query: '', issueOnly: false, kind: '' }
}

async function load(
  id: string,
  connector = '',
  opts: { keepHistory?: boolean; preserve?: boolean } = {}
): Promise<void> {
  if (!id) {
    doc.value = null
    return
  }
  busy.value = true
  try {
    const res = await harnessSchematic(id, connector)
    doc.value = res
    connectorId.value = res.connector
    if (!opts.preserve) {
      selection.value = null
      filters.value = freshFilters()
    }
  } catch (error) {
    toastError(error, '读回路图失败')
    if (opts.keepHistory && history.value.length > 0) history.value.pop()
  } finally {
    busy.value = false
  }
}

async function boot(): Promise<void> {
  try {
    harnesses.value = await listHarness()
  } catch (error) {
    toastError(error, '读线束清单失败')
    return
  }
  if (!harnesses.value.length) return
  harnessId.value = harnesses.value[0].id
  await load(harnessId.value)
}

/** 换线束：清空下钻栈，让后端重挑一个接插件。 */
function onHarness(id: string): void {
  history.value = []
  void load(id)
}

/** 左侧目录点选接插件：直接切，不记返回栈。 */
function pickConnector(id: string): void {
  if (!doc.value || id === doc.value.connector || busy.value) return
  history.value = []
  void load(harnessId.value, id)
}

/** 对端 / 并接点分支下钻：把当前接插件压栈，返回时回到这里。 */
function drill(connectorIdTarget: string): void {
  const current = doc.value
  if (!current || busy.value || connectorIdTarget === current.connector) return
  if (!current.outline.some((item) => item.id === connectorIdTarget)) return
  history.value.push({ connectorId: current.connector, code: current.code })
  void load(harnessId.value, connectorIdTarget, { keepHistory: true })
}

/** 返回上一个接插件（下钻栈为空时按钮不显示）。 */
function back(): void {
  const prev = history.value.pop()
  if (!prev || busy.value) return
  void load(harnessId.value, prev.connectorId, { keepHistory: true })
}

function refresh(): void {
  void load(harnessId.value, connectorId.value, { keepHistory: true, preserve: true })
}

function onSelect(sel: SchematicSelection): void {
  selection.value = sel
}

/** 「去导线表 / 孔位表 / 接插件属性修改」：跳回线束页并定位到对应页签。 */
function navigateEdit(target: SchematicEditTarget): void {
  void app.requestNav({
    tool: 'harness',
    harnessId: harnessId.value,
    connector: target.connectorId,
    tab: target.tab,
    wireId: target.wireId
  })
}

onMounted(boot)
</script>

<template>
  <div class="view">
    <header class="toolbar">
      <strong>回路图</strong>
      <span class="hint">只读视图 · 图由导线表和孔位表生成，改线请回导线表</span>
      <span class="fill" />
      <el-button
        v-if="history.length > 0"
        size="small"
        class="back-btn"
        title="回到上一个接插件"
        @click="back"
      >
        ← 返回 {{ history[history.length - 1]?.code }}
      </el-button>
      <el-select
        v-model="harnessId"
        size="small"
        class="pick"
        placeholder="选线束"
        @change="onHarness"
      >
        <el-option
          v-for="item in harnesses"
          :key="item.id"
          :label="`${item.code} ${item.name}`"
          :value="item.id"
        />
      </el-select>
      <el-select
        v-model="connectorId"
        size="small"
        class="pick wide"
        placeholder="接插件"
        @change="pickConnector"
      >
        <el-option
          v-for="item in doc?.outline ?? []"
          :key="item.id"
          :label="`${item.code}${item.name ? ` · ${item.name}` : ''}`"
          :value="item.id"
        />
      </el-select>
      <el-button size="small" :icon="Refresh" :loading="busy" @click="refresh">刷新</el-button>
    </header>

    <p v-if="!harnesses.length && !busy" class="empty">
      还没有线束。先去「线束」建一条，再把导线录进去。
    </p>

    <div v-else-if="doc" class="workspace">
      <ConnectorDirectory
        :outline="doc.outline"
        :current="doc.connector"
        :loading="busy"
        @pick="pickConnector"
      />
      <SchematicCanvas
        v-model:filters="filters"
        :doc="doc"
        :selection="selection"
        @select="onSelect"
        @drill="drill"
      />
      <SchematicInspector
        :doc="doc"
        :selection="selection"
        @select="onSelect"
        @drill="drill"
        @navigate="navigateEdit"
      />
    </div>

    <p v-else-if="busy" class="empty">读取回路图…</p>
    <p v-else class="empty">这条线束暂时画不出回路图。</p>
  </div>
</template>

<style scoped>
.view {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  overflow: hidden;
  background: var(--bg);
  color: var(--text);
}
.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
  flex: 0 0 auto;
  flex-wrap: wrap;
}
.toolbar strong {
  font-size: 14px;
  white-space: nowrap;
}
.hint {
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.fill {
  flex: 1 1 auto;
}
.pick {
  width: 170px;
}
.pick.wide {
  width: 230px;
}
.back-btn {
  font-family: var(--font-mono);
  font-size: 11.5px;
}
.workspace {
  flex: 1 1 auto;
  min-height: 0;
  display: grid;
  grid-template-columns: 248px minmax(0, 1fr) 312px;
}
.empty {
  margin: 0;
  padding: 32px 20px;
  color: var(--muted);
  font-size: 13px;
}
@media (max-width: 1180px) {
  .workspace {
    grid-template-columns: 216px minmax(0, 1fr) 272px;
  }
}
</style>