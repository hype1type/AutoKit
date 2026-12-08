<script setup lang="ts">
/**
 * 线束清单 + 详情（电气组的主入口）。
 *
 * **一个入口、多个分区**：孔位 / 导线 / 物料 / 完成度都围绕同一条线束，拆成平级
 * 页面会让人来回跳，跳过去还得重建「在看哪条线束」的上下文（`docs/harness-model.md` §4）。
 *
 * 状态归属（AGENTS §1.2 的口径）：
 * - 这份视图持**草稿**（`draft`）与当前选中的接插件 —— 它们是唯一的持有者；
 * - 孔位表交给 `PinTable` 就地改（保存单位就是整张表，子组件再持副本必然漏）；
 * - 孔号、id、编号**一个都不在这里生成**，全在 `carre_core::harness`。
 */
import { computed, onMounted, ref } from 'vue'
import { Plus, Refresh } from '@element-plus/icons-vue'
import { save as saveDialogFn } from '@tauri-apps/plugin-dialog'

import { listElectric, type PartRow } from '../api/electric'
import {
  createHarness,
  deleteHarness,
  harnessBom,
  harnessBomCsv,
  harnessPins,
  harnessTree,
  harnessWires,
  listHarness,
  loadHarness,
  restoreHarnessWires,
  saveHarness,
  saveHarnessPins,
  saveHarnessWires,
  seedHarnessTree,
  type BomRow,
  type ConnectorRow,
  type HarnessDoc,
  type HarnessRow,
  type PinSetRow,
  type TreeDoc
} from '../api/harness'
import BomTable from '../components/harness/BomTable.vue'
import PinTable from '../components/harness/PinTable.vue'
import ProgressPanel from '../components/harness/ProgressPanel.vue'
import TreeCanvas from '../components/harness/TreeCanvas.vue'
import WireTable from '../components/harness/WireTable.vue'
import { useWireTable } from '../composables/useWireTable'
import { writeTextFile } from '../api/system'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import {
  endpointGroups,
  flattenOptions,
  localIssues,
  localStats
} from '../ui/harnessWire'

const rows = ref<HarnessRow[]>([])
/** 打开着的那条线束（草稿；`baseline` 是它的原样，用来判断有没有改动）。 */
const draft = ref<HarnessDoc | null>(null)
const baseline = ref('')
const activeConnector = ref('')
const pinSet = ref<PinSetRow | null>(null)
const pinDirty = ref(false)
const pinBusy = ref(false)
const busy = ref(false)
const wireBusy = ref(false)
const bomBusy = ref(false)
/** 物料清单：后端现算的，改完孔位 / 导线要重算（不会自己变）。 */
const bom = ref<BomRow | null>(null)
/** 走向树：节点 + 分支段 + 能不能画（坐标由画布现算，不存这里）。 */
const treeDoc = ref<TreeDoc | null>(null)
const treeBusy = ref(false)
const tab = ref('pins')

/**
 * 导线草稿 + 撤销栈。**只有它持导线**，视图和 `WireTable` 都用这一份
 * （保存单位是整张表，再持副本必然漏）。
 */
const wires = useWireTable()

/** 新建线束的两个输入。 */
const newCode = ref('')
const newName = ref('')
/** 电器库里的护套（加接插件时选型号用）。 */
const housings = ref<PartRow[]>([])
const modelPick = ref('')

const docDirty = computed(
  () => !!draft.value && JSON.stringify(draft.value) !== baseline.value
)

/** 当前选中的接插件（草稿里那份）。 */
const connector = computed<ConnectorRow | undefined>(() =>
  draft.value?.connectors.find((item) => item.id === activeConnector.value)
)

const drawingText = computed({
  get: () => (draft.value ? draft.value.drawings.join('、') : ''),
  set: (value: string) => {
    if (!draft.value) return
    draft.value.drawings = value
      .split(/[,，、;；\s]+/)
      .map((item) => item.trim())
      .filter(Boolean)
  }
})

