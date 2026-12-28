<script setup lang="ts">
/**
 * 器件「功能定义」面板（2.2）：继电器线圈→触点、开关档位导通、配电盒对外端口。
 * 只描述对外功能，不画内部电路；孔位绑定在接插件孔位表里完成。
 * 视觉对齐方案 A+ demo：左「功能端口」右「符号预览」，下方行为定义 section-card。
 */
import { computed } from 'vue'
import { Delete, Plus } from '@element-plus/icons-vue'

import type { BoxRow, DeviceFunctional, FunctionalPort, FuseRow, GroundRow } from '../../api/harness'
import {
  FUNCTIONAL_KINDS,
  PORT_ROLES,
  cloneFunctional,
  emptyFunctional,
  functionalKindLabel,
  functionalProblems,
  functionalTemplate
} from '../../ui/deviceFunctional'
import type { SymbolDef } from '../../ui/symbolLibrary'
import SymbolGlyph from '../symbols/SymbolGlyph.vue'

const props = defineProps<{
  modelValue?: DeviceFunctional
  symbol?: SymbolDef | null
  symbolLabel?: string
  deviceTag?: string
  deviceName?: string
  /** 当前项目电源分配里的配电盒（`fuseBox` 绑定下拉用）。 */
  boxes?: BoxRow[]
  /** 已被其他器件绑定的盒体：boxId → 占用它的器件 id。 */
  boxOwners?: Record<string, string>
  /** 当前项目电源分配里的保险丝（`fuse` 绑定下拉用）。 */
  fuses?: FuseRow[]
  /** 已被其他器件绑定的保险丝：fuseId → 占用它的器件 id。 */
  fuseOwners?: Record<string, string>
  /** 当前项目电源分配里的接地点（`ground` 绑定下拉用）。 */
  grounds?: GroundRow[]
  /** 已被其他器件绑定的接地点：groundId → 占用它的器件 id。 */
  groundOwners?: Record<string, string>
  /** 当前器件 id（新器件为空）；自己的绑定可选，别人占用的禁用。 */
  deviceId?: string
}>()
const emit = defineEmits<{
  (e: 'update:modelValue', value: DeviceFunctional): void
  (e: 'open-power'): void
}>()

const boxOptions = computed(() => props.boxes ?? [])
const currentBoxId = computed(() => (value.value.boxId ?? '').trim())
const boxMissing = computed(
  () => !!currentBoxId.value && !boxOptions.value.some((box) => box.id === currentBoxId.value)
)

function boxLabel(box: BoxRow): string {
  const name = (box.name ?? '').trim()
  return name ? `${box.code || box.id} · ${name}` : box.code || box.id
}

function boxDisabled(box: BoxRow): boolean {
  const owner = (props.boxOwners ?? {})[box.id]
  return !!owner && owner !== (props.deviceId ?? '')
}

function syncBoxId(next: string): void {
  const copy = cloneFunctional(value.value)
  copy.boxId = (next ?? '').trim()
  commit(copy)
}

const fuseOptions = computed(() => props.fuses ?? [])
const currentFuseId = computed(() => (value.value.fuseId ?? '').trim())
const currentFuse = computed(() => fuseOptions.value.find((fuse) => fuse.id === currentFuseId.value) ?? null)
const fuseMissing = computed(() => !!currentFuseId.value && !currentFuse.value)
const boundFuseBox = computed(() => {
  const fuse = currentFuse.value
  if (!fuse?.boxId) return null
  return (props.boxes ?? []).find((box) => box.id === fuse.boxId) ?? null
})

function fuseRating(fuse: FuseRow): string {
  if (fuse.ratingMa === null) return '额定未填'
  return `${Math.round(fuse.ratingMa / 100) / 10} A`
}

function fuseLabel(fuse: FuseRow): string {
  const code = (fuse.code || fuse.id).trim()
  const box = fuse.boxId ? (props.boxes ?? []).find((item) => item.id === fuse.boxId) : null
  const placement = box
    ? `${box.code || box.id}${fuse.slot ? ` · 槽 ${fuse.slot}` : ''}`
    : fuse.place || '未进盒'
  return `${code} · ${fuseRating(fuse)} · ${placement}`
}

