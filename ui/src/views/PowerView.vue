<script setup lang="ts">
/**
 * 电源分配 / 接地（电气组，§21）—— 方案 A：路径优先 · 三栏工作台。
 *
 * 这一页回答两句话：
 *  1. **这条保险丝下面挂了谁、够不够**（负载合计 vs 额定，跨线束）；
 *  2. **这个搭铁螺柱上压了哪些线、跨了几条线束**（拆装时会互相牵连）。
 *
 * 分工不变：
 *  - 归属（哪个孔接哪条保险丝 / 哪个接地点）在**孔位表**里改，不在这里；
 *  - 这里只改全局实体的属性（编号 / 额定 / 上游 / 位置 / 配电盒归属），
 *    成员是只读的反查结果，点一下跳回对应线束的接插件。
 *
 * 本地编辑副本只有这一份（`fuses` / `grounds` / `boxes`），子组件全部只 emit；
 * 行内显示的负载 / 超载 / 上游链由 `localFuseUse` 在本地行上重算，不等存盘。
 */
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import {
  harnessPower,
  listDevices,
  saveHarnessPower,
  type BoxRow,
  type CalcIssueRow,
  type DeviceRow,
  type FuseRow,
  type FuseUseRow,
  type GroundRow,
  type GroundUseRow,
  type PinUseRow,
  type PowerDoc
} from '../api/harness'
import PowerBoxDialog from '../components/power/PowerBoxDialog.vue'
import PowerCalcBoard from '../components/power/PowerCalcBoard.vue'
import PowerInspector from '../components/power/PowerInspector.vue'
import PowerList from '../components/power/PowerList.vue'
import PowerNav from '../components/power/PowerNav.vue'
import PowerSlotBoard from '../components/power/PowerSlotBoard.vue'
import { mcpEventMatchesProject, useMcpRefresh } from '../composables/useMcpRefresh'
import { usePowerCalc } from '../composables/usePowerCalc'
import { useAppStore } from '../stores/app'
import { askSaveChanges, confirmAction, toastError, toastOk } from '../ui/feedback'
import { clearLeaveGuard, setLeaveGuard } from '../ui/leaveGuard'
import {
  duplicateCodes,
  duplicateSlotKeys,
  effectiveBoxFeeds,
  emptyFuse,
  emptyGround,
  fuseTitle,
  groundTitle,
  resolveFuseBoxFeed,
  slotKey
} from '../ui/power'
import {
  NO_BOX,
  UNSAVED_BOX_PREFIX,
  boxFilterKey,
  localFuseUse,
  workbenchAlerts,
  type PowerAlert,
  type PowerFilter,
  type PowerTab
} from '../ui/powerWorkbench'

const app = useAppStore()

const doc = ref<PowerDoc | null>(null)
/** 编辑中的三份表（从 `doc` 拷出来，保存成功才换掉 `doc`）。 */
const fuses = ref<FuseRow[]>([])
const grounds = ref<GroundRow[]>([])
const boxes = ref<BoxRow[]>([])
const busy = ref(false)
const dirty = ref(false)

const tab = ref<PowerTab>('fuse')
const boxFilter = ref('')
const filter = ref<PowerFilter>('all')
const query = ref('')
const showBoxes = ref(false)
const issuesExpanded = ref(false)
/** 右栏检查器看的是哪一行；新加的行还没有 id，用 `index` 兜底定位。 */
const picked = ref<{ kind: PowerTab; id: string; index: number } | null>(null)
/** 电源页器件下拉仍需要器件清单（配电盒 / 保险丝绑定用）。 */
const wireDevices = ref<DeviceRow[]>([])

/** 只读核算结果（core 生成；草稿编辑时走预览命令覆盖）。 */
const {
  calcDoc,
  calcLoading,
  calcSavingProfile,
  calcError,
  calcIssuesOk,
  loadCalc,
  runPreview,
  saveCalcProfile,
  cancelPreview
} = usePowerCalc({
  fuses,
  grounds,
  boxes,
  dirty,
  active: () => tab.value === 'calc'
})
const allChecksOk = computed(
  () => Boolean(doc.value) && !localAlerts.value.length && calcIssuesOk.value && !calcError.value
)

