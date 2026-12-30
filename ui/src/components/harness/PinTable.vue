<script setup lang="ts">
/**
 * 孔位表：一个接插件一张。
 *
 * **就地改父给的那份 `pins`**（不另存副本）—— 保存单位就是整张表，子组件再持一份
 * 副本，保存时必然漏。这和 `EntryTable` 同理（AGENTS §1.2 里那条唯一的例外）。
 *
 * **孔号不许改**：它由护套孔数生成，是接插件内的唯一键。给自由填就等于允许
 * 「孔号写错」——那类错在手工图纸里最常见，装车就是烧线。
 *
 * 单位：线径内部存 `mm² × 100`、电流存 mA（§6）。输入框做换算，不存字符串。
 *
 * 版式：顶部一条上下文带（编号 · 型号 · 孔数 · 角色 · 图页），表里 12 列，
 * 底部一条口径说明。窗口窄时**表内横滚、孔号列冻住**，而不是把后三列裁掉。
 */
import { computed } from 'vue'

import type { DeviceRow, FunctionalPort, FuseRow, GroundRow, PinRow } from '../../api/harness'
import Mm2Input from '../common/Mm2Input.vue'
import DraftInput from '../common/DraftInput.vue'
import { ampText as ampOf, fuseTitle, groundTitle } from '../../ui/power'
import {
  descCandidates,
  matchSignal,
  normSignal,
  signalOptions,
  type SignalUsage
} from '../../ui/signalRules'
import { applyPinSignal, unmatchedCount } from '../../ui/pinState'
import { useTerminalRules } from '../../composables/useTerminalBooks'

const props = defineProps<{
  pins: PinRow[]
  /** 孔数：与表长度不一致时说明护套型号换过，要提示重铺。 */
  cavities: number
  /** 这个接插件的身份（顶部那条上下文）。 */
  ctx?: {
    code: string
    name?: string
    model: string
    cavities: number
    role: string
    sheets: string[]
    remark: string
  } | null
  /** 全局的保险丝 / 接地点（孔位表里只选「哪一条」，属性在电源分配页改）。 */
  fuses?: FuseRow[]
  grounds?: GroundRow[]
  /** 项目器件（孔位表里把孔绑到器件功能端口）。 */
  devices?: DeviceRow[]
  /** 本束各信号名的分布（跨全部接插件）：用来标「×32」和列出都在哪。 */
  usage?: SignalUsage[]
  /** 这次读进来的孔位补了几个缺字段（老数据）。非 0 就在提示条上说一句。 */
  padded?: number
  /** 正在存盘。 */
  busy?: boolean
  /** 有未保存的改动（页脚上写一句，别让人以为已经落了盘）。 */
  dirty?: boolean
  /**
   * 接插件库里能选的端子系列（去重后的 `series`，如 `6.3` / `1.5`）。
   *
   * 只作候选：这一格仍允许写库外的系列（新端子还没录入库时也得能填）。
   */
  series?: string[]
}>()

const emit = defineEmits<{
  (e: 'dirty'): void
  (e: 'save'): void
  (e: 'cancel'): void
}>()

const STATES = ['已用', '空置', '预留']
const KINDS = ['电源', '接地', '信号', '总线', '模拟', '屏蔽']
const DIRS = ['入', '出', '双向']

/**
 * 当前公司那册端子代号表（设置里切换）：所有查表都走它，**不要退回
 * `BUILTIN_RULES`** —— 那等于用户切了公司却没生效。
 */
const { rules: terminalRules, currentBook } = useTerminalRules()

/**
 * 读一个字符串字段：缺键给空串。
 *
 * 孔位是从 JSON 文件起来的，老版本存的文件少几个键（`代号`、`描述来源`，甚至 `类型`）——
 * 一个 `.trim()` 打在 `undefined` 上就会把整页带崩，而这本来只是一行数据不完整。
 */
function textOf(value: unknown): string {
  return typeof value === 'string' ? value : ''
}

/** 本束各代号的分布。父层给的是全局的；本表新加、还没保存的孔靠自己补。 */
const usageMap = computed(() => {
  const map = new Map<string, SignalUsage>()
  for (const item of props.usage ?? []) map.set(item.key, item)
  return map
})