function fuseDisabled(fuse: FuseRow): boolean {
  const owner = (props.fuseOwners ?? {})[fuse.id]
  return !!owner && owner !== (props.deviceId ?? '')
}

function syncFuseId(next: string): void {
  const copy = cloneFunctional(value.value)
  copy.fuseId = (next ?? '').trim()
  commit(copy)
}

const groundOptions = computed(() => props.grounds ?? [])
const currentGroundId = computed(() => (value.value.groundId ?? '').trim())
const currentGround = computed(
  () => groundOptions.value.find((ground) => ground.id === currentGroundId.value) ?? null
)
const groundMissing = computed(() => !!currentGroundId.value && !currentGround.value)

function groundLabel(ground: GroundRow): string {
  const code = (ground.code || ground.id).trim()
  const where = (ground.place ?? '').trim()
  const kind = (ground.kind ?? '').trim()
  return [code, kind, where].filter(Boolean).join(' · ')
}

function groundDisabled(ground: GroundRow): boolean {
  const owner = (props.groundOwners ?? {})[ground.id]
  return !!owner && owner !== (props.deviceId ?? '')
}

function syncGroundId(next: string): void {
  const copy = cloneFunctional(value.value)
  copy.groundId = (next ?? '').trim()
  commit(copy)
}

const value = computed<DeviceFunctional>(() => props.modelValue ?? emptyFunctional())
const problems = computed(() => functionalProblems(value.value))
const kindLabel = computed(
  () => FUNCTIONAL_KINDS.find((item) => item.value === value.value.kind)?.label ?? '未定义'
)
const simpleNote = computed(() =>
  value.value.kind === 'fuseBox' ? '对外端口与供电类型' : '对外端口与端口角色'
)
const simpleHint = computed(() => {
  switch (value.value.kind) {
    case 'fuseBox':
      return '配电盒本体在「电源分配 / 接地」页建盒体并挂槽位；这里只声明对外端口。'
    case 'fuse':
      return '这里声明输入 / 输出端；额定电流、所属配电盒与槽位在「电源分配 / 接地」页维护。'
    case 'ground':
      return '搭铁点与保险丝同级建模：声明搭铁端口，并绑定电源页里的物理接地点；也可留空仅作原理图示意。'
    case 'load':
      return '声明供电输入与回路 / 搭铁端；具体额定功率或电流可在备注里补充。'
    case 'motor':
      return '声明正极 / 负极（或供电与回路端）；电机按负载行为处理。'
    case 'lamp':
      return '声明正极 / 负极（或供电与回路端）；灯 / 灯泡按负载行为处理。'
    case 'horn':
      return '声明正极 / 负极（或供电与回路端）；喇叭 / 蜂鸣器按负载行为处理。'
    case 'heater':
      return '声明正极 / 负极（或供电与回路端）；加热器按负载行为处理。'
    case 'valve':
      return '声明正极 / 负极（或供电与回路端）；电磁阀按负载行为处理。'
    case 'source':
      return '声明正极、负极（如 B+ / B−）；发电机等可只声明对外输出端。'
    case 'module':
      return '声明供电、搭铁、输入、输出、信号与通信端口；不画内部电路。'
    case 'sensor':
      return '声明供电、搭铁与信号端口；两线制可只保留供电 / 信号端。'
    case 'diode':
      return '声明阳极 A 与阴极 K；发光二极管用备注或专用符号说明。'
    default:
      return `声明${functionalKindLabel(value.value.kind)}的对外端口。`
  }
})

function commit(next: DeviceFunctional): void {
  emit('update:modelValue', next)
}

function touched(): void {
  commit(cloneFunctional(value.value))
}

function changeKind(kind: string): void {
  commit(functionalTemplate(kind, value.value))
}

function addPort(): void {
  const next = cloneFunctional(value.value)
  let index = next.ports.length + 1
  let id = `P${index}`
  while (next.ports.some((p) => p.id === id)) {
    index += 1
    id = `P${index}`
  }
  next.ports.push({ id, name: '', role: 'out' })
  commit(next)
}

function removePort(index: number): void {
  const next = cloneFunctional(value.value)
  next.ports.splice(index, 1)
  commit(next)
}

