<script setup lang="ts">
/**
 * 电源分配 / 接地（电气组，§21）。
 *
 * 这一页回答两句话：
 *  1. **这条保险丝下面挂了谁、够不够**（负载合计 vs 额定，跨线束）；
 *  2. **这个搭铁螺柱上压了哪些线、跨了几条线束**（拆装时会互相牵连）。
 *
 * 和「反查」同一类：**都是跨线束的问题**，放线束详情里做不成 —— 详情每个分区
 * 都只围着一束。所以数据由后端一次汇总（`harness/power.rs`），这里只编辑
 * 保险丝 / 接地点本身，以及显示「谁挂在这儿」。
 *
 * 分工：
 *  - 归属（哪个孔接哪条保险丝 / 哪个接地点）在**孔位表**里改，不在这里 ——
 *    两处都能改归属，必然对不上（§20 第 3 条同一个理由）；
 *  - 这里只改全局实体的属性（编号 / 额定 / 上游 / 位置），成员是只读的反查结果。
 */
import { computed, onMounted, ref } from 'vue'
import { Plus, Refresh } from '@element-plus/icons-vue'

import {
  harnessPower,
  saveHarnessPower,
  type BoxRow,
  type FuseRow,
  type FuseUseRow,
  type GroundRow,
  type PinUseRow,
  type PowerDoc
} from '../api/harness'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import {
  FUSE_KINDS,
  GROUND_KINDS,
  GROUND_MOUNTS,
  ampText,
  chainText,
  duplicateCodes,
  emptyFuse,
  emptyGround,
  fuseTitle,
  groundSummary,
  groundTitle,
  loadText,
  overloadTone,
  parseAmp,
  sourceOptions
} from '../ui/power'

const app = useAppStore()

const doc = ref<PowerDoc | null>(null)
/** 编辑中的两份表（从 `doc` 拷出来，保存成功才换掉 `doc`）。 */
const fuses = ref<FuseRow[]>([])
const grounds = ref<GroundRow[]>([])
const boxes = ref<BoxRow[]>([])
const busy = ref(false)
const dirty = ref(false)
/** 下方「挂在这儿的孔」看的是谁。 */
const picked = ref<{ kind: 'fuse' | 'ground'; id: string } | null>(null)

const problems = computed(() => doc.value?.problems ?? [])
const notes = computed(() => doc.value?.notes ?? [])
const unreadable = computed(() => doc.value?.unreadable ?? [])
/** 编号重复当场标红（等到点保存才报，人得回头找是哪一条）。 */
const dupFuses = computed(() => duplicateCodes(fuses.value.map((fuse) => fuse.code)))
const dupGrounds = computed(() => duplicateCodes(grounds.value.map((ground) => ground.code)))

/** id → 汇总（负载 / 成员都是后端算的，这里只查）。 */
const fuseUse = computed(() => {
  const map = new Map<string, FuseUseRow>()
  for (const item of doc.value?.fuses ?? []) map.set(item.fuse.id, item)
  return map
})
/** 某个接地点压了几根线（新加的行没有 id，返回「—」）。 */
function groundSummaryOf(id: string): string {
  const item = doc.value?.grounds.find((row) => row.ground.id === id)
  return item ? groundSummary(item.members) : '—'
}

/** 选中项的成员（新加的行还没有 id，自然也没有成员）。 */
const members = computed<PinUseRow[]>(() => {
  const target = picked.value
  if (!target?.id) return []
  if (target.kind === 'fuse') return fuseUse.value.get(target.id)?.members ?? []
  return doc.value?.grounds.find((item) => item.ground.id === target.id)?.members ?? []
})

/** 选中项的标题与一句说明。 */
const pickedTitle = computed(() => {
  const target = picked.value
  if (!target) return ''
  if (target.kind === 'fuse') {
    const item = fuseUse.value.get(target.id)
    if (!item) return '新保险丝（还没保存）'
    return `${fuseTitle(item.fuse)} · ${chainText(item.chain)}`
  }
  const item = doc.value?.grounds.find((row) => row.ground.id === target.id)
  return item ? `${groundTitle(item.ground)} · ${item.ground.place || '位置未填'}` : ''
})