function usageOf(pin: PinRow): SignalUsage | null {
  const key = normSignal(pin.code) || normSignal(pin.signal)
  if (!key) return null
  return usageMap.value.get(key) ?? null
}

/** `×32` 角标的悬停文案：这个代号在本束里都落在哪。 */
function usageTitle(pin: PinRow): string {
  const hit = usageOf(pin)
  if (!hit) return ''
  const places = hit.places.join('、')
  const more = hit.count > hit.places.length ? ` 等 ${hit.count} 处` : ''
  return `${hit.signal} 在本束共 ${hit.count} 处：${places}${more}`
}

/**
 * 端子代号下拉：当前那册代号表 + 本束已有的写法，按出处分组。
 *
 * 只有在「本束已用」里出现过、又不在任何规则里的名字才算另一组 —— 那多半是
 * 这个人自己的叫法，不该被规则的默认值盖掉。
 */
const sigOptions = computed(() => signalOptions(props.usage ?? [], terminalRules.value))

/**
 * 描述候选：同代号在本束里已经用过的说法 + 规则默认那句。
 *
 * 用户点一下就等于「照这一处抄」，措辞从此统一 —— 以前是靠人手复制
 * 「常电电源」32 遍。按代号缓存，别每行现算一遍。
 */
const descOptionsMap = computed(() => {
  const map = new Map<string, { label: string; options: { value: string; label: string }[] }[]>()
  for (const pin of props.pins) {
    const key = normSignal(pin.code) || normSignal(pin.signal)
    if (!key || map.has(key)) continue
    const groups: { label: string; options: { value: string; label: string }[] }[] = []
    const used = descCandidates(props.pins, key, (row) => `${textOf(row.no)} 号孔`)
    if (used.length) {
      groups.push({
        label: '本束同代号用过',
        options: used.map((item) => ({
          value: item.desc,
          label: `${item.desc} · ${item.count} 处（${item.from}）`
        }))
      })
    }
    const rule = matchSignal(key, terminalRules.value)?.rule
    if (rule) {
      groups.push({
        label: `规则：${rule.standard}`,
        options: [{ value: rule.desc, label: `${rule.desc}（${rule.code}）` }]
      })
    }
    if (groups.length) map.set(key, groups)
  }
  return map
})

function descOptionsOf(pin: PinRow): { label: string; options: { value: string; label: string }[] }[] {
  const key = normSignal(pin.code) || normSignal(pin.signal)
  return key ? (descOptionsMap.value.get(key) ?? []) : []
}

/** 认不出的端子代号个数：这些孔的描述得自己写。 */
const unmatched = computed(() => unmatchedCount(props.pins, terminalRules.value))

/** 类型不在词表里的孔：`搭铁` 这种 —— 按类型做的检查会对它们静默失效。 */
const offVocab = computed(
  () =>
    props.pins.filter((pin) => {
      const kind = textOf(pin.kind).trim()
      return kind !== '' && !KINDS.includes(kind)
    }).length
)

/**
 * 改端子代号：内部代号跟着走、规则只填空位，**填了代号就把孔标成「已用」**。
 * 规则本身在 `ui/pinState.ts`（纯函数，能单独测），这里只负责写回 + 标脏。
 */
function onSignal(pin: PinRow, value: unknown): void {
  applyPinSignal(pin, value, terminalRules.value)
  emit('dirty')
}

/** 改描述：标「手动」，从此不再被规则覆盖。 */
function onDesc(pin: PinRow, value: unknown): void {
  const text = String(value ?? '')
  pin.desc = text
  pin.descSrc = text.trim() ? '手动' : ''
  emit('dirty')
}

function fuseTerminalOf(pin: PinRow): 'IN' | 'OUT' {
  return pin.fuseTerminal === 'IN' ? 'IN' : 'OUT'
}

function onFuse(pin: PinRow, value: unknown): void {
  pin.fuse = String(value ?? '')
  if (!pin.fuse) pin.fuseTerminal = ''
  else if (pin.fuseTerminal !== 'IN' && pin.fuseTerminal !== 'OUT') pin.fuseTerminal = 'OUT'
  emit('dirty')
}