async function loadList(): Promise<void> {
  try {
    rows.value = await listHarness()
  } catch (err) {
    toastError(err, '读线束清单')
  }
}

async function open(id: string): Promise<void> {
  if (!id || id === draft.value?.id) return
  if (docDirty.value && !(await confirmAction('当前线束有未保存的改动，换一条就丢了。继续吗？', { danger: true }))) {
    return
  }
  try {
    const doc = await loadHarness(id)
    draft.value = doc
    baseline.value = JSON.stringify(doc)
    activeConnector.value = doc.connectors[0]?.id ?? ''
    await loadPins()
    await loadWires()
    await loadTree()
    await loadBom()
  } catch (err) {
    toastError(err, '打开线束')
  }
}

async function loadPins(): Promise<void> {
  pinSet.value = null
  pinDirty.value = false
  const connectorId = activeConnector.value
  if (!connectorId || !draft.value) return
  try {
    pinSet.value = await harnessPins(draft.value.id, connectorId)
  } catch (err) {
    toastError(err, '读孔位')
  }
}

/** 当前配置的孔位行（v1 只有「标准」，但取法按结构来，不写死）。 */
const pins = computed(() => {
  if (!pinSet.value) return []
  const config = Object.keys(pinSet.value.configs)[0] ?? '标准'
  return pinSet.value.configs[config] ?? []
})

/**
 * 能当导线端点的孔，按接插件分组。
 *
 * 只有「已用」孔进得来：空置孔没端子、预留孔是将来用的。**从源头限制**，
 * 比事后报错便宜十倍 —— 这也是「不做校核页」的前提（约束前移到录入）。
 */
const endpointGroupList = computed(() =>
  endpointGroups(draft.value?.connectors ?? [], draft.value?.pins ?? [])
)
const endpointList = computed(() => flattenOptions(endpointGroupList.value))
/** 录入时的即时提示；真正的门在后端保存时（`wire_problems`）。 */
const wireIssues = computed(() => localIssues(wires.rows.value, endpointList.value))
/** 即时统计（存过之后以后端返回的为准，两者同规则）。 */
const wireStat = computed(() => localStats(wires.rows.value, endpointList.value))

async function create(): Promise<void> {
  if (busy.value) return
  const code = newCode.value.trim()
  if (!code) {
    toastError('线束号不能空（例：HX-0101）', '新建线束')
    return
  }
  busy.value = true
  try {
    const row = await createHarness(code, newName.value.trim())
    newCode.value = ''
    newName.value = ''
    await loadList()
    await open(row.id)
    toastOk(`已新建 ${row.code}`)
  } catch (err) {
    toastError(err, '新建线束')
  } finally {
    busy.value = false
  }
}

async function saveDoc(): Promise<void> {
  if (!draft.value || busy.value) return
  busy.value = true
  try {
    await saveHarness(draft.value)
    // 重新读：接插件的新 id / 编号是后端分配的，不重读界面上的还是空的
    const doc = await loadHarness(draft.value.id)
    draft.value = doc
    baseline.value = JSON.stringify(doc)
    if (!doc.connectors.some((item) => item.id === activeConnector.value)) {
      activeConnector.value = doc.connectors[0]?.id ?? ''
    }
    await loadList()
    await loadPins()
    await loadWires()
    await loadTree()
    await loadBom()
    toastOk('线束已保存')
  } catch (err) {
    toastError(err, '保存线束')
  } finally {
    busy.value = false
  }
}

async function remove(): Promise<void> {
  if (!draft.value) return
  if (
    !(await confirmAction(`删除线束「${draft.value.code}」？整条线束会进回收站（不是真删）。`, {
      danger: true,
      confirmText: '删除'
    }))
  ) {
    return
  }
  try {
    await deleteHarness(draft.value.id)
    draft.value = null
    baseline.value = ''
    pinSet.value = null
    activeConnector.value = ''
    wires.load([], null, [])
    bom.value = null
    treeDoc.value = null
    await loadList()
    toastOk('已移入回收站')
  } catch (err) {
    toastError(err, '删除线束')
  }
}