const pickedNote = computed(() => {
  const target = picked.value
  if (target?.kind !== 'fuse') return ''
  const item = fuseUse.value.get(target.id)
  if (!item) return ''
  return `负载合计 ${ampText(item.loadMa)}，额定 ${ampText(item.fuse.ratingMa)}`
})

function mark(): void {
  dirty.value = true
}

function apply(next: PowerDoc): void {
  doc.value = next
  fuses.value = next.fuses.map((item) => ({ ...item.fuse }))
  grounds.value = next.grounds.map((item) => ({ ...item.ground }))
  boxes.value = (next.boxes ?? []).map((item) => ({ ...item }))
  dirty.value = false
  // 选中的那条被删掉了就换一条，否则下面空着会让人以为数据丢了
  const target = picked.value
  if (target) {
    const alive =
      target.kind === 'fuse'
        ? next.fuses.some((item) => item.fuse.id === target.id)
        : next.grounds.some((item) => item.ground.id === target.id)
    if (!alive) picked.value = null
  }
  if (!picked.value) {
    const first = next.fuses[0]
    picked.value = first ? { kind: 'fuse', id: first.fuse.id } : null
  }
}

async function load(): Promise<void> {
  if (busy.value) return
  busy.value = true
  try {
    apply(await harnessPower())
  } catch (err) {
    toastError(err, '读电源分配')
  } finally {
    busy.value = false
  }
}

async function save(): Promise<void> {
  if (busy.value) return
  busy.value = true
  try {
    apply(await saveHarnessPower(fuses.value, grounds.value, boxes.value))
    toastOk('电源分配已保存')
  } catch (err) {
    toastError(err, '保存电源分配')
  } finally {
    busy.value = false
  }
}

function addFuse(): void {
  const row = emptyFuse(fuses.value)
  fuses.value.push(row)
  mark()
}

function addGround(): void {
  grounds.value.push(emptyGround(grounds.value))
  mark()
}

function addBox(): void {
  boxes.value.push({
    id: '',
    code: `IP-${boxes.value.length + 1}`,
    name: '',
    supply: 'BAT',
    remark: ''
  })
  mark()
}

function removeBox(index: number): void {
  const row = boxes.value[index]
  if (!row) return
  // 去掉盒体时顺手清掉保险丝上的盒引用，避免保存时被后端悬空引用挡住
  if (row.id) {
    for (const fuse of fuses.value) {
      if (fuse.boxId === row.id) fuse.boxId = ''
    }
  }
  boxes.value.splice(index, 1)
  mark()
}

function boxLabel(box: BoxRow): string {
  return `${box.code || box.id}${box.name ? ` ${box.name}` : ''}`
}

function fuseInBox(boxId: string): FuseRow[] {
  if (!boxId) return []
  return fuses.value.filter((fuse) => fuse.boxId === boxId)
}

function onRating(fuse: FuseRow, text: string): void {
  fuse.ratingMa = parseAmp(String(text))
  mark()
}

/** 删一行：上面挂着孔的话后端会拒（这里先问一句，省得白点一次）。 */
async function removeFuse(index: number): Promise<void> {
  const row = fuses.value[index]
  if (!row) return
  const users = fuseUse.value.get(row.id)?.members.length ?? 0
  const message = users
    ? `${fuseTitle(row)} 上还挂着 ${users} 个孔，删不掉。\n先去孔位表里把这些孔改到别的保险丝，再回来删。`
    : `删除保险丝 ${fuseTitle(row)}？`
  const ok = await confirmAction(message, {
    title: '删除保险丝',
    danger: true,
    preformatted: true
  })
  if (!ok) return
  fuses.value.splice(index, 1)
  if (picked.value?.kind === 'fuse' && picked.value.id === row.id) picked.value = null
  mark()
}

async function removeGround(index: number): Promise<void> {
  const row = grounds.value[index]
  if (!row) return
  const users = doc.value?.grounds.find((item) => item.ground.id === row.id)?.members.length ?? 0
  const message = users
    ? `${groundTitle(row)} 上还接着 ${users} 个孔，删不掉。\n先去孔位表里把这些孔改到别的接地点，再回来删。`
    : `删除接地点 ${groundTitle(row)}？`
  const ok = await confirmAction(message, {
    title: '删除接地点',
    danger: true,
    preformatted: true
  })
  if (!ok) return
  grounds.value.splice(index, 1)
  if (picked.value?.kind === 'ground' && picked.value.id === row.id) picked.value = null
  mark()
}