const problems = computed(() => doc.value?.problems ?? [])
const unreadable = computed(() => doc.value?.unreadable ?? [])
/** 编号重复当场标红（等到点保存才报，人得回头找是哪一条）。 */
const dupFuses = computed(() => duplicateCodes(fuses.value.map((fuse) => fuse.code)))
const dupGrounds = computed(() => duplicateCodes(grounds.value.map((ground) => ground.code)))
const dupSlots = computed(() => duplicateSlotKeys(fuses.value))

/** id → 后端汇总（负载 / 成员是后端算的，这里只查）。 */
const fuseUseMap = computed(() => {
  const map = new Map<string, FuseUseRow>()
  for (const item of doc.value?.fuses ?? []) map.set(item.fuse.id, item)
  return map
})
const groundUseMap = computed(() => {
  const map = new Map<string, GroundUseRow>()
  for (const item of doc.value?.grounds ?? []) map.set(item.ground.id, item)
  return map
})

const selectedFuse = computed<{ row: FuseRow; index: number } | null>(() => {
  const target = picked.value
  if (!target || target.kind !== 'fuse') return null
  let index = -1
  if (target.id) index = fuses.value.findIndex((row) => row.id === target.id)
  if (index < 0 && target.index >= 0 && target.index < fuses.value.length) index = target.index
  return index >= 0 ? { row: fuses.value[index], index } : null
})

const selectedGround = computed<{ row: GroundRow; index: number } | null>(() => {
  const target = picked.value
  if (!target || target.kind !== 'ground') return null
  let index = -1
  if (target.id) index = grounds.value.findIndex((row) => row.id === target.id)
  if (index < 0 && target.index >= 0 && target.index < grounds.value.length) index = target.index
  return index >= 0 ? { row: grounds.value[index], index } : null
})

const selectedFuseRow = computed(() => selectedFuse.value?.row ?? null)
const selectedGroundRow = computed(() => selectedGround.value?.row ?? null)

const selectedFuseUse = computed<FuseUseRow | null>(() => {
  const target = selectedFuse.value
  if (!target) return null
  const base = target.row.id ? fuseUseMap.value.get(target.row.id) ?? null : null
  return localFuseUse(fuses.value, target.row, base)
})

const selectedMembers = computed<PinUseRow[]>(() => {
  if (selectedFuse.value) return selectedFuseUse.value?.members ?? []
  const target = selectedGround.value
  if (!target?.row.id) return []
  return groundUseMap.value.get(target.row.id)?.members ?? []
})

const selectedFuseDup = computed(() => {
  const code = (selectedFuseRow.value?.code ?? '').trim().toLowerCase()
  return Boolean(code) && dupFuses.value.includes(code)
})
const selectedGroundDup = computed(() => {
  const code = (selectedGroundRow.value?.code ?? '').trim().toLowerCase()
  return Boolean(code) && dupGrounds.value.includes(code)
})

/** 顶部提示条：本地重算（边改边变）+ 编号重复。 */
const localAlerts = computed<PowerAlert[]>(() => {
  const base = workbenchAlerts(
    fuses.value,
    grounds.value,
    doc.value?.fuses ?? [],
    doc.value?.grounds ?? [],
    doc.value?.barePower.length ?? 0,
    doc.value?.bareGround.length ?? 0,
    boxes.value
  )
  const out: PowerAlert[] = []
  for (const code of dupFuses.value) {
    const index = fuses.value.findIndex(
      (fuse) => (fuse.code ?? '').trim().toLowerCase() === code
    )
    if (index >= 0) {
      out.push({
        tone: 'danger',
        text: `保险丝编号 ${fuses.value[index].code} 重复：孔会指混，保存前先改开`,
        kind: 'fuse',
        index
      })
    }
  }
  for (const code of dupGrounds.value) {
    const index = grounds.value.findIndex(
      (ground) => (ground.code ?? '').trim().toLowerCase() === code
    )
    if (index >= 0) {
      out.push({
        tone: 'danger',
        text: `接地点编号 ${grounds.value[index].code} 重复：孔会指混，保存前先改开`,
        kind: 'ground',
        index
      })
    }
  }
  return [...out, ...base]
})


