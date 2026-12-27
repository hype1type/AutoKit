<script setup lang="ts">
/**
 * 线组分区（双绞 / 屏蔽）：原来是个弹窗，现在是一个常驻分区。
 *
 * 为什么搬出来：线组和导线是两套数据（组存在 `meta.json`，导线在分片里），
 * 却挤在导线页的一个按钮里 —— 想核一下「P1 到底绞了哪几根」得先开弹窗，
 * 弹窗一关成员数就看不见了。做成分区之后它和「连接」「物料」同级：
 * 左边选线束、点进这一页，看的就是这条束的全部线组。
 *
 * **成员仍不在这里加**：哪几根线被绞在一起，由导线表「线组」那一列说了算
 * （`carre_core::harness::groups`）。这里只管组的属性，成员数是后端反查出来的 ——
 * 两处都能改成员，必然对不上。
 *
 * 保存是**一次存整份**：加一组、改类型、改引出线都算草稿，点「保存线组」才落盘。
 * 删组时后端会把指向它的导线清成未分组，所以存完要让父重读导线表（`saved`）。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { Plus } from '@element-plus/icons-vue'

import type { ConnectorRow, GroupDoc, WireGroupRow } from '../../api/harness'
import { harnessGroups, saveHarnessGroups } from '../../api/harness'
import {
  GROUP_KINDS,
  SHIELD_MATERIALS,
  drainText,
  emptyGroup,
  isShielded,
  isTwisted,
  memberText,
  removeWarning
} from '../../ui/harnessGroup'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'

/** 引出线在界面上是两个控件（选接插件 + 填孔号），存盘还是一个 `c-0001/3`。 */
interface GroupDraft extends WireGroupRow {
  drainConnector: string
  drainPin: string
}

const props = defineProps<{
  harnessId: string
  /** 本束的接插件：引出线要从里面选（人认编号，不认内部 id）。 */
  connectors: ConnectorRow[]
  /** 导线存过一次就 +1：成员数是导线反查的，得重读才准。 */
  reloadKey?: number
}>()

const emit = defineEmits<{
  /** 存过了：父要重读导线（删组会把引用清成未分组）。 */
  saved: []
  /** 组的个数变了：标签角标用。 */
  summary: [count: number]
}>()

const rows = ref<GroupDraft[]>([])
const problems = ref<string[]>([])
const notes = ref<string[]>([])
const unassigned = ref(0)
const busy = ref(false)
const loading = ref(false)
/** 与盘上不同 = 有未保存改动。 */
const dirty = ref(false)
let baseline = ''

const connectorOptions = computed(() =>
  props.connectors
    .filter((item) => item.id)
    .map((item) => ({ value: item.id, label: item.code || item.id }))
)

function split(row: WireGroupRow): GroupDraft {
  const [connector = '', pin = ''] = (row.drain ?? '').split('/')
  return {
    ...row,
    members: [...(row.members ?? [])],
    drainConnector: connector.trim(),
    drainPin: pin.trim()
  }
}

function join(row: GroupDraft): WireGroupRow {
  const connector = row.drainConnector.trim()
  const pin = row.drainPin.trim()
  // 只填了接插件没填孔 = 屏蔽没地方落，交给后端报（这里拼半截反而更难查）
  const drain = connector ? `${connector}/${pin}` : ''
  return {
    id: row.id,
    code: row.code.trim(),
    name: row.name,
    kind: row.kind,
    pitchMm: row.pitchMm,
    shield: row.shield,
    drain,
    remark: row.remark,
    members: row.members
  }
}

function apply(doc: GroupDoc): void {
  rows.value = doc.groups.map(split)
  problems.value = doc.problems
  notes.value = doc.notes
  unassigned.value = doc.unassigned
  baseline = JSON.stringify(rows.value.map(join))
  dirty.value = false
  emit('summary', rows.value.length)
}

async function load(): Promise<void> {
  if (!props.harnessId) return
  loading.value = true
  try {
    apply(await harnessGroups(props.harnessId))
  } catch (err) {
    toastError(err, '读线组')
  } finally {
    loading.value = false
  }
}

onMounted(() => void load())

