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
 */
import { computed } from 'vue'

import type { FuseRow, GroundRow, PinRow } from '../../api/harness'
import { mm2Text, parseMm2 } from '../../ui/electricForm'
import { ampText as ampOf, fuseTitle, groundTitle } from '../../ui/power'

const props = defineProps<{
  pins: PinRow[]
  /** 孔数：与表长度不一致时说明护套型号换过，要提示重铺。 */
  cavities: number
  /** 全局的保险丝 / 接地点（孔位表里只选「哪一条」，属性在电源分配页改）。 */
  fuses?: FuseRow[]
  grounds?: GroundRow[]
  /** 正在存盘。 */
  busy?: boolean
}>()

const emit = defineEmits<{
  (e: 'dirty'): void
  (e: 'save'): void
}>()

const STATES = ['已用', '空置', '预留']
const KINDS = ['电源', '接地', '信号', '总线', '模拟', '屏蔽']
const DIRS = ['入', '出', '双向']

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
  () => props.pins.filter((pin) => pin.state === '已用' && !pin.signal.trim()).length
)
const mismatched = computed(() => props.cavities > 0 && props.pins.length !== props.cavities)

/** 电流：mA ↔ A。空串给 null（**不给 0**：0 A 和「没填」是两件事）。 */
function ampText(ma: number | null): string {
  if (ma === null || ma === undefined) return ''
  return String(ma / 1000)
}

function onAmp(pin: PinRow, text: string): void {
  const trimmed = String(text).trim()
  if (!trimmed) {
    pin.currentMa = null
  } else {
    const value = Number(trimmed)
    pin.currentMa = Number.isFinite(value) && value >= 0 ? Math.round(value * 1000) : null
  }
  emit('dirty')
}

function onWire(pin: PinRow, text: string): void {
  pin.wire = parseMm2(String(text))
  emit('dirty')
}

/** 改状态的连带动作：从「已用」改成空置/预留时，把信号名留着（可能是手滑），不抹。 */
function onState(pin: PinRow, state: string): void {
  pin.state = state
  emit('dirty')
}
</script>

<template>
  <div class="pin-table">
    <header class="pin-head">
      <span class="stat">
        共 {{ pins.length }} 孔 · 已用 {{ used }} · 空置 {{ blank }} · 预留 {{ reserved }}
      </span>
      <span v-if="incomplete" class="warn">{{ incomplete }} 个已用孔没填信号名</span>
      <span v-if="mismatched" class="warn">
        孔数 {{ cavities }} 与表行数 {{ pins.length }} 不一致，保存时按孔数重铺
      </span>
      <span class="fill" />
      <span v-if="noSource" class="warn">{{ noSource }} 个电源 / 接地孔还没选来源</span>
      <span class="tip">空置要配盲堵，预留不用 —— 两者别混</span>
      <el-button size="small" type="primary" :loading="busy" @click="emit('save')">保存孔位</el-button>
    </header>

    <div class="pin-scroll">
      <table class="grid">
        <thead>
          <tr>
            <th class="c-no">孔号</th>
            <th class="c-state">状态</th>
            <th class="c-signal">信号名</th>
            <th class="c-desc">功能描述</th>
            <th class="c-kind">类型</th>
            <th class="c-dir">方向</th>
            <th class="c-num">额定电流 A</th>
            <th class="c-num">线径 mm²</th>
            <th class="c-term">端子系列</th>
            <th class="c-src">保险丝</th>
            <th class="c-src">接地点</th>
            <th class="c-remark">备注</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="pin in pins" :key="pin.no" :class="{ blank: pin.state !== '已用' }">
            <td class="c-no mono">{{ pin.no }}</td>
            <td>
              <el-select
                :model-value="pin.state"
                size="small"
                @update:model-value="(value: string | number | boolean | undefined) => onState(pin, String(value))"
              >
                <el-option v-for="state in STATES" :key="state" :label="state" :value="state" />
              </el-select>
            </td>
            <td>
              <el-input
                v-model="pin.signal"
                size="small"
                placeholder="KL30 / GND / CAN_H"
                @update:model-value="emit('dirty')"
              />
            </td>
            <td>
              <el-input
                v-model="pin.desc"
                size="small"
                placeholder="左前门升降开关电源"
                @update:model-value="emit('dirty')"
              />
            </td>
            <td>
              <el-select
                v-model="pin.kind"
                size="small"
                clearable
                @update:model-value="emit('dirty')"
              >
                <el-option v-for="kind in KINDS" :key="kind" :label="kind" :value="kind" />
              </el-select>
            </td>
            <td>
              <el-select
                v-model="pin.dir"
                size="small"
                clearable
                @update:model-value="emit('dirty')"
              >
                <el-option v-for="dir in DIRS" :key="dir" :label="dir" :value="dir" />
              </el-select>
            </td>
            <td>
              <el-input
                :model-value="ampText(pin.currentMa)"
                size="small"
                placeholder="8"
                @update:model-value="(value: string | number | boolean | undefined) => onAmp(pin, String(value))"
              />
            </td>
            <td>
              <el-input
                :model-value="mm2Text(pin.wire)"
                size="small"
                placeholder="1.5"
                @update:model-value="(value: string | number | boolean | undefined) => onWire(pin, String(value))"
              />
            </td>
            <td>
              <el-input
                v-model="pin.terminal"
                size="small"
                placeholder="6.3"
                @update:model-value="emit('dirty')"
              />
            </td>
            <td>
              <el-select
                v-model="pin.fuse"
                size="small"
                clearable
                filterable
                placeholder="—"
                :disabled="pin.kind !== '电源'"
                @update:model-value="emit('dirty')"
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
            </td>
            <td>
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
            <td>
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
  </div>