const boxCounts = computed<Record<string, number>>(() => {
  const out: Record<string, number> = { [NO_BOX]: 0 }
  boxes.value.forEach((box, index) => {
    out[boxFilterKey(box, index)] = 0
  })
  const byId = new Map<string, string>()
  boxes.value.forEach((box, index) => {
    if (box.id) byId.set(box.id, boxFilterKey(box, index))
  })
  for (const fuse of fuses.value) {
    const key = fuse.boxId ? byId.get(fuse.boxId) : undefined
    if (key) out[key] = (out[key] ?? 0) + 1
    else out[NO_BOX] = (out[NO_BOX] ?? 0) + 1
  }
  return out
})

const boxIssues = computed<Record<string, boolean>>(() => {
  const out: Record<string, boolean> = {}
  const byId = new Map<string, string>()
  boxes.value.forEach((box, index) => {
    const key = boxFilterKey(box, index)
    out[key] = false
    if (box.id) byId.set(box.id, key)
  })
  out[NO_BOX] = false
  for (const fuse of fuses.value) {
    const base = fuse.id ? fuseUseMap.value.get(fuse.id) ?? null : null
    const use = localFuseUse(fuses.value, fuse, base)
    const code = (fuse.code ?? '').trim().toLowerCase()
    const box = fuse.boxId ? boxes.value.find((item) => item.id === fuse.boxId) ?? null : null
    const numericSlot = /^-?\d+$/.test((fuse.slot ?? '').trim())
      ? Number((fuse.slot ?? '').trim())
      : NaN
    const slotOut =
      !!box &&
      (box.slotCount ?? 0) > 0 &&
      numericSlot === numericSlot &&
      (numericSlot < 1 || numericSlot > (box.slotCount ?? 0))
    const bad =
      use.overload ||
      !use.members.length ||
      (Boolean(code) && dupFuses.value.includes(code)) ||
      dupSlots.value.includes(slotKey(fuse.boxId, fuse.slot)) ||
      (!!box && !resolveFuseBoxFeed(fuse, box)) ||
      slotOut
    if (!bad) continue
    const key = fuse.boxId ? byId.get(fuse.boxId) ?? NO_BOX : NO_BOX
    out[key] = true
  }
  return out
})

function mark(): void {
  dirty.value = true
}

function apply(next: PowerDoc): void {
  cancelPreview()
  const prev = picked.value
  doc.value = next
  fuses.value = next.fuses.map((item) => ({ ...item.fuse }))
  grounds.value = next.grounds.map((item) => ({ ...item.ground }))
  boxes.value = (next.boxes ?? []).map((item) => ({ ...item }))
  dirty.value = false

  picked.value = null
  if (prev) {
    const rows = prev.kind === 'fuse' ? fuses.value : grounds.value
    let index = -1
    if (prev.id) index = rows.findIndex((row) => row.id === prev.id)
    if (index < 0 && prev.index >= 0 && prev.index < rows.length) index = prev.index
    if (index >= 0) {
      picked.value = { kind: prev.kind, id: rows[index].id, index }
    }
  }
  if (!picked.value) {
    const firstFuse = fuses.value[0]
    const firstGround = grounds.value[0]
    if (tab.value === 'ground' && firstGround) {
      picked.value = { kind: 'ground', id: firstGround.id, index: 0 }
    } else if (firstFuse) {
      picked.value = { kind: 'fuse', id: firstFuse.id, index: 0 }
    } else if (firstGround) {
      picked.value = { kind: 'ground', id: firstGround.id, index: 0 }
    }
  }
}

/** 首屏拉器件清单（上游端口下拉要用）；读不到不挡电源页，只是端口下拉为空。 */
async function loadDevices(): Promise<DeviceRow[]> {
  try {
    return await listDevices()
  } catch {
    return []
  }
}

