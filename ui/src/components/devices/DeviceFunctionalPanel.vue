<script setup lang="ts">
/**
 * 器件「功能定义」面板（2.2）：继电器线圈→触点、开关档位导通、配电盒对外端口。
 * 只描述对外功能，不画内部电路；孔位绑定在接插件孔位表里完成。
 */
import { computed } from 'vue'
import { Delete, Plus } from '@element-plus/icons-vue'

import type {
  DeviceFunctional,
  FunctionalPort
} from '../../api/harness'
import {
  FUNCTIONAL_KINDS,
  PORT_ROLES,
  cloneFunctional,
  emptyFunctional,
  functionalProblems,
  functionalTemplate
} from '../../ui/deviceFunctional'

const props = defineProps<{ modelValue?: DeviceFunctional }>()
const emit = defineEmits<{ (e: 'update:modelValue', value: DeviceFunctional): void }>()

const value = computed<DeviceFunctional>(() => props.modelValue ?? emptyFunctional())
const problems = computed(() => functionalProblems(value.value))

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
  return port.id + (port.name ? ` ${port.name}` : '') + (port.role ? `（${roleLabel(port.role)}）` : '')
}

const LINK_FIELDS: { key: 'coilA' | 'coilB' | 'common' | 'no' | 'nc'; label: string }[] = [
  { key: 'coilA', label: '线圈 A 端' },
  { key: 'coilB', label: '线圈 B 端' },
  { key: 'common', label: '公共端' },
  { key: 'no', label: '常开' },
  { key: 'nc', label: '常闭（可空）' }
]

function syncLink(index: number, field: 'id' | 'coilA' | 'coilB' | 'common' | 'no' | 'nc', next: string): void {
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
    <header class="sec-head">
      <b>功能定义</b>
      <span class="note">继电器 / 开关对外端口与联动，供原理图自动生成回路</span>
      <span class="fill" />
    </header>

    <label class="field">
      <span>功能类型</span>
      <el-select
        :model-value="value.kind"
        size="small"
        placeholder="未定义（按黑盒处理）"
        clearable
        @update:model-value="changeKind"
      >
        <el-option
          v-for="item in FUNCTIONAL_KINDS"
          :key="item.value"
          :label="item.label"
          :value="item.value"
        />
      </el-select>
    </label>

    <template v-if="value.kind">
      <div class="sub-block">
        <div class="sub-head">
          <span>功能端口</span>
          <span class="hint">孔位表按端口代号绑定</span>
          <span class="fill" />
          <el-button size="small" :icon="Plus" @click="addPort">加端口</el-button>
        </div>
        <div v-if="value.ports.length" class="port-rows">
          <div v-for="(port, index) in value.ports" :key="index" class="port-row">
            <el-input
              v-model="port.id"
              size="small"
              class="w-id"
              placeholder="代号 86"
              @change="touched"
            />
            <el-input
              v-model="port.name"
              size="small"
              class="w-name"
              placeholder="显示名 线圈 +"
              @change="touched"
            />
            <el-select v-model="port.role" size="small" class="w-role" @change="touched">
              <el-option
                v-for="role in PORT_ROLES"
                :key="role.value"
                :label="role.label"
                :value="role.value"
              />
            </el-select>
            <el-button size="small" text type="danger" :icon="Delete" @click="removePort(index)" />
          </div>
        </div>
        <p v-else class="empty">还没有端口：先加端口，再定义联动 / 档位。</p>
      </div>

      <!-- 继电器 -->
      <div v-if="value.kind === 'relay'" class="sub-block">
        <div class="sub-head">
          <span>线圈 → 触点联动</span>
          <span class="fill" />
          <el-button size="small" :icon="Plus" @click="addLink">加联动</el-button>
        </div>
        <div v-for="(link, index) in value.links" :key="index" class="card">
          <div class="card-head">
            <el-input
              :model-value="link.id"
              size="small"
              class="w-id"
              placeholder="联动名 K1"
              @update:model-value="syncLink(index, 'id', $event)"
              @change="touched"
            />
            <span class="fill" />
            <el-button size="small" text type="danger" :icon="Delete" @click="removeLink(index)" />
          </div>
          <div class="link-grid">
            <label v-for="field in LINK_FIELDS" :key="field.key" class="field">
              <span>{{ field.label }}</span>
              <el-select
                :model-value="link[field.key]"
                size="small"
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
        <p v-if="!value.links.length" class="empty">继电器至少要有一组线圈到触点的联动。</p>
      </div>

      <!-- 开关 -->
      <div v-else-if="value.kind === 'switch'" class="sub-block">
        <div class="sub-head">
          <span>档位导通</span>
          <span class="fill" />
          <el-button size="small" :icon="Plus" @click="addPosition">加档位</el-button>
        </div>
        <div v-for="(position, pi) in value.positions" :key="pi" class="card">
          <div class="card-head">
            <el-input
              :model-value="position.name"
              size="small"
              class="w-name"
              placeholder="档位名"
              @update:model-value="syncPositionField(pi, 'name', $event)"
              @change="touched"
            />
            <span class="fill" />
            <el-button size="small" :icon="Plus" @click="addPair(pi)">加导通对</el-button>
            <el-button size="small" text type="danger" :icon="Delete" @click="removePosition(pi)" />
          </div>
          <div v-if="position.closed.length" class="pairs">
            <div v-for="(pair, ci) in position.closed" :key="ci" class="pair-row">
              <el-select
                :model-value="pair[0]"
                size="small"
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
                size="small"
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
              <el-button size="small" text type="danger" :icon="Delete" @click="removePair(pi, ci)" />
            </div>
          </div>
          <p v-else class="empty">这一档没有导通对（如「断开」档）。</p>
        </div>
        <p v-if="!value.positions.length" class="empty">开关至少要定义一个档位。</p>
      </div>

      <!-- 配电盒 -->
      <div v-else-if="value.kind === 'fuseBox'" class="sub-block">
        <p class="empty">
          配电盒本体在「电源分配 / 接地」页建盒体并挂槽位；这里只声明对外端口。
        </p>
      </div>

      <div v-if="problems.length" class="probs">
        <b>功能定义有问题：</b>
        <ul>
          <li v-for="(item, index) in problems" :key="index">{{ item }}</li>
        </ul>
      </div>
    </template>
  </section>
</template>

<style scoped>
.functional {
  margin-top: 10px;
  padding: 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
}
.sec-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
  font-size: 13px;
}
.note,
.hint,
.empty,
.arrow {
  font-size: 11px;
  color: var(--muted);
}
.fill {
  flex: 1;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 12px;
  color: var(--muted);
}
.sub-block {
  margin-top: 10px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.sub-head {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
}
.port-rows {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.port-row {
  display: flex;
  align-items: center;
  gap: 4px;
}
.w-id {
  width: 78px;
  flex: none;
}
.w-name {
  flex: 1;
  min-width: 0;
}
.w-role {
  width: 96px;
  flex: none;
}
.card {
  padding: 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel-soft, transparent);
}
.card-head {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-bottom: 6px;
}
.link-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 6px;
}
.pairs {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.pair-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr) auto;
  align-items: center;
  gap: 4px;
}
.probs {
  margin-top: 8px;
  padding: 6px 8px;
  border-radius: var(--radius);
  background: color-mix(in srgb, var(--danger, #e55) 12%, transparent);
  font-size: 12px;
}
.probs ul {
  margin: 4px 0 0;
  padding-left: 18px;
}
</style>