function addLink(): void {
  const next = cloneFunctional(value.value)
  const coil = next.ports.find((p) => p.role === 'coil+')?.id ?? next.ports[0]?.id ?? ''
  const common = next.ports.find((p) => p.role === 'common')?.id ?? ''
  const no = next.ports.find((p) => p.role === 'no')?.id ?? ''
  next.links.push({
    id: `K${next.links.length + 1}`,
    coilA: coil,
    coilB: next.ports.find((p) => p.role === 'coil-')?.id ?? '',
    common,
    no,
    nc: next.ports.find((p) => p.role === 'nc')?.id ?? ''
  })
  commit(next)
}

function removeLink(index: number): void {
  const next = cloneFunctional(value.value)
  next.links.splice(index, 1)
  commit(next)
}

function addPosition(): void {
  const next = cloneFunctional(value.value)
  next.positions.push({
    id: `pos-${next.positions.length + 1}`,
    name: `档位 ${next.positions.length + 1}`,
    closed: []
  })
  commit(next)
}

function removePosition(index: number): void {
  const next = cloneFunctional(value.value)
  next.positions.splice(index, 1)
  commit(next)
}

function addPair(positionIndex: number): void {
  const next = cloneFunctional(value.value)
  const first = next.ports[0]?.id ?? ''
  const second = next.ports[1]?.id ?? ''
  next.positions[positionIndex].closed.push([first, second])
  commit(next)
}

function removePair(positionIndex: number, pairIndex: number): void {
  const next = cloneFunctional(value.value)
  next.positions[positionIndex].closed.splice(pairIndex, 1)
  commit(next)
}

function roleLabel(role: string): string {
  return PORT_ROLES.find((item) => item.value === role)?.label ?? role
}

function portLabel(port: FunctionalPort): string {
  const role = roleLabel(port.role)
  const showRole = port.role && role !== (port.name ?? '').trim()
  return port.id + (port.name ? ` ${port.name}` : '') + (showRole ? `（${role}）` : '')
}

const LINK_FIELDS: { key: 'coilA' | 'coilB' | 'common' | 'no' | 'nc'; label: string }[] = [
  { key: 'coilA', label: '线圈 A 端' },
  { key: 'coilB', label: '线圈 B 端' },
  { key: 'common', label: '公共端' },
  { key: 'no', label: '常开' },
  { key: 'nc', label: '常闭（可空）' }
]

function syncLink(
  index: number,
  field: 'id' | 'coilA' | 'coilB' | 'common' | 'no' | 'nc',
  next: string
): void {
  const copy = cloneFunctional(value.value)
  const target = copy.links[index]
  if (!target) return
  target[field] = next
  commit(copy)
}

function syncPositionField(positionIndex: number, field: 'id' | 'name', next: string): void {
  const copy = cloneFunctional(value.value)
  const target = copy.positions[positionIndex]
  if (!target) return
  target[field] = next
  commit(copy)
}

function syncPair(positionIndex: number, pairIndex: number, side: 0 | 1, next: string): void {
  const copy = cloneFunctional(value.value)
  copy.positions[positionIndex].closed[pairIndex][side] = next
  commit(copy)
}
</script>