async function load(): Promise<void> {
  if (busy.value) return
  busy.value = true
  try {
    const [next, devices] = await Promise.all([harnessPower(), loadDevices()])
    wireDevices.value = devices
    apply(next)
    void loadCalc()
  } catch (err) {
    toastError(err, '读电源分配')
  } finally {
    busy.value = false
  }
}

/** 显式逻辑导线入口：跳到「导线 → 显式逻辑导线」。 */
function openLogicalWires(): void {
  void app.requestNav({ tool: 'wires', tab: 'logical' })
}

async function save(): Promise<boolean> {
  if (busy.value) return false
  busy.value = true
  try {
    apply(await saveHarnessPower(fuses.value, grounds.value, boxes.value))
    toastOk('电源分配已保存')
    void loadCalc()
    return true
  } catch (err) {
    toastError(err, '保存电源分配')
    return false
  } finally {
    busy.value = false
  }
}

/** 放弃草稿：用最近一次读到的 `doc` 重填三份表（不重新请求后端）。 */
async function discard(): Promise<void> {
  if (busy.value || !dirty.value) return
  const ok = await confirmAction('放弃当前所有未保存的改动，恢复到最近一次保存的内容？', {
    title: '放弃修改',
    danger: true,
    confirmText: '放弃修改'
  })
  if (!ok) return
  if (doc.value) {
    apply(doc.value)
    void loadCalc()
  } else await load()
  toastOk('已放弃未保存的改动')
}

/** 刷新按钮：有草稿时先问「保存 / 不保存 / 取消」，不能直接覆盖。 */
async function refresh(): Promise<void> {
  if (busy.value) return
  if (dirty.value) {
    const choice = await askSaveChanges('刷新')
    if (choice === 'cancel') return
    if (choice === 'save') {
      await save()
      return
    }
  }
  await load()
}

/** 离开本页（切工具 / 切项目 / 点成员跳线束）之前先把草稿处理掉。 */
async function leaveGuard(): Promise<boolean> {
  if (!dirty.value) return true
  const choice = await askSaveChanges('离开')
  if (choice === 'save') return save()
  return choice === 'discard'
}

function selectTab(next: PowerTab): void {
  tab.value = next
  boxFilter.value = ''
  filter.value = 'all'
  // 槽位视图占满中右两栏，不进入列表/检查器；
  if (next === 'slots') return
  // 核算页签独立占满中右两栏；进来时如果草稿有改动就先按草稿预览一次。
  if (next === 'calc') {
    cancelPreview()
    if (dirty.value) void runPreview()
    else if (!calcDoc.value || calcError.value) void loadCalc()
    return
  }
  if (picked.value?.kind === next) return
  const rows = next === 'fuse' ? fuses.value : grounds.value
  picked.value = rows[0] ? { kind: next, id: rows[0].id, index: 0 } : null
}

function selectBox(key: string): void {
  boxFilter.value = boxFilter.value === key ? '' : key
  tab.value = 'fuse'
  filter.value = 'all'
  if (picked.value?.kind === 'fuse') return
  const first = fuses.value[0]
  picked.value = first ? { kind: 'fuse', id: first.id, index: 0 } : null
}

function pickFuse(index: number): void {
  const row = fuses.value[index]
  if (!row) return
  tab.value = 'fuse'
  picked.value = { kind: 'fuse', id: row.id, index }
}

/** 槽位视图点保险丝：切回保险丝 tab，并过滤到它所属配电盒。 */
function pickSlotFuse(index: number): void {
  const row = fuses.value[index]
  if (!row) return
  const boxIndex = row.boxId ? boxes.value.findIndex((box) => box.id === row.boxId) : -1
  boxFilter.value =
    boxIndex >= 0 ? boxFilterKey(boxes.value[boxIndex], boxIndex) : NO_BOX
  tab.value = 'fuse'
  filter.value = 'all'
  query.value = ''
  picked.value = { kind: 'fuse', id: row.id, index }
}