/** 加一个接插件：型号从电器库的护套里选，孔数由型号带出。 */
function addConnector(): void {
  if (!draft.value) return
  const part = housings.value.find((item) => item.code === modelPick.value)
  if (!part) {
    toastError('先在电器库里录一个护套，再回这里选型号', '加接插件')
    return
  }
  const row: ConnectorRow = {
    id: '',
    code: '',
    deviceId: '',
    role: part.gender || '',
    model: part.code,
    cavities: part.cavities ?? 0,
    mate: '',
    pinMap: '',
    remark: ''
  }
  draft.value.connectors.push(row)
  modelPick.value = ''
  pinDirty.value = false
}

function removeConnector(target: ConnectorRow): void {
  if (!draft.value) return
  draft.value.connectors = draft.value.connectors.filter((item) => item !== target)
  if (activeConnector.value === target.id) {
    activeConnector.value = draft.value.connectors[0]?.id ?? ''
    void loadPins()
  }
}

async function pickConnector(id: string): Promise<void> {
  if (!id || id === activeConnector.value) return
  if (pinDirty.value && !(await confirmAction('孔位有未保存的改动，换一个接插件就丢了。继续吗？', { danger: true }))) {
    return
  }
  activeConnector.value = id
  await loadPins()
}

/**
 * 重算物料清单。
 *
 * **必须显式重算**：物料是孔位表 + 导线 + 电器库的函数，后端不缓存，
 * 界面也不该假装它会自己更新 —— 改了孔位不重算，看到的就是上一版。
 */
async function loadBom(): Promise<void> {
  if (!draft.value) {
    bom.value = null
    return
  }
  bomBusy.value = true
  try {
    bom.value = await harnessBom(draft.value.id)
  } catch (err) {
    toastError(err, '算物料')
  } finally {
    bomBusy.value = false
  }
}

/**
 * 导出物料清单 CSV。
 *
 * 后端只给文本、不写盘：写哪个目录、叫什么名是用户的决定（与表格块导出同一套）。
 */
