<script setup lang="ts">
/**
 * 接插件出线口编辑区（检查器内）：
 * - 列出默认出线口与额外自定义出线口；
 * - 默认口跟随接插件出线方向，只支持改名和图纸连线；
 * - 自定义口可改所在边、沿边偏移、名称，并管理到分支点 / 并接点的图纸连线。
 */
import { computed, ref } from 'vue'

import AppSelect from '../common/AppSelect.vue'
import type { SchematicBundlePort } from '../../ui/harnessBoard/schematicModel'
import {
  BUNDLE_PORT_SIDES,
  type BundlePortPatch,
  type BundlePortSide
} from '../../ui/harnessBoard/bundlePorts'

const props = withDefaults(
  defineProps<{
    ports: SchematicBundlePort[]
    targets: { key: string; label: string; kind: 'branch' | 'splice' }[]
    readonly?: boolean
  }>(),
  { readonly: false }
)

const emit = defineEmits<{
  (e: 'update', payload: { id: string; patch: BundlePortPatch }): void
  (e: 'add'): void
  (e: 'remove', id: string): void
}>()

const picked = ref<Record<string, string>>({})

const targetByKey = computed(() => new Map(props.targets.map((item) => [item.key, item])))
const availableTargets = computed(() => props.targets)

const SIDE_LABELS: Record<BundlePortSide, string> = {
  left: '向左',
  right: '向右',
  up: '向上',
  down: '向下'
}

function sideLabel(side: BundlePortSide): string {
  return SIDE_LABELS[side] ?? side
}

function remainingTargets(port: SchematicBundlePort) {
  return availableTargets.value.filter((item) => !port.links.includes(item.key))
}

function linkTargetLabel(key: string): string {
  const target = targetByKey.value.get(key)
  if (target) return target.label
  if (key.startsWith('branch:')) return `分支点 · ${key.slice(7)}（当前视图外或已删除）`
  if (key.startsWith('splice:')) return `并接点 · ${key.slice(7)}（当前视图外或已删除）`
  return key
}

function onChangeName(port: SchematicBundlePort, event: Event): void {
  const input = event.target as HTMLInputElement
  const normalized = input.value.trim().slice(0, 24) || '出线口'
  // 清空 / 超长时把归一化后的名字写回输入框，避免模型已回落为「出线口」而框里仍显示空白。
  input.value = normalized
  emit('update', { id: port.id, patch: { name: normalized } })
}

function onChangeSide(port: SchematicBundlePort, event: Event): void {
  const value = (event.target as HTMLSelectElement).value
  if (value === 'left' || value === 'right' || value === 'up' || value === 'down') {
    emit('update', { id: port.id, patch: { side: value } })
  }
}

function onChangeOffset(port: SchematicBundlePort, event: Event): void {
  const value = Number((event.target as HTMLInputElement).value)
  if (Number.isFinite(value)) emit('update', { id: port.id, patch: { offset: value } })
}

function onPickLink(port: SchematicBundlePort, event: Event): void {
  const value = (event.target as HTMLSelectElement).value
  picked.value[port.id] = ''
  if (!value || port.links.includes(value)) return
  emit('update', { id: port.id, patch: { links: [...port.links, value] } })
}

function onRemoveLink(port: SchematicBundlePort, key: string): void {
  emit('update', { id: port.id, patch: { links: port.links.filter((item) => item !== key) } })
}
</script>