/** 槽位网格内拖动：把保险丝调到目标盒体的目标槽位（跨盒时清掉旧盒的馈电归属）。 */
function onSlotMove(payload: { index: number; boxId: string; slot: string }): void {
  const row = fuses.value[payload.index]
  const box = boxes.value.find((item) => item.id === payload.boxId)
  if (!row || !box) return
  const changedBox = row.boxId !== payload.boxId
  row.boxId = payload.boxId
  row.slot = payload.slot
  if (changedBox) row.feed = undefined
  mark()
}

/** 空槽直接新建：在该盒该槽位落一条新保险丝（单馈电盒顺手归属馈电），随后跳去编辑详情。 */
function onSlotCreate(payload: { boxId: string; slot: string }): void {
  const box = boxes.value.find((item) => item.id === payload.boxId)
  if (!box) return
  const row = emptyFuse(fuses.value)
  row.boxId = box.id
  row.slot = payload.slot
  const feeds = effectiveBoxFeeds(box)
  if (feeds.length === 1) row.feed = feeds[0].code
  fuses.value.push(row)
  mark()
  pickSlotFuse(fuses.value.length - 1)
}

function pickGround(index: number): void {
  const row = grounds.value[index]
  if (!row) return
  tab.value = 'ground'
  picked.value = { kind: 'ground', id: row.id, index }
}

function pickAlert(alert: PowerAlert): void {
  if (alert.kind !== 'fuse' && alert.kind !== 'ground') return
  if (alert.index === undefined) return
  const rows = alert.kind === 'fuse' ? fuses.value : grounds.value
  const index = Math.min(Math.max(alert.index, 0), rows.length - 1)
  if (index < 0 || !rows[index]) return
  tab.value = alert.kind
  boxFilter.value = ''
  filter.value = 'all'
  query.value = ''
  picked.value = { kind: alert.kind, id: rows[index].id, index }
}

function onAdd(): void {
  if (tab.value === 'fuse') addFuse()
  else addGround()
}

function addFuse(): void {
  const row = emptyFuse(fuses.value)
  const key = boxFilter.value
  if (key && key !== NO_BOX && !key.startsWith(UNSAVED_BOX_PREFIX)) {
    const box = boxes.value.find((item) => item.id === key)
    if (box?.id) {
      row.boxId = box.id
      row.slot = ''
    }
  }
  fuses.value.push(row)
  tab.value = 'fuse'
  filter.value = 'all'
  query.value = ''
  if (boxFilter.value.startsWith(UNSAVED_BOX_PREFIX)) boxFilter.value = ''
  picked.value = { kind: 'fuse', id: '', index: fuses.value.length - 1 }
  mark()
}

function addGround(): void {
  grounds.value.push(emptyGround(grounds.value))
  tab.value = 'ground'
  boxFilter.value = ''
  filter.value = 'all'
  query.value = ''
  picked.value = { kind: 'ground', id: '', index: grounds.value.length - 1 }
  mark()
}

function patchFuse(patch: Partial<FuseRow>): void {
  const target = selectedFuse.value
  if (!target) return
  Object.assign(target.row, patch)
  mark()
}

function patchGround(patch: Partial<GroundRow>): void {
  const target = selectedGround.value
  if (!target) return
  Object.assign(target.row, patch)
  mark()
}

function addBox(): void {
  boxes.value.push({
    id: '',
    code: `IP-${boxes.value.length + 1}`,
    name: '',
    supply: 'BAT',
    feeds: [{ code: 'BAT', upstream: 'BAT', ratingMa: null }],
    slotCount: 0,
    remark: ''
  })
  mark()
}

function patchBox(index: number, patch: Partial<BoxRow>): void {
  const row = boxes.value[index]
  if (!row) return
  Object.assign(row, patch)
  mark()
}

