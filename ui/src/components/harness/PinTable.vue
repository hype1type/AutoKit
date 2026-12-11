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

import type { FuseRow, GroundRow, PinRow } from '../../api/harness'
import { mm2Text, parseMm2 } from '../../ui/electricForm'
import { ampText as ampOf, fuseTitle, groundTitle } from '../../ui/power'

const props = defineProps<{
  pins: PinRow[]
  /** 孔数：与表长度不一致时说明护套型号换过，要提示重铺。 */
  cavities: number
  /** 这个接插件的身份（顶部那条上下文）。 */
  ctx?: {
    code: string
    model: string
    cavities: number
    role: string
    sheets: string[]
    remark: string
  } | null
  /** 全局的保险丝 / 接地点（孔位表里只选「哪一条」，属性在电源分配页改）。 */
  fuses?: FuseRow[]
  grounds?: GroundRow[]
  /** 正在存盘。 */
  busy?: boolean
  /** 有未保存的改动（页脚上写一句，别让人以为已经落了盘）。 */
  dirty?: boolean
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
        <span class="sep">·</span>{{ ctx?.model || '未选型号' }}
        <span class="sep">·</span>{{ ctx?.cavities ?? cavities }} 孔
        <template v-if="ctx?.role"><span class="sep">·</span>{{ ctx.role }}</template>
        <template v-if="ctx?.sheets?.length">
          <span class="sep">·</span>{{ ctx.sheets.join(' / ') }}
        </template>
      </div>
      <div class="ops">
        <span class="tip">空置要配盲堵，预留不用</span>
        <el-button size="small" type="primary" :loading="busy" @click="emit('save')">
          保存孔位
        </el-button>
      </div>
    </div>

    <!-- 有问题就明说，不折叠：这张表交出去之前这几条必须清掉 -->
    <div v-if="incomplete || mismatched || noSource" class="warnbar">
      <span v-if="incomplete">{{ incomplete }} 个已用孔没填信号名</span>
      <span v-if="noSource">{{ noSource }} 个电源 / 接地孔还没选来源</span>
      <span v-if="mismatched">
        孔数 {{ cavities }} 与表行数 {{ pins.length }} 不一致，保存时按孔数重铺
      </span>
    </div>

    <div class="pin-scroll">
      <table class="grid">
        <colgroup>
          <col class="c-no" /><col class="c-state" /><col class="c-signal" /><col class="c-desc" />
          <col class="c-kind" /><col class="c-dir" /><col class="c-amp" /><col class="c-wire" />
          <col class="c-term" /><col class="c-src" /><col class="c-src" /><col class="c-remark" />
        </colgroup>
        <thead>
          <tr>
            <th class="c-no">孔号</th>
            <th class="c-state">状态</th>
            <th class="c-signal">信号名</th>
            <th class="c-desc">功能描述</th>
            <th class="c-kind">类型</th>
            <th class="c-dir">方向</th>
            <th class="c-amp num">额定 A</th>
            <th class="c-wire num">线径 mm²</th>
            <th class="c-term">端子系列</th>
            <th class="c-src">保险丝</th>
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
              <el-input
                v-model="pin.signal"
                size="small"
                placeholder="KL30 / GND / CAN_H"
                @update:model-value="emit('dirty')"
              />
            </td>
            <td class="c-desc">
              <el-input
                v-model="pin.desc"
                size="small"
                placeholder="左前门升降开关电源"
                @update:model-value="emit('dirty')"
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
              <el-input
                :model-value="ampText(pin.currentMa)"
                size="small"
                placeholder="8"
                @update:model-value="(value: string | number | boolean | undefined) => onAmp(pin, String(value))"
              />
            </td>
            <td class="c-wire num">
              <el-input
                :model-value="mm2Text(pin.wire)"
                size="small"
                placeholder="1.5"
                @update:model-value="(value: string | number | boolean | undefined) => onWire(pin, String(value))"
              />
            </td>
            <td class="c-term">
              <el-input
                v-model="pin.terminal"
                size="small"
                placeholder="6.3"
                @update:model-value="emit('dirty')"
              />
            </td>
            <td class="c-src">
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
  font-size: 12px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.ctx b {
  font-family: var(--font-mono);
  font-size: 12.5px;
  color: var(--text);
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
  font-size: 11px;
  color: var(--hint-text);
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
  font-size: 11.5px;
}

.pin-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

/*
 * 12 列在 1280 的窗口里放不下：宁可表内横滚，也不把后三列裁掉。
 * 孔号列冻在左边，横滚时还能对上「第几孔」。
 */
.grid {
  width: 100%;
  min-width: 1000px;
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
  font-size: 11px;
  font-weight: 600;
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
  font-size: 11.5px;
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
  width: 132px;
}

.c-desc {
  width: 152px;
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

.c-src {
  width: 96px;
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
  font-size: 11.5px;
  color: var(--hint-text);
}

.pin-foot .hot {
  color: var(--card-title-warn);
}

.pick-empty {
  padding: 6px 10px;
  font-size: 12px;
  color: var(--hint-text);
}
</style>