/** 点一个孔：跳到那条线束并选中它的接插件（不自己切视图，走导航意图）。 */
function openMember(item: PinUseRow): void {
  void app.requestNav({
    tool: 'harness',
    harnessId: item.harnessId,
    connector: item.connectorId
  })
}

onMounted(load)
</script>

<template>
  <div class="view">
    <header class="toolbar">
      <strong>电源分配 / 接地</strong>
      <span class="hint">
        {{ fuses.length }} 条保险丝 · {{ boxes.length }} 个配电盒 · {{ grounds.length }} 个接地点 · 汇总跨全部线束
      </span>
      <span v-if="dirty" class="warn">有未保存的改动</span>
      <span class="fill" />
      <el-button size="small" :icon="Refresh" :loading="busy" @click="load">刷新</el-button>
      <el-button size="small" type="primary" :loading="busy" @click="save">保存</el-button>
    </header>

    <ul v-if="problems.length" class="problems">
      <li v-for="(item, index) in problems" :key="`p-${index}`">{{ item }}</li>
    </ul>
    <ul v-if="notes.length" class="notes">
      <li v-for="(item, index) in notes" :key="`n-${index}`">{{ item }}</li>
    </ul>
    <p v-if="unreadable.length" class="notes">
      {{ unreadable.join('；') }} —— 少一条线束，下面的汇总就不全
    </p>

    <div class="panes">
      <section class="pane">
        <header class="pane-head">
          <span class="pane-title">保险丝</span>
          <span class="count">{{ fuses.length }}</span>
          <span class="fill" />
          <el-button size="small" :icon="Plus" @click="addFuse">加一条</el-button>
        </header>
        <el-table
          :data="fuses"
          size="small"
          height="100%"
          empty-text="还没有保险丝。加一条，再去孔位表把电源孔指过来"
        >
          <el-table-column label="编号" width="86">
            <template #default="{ row }">
              <el-input
                v-model="row.code"
                size="small"
                :class="{ dup: dupFuses.includes(row.code.trim().toLowerCase()) }"
                @update:model-value="mark"
              />
            </template>
          </el-table-column>
          <el-table-column label="额定 A" width="78">
            <template #default="{ row }">
              <el-input
                :model-value="row.ratingMa === null ? '' : String(row.ratingMa / 1000)"
                size="small"
                placeholder="15"
                @update:model-value="(value: string) => onRating(row, value)"
              />
            </template>
          </el-table-column>
          <el-table-column label="型式" width="96">
            <template #default="{ row }">
              <el-select
                v-model="row.kind"
                size="small"
                filterable
                allow-create
                @update:model-value="mark"
              >
                <el-option v-for="kind in FUSE_KINDS" :key="kind" :label="kind" :value="kind" />
              </el-select>
            </template>
          </el-table-column>
          <el-table-column label="上游" min-width="120">
            <template #default="{ row }">
              <el-select
                v-model="row.upstream"
                size="small"
                filterable
                allow-create
                @update:model-value="mark"
              >
                <el-option label="常电 BAT" value="BAT" />
                <el-option label="点火 IG" value="IG" />
                <el-option label="附件 ACC" value="ACC" />
                <el-option
                  v-for="item in sourceOptions(fuses, row.id)"
                  :key="item.id"
                  :label="`上游 ${fuseTitle(item)}`"
                  :value="item.id"
                />
              </el-select>
            </template>
          </el-table-column>
          <el-table-column label="配电盒 / 槽位" width="158">
            <template #default="{ row }">
              <div class="box-cell">
                <el-select
                  v-model="row.boxId"
                  size="small"
                  clearable
                  placeholder="盒体"
                  @update:model-value="mark"
                >
                  <el-option
                    v-for="box in boxes"
                    :key="box.id"
                    :label="boxLabel(box)"
                    :value="box.id"
                  />
                </el-select>
                <el-input
                  v-model="row.slot"
                  size="small"
                  placeholder="槽"
                  class="slot-input"
                  @update:model-value="mark"
                />
              </div>
            </template>
          </el-table-column>
          <el-table-column label="位置" min-width="110">
            <template #default="{ row }">
              <el-input v-model="row.place" size="small" placeholder="IP-1" @update:model-value="mark" />
            </template>
          </el-table-column>
          <el-table-column label="负载 / 额定" width="120">
            <template #default="{ row }">
              <span v-if="fuseUse.get(row.id)" :class="overloadTone(fuseUse.get(row.id)!)">
                {{ loadText(fuseUse.get(row.id)!) }}
              </span>
              <span v-else class="muted">—</span>
            </template>
          </el-table-column>
          <el-table-column label="孔" width="64">
            <template #default="{ row }">
              <el-button
                link
                size="small"
                @click="picked = { kind: 'fuse', id: row.id }"
              >
                {{ fuseUse.get(row.id)?.members.length ?? 0 }}
              </el-button>
            </template>
          </el-table-column>
          <el-table-column width="52">
            <template #default="{ $index }">
              <el-button link size="small" type="danger" @click="removeFuse($index)">删</el-button>
            </template>
          </el-table-column>
        </el-table>
      </section>

      <section class="pane">
        <header class="pane-head">
          <span class="pane-title">接地点</span>
          <span class="count">{{ grounds.length }}</span>
          <span class="fill" />
          <el-button size="small" :icon="Plus" @click="addGround">加一个</el-button>
        </header>
        <el-table
          :data="grounds"
          size="small"
          height="100%"
          empty-text="还没有接地点。加一个（车身螺柱上的记号，G1）"
        >
          <el-table-column label="编号" width="76">
            <template #default="{ row }">
              <el-input
                v-model="row.code"
                size="small"
                :class="{ dup: dupGrounds.includes(row.code.trim().toLowerCase()) }"
                @update:model-value="mark"
              />
            </template>
          </el-table-column>
          <el-table-column label="位置" min-width="130">
            <template #default="{ row }">
              <el-input
                v-model="row.place"
                size="small"
                placeholder="左前轮罩螺柱"
                @update:model-value="mark"
              />
            </template>
          </el-table-column>
          <el-table-column label="型式" width="112">
            <template #default="{ row }">
              <el-select
                v-model="row.kind"
                size="small"
                filterable
                allow-create
                @update:model-value="mark"
              >
                <el-option v-for="kind in GROUND_KINDS" :key="kind" :label="kind" :value="kind" />
              </el-select>
            </template>
          </el-table-column>
          <el-table-column label="固定形式" width="130">
            <template #default="{ row }">
              <el-select
                v-model="row.mount"
                size="small"
                clearable
                filterable
                allow-create
                placeholder="未填"
                @update:model-value="mark"
              >
                <el-option
                  v-for="mount in GROUND_MOUNTS"
                  :key="mount"
                  :label="mount"
                  :value="mount"
                />
              </el-select>
            </template>
          </el-table-column>
          <el-table-column label="压了几根线" width="130">
            <template #default="{ row }">
              <el-button link size="small" @click="picked = { kind: 'ground', id: row.id }">
                {{ groundSummaryOf(row.id) }}
              </el-button>
            </template>
          </el-table-column>
          <el-table-column width="52">
            <template #default="{ $index }">
              <el-button link size="small" type="danger" @click="removeGround($index)">删</el-button>
            </template>
          </el-table-column>
        </el-table>
      </section>
    </div>

    <section class="boxes">
      <header class="pane-head">
        <span class="pane-title">配电盒 / 保险丝盒</span>
        <span class="count">{{ boxes.length }}</span>
        <span class="hint-inline">盒体 → 上游进线；保险丝在上表挂进盒体并填槽位</span>
        <span class="fill" />
        <el-button size="small" :icon="Plus" @click="addBox">加盒体</el-button>
      </header>
      <div v-if="boxes.length" class="box-list">
        <div v-for="(box, index) in boxes" :key="index" class="box-row">
          <el-input v-model="box.code" size="small" class="w-code" placeholder="代号 IP-1" @update:model-value="mark" />
          <el-input v-model="box.name" size="small" class="w-name" placeholder="名称 仪表板保险丝盒" @update:model-value="mark" />
          <el-select
            v-model="box.supply"
            size="small"
            class="w-supply"
            filterable
            allow-create
            placeholder="上游进线"
            @update:model-value="mark"
          >
            <el-option label="常电 BAT" value="BAT" />
            <el-option label="点火 IG" value="IG" />
            <el-option label="附件 ACC" value="ACC" />
            <el-option
              v-for="other in boxes.filter((item) => item !== box)"
              :key="other.id || other.code"
              :label="`上游盒 ${boxLabel(other)}`"
              :value="other.id"
            />
            <el-option
              v-for="fuse in fuses.filter((item) => item.boxId === box.id && box.id)"
              :key="fuse.id"
              :label="`盒内保险丝 ${fuseTitle(fuse)}`"
              :value="fuse.id"
            />
          </el-select>
          <span class="box-slots">
            {{ box.id ? `${fuseInBox(box.id).length} 条保险丝` : '保存后挂保险丝' }}
          </span>
          <span class="fill" />
          <el-button link size="small" type="danger" @click="removeBox(index)">删</el-button>
        </div>
      </div>
      <p v-else class="empty-line">
        还没有配电盒。加一个盒体（如 IP-1 仪表板保险丝盒），再给保险丝选盒体与槽位。
      </p>
    </section>

    <section class="detail">
      <header class="pane-head">
        <span class="pane-title">{{ pickedTitle || '挂在这儿的孔' }}</span>
        <span v-if="pickedNote" class="hint">{{ pickedNote }}</span>
        <span class="fill" />
        <span class="hint-inline">点一行跳到那条线束；归属在孔位表里改</span>
      </header>
      <div v-if="!picked" class="empty-line">
        上面点「孔」那一列，看这条保险丝 / 这个接地点上挂了谁
      </div>
      <el-table
        v-else
        class="member-table"
        :data="members"
        size="small"
        height="100%"
        empty-text="还没挂孔。去线束的孔位表，把「类型」设成电源 / 接地，再选上它"
        @row-click="openMember"
      >
        <el-table-column prop="title" label="孔" min-width="220" show-overflow-tooltip />
        <el-table-column label="线束" width="110">
          <template #default="{ row }">{{ row.harnessCode || '—' }}</template>
        </el-table-column>
        <el-table-column label="功能" min-width="160" show-overflow-tooltip>
          <template #default="{ row }">{{ row.desc || '—' }}</template>
        </el-table-column>
        <el-table-column label="额定电流" width="96">
          <template #default="{ row }">{{ ampText(row.currentMa) }}</template>
        </el-table-column>
      </el-table>
    </section>

  </div>
