<script setup lang="ts">
/**
 * 数据模板页「预览 + 检查器」布局里的右侧检查器。
 *
 * 选中字段的快捷属性（显示名 / 类型 / 分组对齐 / 占宽 / 必填 / 上下移 / 删除）在这里；
 * 不常用的键、单位、选项、说明、脚本与宏走「更多设置」打开原来的 BlockEditDialog，
 * 不为了改排版把完整编辑能力弄丢。
 *
 * 模板设置只保留默认单位、说明、正在使用的工具页（模板名只在顶部与左清单各出现一次）。
 */
import { computed } from 'vue'
import {
  ArrowDown,
  ArrowUp,
  CircleCheck,
  Delete,
  Document,
  Operation,
  Setting,
  WarningFilled
} from '@element-plus/icons-vue'

import type { BlockDef, Problem, Template } from '../../api/pages'
import { FULL, HALF, setWidth, widthOf } from '../../ui/blockWidth'
import { alignSummary } from '../../ui/templateVisual'
import TemplateFieldIcon from './TemplateFieldIcon.vue'

const props = defineProps<{
  draft: Template
  blocks: BlockDef[]
  activeIndex: number
  readonly: boolean
  locked: boolean
  usedBy: string[]
  problems: Problem[]
  kinds: string[]
}>()

const emit = defineEmits<{
  (e: 'changed'): void
  (e: 'remove', index: number): void
  (e: 'move', index: number, delta: number): void
  (e: 'type-change', index: number, kind: string): void
  (e: 'edit-detail', index: number): void
}>()

const block = computed<BlockDef | null>(() => props.blocks[props.activeIndex] ?? null)
const cols = computed(() => (block.value ? widthOf(block.value) : HALF))
const errorCount = computed(() => props.problems.filter((item) => item.error).length)
const warnCount = computed(() => props.problems.length - errorCount.value)

const WIDTH_PRESETS: { value: number; label: string }[] = [
  { value: HALF, label: '半' },
  { value: 8, label: '2/3' },
  { value: 4, label: '4/12' },
  { value: FULL, label: '整' }
]

/** 快照里可能带着 core 新增但前端清单没同步的类型，补进下拉免得当前值显示成空白。 */
const typeOptions = computed(() => {
  const current = block.value?.类型 ?? ''
  if (!current || props.kinds.includes(current)) return props.kinds
  return [current, ...props.kinds]
})

function setTitle(event: Event) {
  const target = block.value
  if (!target || props.readonly) return
  target.显示名 = (event.target as HTMLInputElement).value
}

function onTypeChange(event: Event) {
  const target = block.value
  if (!target || props.readonly) return
  const kind = (event.target as HTMLSelectElement).value
  if (kind && kind !== target.类型) emit('type-change', props.activeIndex, kind)
}

function pickWidth(value: number) {
  const target = block.value
  if (!target || props.readonly) return
  setWidth(target, value)
  emit('changed')
}

function toggleRequired() {
  const target = block.value
  if (!target || props.readonly) return
  target.必填 = !target.必填
  emit('changed')
}

function setUnit(event: Event) {
  if (props.readonly) return
  props.draft.单位 = (event.target as HTMLInputElement).value
}

function setDesc(event: Event) {
  if (props.readonly) return
  props.draft.说明 = (event.target as HTMLInputElement).value
}

function canMove(delta: number): boolean {
  if (!block.value || props.readonly) return false
  const next = props.activeIndex + delta
  return next >= 0 && next < props.blocks.length
}

function statusLine(): string {
  if (props.locked) return '模板随工具页锁定，字段只读。'
  if (props.usedBy.length > 0) {
    return `${props.usedBy.length} 个工具页引用正常，模板未锁定，可以编辑。`
  }
  return '模板未锁定，可以编辑。'
}
</script>