function removeBox(index: number): void {
  const row = boxes.value[index]
  if (!row) return
  // 去掉盒体时顺手清掉保险丝上的盒引用，避免保存时被后端悬空引用挡住
  if (row.id) {
    for (const fuse of fuses.value) {
      if (fuse.boxId === row.id) {
        fuse.boxId = undefined
        fuse.feed = undefined
      }
    }
  }
  const wasUnsavedFilter = boxFilter.value.startsWith(UNSAVED_BOX_PREFIX)
  boxes.value.splice(index, 1)
  if (boxFilter.value === row.id || wasUnsavedFilter) boxFilter.value = ''
  mark()
}

function syncPickedAfterRemove(kind: PowerTab, removedIndex: number, removedId: string): void {
  const current = picked.value
  if (!current || current.kind !== kind) return
  const rows = kind === 'fuse' ? fuses.value : grounds.value
  if (current.id && current.id !== removedId) return
  if ((current.id && current.id === removedId) || (!current.id && current.index === removedIndex)) {
    const next = Math.min(removedIndex, rows.length - 1)
    picked.value = next >= 0 ? { kind, id: rows[next].id, index: next } : null
    return
  }
  if (!current.id && current.index > removedIndex) {
    picked.value = { ...current, index: current.index - 1 }
  }
}

/** 删一行：上面挂着孔的话后端会拒（这里先问一句，省得白点一次）。 */
async function removeFuse(index: number): Promise<void> {
  const row = fuses.value[index]
  if (!row) return
  const users = row.id ? fuseUseMap.value.get(row.id)?.members.length ?? 0 : 0
  const message = users
    ? `${fuseTitle(row)} 上还挂着 ${users} 个孔，删不掉。\n先去孔位表里把这些孔改到别的保险丝，再回来删。`
    : `删除保险丝 ${fuseTitle(row)}？`
  const ok = await confirmAction(message, {
    title: '删除保险丝',
    danger: true,
    preformatted: true
  })
  if (!ok) return
  const removedId = row.id
  fuses.value.splice(index, 1)
  syncPickedAfterRemove('fuse', index, removedId)
  mark()
}

async function removeGround(index: number): Promise<void> {
  const row = grounds.value[index]
  if (!row) return
  const users = row.id ? groundUseMap.value.get(row.id)?.members.length ?? 0 : 0
  const message = users
    ? `${groundTitle(row)} 上还接着 ${users} 个孔，删不掉。\n先去孔位表里把这些孔改到别的接地点，再回来删。`
    : `删除接地点 ${groundTitle(row)}？`
  const ok = await confirmAction(message, {
    title: '删除接地点',
    danger: true,
    preformatted: true
  })
  if (!ok) return
  const removedId = row.id
  grounds.value.splice(index, 1)
  syncPickedAfterRemove('ground', index, removedId)
  mark()
}

function onDeleteFuse(): void {
  if (selectedFuse.value) void removeFuse(selectedFuse.value.index)
}

function onDeleteGround(): void {
  if (selectedGround.value) void removeGround(selectedGround.value.index)
}

function pickCalcRow(kind: 'fuse' | 'ground', id: string): void {
  const rows = kind === 'fuse' ? fuses.value : grounds.value
  const index = rows.findIndex((row) => row.id === id)
  if (index < 0) return
  boxFilter.value = ''
  filter.value = 'all'
  query.value = ''
  if (kind === 'fuse') pickFuse(index)
  else pickGround(index)
}

function jumpCalcIssue(issue: CalcIssueRow): void {
  if (issue.fuseId && fuses.value.some((row) => row.id === issue.fuseId)) return pickCalcRow('fuse', issue.fuseId)
  if (issue.groundId && grounds.value.some((row) => row.id === issue.groundId)) return pickCalcRow('ground', issue.groundId)
  if (!issue.harnessId) return
  if (issue.wireId) {
    void app.requestNav({ tool: 'wires', harnessId: issue.harnessId, tab: 'wires', wireId: issue.wireId })
    return
  }
  void app.requestNav({
    tool: 'harness',
    harnessId: issue.harnessId,
    connector: issue.connectorId,
    pinNo: issue.pin,
    calcIssueKey: issue.key
  })
}

