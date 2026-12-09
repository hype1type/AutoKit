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
import { computed, onMounted, ref, watch } from 'vue'
import { save as saveDialogFn } from '@tauri-apps/plugin-dialog'

import { listElectric, type PartRow } from '../api/electric'
import {
  deleteHarness,
  harnessBom,
  harnessBomCsv,
  harnessGroups,
  harnessImpact,
  harnessPins,
  harnessWires,
  listHarness,
  loadHarness,
  restoreHarnessWires,
  saveHarness,
  saveHarnessPins,
  saveHarnessWires,
  type BomRow,
  type ConnectorRow,
  type HarnessDoc,
  type HarnessRow,
  type PinSetRow,
  type WireGroupRow
} from '../api/harness'
import BomTable from '../components/harness/BomTable.vue'
import ConnectionPanel from '../components/harness/ConnectionPanel.vue'
import ConnectorDialog from '../components/harness/ConnectorDialog.vue'
import ConnectorNav from '../components/harness/ConnectorNav.vue'
import GroupDialog from '../components/harness/GroupDialog.vue'
import HarnessHead from '../components/harness/HarnessHead.vue'
import HarnessNav from '../components/harness/HarnessNav.vue'
import PinTable from '../components/harness/PinTable.vue'
import ProgressPanel from '../components/harness/ProgressPanel.vue'
import TreeEditor from '../components/harness/TreeEditor.vue'
import WireTable from '../components/harness/WireTable.vue'
import { usePowerOptions } from '../composables/usePowerOptions'
import { useWireEndpoints } from '../composables/useWireEndpoints'
import { useWireTable } from '../composables/useWireTable'
import { writeTextFile } from '../api/system'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { impactMessage, needsImpactConfirm } from '../ui/harnessImpact'
import { useAppStore } from '../stores/app'

const app = useAppStore()

const rows = ref<HarnessRow[]>([])
/** 打开着的那条线束（草稿；`baseline` 是它的原样，用来判断有没有改动）。 */
const draft = ref<HarnessDoc | null>(null)
const baseline = ref('')
/** 当前选中的接插件**下标**（-1 = 没选）。 */
const activeIndex = ref(-1)
const pinSet = ref<PinSetRow | null>(null)
const pinDirty = ref(false)
const pinBusy = ref(false)
const busy = ref(false)
const wireBusy = ref(false)
const bomBusy = ref(false)
/** 物料清单：后端现算的，改完孔位 / 导线要重算（不会自己变）。 */
const bom = ref<BomRow | null>(null)
/**
 * 子面板的重读计数戳。
 *
 * 走向树与连接页各自从磁盘读（它们要跨线束看），线束存过一次就得让它们重读：
 * 接插件被删了，树上会悬空、配对会变成空的。
 */
const reloadKey = ref(0)
const tab = ref('pins')

/**
 * 导线草稿 + 撤销栈。**只有它持导线**，视图和 `WireTable` 都用这一份
 * （保存单位是整张表，再持副本必然漏）。
 */
const wires = useWireTable()
/** 孔位表的两个下拉（保险丝 / 接地点）：全局的，在电源分配页维护。 */
const power = usePowerOptions()

/**
 * 线组清单（导线表那一列的下拉选项）。
 *
 * 和导线分开取：线组存在 meta.json 里，导线在分片里，**改一组的类型不该
 * 把整张导线表重读一遍**。编辑框存过之后（`@saved`）才重取，那边可能顺手
 * 清掉了指向被删组的引用。
 */
const groupRows = ref<WireGroupRow[]>([])
const showGroups = ref(false)

/** 电器库里的护套（加接插件时选型号用）。 */
const housings = ref<PartRow[]>([])

/** 接插件属性弹窗开在哪一条（-1 = 没开）。 */
const editIndex = ref(-1)
const showConnector = ref(false)
const editTarget = computed<ConnectorRow | null>(() =>
  editIndex.value >= 0 ? draft.value?.connectors[editIndex.value] ?? null : null
)

/** 打开属性弹窗：记**下标**不记对象 —— 中途存盘会整份替换，拿着旧对象就改丢了。 */
function openConnector(index: number): void {
  editIndex.value = index
  showConnector.value = true
}

/**
 * 属性弹窗确定：按下标替换草稿里那一条。
 *
 * 这里**不重读孔位**：还没保存，磁盘上仍是旧的孔数。孔数若改了，`PinTable`
 * 会拿新孔数和旧行数比对，自己报「保存时按孔数重铺」—— 比静默重读诚实。
 */