// 换了线束：读新的那份，别拿上一条的组去改
watch(
  () => props.harnessId,
  () => void load()
)

// 导线存过：成员数变了，重读。有未保存改动时不覆盖（那是人正在改的草稿）
watch(
  () => props.reloadKey,
  () => {
    if (!dirty.value) void load()
  }
)

watch(
  rows,
  () => {
    dirty.value = JSON.stringify(rows.value.map(join)) !== baseline
  },
  { deep: true }
)

function addRow(): void {
  rows.value.push(split(emptyGroup(rows.value)))
}

async function removeRow(index: number): Promise<void> {
  const row = rows.value[index]
  if (!(await confirmAction(removeWarning(join(row)), { danger: true, confirmText: '删除' }))) {
    return
  }
  rows.value.splice(index, 1)
}

/** 引出线的悬浮提示：用编号说（`HX-0101.C03 的 3 号孔`），人认的是编号。 */
function drainHint(row: GroupDraft): string {
  const code =
    connectorOptions.value.find((item) => item.value === row.drainConnector)?.label ??
    row.drainConnector
  if (!code) return drainText('')
  return drainText(`${code}/${row.drainPin}`)
}

/** 节距：人写「20」就是 20mm；写不出来就留空（空 ≠ 0）。 */
function onPitch(row: GroupDraft, text: string): void {
  const value = Number(String(text ?? '').trim())
  row.pitchMm = Number.isFinite(value) && value > 0 ? Math.round(value) : null
}