/** 点一个孔：跳到那条线束并选中它的接插件（不自己切视图，走导航意图）。 */
function openMember(item: PinUseRow): void {
  void app.requestNav({
    tool: 'harness',
    harnessId: item.harnessId,
    connector: item.connectorId
  })
}

async function applyPowerNav(): Promise<void> {
  const intent = app.consumeNav('power')
  if (!intent) return
  if (intent.fuseId && fuses.value.some((row) => row.id === intent.fuseId)) return pickCalcRow('fuse', intent.fuseId)
  if (intent.groundId && grounds.value.some((row) => row.id === intent.groundId)) return pickCalcRow('ground', intent.groundId)
  if (intent.powerTab === 'calc' || intent.calcIssueKey) return selectTab('calc')
  const boxId = intent.boxId
  if (!boxId) return
  const index = boxes.value.findIndex((box) => box.id === boxId)
  if (index < 0) return
  boxFilter.value = boxFilterKey(boxes.value[index], index)
  tab.value = 'fuse'
  filter.value = 'all'
  query.value = ''
}

useMcpRefresh(async (event) => {
  if (!mcpEventMatchesProject(event, app.projectId)) return
  if (event.scope === 'device') {
    // 电源页的配电盒 / 保险丝 / 接地会引用器件，器件列表不能留着旧的
    wireDevices.value = await loadDevices()
    if (busy.value || dirty.value) return
    await load()
    return
  }
  if (event.scope === 'harness' || event.scope === 'connector_library') {
    // 孔位 / 导线 / 端子库变了，核算结果跟着变；电源草稿有未保存改动时不动它
    if (!busy.value && !dirty.value) void loadCalc()
    return
  }
  if (event.scope !== 'power' || busy.value) return
  if (dirty.value) {
    toastOk('MCP 已修改电源分配 / 接地；当前有未保存改动，草稿已保留')
    return
  }
  await load()
  toastOk('MCP 已修改电源分配 / 接地，已刷新')
})

onMounted(async () => {
  setLeaveGuard(leaveGuard)
  await load()
  await applyPowerNav()
})

onBeforeUnmount(() => {
  clearLeaveGuard(leaveGuard)
})
</script>