</template>

<style scoped>
.view {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 12px;
}

.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.fill {
  flex: 1;
}

.hint,
.hint-inline,
.count {
  color: var(--hint-text);
  font-size: 11px;
}

.warn {
  color: var(--card-warn);
  font-size: 12px;
}

.problems,
.notes {
  margin: 0;
  padding: 6px 10px;
  list-style: none;
  font-size: 12px;
  line-height: 1.7;
  border-radius: var(--radius-sm);
}

.problems {
  color: var(--card-error);
  background: var(--card-bg-warn);
  border: 1px solid var(--card-error);
}

.notes {
  color: var(--muted);
  background: var(--panel);
  border: 1px solid var(--border);
}

.panes {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
  /* 两张表各占一半高度，明细区在下面 */
  height: 38%;
  min-height: 160px;
}

.boxes {
  flex: none;
  max-height: 118px;
  overflow-y: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--panel);
}

.box-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 6px 8px;
}

.box-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.w-code {
  width: 92px;
  flex: none;
}

.w-name {
  width: 190px;
  flex: none;
}

.w-supply {
  width: 170px;
  flex: none;
}

.box-slots {
  font-size: 11px;
  color: var(--hint-text);
  white-space: nowrap;
}

.box-cell {
  display: flex;
  align-items: center;
  gap: 3px;
}

.box-cell > :first-child {
  flex: 1;
  min-width: 0;
}

.slot-input {
  width: 44px;
  flex: none;
}

.pane,
.detail {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--panel);
}

.detail {
  flex: 1;
  min-height: 120px;
}

.pane-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 8px;
  border-bottom: 1px solid var(--border);
}

.pane-title {
  font-size: 12px;
  font-weight: 600;
}

.empty-line {
  padding: 14px;
  font-size: 12px;
  color: var(--hint-text);
}

.duplicate :deep(.el-input__wrapper),
.dup :deep(.el-input__wrapper) {
  box-shadow: 0 0 0 1px var(--card-error) inset;
}

.ok {
  color: var(--muted);
}

.muted {
  color: var(--hint-text);
}

</style>