function applyConnector(row: ConnectorRow): void {
  if (!draft.value || editIndex.value < 0) return
  draft.value.connectors[editIndex.value] = row
}

const docDirty = computed(
  () => !!draft.value && JSON.stringify(draft.value) !== baseline.value
)

/**
 * 当前选中的接插件（草稿里那份）。
 *
 * 按**下标**而不是 id 取：新加的接插件 id 是空串（编号要保存后后端才分配），
 * 按 id 匹配永远找不到它 —— 加完选不上，界面停在「还没保存过」。
 */
const connector = computed<ConnectorRow | undefined>(
  () => draft.value?.connectors[activeIndex.value]
)

async function loadList(): Promise<void> {
  try {
    rows.value = await listHarness()
  } catch (err) {
    toastError(err, '读线束清单')
  }
}

/**
 * 新建完一条线束：**先重读清单，再打开它**。
 *
 * 只 `open` 不重读的话，草稿换成了新的那条，左侧清单还是建之前那份 —— 新建
 * 的线束要等下次保存才出现在列表里，看着像「没建成」。
 */
async function created(id: string): Promise<void> {
  await loadList()
  await open(id)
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
    activeIndex.value = doc.connectors.length ? 0 : -1
    await loadPins()
    await loadWires()
    await loadGroups()
    await loadBom()
    reloadKey.value += 1
  } catch (err) {
    toastError(err, '打开线束')
  }
}

async function loadPins(): Promise<void> {
  pinSet.value = null
  pinDirty.value = false
  const connectorId = connector.value?.id ?? ''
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

/** 端点候选、即时提示与统计：四样都是同一份输入的投影，见那个 composable。 */
const wireView = useWireEndpoints(
  () => draft.value?.connectors ?? [],
  () => draft.value?.pins ?? [],
  () => wires.splices.value,
  () => wires.rows.value
)
const endpointGroupList = wireView.groups
const endpointList = wireView.options
const wireIssues = wireView.issues
const wireStat = wireView.stats

async function saveDoc(): Promise<void> {
  if (!draft.value || busy.value) return
  busy.value = true
  try {
    await saveHarness(draft.value)
    // 重新读：接插件的新 id / 编号是后端分配的，不重读界面上的还是空的
    const doc = await loadHarness(draft.value.id)
    draft.value = doc
    baseline.value = JSON.stringify(doc)
    // 重读后接插件顺序不变，下标还能用；只有越界（删空了）才归位
    if (activeIndex.value >= doc.connectors.length) {
      activeIndex.value = doc.connectors.length ? 0 : -1
    }
    await loadList()
    await loadPins()
    await loadWires()
    await loadGroups()
    await loadBom()
    reloadKey.value += 1
    toastOk('线束已保存')
  } catch (err) {
    toastError(err, '保存线束')
  } finally {
    busy.value = false
  }
}

async function remove(): Promise<void> {
  const doc = draft.value
  if (!doc) return
  // 别的线束可能配对到本束的接插件：删完整条线束一身干净，对端红一片
  const impact = await harnessImpact('harness', doc.id, doc.id).catch(() => null)
  const warned = needsImpactConfirm(impact)
  const message = warned
    ? `${impactMessage(impact!, '删除线束')}\n\n整条线束进回收站（不是真删）。`
    : `删除线束「${doc.code}」？整条线束会进回收站（不是真删）。`
  if (
    !(await confirmAction(message, {
      danger: true,
      confirmText: '删除',
      preformatted: warned
    }))
  ) {
    return
  }
  try {
    await deleteHarness(doc.id)
    draft.value = null
    baseline.value = ''
    pinSet.value = null
    activeIndex.value = -1
    wires.load([], [], null, [])
    bom.value = null
    reloadKey.value += 1
    await loadList()
    toastOk('已移入回收站')
  } catch (err) {
    toastError(err, '删除线束')
  }
}

/** 加一个接插件：型号从电器库的护套里选，孔数由型号带出。 */
function addConnector(model: string): void {
  if (!draft.value) return
  const part = housings.value.find((item) => item.code === model)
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
    sheets: [],
    remark: ''
  }
  draft.value.connectors.push(row)
  // 加完就选中它：以前只 push 不选，新的一条 id 为空、按 id 选不上，
  // 界面停在「这个接插件还没保存过」，看着像没加成功
  activeIndex.value = draft.value.connectors.length - 1
  pinSet.value = null
  pinDirty.value = false
}

/**
 * 删一个接插件。
 *
 * 先查它被谁用着（导线 / 配对件 / 走向节点 / 孔位）：这三类断引用都在别的分区里，
 * 删的当下看不见 —— 等打印图纸才发现「线还画着、头没了」。
 *
 * 草稿里刚加的（id 为空）没人引用得到，直接删；查不出来也不拦（删还是要能删）。
 */