function onFuseTerminal(pin: PinRow, value: unknown): void {
  pin.fuseTerminal = value === 'IN' ? 'IN' : 'OUT'
  emit('dirty')
}

/** 电源孔没选保险丝 / 接地孔没选接地点 —— 提示用，不挡保存（还没填完）。 */
const noSource = computed(
  () =>
    props.pins.filter(
      (pin) =>
        pin.state === '已用' &&
        ((pin.kind === '电源' && !pin.fuse.trim()) || (pin.kind === '接地' && !pin.ground.trim()))
    ).length
)

const used = computed(() => props.pins.filter((pin) => pin.state === '已用').length)
const blank = computed(() => props.pins.filter((pin) => pin.state === '空置').length)
const reserved = computed(() => props.pins.filter((pin) => pin.state === '预留').length)
/** 已用但没信号名 —— 这张表交出去之前必须清掉。 */
const incomplete = computed(
  () => props.pins.filter((pin) => pin.state === '已用' && !textOf(pin.signal).trim()).length
)
const mismatched = computed(() => props.cavities > 0 && props.pins.length !== props.cavities)

/** 电流：mA ↔ A。空串给 null（**不给 0**：0 A 和「没填」是两件事）。 */
function ampText(ma: number | null): string {
  if (ma === null || ma === undefined) return ''
  return String(ma / 1000)
}

function onAmp(pin: PinRow, text: string): void {
  const trimmed = String(text ?? '').trim()
  if (!trimmed) {
    pin.currentMa = null
  } else {
    const value = Number(trimmed)
    // 半截字（`0.`、`.`）认成 0 或认不出时先别覆盖旧值，草稿由输入框自己留着
    if (Number.isFinite(value) && value >= 0) pin.currentMa = Math.round(value * 1000)
  }
  emit('dirty')
}

function onWire(pin: PinRow, value: number | null): void {
  pin.wire = value
  emit('dirty')
}

/** 改状态的连带动作：从「已用」改成空置/预留时，把信号名留着（可能是手滑），不抹。 */
function onState(pin: PinRow, state: string): void {
  pin.state = state
  emit('dirty')
}

function portsOf(deviceId: string | undefined): FunctionalPort[] {
  const device = (props.devices ?? []).find((item) => item.id === (deviceId ?? ''))
  return device?.functional?.ports ?? []
}

function deviceLabel(device: DeviceRow): string {
  return `${device.tag}${device.name ? ` ${device.name}` : ''}`
}

function portLabel(port: FunctionalPort): string {
  return `${port.id}${port.name ? ` ${port.name}` : ''}`
}

function onBindDevice(pin: PinRow, value: unknown): void {
  pin.deviceId = String(value ?? '')
  const ports = portsOf(pin.deviceId)
  if (!ports.some((item) => item.id === pin.devicePort)) pin.devicePort = ''
  emit('dirty')
}

function onBindPort(pin: PinRow, value: unknown): void {
  pin.devicePort = String(value ?? '')
  emit('dirty')
}

/** 三态的中文与配色：已用是实的、预留是蓝的（将来用）、空置是灰的（要盲堵）。 */
function toneOf(state: string): string {
  return state === '已用' ? 'used' : state === '预留' ? 'res' : 'blank'
}
</script>