<template>
  <div class="bp-block">
    <div class="bp-head">
      <span>出线口</span>
      <em>图纸层</em>
    </div>
    <p class="bp-note">
      出线口只用于线束图 / 布局绘图，不进孔位表、导线端点和电气统计；连线只表示图纸连接到分支点 / 并接点。
    </p>

    <div v-for="port in ports" :key="port.key" class="bp-card">
      <div class="bp-card-head">
        <strong>{{ port.name }}</strong>
        <span class="bp-tag" :class="{ custom: !port.auto }">{{ port.auto ? '默认' : '自定义' }}</span>
        <button
          v-if="!port.auto && !readonly"
          type="button"
          class="bp-del"
          title="删除出线口"
          @click="emit('remove', port.id)"
        >
          删除
        </button>
      </div>

      <label class="bp-field">
        <span>名称</span>
        <input
          type="text"
          :value="port.name"
          :disabled="readonly"
          maxlength="24"
          placeholder="出线口"
          @change="onChangeName(port, $event)"
        />
      </label>

      <div v-if="port.auto" class="bp-auto-hint">默认出线口跟随接插件出线方向（自动贴符号边缘）</div>
      <div v-else class="bp-grid">
        <label class="bp-field">
          <span>所在边</span>
          <AppSelect :value="port.side" :disabled="readonly" @change="onChangeSide(port, $event)">
            <option v-for="side in BUNDLE_PORT_SIDES" :key="side" :value="side">{{ sideLabel(side) }}</option>
          </AppSelect>
        </label>
        <label class="bp-field">
          <span>沿边偏移（px）</span>
          <input
            type="number"
            :value="port.offset"
            :disabled="readonly"
            min="-400"
            max="400"
            step="8"
            @change="onChangeOffset(port, $event)"
          />
        </label>
      </div>

      <div class="bp-links">
        <div class="bp-links-title">
          <span>图纸连线</span>
          <em>{{ port.links.length }}</em>
        </div>
        <div v-if="port.links.length > 0" class="bp-chips">
          <span v-for="key in port.links" :key="key" class="bp-chip">
            {{ linkTargetLabel(key) }}
            <button
              v-if="!readonly"
              type="button"
              title="移除连线"
              @click="onRemoveLink(port, key)"
            >
              ×
            </button>
          </span>
        </div>
        <p v-else class="bp-empty">还没有图纸连线</p>
        <div v-if="!readonly" class="bp-link-add">
          <AppSelect
            :value="picked[port.id] ?? ''"
            :disabled="remainingTargets(port).length === 0"
            @change="onPickLink(port, $event)"
          >
            <option value="">{{ remainingTargets(port).length > 0 ? '连接到分支点 / 并接点…' : availableTargets.length > 0 ? '已连接当前视图的全部分支点 / 并接点' : '当前没有可连接的分支点 / 并接点' }}</option>
            <option v-for="item in remainingTargets(port)" :key="item.key" :value="item.key">{{ item.label }}</option>
          </AppSelect>
        </div>
      </div>
    </div>

    <button v-if="!readonly" type="button" class="bp-add" @click="emit('add')">＋ 新增出线口</button>
  </div>
</template>

<style scoped>
.bp-block {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding-top: var(--space-3);
  border-top: 1px solid var(--color-border);
}

.bp-head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  color: var(--color-text);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
}

.bp-head em {
  margin-left: auto;
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
  font-style: normal;
  font-weight: var(--font-weight-normal);
}

.bp-note {
  margin: 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
  line-height: var(--line-height-ui);
}

.bp-card {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-card);
  background: var(--color-surface-muted);
}

.bp-card-head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.bp-card-head strong {
  overflow: hidden;
  color: var(--color-text);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.bp-tag {
  padding: 1px var(--space-2);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-pill);
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
  line-height: var(--line-height-ui);
}

.bp-tag.custom {
  border-color: var(--color-accent-border);
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
}

.bp-del {
  margin-left: auto;
  padding: 0 var(--space-2);
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-danger);
  font-size: var(--font-size-2xs);
  cursor: pointer;
}

.bp-del:hover {
  border-color: var(--color-danger);
  background: var(--color-danger-soft);
}

.bp-field {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
}

.bp-field input {
  width: 100%;
  min-width: 0;
  padding: var(--space-1) var(--space-2);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text);
  font-size: var(--font-size-xs);
  line-height: var(--line-height-ui);
}

.bp-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: var(--space-2);
}

.bp-auto-hint {
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
  line-height: var(--line-height-ui);
}

.bp-links {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.bp-links-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
}

.bp-links-title em {
  font-style: normal;
}

.bp-chips {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
}

.bp-chip {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: 1px var(--space-2);
  border: 1px solid var(--color-accent-border);
  border-radius: var(--radius-pill);
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
  font-size: var(--font-size-2xs);
  line-height: var(--line-height-ui);
}

.bp-chip button {
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  font-size: var(--font-size-xs);
  line-height: 1;
  cursor: pointer;
}

.bp-empty {
  margin: 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
}

.bp-link-add {
  margin-top: var(--space-1);
}

.bp-add {
  align-self: flex-start;
  padding: var(--space-1) var(--space-3);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.bp-add:hover {
  border-color: var(--color-accent-border);
  color: var(--color-accent-deep);
}
</style>