</template>

<style scoped>
.pin-table {
  display: flex;
  flex-direction: column;
  min-height: 0;
  flex: 1;
}

.pin-head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 2px;
  font-size: 12px;
  color: var(--muted);
}

.stat {
  font-size: 12px;
}

.warn {
  color: var(--card-warn);
  font-size: 12px;
}

.tip {
  font-size: 11px;
  color: var(--hint-text);
}

.fill {
  flex: 1;
}

/*
 * 表格不套外框：它已经在详情卡里，再套一层就是三层边框。
 * 十二列每格都套一个带边框的输入框，整屏就变成一片「小框」—— 看着像重表单，
 * 而这张表九成时间是拿来读的。控件默认**无框透明**，hover 给浅底、聚焦才出框，
 * 编辑入口仍然在（点一下就能改），只是不再一直喊着「我能改」。
 */
.pin-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.grid {
  width: 100%;
  border-collapse: collapse;
  table-layout: fixed;
}

.grid th {
  position: sticky;
  top: 0;
  z-index: 1;
  background: var(--panel);
  border-bottom: 1px solid var(--border);
  font-size: 11px;
  font-weight: 500;
  color: var(--hint-text);
  text-align: left;
  padding: 5px 6px;
  white-space: nowrap;
}

.grid td {
  border-bottom: 1px solid var(--border);
  padding: 1px 3px;
  vertical-align: middle;
}

.grid tbody tr:hover td {
  background: var(--row-hover);
}

.grid tr.blank td {
  background: var(--sheet-bg);
}

.grid :deep(.el-input__wrapper),
.grid :deep(.el-select__wrapper) {
  min-height: 24px;
  padding: 0 6px;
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
  width: 52px;
  text-align: center;
}

.c-state {
  width: 92px;
}

.c-signal {
  width: 150px;
}

.c-desc {
  width: 220px;
}

.c-kind {
  width: 92px;
}

.c-dir {
  width: 78px;
}

.c-num {
  width: 92px;
}

.c-term {
  width: 92px;
}

.c-src {
  width: 104px;
}

.c-remark {
  width: 130px;
}

.pick-empty {
  padding: 6px 10px;
  font-size: 12px;
  color: var(--hint-text);
}

.mono {
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--muted);
}
</style>