async function removeConnector(index: number): Promise<void> {
  const doc = draft.value
  if (!doc) return
  const target = doc.connectors[index]
  if (!target) return
  if (target.id.trim()) {
    const impact = await harnessImpact('connector', target.id, doc.id).catch(() => null)
    if (
      needsImpactConfirm(impact) &&
      !(await confirmAction(impactMessage(impact!, '删接插件'), {
        danger: true,
        confirmText: '删除',
        preformatted: true
      }))
    ) {
      return
    }
  }
  doc.connectors = doc.connectors.filter((item) => item !== target)
  if (index === activeIndex.value) {
    // 删的是当前这条：落到它前一条；删最后一条就落到新的最后一条
    activeIndex.value = doc.connectors.length ? Math.min(index, doc.connectors.length - 1) : -1
    void loadPins()
  } else if (index < activeIndex.value) {
    // 删的是它前面那条：后面全往前挪一位，下标不跟着减，选中的人会悄悄换掉
    activeIndex.value -= 1
  }
}

async function pickConnector(index: number): Promise<void> {
  if (index < 0 || index === activeIndex.value) return
  if (pinDirty.value && !(await confirmAction('孔位有未保存的改动，换一个接插件就丢了。继续吗？', { danger: true }))) {
    return
  }
  activeIndex.value = index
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
async function loadGroups(): Promise<void> {
  if (!draft.value) {
    groupRows.value = []
    return
  }
  try {
    groupRows.value = (await harnessGroups(draft.value.id)).groups
  } catch (err) {
    toastError(err, '读线组')
  }
}

/**
 * 线组存过了：删组会把指向它的导线清成未分组（后端做的），这里要跟上。
 *
 * 导线表**有未保存改动时不能重读** —— 那会把草稿冲掉。改成把草稿里已经失效的
 * 线组清掉：不重读、也不让草稿带着一个不存在的组往下存。
 */
async function onGroupsSaved(): Promise<void> {
  await loadGroups()
  if (!wires.dirty.value) {
    await loadWires()
    return
  }
  const alive = new Set(groupRows.value.map((item) => item.id))
  for (const row of wires.rows.value) {
    if (row.group && !alive.has(row.group)) row.group = ''
  }
  wires.touch()
}

async function loadWires(): Promise<void> {
  if (!draft.value) {
    wires.load([], [], null, [])
    return
  }
  try {
    const doc = await harnessWires(draft.value.id)
    wires.load(doc.wires, doc.splices, doc.stats, doc.history)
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
    const doc = await saveHarnessWires(draft.value.id, wires.rows.value, wires.splices.value)
    // 后端补了 id 与线号，必须用它那份替换（自己留着旧的，下次保存会重复分配）
    wires.commit(doc.wires, doc.splices, doc.stats, doc.history)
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
    wires.commit(doc.wires, doc.splices, doc.stats, doc.history)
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
  await applyNav()
})

/**
 * 从反查页跳过来：「打开这条线束 + 选中这个接插件」。
 *
 * 意图由 `app.requestNav` 留下、这里取走。**没选中就跳过来等于没跳** ——
 * 人点的是某个接插件，落到第一条接插件上会以为数据错了。
 */
async function applyNav(): Promise<void> {
  const intent = app.consumeNav('harness')
  if (!intent?.harnessId) return
  await open(intent.harnessId)
  const target = intent.connector
  const at = target ? draft.value?.connectors.findIndex((item) => item.id === target) ?? -1 : -1
  if (at >= 0) {
    activeIndex.value = at
    tab.value = 'pins'
    await loadPins()
  }
}

// 已经在本页时再跳一次也要动（工具页没换，onMounted 不会再跑）
watch(
  () => app.pendingNav,
  (intent) => {
    if (intent?.tool === 'harness') void applyNav()
  }
)
</script>

<template>
  <div class="view">
    <div class="body">
      <HarnessNav
        :rows="rows"
        :active-id="draft?.id ?? ''"
        @open="open"
        @refresh="loadList"
        @created="created"
      />

      <section class="pane detail-pane">
        <template v-if="draft">
          <HarnessHead
            :doc="draft"
            :dirty="docDirty"
            :busy="busy"
            @save="saveDoc"
            @remove="remove"
          />

          <el-tabs v-model="tab" class="tabs">
            <el-tab-pane label="接插件 / 孔位" name="pins">
              <div class="pins-layout">
                <ConnectorNav
                  :connectors="draft.connectors"
                  :active="activeIndex"
                  :housings="housings"
                  @pick="pickConnector"
                  @add="addConnector"
                  @remove="removeConnector"
                  @edit="openConnector"
                />

                <div class="pin-pane">
                  <PinTable
                    v-if="connector && connector.id && pins.length"
                    :pins="pins"
                    :cavities="connector.cavities"
                    :fuses="power.fuses.value"
                    :grounds="power.grounds.value"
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
                  :splices="wires.splices.value"
                  :groups="endpointGroupList"
                  :wire-groups="groupRows"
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
                  @add-splice="wires.addSplice()"
                  @remove-splice="wires.removeSplice($event)"
                  @undo="wires.undo()"
                  @redo="wires.redo()"
                  @save="saveWires"
                  @restore="restoreWires"
                  @groups="showGroups = true"
                />
                <p v-if="wires.dirty.value" class="placeholder-note">
                  导线有未保存的改动 —— 撤销只活在这次会话里，关掉窗口就没了；
                  存过之后才能从「历史」里翻回去。
                </p>
                <GroupDialog
                  v-model="showGroups"
                  :harness-id="draft.id"
                  :connectors="draft.connectors"
                  @saved="onGroupsSaved"
                />
              </div>
            </el-tab-pane>

            <el-tab-pane label="走向" name="tree">
              <TreeEditor
                :harness-id="draft.id"
                :connectors="draft.connectors"
                :reload-key="reloadKey"
              />
            </el-tab-pane>

            <el-tab-pane label="连接" name="link">
              <ConnectionPanel
                :harness-id="draft.id"
                :connectors="draft.connectors"
                :wires="wires.rows.value"
                :reload-key="reloadKey"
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

    <ConnectorDialog
      v-model="showConnector"
      :connector="editTarget"
      :housings="housings"
      @save="applyConnector"
    />
  </div>
</template>

<style scoped>
.view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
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

.count {
  font-size: 12px;
  color: var(--muted);
}

/* 目录标题行里的小按钮（刷新） */
.icon-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  padding: 0;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--muted);
  cursor: pointer;
  font-size: 13px;
}