<template>
  <section class="functional">
    <template v-if="value.kind">
      <div class="a-func-grid">
        <div class="section-card">
          <div class="section-head">
            <b>功能端口</b>
            <span class="note">{{ kindLabel }} · 孔位表按端口代号绑定</span>
            <span class="push">
              <el-select
                :model-value="value.kind"
                class="kind-inline"
                aria-label="功能类型"
                @update:model-value="changeKind"
              >
                <el-option
                  v-for="item in FUNCTIONAL_KINDS"
                  :key="item.value"
                  :label="item.label"
                  :value="item.value"
                />
              </el-select>
              <button type="button" class="btn sm" @click="addPort">
                <el-icon><Plus /></el-icon>
                加端口
              </button>
            </span>
          </div>
          <div v-if="value.ports.length" class="a-func-list">
            <div v-for="(port, index) in value.ports" :key="index" class="edit-port">
              <el-input
                v-model="port.id"
                class="w-id"
                placeholder="代号 86"
                @change="touched"
              />
              <el-input
                v-model="port.name"
                class="w-name"
                placeholder="显示名 线圈 +"
                @change="touched"
              />
              <el-select v-model="port.role" class="w-role" @change="touched">
                <el-option
                  v-for="role in PORT_ROLES"
                  :key="role.value"
                  :label="role.label"
                  :value="role.value"
                />
              </el-select>
              <el-input
                v-if="value.kind === 'fuseBox'"
                v-model="port.slot"
                class="w-slot"
                placeholder="槽位"
                title="绑定配电盒里的槽位号（正整数，可空）；接插件导线经这个端口落到该槽位的保险丝上"
                @change="touched"
              />
              <button
                type="button"
                class="icon-del"
                title="删除端口"
                @click="removePort(index)"
              >
                <el-icon><Delete /></el-icon>
              </button>
            </div>
          </div>
          <div v-else class="a-empty-block">还没有端口：先加端口，再定义联动 / 档位。</div>
        </div>

        <div class="section-card">
          <div class="section-head">
            <b>符号预览</b>
            <span class="note">{{ symbolLabel || '自动匹配' }}</span>
            <span class="push">
              <span class="pill accent">{{ kindLabel }}</span>
            </span>
          </div>
          <div class="a-symbol-box">
            <SymbolGlyph v-if="symbol" :sym="symbol" :size="92" class="sym-glyph" />
            <div v-else class="sym-placeholder">未匹配符号</div>
            <div class="sym-caption">
              {{ deviceTag || '新器件' }} · {{ deviceName || '未命名器件' }}
              <br />
              <span class="hint">原理图中按此符号与端口生成图形</span>
            </div>
          </div>
        </div>
      </div>

      <!-- 继电器 -->
      <div v-if="value.kind === 'relay'" class="section-card">
        <div class="section-head">
          <b>联动定义</b>
          <span class="note">线圈 → 触点</span>
          <span class="push group-push">
            <span class="group-count">{{ value.links.length }} 组</span>
            <button type="button" class="btn sm" @click="addLink">
              <el-icon><Plus /></el-icon>
              加联动
            </button>
          </span>
        </div>
        <div v-if="value.links.length" class="a-func-list">
          <div v-for="(link, index) in value.links" :key="index" class="link-card">
            <div class="card-head">
              <el-input
                :model-value="link.id"
                class="w-id"
                placeholder="联动名 K1"
                @update:model-value="syncLink(index, 'id', $event)"
                @change="touched"
              />
              <span class="fill" />
              <button type="button" class="icon-del" title="删除联动" @click="removeLink(index)">
                <el-icon><Delete /></el-icon>
              </button>
            </div>
            <div class="link-grid">
              <label v-for="field in LINK_FIELDS" :key="field.key" class="fld">
                <span>{{ field.label }}</span>
                <el-select
                  :model-value="link[field.key]"
                  clearable
                  filterable
                  allow-create
                  @update:model-value="syncLink(index, field.key, $event ?? '')"
                >
                  <el-option
                    v-for="port in value.ports"
                    :key="port.id"
                    :label="portLabel(port)"
                    :value="port.id"
                  />
                </el-select>
              </label>
            </div>
          </div>
        </div>
        <div v-else class="a-empty-block">继电器至少要有一组线圈到触点的联动。</div>
      </div>

      <!-- 开关 -->
      <div v-else-if="value.kind === 'switch'" class="section-card">
        <div class="section-head">
          <b>档位导通</b>
          <span class="note">开关各档位下导通的端口对</span>
          <span class="push group-push">
            <span class="group-count">{{ value.positions.length }} 个档位</span>
            <button type="button" class="btn sm" @click="addPosition">
              <el-icon><Plus /></el-icon>
              加档位
            </button>
          </span>
        </div>
        <div v-if="value.positions.length" class="a-func-list">
          <div v-for="(position, pi) in value.positions" :key="pi" class="link-card">
            <div class="card-head">
              <el-input
                :model-value="position.name"
                class="w-name"
                placeholder="档位名"
                @update:model-value="syncPositionField(pi, 'name', $event)"
                @change="touched"
              />
              <span class="fill" />
              <button type="button" class="btn sm" @click="addPair(pi)">
                <el-icon><Plus /></el-icon>
                导通对
              </button>
              <button type="button" class="icon-del" title="删除档位" @click="removePosition(pi)">
                <el-icon><Delete /></el-icon>
              </button>
            </div>
            <div v-if="position.closed.length" class="pairs">
              <div v-for="(pair, ci) in position.closed" :key="ci" class="pair-row">
                <el-select
                  :model-value="pair[0]"
                  filterable
                  @update:model-value="syncPair(pi, ci, 0, $event ?? '')"
                >
                  <el-option
                    v-for="port in value.ports"
                    :key="port.id"
                    :label="portLabel(port)"
                    :value="port.id"
                  />
                </el-select>
                <span class="arrow">↔</span>
                <el-select
                  :model-value="pair[1]"
                  filterable
                  @update:model-value="syncPair(pi, ci, 1, $event ?? '')"
                >
                  <el-option
                    v-for="port in value.ports"
                    :key="port.id"
                    :label="portLabel(port)"
                    :value="port.id"
                  />
                </el-select>
                <button
                  type="button"
                  class="icon-del"
                  title="删除导通对"
                  @click="removePair(pi, ci)"
                >
                  <el-icon><Delete /></el-icon>
                </button>
              </div>
            </div>
            <p v-else class="empty-line">这一档没有导通对（如「断开」档）。</p>
          </div>
        </div>
        <div v-else class="a-empty-block">开关至少要定义一个档位。</div>
      </div>

      <!-- 配电盒：绑定电源分配页已经建好的盒体 -->
      <div v-else-if="value.kind === 'fuseBox'" class="section-card">
        <div class="section-head">
          <b>绑定配电盒</b>
          <span class="note">一只盒体只能绑定一台器件；端口行可再填槽位号，原理图按槽位关联盒内保险丝</span>
          <span class="push">
            <button type="button" class="btn sm" @click="emit('open-power')">去电源页</button>
          </span>
        </div>
        <div class="box-bind-row">
          <el-select
            :model-value="currentBoxId"
            class="box-select"
            clearable
            filterable
            placeholder="选择电源页里已建的配电盒"
            @update:model-value="syncBoxId"
          >
            <el-option
              v-for="box in boxOptions"
              :key="box.id"
              :label="boxDisabled(box) ? `${boxLabel(box)}（已被其他器件绑定）` : boxLabel(box)"
              :value="box.id"
              :disabled="boxDisabled(box)"
            />
          </el-select>
          <span v-if="!boxOptions.length" class="box-bind-hint">
            电源页还没有配电盒：先去「电源分配 / 接地」建一只盒体，再回来绑定。
          </span>
          <span v-else-if="boxMissing" class="box-bind-hint warn">
            当前绑定的配电盒已经不存在，请重新选择或清空。
          </span>
          <span v-else-if="!currentBoxId" class="box-bind-hint">
            未绑定盒体：这台器件在原理图里只显示对外端口，不展开盒内馈电。
          </span>
        </div>
      </div>

      <!-- 保险丝：绑定电源分配页已经建好的真实保险丝（一条保险丝只对应一台器件） -->
      <div v-else-if="value.kind === 'fuse'" class="section-card">
        <div class="section-head">
          <b>绑定电源页保险丝</b>
          <span class="note">绑定后额定 / 上游 / 配电盒槽位以电源页为准；一条保险丝只能绑一台器件</span>
          <span class="push">
            <button type="button" class="btn sm" @click="emit('open-power')">去电源页</button>
          </span>
        </div>
        <div class="box-bind-row">
          <el-select
            :model-value="currentFuseId"
            class="box-select"
            clearable
            filterable
            placeholder="选择电源页里已建的保险丝"
            @update:model-value="syncFuseId"
          >
            <el-option
              v-for="fuse in fuseOptions"
              :key="fuse.id"
              :label="fuseDisabled(fuse) ? `${fuseLabel(fuse)}（已被其他器件绑定）` : fuseLabel(fuse)"
              :value="fuse.id"
              :disabled="fuseDisabled(fuse)"
            />
          </el-select>
          <span v-if="!fuseOptions.length" class="box-bind-hint">
            电源页还没有保险丝：先去「电源分配 / 接地」建一条保险丝，再回来绑定。
          </span>
          <span v-else-if="fuseMissing" class="box-bind-hint warn">
            当前绑定的保险丝已经不存在，请重新选择或清空。
          </span>
          <span v-else-if="!currentFuseId" class="box-bind-hint">
            未绑定：仅原理图示意，不参与电源分配，也不会在 A3 图纸 / 泳道里落到保险丝节点。
          </span>
        </div>
        <div v-if="currentFuse" class="fuse-bind-detail">
          <span class="fuse-chip">编号 {{ currentFuse.code || currentFuse.id }}</span>
          <span class="fuse-chip">额定 {{ fuseRating(currentFuse) }}</span>
          <span v-if="currentFuse.kind" class="fuse-chip">{{ currentFuse.kind }}</span>
          <span class="fuse-chip">{{ boundFuseBox ? `配电盒 ${boundFuseBox.code || boundFuseBox.id}${currentFuse.slot ? ` · 槽 ${currentFuse.slot}` : ''}` : currentFuse.place || '未进盒' }}</span>
          <span class="fuse-chip">上游 {{ currentFuse.upstream || (currentFuse.upstreamPort ? currentFuse.upstreamPort : '未填') }}</span>
        </div>
      </div>

      <!-- 搭铁点：绑定电源分配页已经建好的真实接地点（一个接地点只对应一台器件） -->
      <div v-else-if="value.kind === 'ground'" class="section-card">
        <div class="section-head">
          <b>绑定电源页接地点</b>
          <span class="note">绑定后位置 / 固定形式以电源页为准；一个接地点只能绑一台搭铁器件</span>
          <span class="push">
            <button type="button" class="btn sm" @click="emit('open-power')">去电源页</button>
          </span>
        </div>
        <div class="box-bind-row">
          <el-select
            :model-value="currentGroundId"
            class="box-select"
            clearable
            filterable
            placeholder="选择电源页里已建的接地点"
            @update:model-value="syncGroundId"
          >
            <el-option
              v-for="ground in groundOptions"
              :key="ground.id"
              :label="groundDisabled(ground) ? `${groundLabel(ground)}（已被其他器件绑定）` : groundLabel(ground)"
              :value="ground.id"
              :disabled="groundDisabled(ground)"
            />
          </el-select>
          <span v-if="!groundOptions.length" class="box-bind-hint">
            电源页还没有接地点：先去「电源分配 / 接地」建一个接地点，再回来绑定。
          </span>
          <span v-else-if="groundMissing" class="box-bind-hint warn">
            当前绑定的接地点已经不存在，请重新选择或清空。
          </span>
          <span v-else-if="!currentGroundId" class="box-bind-hint">
            未绑定：仅原理图示意，不参与物理搭铁汇总，也不会在器件电气信息里显示接地位置。
          </span>
        </div>
        <div v-if="currentGround" class="fuse-bind-detail">
          <span class="fuse-chip">编号 {{ currentGround.code || currentGround.id }}</span>
          <span v-if="currentGround.kind" class="fuse-chip">{{ currentGround.kind }}</span>
          <span v-if="currentGround.place" class="fuse-chip">{{ currentGround.place }}</span>
          <span v-if="currentGround.mount" class="fuse-chip">{{ currentGround.mount }}</span>
        </div>
      </div>

      <!-- 负载 / 电源 / 控制器 / 传感器 / 二极管：对外端口 + 端口角色 -->
      <div v-else class="section-card">
        <div class="section-head">
          <b>行为定义</b>
          <span class="note">{{ simpleNote }}</span>
        </div>
        <div class="a-empty-block small">
          {{ simpleHint }}
        </div>
      </div>

      <div v-if="problems.length" class="a-alert danger">
        <b>⚠ 功能定义有问题：</b>
        <div>
          <div v-for="(item, index) in problems" :key="index">· {{ item }}</div>
        </div>
      </div>
    </template>

    <div v-else class="section-card">
      <div class="section-head">
        <b>功能定义</b>
        <span class="note">选择功能类型后自动带出常用端口</span>
        <span class="push">
          <el-select
            :model-value="value.kind"
            class="kind-inline"
            aria-label="功能类型"
            placeholder="未定义（黑盒）"
            @update:model-value="changeKind"
          >
            <el-option
              v-for="item in FUNCTIONAL_KINDS"
              :key="item.value"
              :label="item.label"
              :value="item.value"
            />
          </el-select>
        </span>
      </div>
      <div class="a-empty-block">
        这台器件还没有功能定义
        <br />
        <span class="hint">可以按黑盒处理，或选择功能类型后补充端口与行为</span>
      </div>
    </div>
  </section>
</template>

<style scoped src="./DeviceFunctionalPanel.css"></style>