<template>
  <div class="pin-table">
    <div class="pane-bar">
      <div class="ctx">
        <b>{{ ctx?.code || '—' }}</b>
        <span v-if="ctx?.name" class="ctx-name">{{ ctx.name }}</span>
        <span class="sep">·</span>{{ ctx?.model || '未绑定型号' }}
        <span class="sep">·</span>{{ ctx?.cavities ?? cavities }} 孔
        <template v-if="ctx?.role"><span class="sep">·</span>{{ ctx.role }}</template>
        <template v-if="ctx?.sheets?.length">
          <span class="sep">·</span>{{ ctx.sheets.join(' / ') }}
        </template>
      </div>
      <div class="ops">
        <span v-if="dirty" class="dirty-tip">有未保存的改动</span>
        <span class="tip">空置要配盲堵，预留不用</span>
        <el-button size="small" :disabled="busy" @click="emit('cancel')">取消</el-button>
        <el-button size="small" type="primary" :loading="busy" @click="emit('save')">
          保存孔位
        </el-button>
      </div>
    </div>

    <!-- 有问题就明说，不折叠：这张表交出去之前这几条必须清掉 -->
    <div v-if="incomplete || mismatched || noSource || unmatched || offVocab || padded" class="warnbar">
      <span v-if="padded" class="soft">
        这台是老数据：{{ padded }} 个字段缺失，已按空值读进来；保存一次就补齐
      </span>
      <span v-if="incomplete">{{ incomplete }} 个已用孔没填端子代号</span>
      <span v-if="noSource">{{ noSource }} 个电源 / 接地孔还没选来源</span>
      <span v-if="unmatched" class="soft">
        {{ unmatched }} 个端子代号在「{{ currentBook?.name || '当前代号表' }}」里认不出：代号留空，描述要自己写
      </span>
      <span v-if="offVocab" class="soft">
        {{ offVocab }} 个「类型」不在词表里（{{ KINDS.join(' / ') }}），按类型做的检查会对它们失效
      </span>
      <span v-if="mismatched">
        孔数 {{ cavities }} 与表行数 {{ pins.length }} 不一致，保存时按孔数重铺
      </span>
    </div>

    <div class="pin-scroll">
      <table class="grid">
        <colgroup>
          <col class="c-no" /><col class="c-state" /><col class="c-signal" /><col class="c-desc" />
          <col class="c-kind" /><col class="c-dir" /><col class="c-amp" /><col class="c-wire" />
          <col class="c-term" /><col class="c-bind" /><col class="c-fuse" /><col class="c-src" /><col class="c-remark" />
        </colgroup>
        <thead>
          <tr>
            <th class="c-no">孔号</th>
            <th class="c-state">状态</th>
            <th class="c-signal">端子代号</th>
            <th class="c-desc">功能描述</th>
            <th class="c-kind">类型</th>
            <th class="c-dir">方向</th>
            <th class="c-amp num">额定 A</th>
            <th class="c-wire num">线径 mm²</th>
            <th class="c-term">端子系列</th>
            <th class="c-bind">器件功能端口</th>
            <th class="c-fuse">保险丝 / 端子</th>
            <th class="c-src">接地点</th>
            <th class="c-remark">备注</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="pin in pins" :key="pin.no" :class="[toneOf(pin.state)]">
            <td class="c-no mono">{{ pin.no }}</td>
            <td class="c-state">
              <span class="st" :class="toneOf(pin.state)">
                <i />
                <el-select
                  :model-value="pin.state"
                  size="small"
                  @update:model-value="(value: string | number | boolean | undefined) => onState(pin, String(value))"
                >
                  <el-option v-for="state in STATES" :key="state" :label="state" :value="state" />
                </el-select>
              </span>
            </td>
            <td class="c-signal">
              <div class="sig-cell" :class="{ 'has-dup': usageOf(pin) }">
                <el-select-v2
                  :model-value="pin.signal"
                  :options="sigOptions"
                  size="small"
                  filterable
                  allow-create
                  clearable
                  default-first-option
                  placeholder="30 / 15 / 77"
                  @update:model-value="(value: unknown) => onSignal(pin, value)"
                />
                <span
                  v-if="usageOf(pin)"
                  class="dup"
                  :title="usageTitle(pin)"
                >×{{ usageOf(pin)?.count }}</span>
              </div>
            </td>
            <td class="c-desc">
              <el-select-v2
                :model-value="pin.desc"
                :options="descOptionsOf(pin)"
                size="small"
                filterable
                allow-create
                clearable
                default-first-option
                placeholder="左前门升降开关电源"
                @update:model-value="(value: unknown) => onDesc(pin, value)"
              />
            </td>
            <td class="c-kind">
              <el-select
                v-model="pin.kind"
                size="small"
                clearable
                @update:model-value="emit('dirty')"
              >
                <el-option v-for="kind in KINDS" :key="kind" :label="kind" :value="kind" />
              </el-select>
            </td>
            <td class="c-dir">
              <el-select
                v-model="pin.dir"
                size="small"
                clearable
                @update:model-value="emit('dirty')"
              >
                <el-option v-for="dir in DIRS" :key="dir" :label="dir" :value="dir" />
              </el-select>
            </td>
            <td class="c-amp num">
              <DraftInput
                :model-value="ampText(pin.currentMa)"
                size="small"
                placeholder="8"
                @update:model-value="(value: string) => onAmp(pin, value)"
              />
            </td>
            <td class="c-wire num">
              <Mm2Input :model-value="pin.wire" @update:model-value="(value: number | null) => onWire(pin, value)" />
            </td>
            <td class="c-term">
              <!-- 候选来自接插件库的端子系列；库外的系列也允许直接写（`allow-create`） -->
              <el-select
                v-model="pin.terminal"
                size="small"
                clearable
                filterable
                allow-create
                default-first-option
                placeholder="6.3"
                @update:model-value="emit('dirty')"
              >
                <el-option v-for="item in props.series ?? []" :key="item" :label="item" :value="item" />
                <template #empty>
                  <span class="pick-empty">接插件库里还没有端子系列：直接输入也行</span>
                </template>
              </el-select>
            </td>
            <td class="c-bind">
              <div class="bind-cell">
                <el-select
                  :model-value="pin.deviceId ?? ''"
                  size="small"
                  clearable
                  filterable
                  placeholder="器件"
                  @update:model-value="(value: unknown) => onBindDevice(pin, value)"
                >
                  <el-option
                    v-for="device in devices ?? []"
                    :key="device.id"
                    :label="deviceLabel(device)"
                    :value="device.id"
                  />
                </el-select>
                <el-select
                  :model-value="pin.devicePort ?? ''"
                  size="small"
                  clearable
                  filterable
                  allow-create
                  placeholder="端口"
                  :disabled="!pin.deviceId"
                  @update:model-value="(value: unknown) => onBindPort(pin, value)"
                >
                  <el-option
                    v-for="port in portsOf(pin.deviceId)"
                    :key="port.id"
                    :label="portLabel(port)"
                    :value="port.id"
                  />
                  <template #empty>
                    <span class="pick-empty">这个器件还没定义功能端口：去「器件」页补</span>
                  </template>
                </el-select>
              </div>
            </td>
            <td class="c-fuse">
              <div class="fuse-cell">
                <el-select
                  :model-value="pin.fuse"
                  size="small"
                  clearable
                  filterable
                  placeholder="—"
                  :disabled="pin.kind !== '电源'"
                  @update:model-value="(value: unknown) => onFuse(pin, value)"
                >
                  <el-option
                    v-for="fuse in fuses ?? []"
                    :key="fuse.id"
                    :label="`${fuseTitle(fuse)} ${ampOf(fuse.ratingMa)}`"
                    :value="fuse.id"
                  />
                  <template #empty>
                    <span class="pick-empty">还没有保险丝：去「电源接地」加一条</span>
                  </template>
                </el-select>
                <el-select
                  :model-value="fuseTerminalOf(pin)"
                  size="small"
                  :disabled="pin.kind !== '电源' || !pin.fuse"
                  :title="fuseTerminalOf(pin) === 'IN' ? '保险丝虚拟输入端子：进线侧，不计入下游负载' : '保险丝虚拟输出端子：下游负载侧'"
                  @update:model-value="(value: unknown) => onFuseTerminal(pin, value)"
                >
                  <el-option label="OUT" value="OUT" />
                  <el-option label="IN" value="IN" />
                </el-select>
              </div>
            </td>
            <td class="c-src">
              <el-select
                v-model="pin.ground"
                size="small"
                clearable
                filterable
                placeholder="—"
                :disabled="pin.kind !== '接地'"
                @update:model-value="emit('dirty')"
              >
                <el-option
                  v-for="ground in grounds ?? []"
                  :key="ground.id"
                  :label="groundTitle(ground)"
                  :value="ground.id"
                />
                <template #empty>
                  <span class="pick-empty">还没有接地点：去「电源接地」加一个</span>
                </template>
              </el-select>
            </td>
            <td class="c-remark">
              <el-input
                v-model="pin.remark"
                size="small"
                placeholder="双绞 / 屏蔽"
                @update:model-value="emit('dirty')"
              />
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <div class="pin-foot">
      已用 {{ used }} · 预留 {{ reserved }} · 空置 {{ blank }}（要盲堵）
      <span class="sep">|</span>
      <span :class="{ hot: dirty }">{{ dirty ? '改动还没落盘' : '与磁盘一致' }}</span>
      <span class="sep">|</span>预留孔 <b>不装</b> 盲堵
      <span v-if="ctx?.remark" class="sep">|</span>
      <span v-if="ctx?.remark">{{ ctx.remark }}</span>
    </div>
  </div>