.icon-btn:hover {
  background: var(--row-hover);
  color: var(--text);
}

.tabs {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

/*
 * 分区标签自己做，不用 Element Plus 默认那套。
 *
 * 默认是 40px 高 + 20px 缩进 + 主题色粗指示条 —— 在卡片里像一条「工具栏」，
 * 而它其实只是分区名。压到 30px、细下划线、选中只加黑，视线才落在下面的表格上。
 * 16px 左缩进是为了和内容左边缘对齐（默认 20px 会比内容更靠里）。
 */
.tabs :deep(.el-tabs__header) {
  margin: 0 0 8px;
}

.tabs :deep(.el-tabs__nav-wrap) {
  padding-left: 16px;
}

.tabs :deep(.el-tabs__nav-wrap::after) {
  height: 1px;
  background: var(--border);
}

.tabs :deep(.el-tabs__item) {
  height: 30px;
  line-height: 30px;
  padding: 0 12px;
  font-size: 12px;
  color: var(--muted);
}

.tabs :deep(.el-tabs__item:first-child) {
  padding-left: 0;
}

.tabs :deep(.el-tabs__item.is-active) {
  color: var(--text);
  font-weight: 600;
}

.tabs :deep(.el-tabs__active-bar) {
  height: 2px;
  background: var(--text);
}

.tabs :deep(.el-tabs__content) {
  flex: 1;
  min-height: 0;
}

/*
 * 六个分区的内容统一在这里留守白。
 *
 * 各子组件内部只有列间距（`padding: 0 2px` 那种量级），以前靠每个面板自己补，
 * 结果线束头 / 孔位 / 导线全都贴着卡片边缘 —— 表格有边框还好，纯文字（统计、
 * 提示、进度）就直接顶到框上。放在 tab-pane 这一层补，六处必然一致。
 *
 * 16px 而不是 12px：12px 和标签条自身的缩进（`.el-tabs__item` 是 20px）差得不多，
 * 肉眼看还是「贴着边」。留白要么明显、要么别留。
 */
.tabs :deep(.el-tab-pane) {
  height: 100%;
  box-sizing: border-box;
  padding: 6px 16px 12px;
}

/* 左：接插件目录（可收起）；右：孔位表 */
.pins-layout {
  display: flex;
  gap: 10px;
  height: 100%;
  min-height: 0;
  padding: 4px 0 0;
}

.pin-pane {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  min-height: 0;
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

</style>