async function exportBom(): Promise<void> {
  if (!draft.value || !bom.value?.materials.length) return
  const name = (draft.value.code || '线束').replace(/[\\/:*?"<>|]/g, '')
  try {
    const path = await saveDialogFn({
      defaultPath: `${name}-物料.csv`,
      filters: [{ name: 'CSV', extensions: ['csv'] }]
    })
    if (!path) return
    await writeTextFile(path, await harnessBomCsv(draft.value.id))
    toastOk(`已导出：${path}`)
  } catch (err) {
    toastError(err, '导出物料清单')
  }
}

/** 读导线全表 + 统计 + 历史清单。打开线束、存完孔位之后都要重读。 */
async function loadWires(): Promise<void> {
  if (!draft.value) {
    wires.load([], null, [])
    return
  }
  try {
    const doc = await harnessWires(draft.value.id)
    wires.load(doc.wires, doc.stats, doc.history)
  } catch (err) {
    toastError(err, '读导线')
  }
}

/**
 * 存导线。
 *
 * 前端先按同一套规则查一遍（`wireIssues`）：能在本地拦住就不必跑一趟后端，
 * 而且提示是逐条列的。后端**仍会再校验**，它才是门。
 */
async function saveWires(): Promise<void> {
  if (!draft.value || wireBusy.value) return
  if (wireIssues.value.length) {
    toastError(wireIssues.value[0], `导线有 ${wireIssues.value.length} 处问题`)
    return
  }
  wireBusy.value = true
  try {
    const doc = await saveHarnessWires(draft.value.id, wires.rows.value)
    // 后端补了 id 与线号，必须用它那份替换（自己留着旧的，下次保存会重复分配）
    wires.commit(doc.wires, doc.stats, doc.history)
    // 完成度里包含导线统计，重读一次线束头才准
    const fresh = await loadHarness(draft.value.id)
    draft.value = { ...fresh, connectors: draft.value.connectors }
    baseline.value = JSON.stringify(draft.value)
    await loadBom()
    toastOk(`导线已保存（${doc.wires.length} 根）`)
  } catch (err) {
    toastError(err, '保存导线')
  } finally {
    wireBusy.value = false
  }
}

/** 恢复到某份历史快照。恢复本身也会留一份快照，恢复错了还能回去。 */
async function restoreWires(stamp: string): Promise<void> {
  if (!draft.value || wireBusy.value) return
  const ok = await confirmAction(
    `把导线恢复到这个时间点？当前内容会先存成一份新的历史，不会丢。`,
    { danger: true, confirmText: '恢复' }
  )
  if (!ok) return
  wireBusy.value = true
  try {
    const doc = await restoreHarnessWires(draft.value.id, stamp)
    wires.commit(doc.wires, doc.stats, doc.history)
    const fresh = await loadHarness(draft.value.id)
    draft.value = { ...fresh, connectors: draft.value.connectors }
    baseline.value = JSON.stringify(draft.value)
    await loadBom()
    toastOk(`已恢复（${doc.wires.length} 根）`)
  } catch (err) {
    toastError(err, '恢复导线')
  } finally {
    wireBusy.value = false
  }
}

/** 读走向全表（节点 + 分支段 + 问题清单）。 */
async function loadTree(): Promise<void> {
  if (!draft.value) {
    treeDoc.value = null
    return
  }
  try {
    treeDoc.value = await harnessTree(draft.value.id)
  } catch (err) {
    toastError(err, '读走向')
  }
}

/**
 * 铺一版初版走向（每插件一个节点串成链）。
 *
 * 只在还没有走向时可用：链的顺序是猜的，改过的那棵不许被它盖掉（后端也拦）。
 * 接插件必须先保存 —— 新节点要引用接插件 id，那是后端分配的。
 */
async function seedTree(): Promise<void> {
  if (!draft.value || treeBusy.value) return
  if (draft.value.connectors.some((item) => !item.id)) {
    toastError('先点「保存」（接插件编号与 id 由后端分配），再铺走向', '铺走向')
    return
  }
  treeBusy.value = true
  try {
    treeDoc.value = await seedHarnessTree(draft.value.id)
    toastOk('已铺一版走向：只是把接插件串成链，顺序要自己改')
  } catch (err) {
    toastError(err, '铺走向')
  } finally {
    treeBusy.value = false
  }
}

async function savePins(): Promise<void> {
  if (!pinSet.value || !draft.value || pinBusy.value) return
  pinBusy.value = true
  try {
    await saveHarnessPins(draft.value.id, pinSet.value)
    pinDirty.value = false
    // 完成度是后端算的，存完重读一次才准
    const doc = await loadHarness(draft.value.id)
    draft.value = { ...doc, connectors: draft.value.connectors }
    baseline.value = JSON.stringify(draft.value)
    await loadBom()
    toastOk('孔位已保存')
  } catch (err) {
    toastError(err, '保存孔位')
  } finally {
    pinBusy.value = false
  }
}

onMounted(async () => {
  await loadList()
  try {
    // 只要护套：接插件 = 护套 + 里面的端子
    housings.value = await listElectric(undefined, '护套')
  } catch (err) {
    toastError(err, '读电器库')
  }
})
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <el-input
        v-model="newCode"
        size="small"
        placeholder="线束号，例 HX-0101"
        style="width: 170px"
        @keyup.enter="create"
      />
      <el-input
        v-model="newName"
        size="small"
        placeholder="名称（可空）"
        style="width: 150px"
        @keyup.enter="create"
      />
      <el-button size="small" type="primary" :icon="Plus" :loading="busy" @click="create">
        新建线束
      </el-button>
      <span class="fill" />
      <el-button size="small" :icon="Refresh" @click="loadList">刷新</el-button>
    </div>

    <div class="body">
      <section class="pane list-pane">
        <header class="pane-head">
          <span class="pane-title">线束</span>
          <span class="count">{{ rows.length }}</span>
        </header>
        <div class="list scroll">
          <article
            v-for="row in rows"
            :key="row.id"
            class="row"
            :class="{ active: row.id === draft?.id }"
            @click="open(row.id)"
          >
            <div class="line">
              <span class="code mono">{{ row.code }}</span>
              <span class="fill" />
              <span class="count">{{ row.connectorCount }} 接插件</span>
            </div>
            <div class="line sub">{{ row.name || '（未命名）' }}</div>
          </article>
          <el-empty
            v-if="!rows.length"
            description="还没有线束：上面填线束号，点「新建线束」"
            :image-size="70"
          />
        </div>
      </section>

      <section class="pane detail-pane">
        <template v-if="draft">
          <header class="pane-head">
            <el-input v-model="draft.code" size="small" style="width: 140px" />
            <el-input
              v-model="draft.name"
              size="small"
              placeholder="名称"
              style="width: 180px"
            />
            <el-input
              v-model="drawingText"
              size="small"
              placeholder="图号（多个用、分隔）"
              style="width: 220px"
            />
            <span v-if="docDirty" class="dirty">未保存</span>
            <span class="fill" />
            <el-button size="small" type="primary" :loading="busy" @click="saveDoc">
              保存
            </el-button>
            <el-button size="small" @click="remove">删除</el-button>
          </header>

          <el-tabs v-model="tab" class="tabs">
            <el-tab-pane label="接插件 / 孔位" name="pins">
              <div class="pins-layout">
                <aside class="conn-pane">
                  <div class="conn-head">
                    <el-select
                      v-model="modelPick"
                      size="small"
                      filterable
                      placeholder="选电器库里的护套"
                      style="flex: 1"
                    >
                      <el-option
                        v-for="part in housings"
                        :key="part.code"
                        :label="`${part.code}（${part.cavities ?? '?'} 孔）`"
                        :value="part.code"
                      />
                    </el-select>
                    <el-button size="small" :icon="Plus" @click="addConnector">加</el-button>
                  </div>
                  <ul class="conn-list scroll">
                    <li
                      v-for="item in draft.connectors"
                      :key="item.id || item.model + item.code"
                      class="conn"
                      :class="{ active: item.id === activeConnector }"
                      @click="pickConnector(item.id)"
                    >
                      <div class="line">
                        <span class="code mono">{{ item.code || '（保存后分配编号）' }}</span>
                        <span class="fill" />
                        <span class="close" @click.stop="removeConnector(item)">✕</span>
                      </div>
                      <div class="line sub">
                        <span>{{ item.model }}</span>
                        <span class="fill" />
                        <span>{{ item.cavities }} 孔</span>
                      </div>
                    </li>
                    <li v-if="!draft.connectors.length" class="hint">
                      还没有接插件：右边选一个护套型号加进来
                    </li>
                  </ul>
                </aside>

                <div class="pin-pane">
                  <PinTable
                    v-if="connector && connector.id && pins.length"
                    :pins="pins"
                    :cavities="connector.cavities"
                    :busy="pinBusy"
                    @dirty="pinDirty = true"
                    @save="savePins"
                  />
                  <el-empty
                    v-else-if="draft.connectors.length"
                    description="这个接插件还没保存过：先点上面的「保存」，孔位会按孔数自动铺好"
                    :image-size="70"
                  />
                  <el-empty
                    v-else
                    description="先加一个接插件，孔位表按它的孔数生成"
                    :image-size="70"
                  />
                </div>
              </div>
            </el-tab-pane>

            <el-tab-pane label="导线" name="wires">
              <div class="wire-pane">
                <WireTable
                  :rows="wires.rows.value"
                  :groups="endpointGroupList"
                  :options="endpointList"
                  :history="wires.history.value"
                  :issues="wireIssues"
                  :stats="wireStat"
                  :busy="wireBusy"
                  :can-undo="wires.canUndo.value"
                  :can-redo="wires.canRedo.value"
                  @checkpoint="wires.checkpoint()"
                  @dirty="wires.touch()"
                  @add="wires.add()"
                  @remove="wires.remove($event)"
                  @undo="wires.undo()"
                  @redo="wires.redo()"
                  @save="saveWires"
                  @restore="restoreWires"
                />
                <p v-if="wires.dirty.value" class="placeholder-note">
                  导线有未保存的改动 —— 撤销只活在这次会话里，关掉窗口就没了；
                  存过之后才能从「历史」里翻回去。
                </p>
              </div>
            </el-tab-pane>

            <el-tab-pane label="走向" name="tree">
              <TreeCanvas
                :nodes="treeDoc?.nodes ?? []"
                :segments="treeDoc?.segments ?? []"
                :problems="treeDoc?.problems ?? []"
                :connectors="draft.connectors"
                :busy="treeBusy"
                @seed="seedTree"
              />
            </el-tab-pane>

            <el-tab-pane label="物料" name="bom">
              <BomTable :bom="bom" :busy="bomBusy" @refresh="loadBom" @export="exportBom" />
            </el-tab-pane>

            <el-tab-pane label="完成度" name="progress">
              <ProgressPanel :progress="draft.progress" :wires="wires.stats.value" />
            </el-tab-pane>

          </el-tabs>
        </template>

        <el-empty v-else description="左边选一条线束，或者新建一条" :image-size="80" />
      </section>
    </div>
  </div>
</template>

<style scoped>
.view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.fill {
  flex: 1;
}

.body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 8px;
  padding: 8px;
}

.pane {
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

.list-pane {
  width: 260px;
  flex: none;
}

.detail-pane {
  flex: 1;
  min-width: 0;
}

.pane-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  min-height: 34px;
}

.pane-title {
  font-weight: 600;
  font-size: 13px;
}

.count {
  font-size: 12px;
  color: var(--muted);
}

.dirty {
  font-size: 12px;
  color: var(--card-warn);
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.row {
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  cursor: pointer;
}

.row:hover {
  background: var(--row-hover);
}

.row.active {
  background: var(--accent-soft);
}

.line {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.line.sub {
  color: var(--muted);
  font-size: 11px;
  margin-top: 2px;
}

.code {
  font-size: 12px;
}

.tabs {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.tabs :deep(.el-tabs__content) {
  flex: 1;
  min-height: 0;
}

.tabs :deep(.el-tab-pane) {
  height: 100%;
}

.pins-layout {
  display: flex;
  gap: 8px;
  height: 100%;
  min-height: 0;
  padding: 4px 0;
}

.conn-pane {
  width: 250px;
  flex: none;
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.conn-head {
  display: flex;
  gap: 6px;
  padding-bottom: 6px;
}

.conn-list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  margin: 0;
  padding: 0;
  list-style: none;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.conn {
  padding: 5px 8px;
  border-bottom: 1px solid var(--border);
  cursor: pointer;
}

.conn:hover {
  background: var(--row-hover);
}

.conn.active {
  background: var(--accent-soft);
}

.close {
  color: var(--hint-text);
  font-size: 11px;
  padding: 0 2px;
}

.close:hover {
  color: var(--danger);
}

.hint {
  padding: 10px;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.6;
}

.pin-pane {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.muted {
  color: var(--muted);
}

.placeholder-note {
  padding: 4px 18px;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.7;
}

.wire-pane {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  padding: 4px 0;
}

.mono {
  font-family: var(--font-mono);
}
</style>