<template>
  <div class="view pw-page">
    <div class="pw-top">
      <div class="pw-top-title">
        <b>电源分配 / 接地</b>
        <span v-if="allChecksOk" class="pw-ok-inline"><i />全部电源与接地检查通过</span>
        <span v-if="dirty" class="pw-dirty"><i />有未保存的改动</span>
      </div>
      <span class="fill" />
      <button type="button" class="pw-topbtn" :disabled="busy" @click="openLogicalWires">显式逻辑导线</button>
      <button type="button" class="pw-topbtn" :disabled="busy" @click="refresh">
        <el-icon :class="{ spinning: busy }"><Refresh /></el-icon>
        <span>刷新</span>
      </button>
      <button
        type="button"
        class="pw-topbtn discard"
        :disabled="busy || !dirty"
        title="放弃未保存的改动，恢复上次保存的内容"
        @click="discard"
      >放弃修改</button>
      <button type="button" class="pw-topbtn primary" :disabled="busy" @click="save">保存</button>
    </div>

    <ul v-if="problems.length" class="pw-problems">
      <li v-for="(item, index) in problems" :key="`p-${index}`">{{ item }}</li>
    </ul>
    <p v-if="unreadable.length" class="pw-unreadable">
      {{ unreadable.join('；') }} —— 少一条线束，下面的汇总就不全
    </p>

    <section
      v-if="doc && localAlerts.length"
      class="pw-issues"
      :class="{ expanded: issuesExpanded }"
    >
      <template v-if="localAlerts.length">
        <template v-if="!issuesExpanded">
          <button
            v-for="(alert, index) in localAlerts.slice(0, 2)"
            :key="`a-${index}`"
            type="button"
            class="pw-issue-chip"
            :title="alert.text"
            @click="pickAlert(alert)"
          >
            <span class="dot" :class="alert.tone" />
            <span class="txt">{{ alert.text }}</span>
          </button>
          <button
            v-if="localAlerts.length > 2"
            type="button"
            class="pw-more"
            @click="issuesExpanded = true"
          >
            还有 {{ localAlerts.length - 2 }} 项
          </button>
        </template>
        <template v-else>
          <button
            v-for="(alert, index) in localAlerts"
            :key="`ae-${index}`"
            type="button"
            class="pw-issue-chip"
            :title="alert.text"
            @click="pickAlert(alert)"
          >
            <span class="dot" :class="alert.tone" />
            <span class="txt">{{ alert.text }}</span>
          </button>
          <button type="button" class="pw-more" @click="issuesExpanded = false">收起</button>
        </template>
      </template>
    </section>

    <div class="pw-body">
      <PowerNav
        :tab="tab"
        :box-filter="boxFilter"
        :boxes="boxes"
        :fuse-count="fuses.length"
        :ground-count="grounds.length"
        :issue-count="calcDoc?.issues.length ?? 0"
        :box-counts="boxCounts"
        :box-issues="boxIssues"
        @update:tab="selectTab"
        @update:boxFilter="selectBox"
        @manage="showBoxes = true"
      />

      <PowerSlotBoard
        v-if="tab === 'slots'"
        class="pw-slot-board"
        :boxes="boxes"
        :fuses="fuses"
        @pick-fuse="pickSlotFuse"
        @move-fuse="onSlotMove"
        @create-fuse="onSlotCreate"
        @manage="showBoxes = true"
      />

      <PowerCalcBoard
        v-if="tab === 'calc'"
        class="pw-calc-board"
        :doc="calcDoc"
        :loading="calcLoading"
        :saving-profile="calcSavingProfile"
        :error="calcError"
        :dirty="dirty"
        @save-profile="saveCalcProfile"
        @pick-fuse="(id: string) => pickCalcRow('fuse', id)"
        @pick-ground="(id: string) => pickCalcRow('ground', id)"
        @jump="jumpCalcIssue"
      />

      <PowerList
        v-if="tab !== 'slots' && tab !== 'calc'"
        :tab="tab"
        :fuses="fuses"
        :grounds="grounds"
        :boxes="boxes"
        :fuse-use-map="fuseUseMap"
        :ground-use-map="groundUseMap"
        :query="query"
        :filter="filter"
        :box-filter="boxFilter"
        :selected-kind="picked?.kind ?? null"
        :selected-index="picked?.index ?? -1"
        :dup-fuses="dupFuses"
        :dup-grounds="dupGrounds"
        :dup-slots="dupSlots"
        @update:query="query = $event"
        @update:filter="filter = $event"
        @pick-fuse="pickFuse"
        @pick-ground="pickGround"
        @add="onAdd"
      />

      <PowerInspector
        v-if="tab !== 'slots' && tab !== 'calc' && selectedFuseRow"
        kind="fuse"
        :fuse="selectedFuseRow"
        :use="selectedFuseUse"
        :members="selectedMembers"
        :boxes="boxes"
        :fuses="fuses"
        :devices="wireDevices"
        :duplicate="selectedFuseDup"
        @patch-fuse="patchFuse"
        @delete="onDeleteFuse"
        @jump="openMember"
      />
      <PowerInspector
        v-else-if="tab !== 'slots' && tab !== 'calc' && selectedGroundRow"
        kind="ground"
        :ground="selectedGroundRow"
        :members="selectedMembers"
        :boxes="boxes"
        :fuses="fuses"
        :duplicate="selectedGroundDup"
        @patch-ground="patchGround"
        @delete="onDeleteGround"
        @jump="openMember"
      />
      <aside v-else-if="tab !== 'slots' && tab !== 'calc'" class="pw-insp-empty">在左边选一条保险丝或接地点，看负载、上游与挂着的孔。</aside>
    </div>

    <PowerBoxDialog
      v-model="showBoxes"
      :boxes="boxes"
      :fuses="fuses"
      :devices="wireDevices"
      @add="addBox"
      @patch="patchBox"
      @remove="removeBox"
    />
  </div>
</template>

<style scoped src="./PowerView.css"></style>