</template>

<style scoped>
.pin-table {
  display: flex;
  flex-direction: column;
  min-height: 0;
  flex: 1;
}

/* 顶部一条上下文带：这个表是哪个接插件的，全在这一行里 */
.pane-bar {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 8px;
  height: 36px;
  padding: 0 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.ctx {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  font-size: var(--font-size-sm);
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.ctx b {
  font-family: var(--font-mono);
  font-size: var(--font-size-md);
  color: var(--text);
}

.ctx-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--text);
  font-weight: var(--font-weight-medium);
}

.sep {
  color: var(--sep-text);
}

.ops {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 8px;
}

.tip {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.dirty-tip {
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  color: var(--card-title-warn);
}

/* Android 平板：编辑态页头按钮放大到触控高度，表格保持横滚。 */
html.is-android .pane-bar {
  height: auto;
  min-height: 48px;
  flex-wrap: wrap;
  gap: 6px 8px;
  padding: 6px 10px;
}

html.is-android .ops {
  gap: 6px;
}

html.is-android .ops :deep(.el-button) {
  height: 36px;
  padding: 0 14px;
  font-size: var(--font-size-md);
}

.warnbar {
  flex: 0 0 auto;
  display: flex;
  flex-wrap: wrap;
  gap: 14px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--card-bg-warn);
  background: var(--card-bg-warn);
  color: var(--card-title-warn);
  font-size: var(--font-size-sm);
}