async function save(): Promise<void> {
  if (!props.harnessId || busy.value) return
  busy.value = true
  try {
    const doc = await saveHarnessGroups(
      props.harnessId,
      rows.value.map(join)
    )
    apply(doc)
    // 删组会顺手清掉导线上的引用 —— 不清的话导线表还显示着已经不存在的组
    if (doc.cleared) {
      toastOk(`线组已保存；${doc.cleared} 根线变成了未分组`)
      emit('saved')
    } else {
      toastOk('线组已保存')
    }
  } catch (err) {
    toastError(err, '保存线组')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="pane">
    <div class="bar">
      <div class="ctx">
        <span class="hint">
          这里只定组的属性。<b>哪几根线属于这一组，在导线表的「线组」列里选</b> ——
          成员由导线反查，不在这里加。
        </span>
      </div>
      <div class="ops">
        <span class="s" :class="{ warn: dirty }">{{ dirty ? '改动未保存' : '与磁盘一致' }}</span>
        <el-button size="small" :icon="Plus" :disabled="loading" @click="addRow">加一组</el-button>
        <el-button size="small" type="primary" :loading="busy" :disabled="!dirty" @click="save">
          保存线组
        </el-button>
      </div>
    </div>

    <div class="rows scroll">
      <div class="row head">
        <span class="c-code">组号</span>
        <span class="c-kind">类型</span>
        <span class="c-name">名称</span>
        <span class="c-num">节距 mm</span>
        <span class="c-shield">屏蔽方式</span>
        <span class="c-drain">引出线</span>
        <span class="c-members">成员</span>
        <span class="c-del" />
      </div>

      <div v-for="(row, index) in rows" :key="row.id || `new-${index}`" class="row">
        <el-input v-model="row.code" class="c-code" size="small" placeholder="P1" />
        <el-select v-model="row.kind" class="c-kind" size="small">
          <el-option v-for="kind in GROUP_KINDS" :key="kind" :label="kind" :value="kind" />
        </el-select>
        <el-input v-model="row.name" class="c-name" size="small" placeholder="CAN 双绞" />

        <el-input
          v-if="isTwisted(row.kind)"
          :model-value="row.pitchMm ?? ''"
          class="c-num"
          size="small"
          placeholder="20"
          @update:model-value="(value: string | number | undefined) => onPitch(row, String(value ?? ''))"
        />
        <span v-else class="c-num muted">—</span>

        <el-select
          v-if="isShielded(row.kind)"
          v-model="row.shield"
          class="c-shield"
          size="small"
          filterable
          allow-create
          clearable
          default-first-option
          placeholder="编织"
        >
          <el-option
            v-for="item in SHIELD_MATERIALS"
            :key="item"
            :label="item"
            :value="item"
          />
        </el-select>
        <span v-else class="c-shield muted">—</span>

        <span v-if="isShielded(row.kind)" class="c-drain drain" :title="drainHint(row)">
          <el-select
            v-model="row.drainConnector"
            size="small"
            clearable
            placeholder="接插件"
            class="drain-conn"
          >
            <el-option
              v-for="item in connectorOptions"
              :key="item.value"
              :label="item.label"
              :value="item.value"
            />
          </el-select>
          <el-input v-model="row.drainPin" size="small" placeholder="孔" class="drain-pin" />
        </span>
        <span v-else class="c-drain muted">—</span>

        <span class="c-members members" :title="row.members.join('、')">
          {{ memberText(row) }}
        </span>
        <span class="c-del close" @click="removeRow(index)">✕</span>
      </div>

      <p v-if="!rows.length" class="empty">
        还没有线组。现场常见的就两种：CAN / 传感器信号的双绞（`P1`），
        和穿在编织网里的屏蔽束（`S1`）。
      </p>
    </div>

    <p class="note muted">
      未分组导线 {{ unassigned }} 根。节的公差（`20±5`）写在「名称」或备注里 ——
      节距这一格存的是标称数值。
    </p>

    <ul v-if="problems.length || notes.length" class="issues">
      <li v-for="item in problems" :key="item" class="bad">{{ item }}</li>
      <li v-for="item in notes" :key="item" class="warn">{{ item }}</li>
    </ul>
  </div>
</template>

<style scoped>
.pane {
  flex: 1;
  height: 100%;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 0 2px 6px;
}

html.is-android .pane {
  padding: 6px 8px 10px;
}

html.is-android .bar {
  flex-wrap: wrap;
  gap: 4px 8px;
}

html.is-android .ops {
  flex-wrap: wrap;
  width: 100%;
}

.bar {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 8px;
}

.ctx {
  flex: 1;
  min-width: 0;
}

.hint {
  font-size: var(--font-size-sm);
  line-height: 1.6;
  color: var(--hint-text);
}

.ops {
  display: flex;
  align-items: center;
  gap: 6px;
  flex: none;
}

.s {
  font-size: var(--font-size-sm);
  color: var(--muted);
}

.s.warn {
  color: var(--card-warn);
}

.rows {
  flex: 1;
  min-height: 0;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.row {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 8px;
  border-bottom: 1px solid var(--border);
}

.row.head {
  position: sticky;
  top: 0;
  z-index: 1;
  background: var(--toolbar-bg);
  font-size: var(--font-size-sm);
  color: var(--muted);
  font-weight: var(--font-weight-semibold);
}

.c-code {
  width: 72px;
  flex: none;
}

.c-kind {
  width: 90px;
  flex: none;
}

.c-name {
  width: 130px;
  flex: none;
}

.c-num {
  width: 68px;
  flex: none;
}

.c-shield {
  width: 88px;
  flex: none;
}

.c-drain {
  width: 190px;
  flex: none;
}

.c-members {
  flex: 1;
  min-width: 0;
}

.c-del {
  width: 20px;
  flex: none;
  text-align: center;
}

.drain {
  display: flex;
  gap: 4px;
}

.drain-conn {
  flex: 1;
  min-width: 0;
}

.drain-pin {
  width: 44px;
  flex: none;
}

.members {
  font-size: var(--font-size-xs);
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.muted {
  color: var(--hint-text);
  font-size: var(--font-size-sm);
}

.close {
  color: var(--hint-text);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.close:hover {
  color: var(--danger);
}

.empty {
  margin: 0;
  padding: 18px;
  text-align: center;
  font-size: var(--font-size-sm);
  line-height: 1.7;
  color: var(--muted);
}

.note {
  flex: 0 0 auto;
  margin: 0;
  font-size: var(--font-size-sm);
}

.issues {
  flex: 0 0 auto;
  margin: 0;
  padding-left: 18px;
  font-size: var(--font-size-sm);
  line-height: 1.7;
}

.issues .bad {
  color: var(--danger);
}

.issues .warn {
  color: var(--card-warn);
}
</style>