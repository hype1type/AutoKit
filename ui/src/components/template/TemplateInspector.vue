<script setup lang="ts">
/**
 * 数据模板页「预览 + 检查器」布局里的右侧检查器。
 *
 * 现在完整替代 BlockEditDialog：基本属性（显示名 / 类型 / 占宽 / 必填）直接改，
 * 类型专属设置（下拉候选值、附件方式、选块、宏 / 脚本、组内子字段）按类型就地展开，
 * 其余通用属性（键 / 分组 / 单位 / 精确占宽 / 对齐 / 字号 / 加粗 / 说明）在「更多属性」里。
 *
 * 模板设置只保留默认单位、说明、正在使用的工具页（模板名只在顶部与左清单各出现一次）。
 */
import { computed, ref } from 'vue'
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
import { subsOf } from '../../ui/blockPresets'
import { uniqueName } from '../../ui/templateForms'
import { alignSummary } from '../../ui/templateVisual'
import TemplateBlockExtra from './TemplateBlockExtra.vue'
import TemplateBlockTypeConfig from './TemplateBlockTypeConfig.vue'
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
  scripts: string[]
  scriptsLoading: boolean
  macros: string[]
  macrosLoading: boolean
}>()

const emit = defineEmits<{
  (e: 'changed'): void
  (e: 'remove', index: number): void
  (e: 'move', index: number, delta: number): void
  (e: 'reload-scripts'): void
  (e: 'reload-macros'): void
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

const TYPE_CONFIG_TYPES = new Set([
  '下拉',
  'BOM清单',
  '表格',
  '附件',
  '判断',
  '复制',
  'CATIA宏',
  '脚本',
  '分组',
  '选型',
  '原理图',
  '线束'
])
const GROUP_KINDS = ['选型', '原理图', '线束', '分组']

const hasTypeConfig = computed(() => !!block.value && TYPE_CONFIG_TYPES.has(block.value.类型))
const moreOpen = ref(false)

/** 快照里可能带着 core 新增但前端清单没同步的类型，补进下拉免得当前值显示成空白。 */
const typeOptions = computed(() => {
  const current = block.value?.类型 ?? ''
  if (!current || props.kinds.includes(current)) return props.kinds
  return [current, ...props.kinds]
})

const otherBlocks = computed(() =>
  props.blocks.filter((_item, index) => index !== props.activeIndex)
)
const otherTitles = computed(() => otherBlocks.value.map((item) => item.显示名).filter(Boolean))

function setTitle(event: Event) {
  const target = block.value
  if (!target || props.readonly) return
  target.显示名 = (event.target as HTMLInputElement).value
}

function isAutoTitle(label: string, type: string): boolean {
  const text = label.trim()
  if (!text) return true
  if (!type) return false
  return text === type || new RegExp(`^${type}\\d+$`).test(text)
}

function normalizeOptions(target: BlockDef) {
  const raw = target.选项 ?? []
  switch (target.类型) {
    case '下拉':
    case '表格':
      target.选项 = raw.map((item) => item.trim()).filter(Boolean)
      break
    case 'CATIA宏':
    case '脚本':
      target.选项 = [raw[0] ?? '', raw[1] ?? '', raw[2] ?? '']
      break
    case '判断':
      target.选项 = [raw[0] ?? '', raw[1] ?? '']
      break
    case '复制':
      target.选项 = raw.filter(Boolean)
      break
    case 'BOM清单': {
      const candidates = raw.slice(1).map((item) => item.trim()).filter(Boolean)
      target.选项 = candidates.length > 0 ? [(raw[0] ?? '').trim(), ...candidates] : []
      break
    }
    case '附件':
      target.选项 = [raw[0] === '复制' ? '复制' : '链接']
      break
    default:
      target.选项 = []
  }
}

async function onTypeChange(event: Event) {
  const target = block.value
  if (!target || props.readonly) return
  const kind = (event.target as HTMLSelectElement).value
  if (!kind || kind === target.类型) return
  const previous = target.类型
  target.类型 = kind
  if (isAutoTitle(target.显示名, previous)) {
    target.显示名 = uniqueName(kind, otherTitles.value)
  }
  if (kind === 'BOM清单' && previous !== 'BOM清单') target.选项 = []
  if (kind === 'CATIA宏' && !target.选项?.[0] && props.macros[0]) {
    target.选项 = [props.macros[0], target.选项?.[1] ?? '', target.选项?.[2] ?? '']
  }
  if (GROUP_KINDS.includes(kind)) {
    setWidth(target, FULL)
    if (!(target.子块?.length ?? 0)) {
      const subs = await subsOf(kind)
      if (props.blocks[props.activeIndex] === target && !(target.子块?.length ?? 0)) {
        target.子块 = subs
      }
    }
  } else if (kind === '表格' && !(target.选项?.length ?? 0)) {
    target.选项 = ['序号', '项目', '内容', '备注']
    setWidth(target, FULL)
  }
  normalizeOptions(target)
  emit('changed')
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

function toggleMore() {
  moreOpen.value = !moreOpen.value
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
            :title="readonly ? '分组、对齐等更多属性' : '展开「更多属性」改分组、对齐等'"
            @click="toggleMore"
          >
            <span>{{ alignSummary(block) }}</span>
            <ArrowDown class="row-chev" :class="{ open: moreOpen }" />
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
          type="button"
          class="danger-btn"
          :disabled="readonly"
          @click="emit('remove', activeIndex)"
        >
          <Delete class="danger-ico" />
          <span>删除这个字段</span>
        </button>
      </div>

      <TemplateBlockTypeConfig
        v-if="hasTypeConfig"
        :block="block"
        :blocks="blocks"
        :active-index="activeIndex"
        :readonly="readonly"
        :scripts="scripts"
        :scripts-loading="scriptsLoading"
        :macros="macros"
        :macros-loading="macrosLoading"
        @changed="emit('changed')"
        @reload-scripts="emit('reload-scripts')"
        @reload-macros="emit('reload-macros')"
      />

      <div class="insp-section more-section">
        <button
          type="button"
          class="more-toggle"
          :class="{ open: moreOpen }"
          :aria-expanded="moreOpen"
          @click="toggleMore"
        >
          <Setting class="more-ico" />
          <span class="mt-label">更多属性</span>
          <span class="mt-sum">键 / 分组 / 单位 / 对齐 / 说明</span>
          <ArrowDown class="mt-chev" />
        </button>
        <TemplateBlockExtra
          v-if="moreOpen"
          :block="block"
          :blocks="blocks"
          :active-index="activeIndex"
          :readonly="readonly"
          @changed="emit('changed')"
        />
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