.pin-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

/*
 * 12 列在 1280 的窗口里放不下：宁可表内横滚，也不把后三列裁掉。
 * 孔号列冻在左边，横滚时还能对上「第几孔」。
 * 最小宽度按列宽之和给（信号名 176 + 描述 230 是这轮加宽的），
 * 否则 table-layout: fixed 会把加宽的那部分按比例又压回去。
 */
.grid {
  width: 100%;
  min-width: 1320px;
  border-collapse: separate;
  border-spacing: 0;
  table-layout: fixed;
}

.grid th {
  position: sticky;
  top: 0;
  z-index: 2;
  height: 28px;
  padding: 0 8px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  color: var(--muted);
  text-align: left;
  white-space: nowrap;
}

.grid th.num {
  text-align: right;
}

.grid td {
  height: 28px;
  padding: 1px 4px;
  border-bottom: 1px solid var(--row-hover);
  vertical-align: middle;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.grid tbody tr:hover td {
  background: var(--row-hover);
}

.grid th.c-no {
  left: 0;
  z-index: 3;
}

.grid td.c-no {
  position: sticky;
  left: 0;
  z-index: 1;
  background: var(--panel);
}

.grid tbody tr:hover td.c-no {
  background: var(--row-hover);
}

/* 三态：左侧一道 2px 色条，扫一眼就知道这一行是实的、将来的、还是空的 */
tr.used td.c-no {
  box-shadow: inset 2px 0 0 var(--card-history-marked);
}

tr.res td.c-no {
  box-shadow: inset 2px 0 0 var(--selection);
}

tr.blank td.c-no {
  box-shadow: inset 2px 0 0 var(--border);
}

/* 空置行整行弱下去：它没有端子，不该和已用孔一样显眼 */
tr.blank td {
  color: var(--hint-text);
}

tr.blank :deep(.el-input__inner),
tr.blank :deep(.el-select__placeholder) {
  color: var(--hint-text);
}

/* 状态列：一个色点 + 一个无框下拉，读起来是「● 已用」，点开还是能改 */
.st {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: var(--font-size-sm);
}

.st i {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  display: inline-block;
  flex: none;
}

.st.used {
  color: var(--card-marked);
}

.st.used i {
  background: var(--card-marked);
}

.st.res {
  color: var(--accent);
}

.st.res i {
  background: var(--accent);
}

.st.blank {
  color: var(--muted);
}

.st.blank i {
  background: var(--sep-text);
}

.st :deep(.el-select) {
  width: 62px;
}

/*
 * 控件默认无框透明：这张表九成时间是拿来读的，十二列都长着边框就成了重表单。
 * hover 给浅底、聚焦才出框 —— 编辑入口还在，只是不再一直喊「我能改」。
 */
.grid :deep(.el-input__wrapper),
.grid :deep(.el-select__wrapper) {
  min-height: 24px;
  padding: 0 5px;
  background: transparent;
  box-shadow: none;
}

.grid :deep(.el-input__wrapper:hover),
.grid :deep(.el-select__wrapper:hover) {
  background: var(--row-hover);
}

.grid :deep(.el-input__wrapper.is-focus),
.grid :deep(.el-select__wrapper.is-focused) {
  background: var(--panel);
  box-shadow: 0 0 0 1px var(--accent) inset;
}

.c-no {
  width: 46px;
}

td.c-no {
  font-family: var(--font-mono);
  color: var(--muted);
}

.c-state {
  width: 84px;
}

.c-signal {
  width: 176px;
}

/*
 * 信号名 + 重复代号角标。
 * 角标钉在格子**左下角**（`left: 0; bottom: 0`），有角标的那一行把下拉的左边距让出 20px，
 * 名字从角标右侧起笔 —— 没有角标的行不动，省得整列左边空出一条。
 */
.sig-cell {
  position: relative;
  display: flex;
  align-items: center;
  min-width: 0;
}

.sig-cell :deep(.el-select) {
  width: 100%;
  min-width: 0;
}

.sig-cell.has-dup :deep(.el-select__wrapper) {
  padding-left: 20px;
}

.dup {
  position: absolute;
  left: 1px;
  bottom: -1px;
  padding: 0 3px;
  border-radius: var(--radius-control);
  background: var(--row-hover);
  font-family: var(--font-mono);
  font-size: 9.5px;
  line-height: 12px;
  color: var(--hint-text);
  pointer-events: auto;
  cursor: help;
}

/* 提示分两档：挡事的（没信号名 / 没来源）用正文色，可容忍的用灰字 */
.warnbar .soft {
  color: var(--hint-text);
}

.c-desc {
  /* 功能描述是这张表里最长的一句话（「左前门升降开关电源」），给足宽度，
     窄窗口宁可表内横滚 —— 之前 152px 只看得见半句，等于没写 */
  width: 230px;
}

.c-kind {
  width: 62px;
}

.c-dir {
  width: 54px;
}

.c-amp {
  width: 72px;
}

.c-wire {
  width: 76px;
}

.c-term {
  width: 74px;
}

.c-bind {
  width: 154px;
}

.bind-cell {
  display: flex;
  gap: 3px;
  align-items: center;
}
.bind-cell > :first-child {
  flex: 1.25;
  min-width: 0;
}
.bind-cell > :last-child {
  flex: 0.85;
  min-width: 0;
}

.c-src {
  width: 96px;
}

.c-fuse {
  width: 132px;
}

.fuse-cell {
  display: flex;
  gap: 3px;
  align-items: center;
}
.fuse-cell > :first-child {
  flex: 1;
  min-width: 0;
}
.fuse-cell > :last-child {
  flex: 0 0 58px;
  width: 58px;
}

.c-remark {
  /* 最后一列吃掉剩余宽度：宽窗口下表格不铺满会在右边留一条突兀的白 */
  width: auto;
  min-width: 96px;
}

.pin-foot {
  flex: 0 0 auto;
  padding: 6px 12px;
  border-top: 1px solid var(--border);
  background: var(--toolbar-bg);
  font-size: var(--font-size-sm);
  color: var(--hint-text);
}

.pin-foot .hot {
  color: var(--card-title-warn);
}

.pick-empty {
  padding: 6px 10px;
  font-size: var(--font-size-sm);
  color: var(--hint-text);
}
</style>