<template>
  <aside class="inspector">
    <div class="insp-head">
      <Operation class="head-ico" />
      <b>检查器</b>
      <template v-if="block">
        <span class="idx-chip">
          {{ String(activeIndex + 1).padStart(2, '0') }} / {{ String(blocks.length).padStart(2, '0') }}
        </span>
        <button
          type="button"
          class="move-btn"
          title="上移字段"
          :disabled="!canMove(-1)"
          @click="emit('move', activeIndex, -1)"
        >
          <ArrowUp />
        </button>
        <button
          type="button"
          class="move-btn"
          title="下移字段"
          :disabled="!canMove(1)"
          @click="emit('move', activeIndex, 1)"
        >
          <ArrowDown />
        </button>
      </template>
    </div>

    <template v-if="block">
      <div class="insp-hero">
        <span class="hero-ico"><TemplateFieldIcon :type="block.类型" /></span>
        <span class="hero-copy">
          <b>{{ block.显示名 || block.键 }}</b>
          <span>{{ block.类型 }} · {{ block.必填 ? '必填字段' : '选填字段' }}</span>
        </span>
      </div>

      <div class="insp-section">
        <div class="insp-title"><span>基本属性</span></div>

        <div class="insp-field">
          <label>显示名</label>
          <div v-if="readonly" class="insp-input readonly">
            <span>{{ block.显示名 || block.键 }}</span>
          </div>
          <div v-else class="insp-input">
            <input
              :value="block.显示名"
              placeholder="表单上写什么，空则用键"
              @input="setTitle"
              @change="emit('changed')"
            />
          </div>
        </div>

        <div class="insp-field">
          <label>类型</label>
          <div v-if="readonly" class="insp-input readonly">
            <span>{{ block.类型 }}</span>
            <ArrowDown class="row-chev" />
          </div>
          <div v-else class="insp-input">
            <select :value="block.类型" @change="onTypeChange">
              <option v-for="kind in typeOptions" :key="kind" :value="kind">{{ kind }}</option>
            </select>
          </div>
        </div>

        <div class="insp-field">
          <label>分组 / 对齐</label>
          <button
            type="button"
            class="insp-input readonly as-btn"
            :disabled="readonly"
            title="分组、对齐、字号在「更多设置」里改"
            @click="emit('edit-detail', activeIndex)"
          >
            <span>{{ alignSummary(block) }}</span>
            <ArrowDown class="row-chev" />
          </button>
        </div>

        <div class="insp-field">
          <label>占宽</label>
          <div class="seg" :title="`当前占宽 ${cols}/12`">
            <button
              v-for="item in WIDTH_PRESETS"
              :key="item.value"
              type="button"
              :class="{ on: cols === item.value }"
              :disabled="readonly"
              @click="pickWidth(item.value)"
            >
              {{ item.label }}
            </button>
          </div>
        </div>

        <div class="toggle-row">
          <span class="tr-copy">
            <span>必填</span>
            <small>录入时为空不能保存</small>
          </span>
          <button
            type="button"
            class="switch"
            :class="{ on: block.必填 }"
            :disabled="readonly"
            role="switch"
            :aria-checked="block.必填"
            aria-label="切换必填"
            @click="toggleRequired"
          />
        </div>

        <button
          v-if="!readonly"
          type="button"
          class="more-btn"
          @click="emit('edit-detail', activeIndex)"
        >
          <Setting class="more-ico" />
          <span>更多设置（键 / 单位 / 选项 / 说明…）</span>
        </button>

        <button
          type="button"
          class="danger-btn"
          :disabled="readonly"
          @click="emit('remove', activeIndex)"
        >
          <Delete class="danger-ico" />
          <span>删除这个字段</span>
        </button>
      </div>
    </template>

    <div v-else class="insp-placeholder">选一个字段查看属性</div>

    <div class="insp-section">
      <div class="insp-title"><Document class="title-ico" /><span>模板设置</span></div>

      <div class="insp-field">
        <label>默认单位</label>
        <div v-if="readonly" class="insp-input readonly">
          <span>{{ draft.单位 || '未设置' }}</span>
        </div>
        <div v-else class="insp-input">
          <input
            :value="draft.单位"
            placeholder="mm"
            @input="setUnit"
            @change="emit('changed')"
          />
        </div>
      </div>

      <div class="insp-field">
        <label>说明</label>
        <div v-if="readonly" class="insp-input readonly">
          <span>{{ draft.说明 || '—' }}</span>
        </div>
        <div v-else class="insp-input">
          <input
            :value="draft.说明"
            placeholder="这个模板是干什么用的"
            @input="setDesc"
            @change="emit('changed')"
          />
        </div>
      </div>

      <div class="insp-field">
        <label>正在使用的工具页（{{ usedBy.length }}）</label>
        <div v-if="usedBy.length" class="insp-usage">
          <span v-for="name in usedBy" :key="name" class="chip">{{ name }}</span>
        </div>
        <span v-else class="insp-none">还没有工具页引用它</span>
      </div>
    </div>

    <div class="insp-section last">
      <div class="insp-title"><WarningFilled class="title-ico" /><span>校验</span></div>

      <div v-if="errorCount > 0" class="insp-check err">
        <WarningFilled class="check-ico" />
        <span>
          {{ errorCount }} 个错误 · {{ warnCount }} 个提醒。保存前会自动校验，有错误不允许写盘。
        </span>
      </div>
      <div v-else-if="warnCount > 0" class="insp-check">
        <WarningFilled class="check-ico" />
        <span>
          {{ warnCount }} 项提醒 · 0 个错误。保存前会自动校验，有错误不允许写盘。
        </span>
      </div>
      <div v-else class="insp-check ok">
        <CircleCheck class="check-ico" />
        <span>校验通过，没有错误或提醒。保存前仍会自动校验。</span>
      </div>

      <div class="insp-check" :class="{ ok: !locked }">
        <CircleCheck class="check-ico" />
        <span>{{ statusLine() }}</span>
      </div>
    </div>
  </aside>
</template>

<style scoped src="./TemplateInspector.css"></style>