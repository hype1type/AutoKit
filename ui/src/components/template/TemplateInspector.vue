<script setup lang="ts">
import AppSelect from '../common/AppSelect.vue'
/**
 * 数据模板页右侧检查器（方案 A）：顶部「字段属性 / 模板设置」页签。
 *
 * 字段属性：基本属性、类型专属设置、更多属性、排序 / 删除；
 * 模板设置：名称 / 说明 / 文件与用量信息 / 校验结果。
 * 仍直接改草稿对象，改完 emit changed 让父组件重新校验。
 */
import { computed, ref, watch } from 'vue'
import {
  ArrowDown,
  ArrowUp,
  CircleCheck,
  Delete,
  Setting,
  Tickets,
  WarningFilled
} from '@element-plus/icons-vue'

import type { BlockDef, Problem, TableDef, Template } from '../../api/pages'
import { FULL, HALF, setWidth, widthOf } from '../../ui/blockWidth'
import { uniqueName } from '../../ui/templateForms'
import { alignSummary } from '../../ui/templateVisual'
import TemplateBlockExtra from './TemplateBlockExtra.vue'
import TemplateBlockTypeConfig from './TemplateBlockTypeConfig.vue'
import TemplateFieldIcon from './TemplateFieldIcon.vue'

const props = defineProps<{
  draft: Template
  blocks: BlockDef[]
  table: TableDef | null
  tableActive: boolean
  activeIndex: number
  readonly: boolean
  locked: boolean
  savedName: string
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
  (e: 'edit-table'): void
  (e: 'remove-table'): void
  (e: 'reload-scripts'): void
  (e: 'reload-macros'): void
}>()

const tab = ref<'field' | 'tpl'>('field')

const block = computed<BlockDef | null>(() => props.blocks[props.activeIndex] ?? null)
const cols = computed(() => (block.value ? widthOf(block.value) : HALF))
const errorCount = computed(() => props.problems.filter((item) => item.error).length)
const warnCount = computed(() => props.problems.length - errorCount.value)
const tableColumns = computed(() => props.table?.列 ?? [])

// 点底部表格 / 清空选择时自动落到「字段属性」页，避免停在模板设置里看不到选择
watch(
  () => props.tableActive,
  (on) => {
    if (on) tab.value = 'field'
  }
)

/** 紧凑三段占宽（精确档走「更多属性」）。 */
const WIDTH_SEG: { value: number; label: string }[] = [
  { value: HALF, label: '半栏' },
  { value: 4, label: '1/3 栏' },
  { value: FULL, label: '整栏' }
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
  '组合块'
])
const GROUP_KINDS = ['组合块']

const hasTypeConfig = computed(() => !!block.value && TYPE_CONFIG_TYPES.has(block.value.类型))
const moreOpen = ref(false)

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
  emit('changed')
}

function setNote(event: Event) {
  const target = block.value
  if (!target || props.readonly) return
  target.说明 = (event.target as HTMLInputElement).value
  emit('changed')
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

function onTypeChange(event: Event) {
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
  if (kind === '三维线束') {
    target.选项 = []
    setWidth(target, FULL)
  }
  if (kind === 'CATIA宏' && !target.选项?.[0] && props.macros[0]) {
    target.选项 = [props.macros[0], target.选项?.[1] ?? '', target.选项?.[2] ?? '']
  }
  if (GROUP_KINDS.includes(kind)) {
    setWidth(target, FULL)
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

function setUnit(event: Event) {
  if (props.readonly) return
  props.draft.单位 = (event.target as HTMLInputElement).value
  emit('changed')
}

function setDesc(event: Event) {
  if (props.readonly) return
  props.draft.说明 = (event.target as HTMLInputElement).value
  emit('changed')
}

function setName(event: Event) {
  if (props.readonly) return
  props.draft.名称 = (event.target as HTMLInputElement).value
  emit('changed')
}

function canMove(delta: number): boolean {
  if (!block.value || props.readonly) return false
  const next = props.activeIndex + delta
  return next >= 0 && next < props.blocks.length
}
</script>

<template>
  <aside class="insp">
    <div class="insp-top">
      <div class="insp-tabs">
        <button type="button" :class="{ on: tab === 'field' }" @click="tab = 'field'">
          字段属性
        </button>
        <button type="button" :class="{ on: tab === 'tpl' }" @click="tab = 'tpl'">
          模板设置
        </button>
      </div>
    </div>

    <div class="insp-scroll">
      <!-- ================= 字段属性 ================= -->
      <template v-if="tab === 'field'">
        <!-- 选中的是表格 -->
        <template v-if="tableActive && table">
          <div class="hero">
            <span class="hero-ico table"><Tickets /></span>
            <div class="hero-copy">
              <b>表 · {{ table.键 || '未命名' }}</b>
              <span>表格块 · {{ tableColumns.length }} 列 · {{ table.整栏 ? '整栏' : '半栏' }}</span>
            </div>
          </div>

          <div class="sec">
            <div class="sec-title">表属性</div>
            <div class="field">
              <label>表名称 <em>打印与导出时作为表名</em></label>
              <div class="inp">
                <input
                  :value="table.键"
                  :disabled="readonly"
                  placeholder="如：尺寸 / 参数"
                  @input="table.键 = ($event.target as HTMLInputElement).value; emit('changed')"
                />
              </div>
            </div>
            <div class="col-head">
              <span>列定义</span>
              <span>{{ tableColumns.length }} 列</span>
            </div>
            <div class="col-list">
              <div v-for="(column, i) in tableColumns" :key="column.键" class="col-row">
                <span class="col-idx">{{ i + 1 }}</span>
                <span class="col-name">{{ column.表头?.join(' / ') || column.键 }}</span>
                <span class="col-type">{{ column.类型 }}</span>
              </div>
              <div v-if="tableColumns.length === 0" class="empty-note">
                这张表还没有列，打开表设置添加列。
              </div>
            </div>
          </div>

          <div class="sec actions">
            <button type="button" class="wide-btn" :disabled="readonly" @click="emit('edit-table')">
              <Setting class="bi" />打开表设置…
            </button>
            <button
              type="button"
              class="wide-btn danger"
              :disabled="readonly"
              @click="emit('remove-table')"
            >
              <Delete class="bi" />移除这张表
            </button>
          </div>
        </template>

        <!-- 选中的是字段 -->
        <template v-else-if="block">
          <div class="hero">
            <span class="hero-ico"><TemplateFieldIcon :type="block.类型" /></span>
            <div class="hero-copy">
              <b>{{ block.显示名 || block.键 }}</b>
              <span>{{ block.类型 }} · 占宽 {{ cols }}/12</span>
            </div>
            <span class="pos">{{ String(activeIndex + 1).padStart(2, '0') }}</span>
          </div>

          <div class="sec">
            <div class="sec-title">基本属性</div>

            <div class="field">
              <label>显示名</label>
              <div class="inp">
                <input
                  :value="block.显示名"
                  :disabled="readonly"
                  placeholder="字段名称"
                  @input="setTitle"
                />
              </div>
            </div>

            <div class="field-row">
              <div class="field">
                <label>键名</label>
                <div class="inp ro" :title="block.键">{{ block.键 }}</div>
              </div>
              <div class="field">
                <label>类型</label>
                <div class="inp">
                  <AppSelect :value="block.类型" :disabled="readonly" @change="onTypeChange">
                    <option v-for="kind in typeOptions" :key="kind" :value="kind">
                      {{ kind }}
                    </option>
                  </AppSelect>
                </div>
              </div>
            </div>

            <div class="field">
              <label>提示文字</label>
              <div class="inp">
                <input
                  :value="block.说明"
                  :disabled="readonly"
                  placeholder="留空则不显示提示"
                  @input="setNote"
                />
              </div>
            </div>

            <div class="field">
              <label>占宽 <em>{{ alignSummary(block) }}</em></label>
              <div class="seg">
                <button
                  v-for="preset in WIDTH_SEG"
                  :key="preset.value"
                  type="button"
                  :class="{ on: cols === preset.value }"
                  :disabled="readonly"
                  @click="pickWidth(preset.value)"
                >
                  {{ preset.label }}
                </button>
              </div>
            </div>

            <div class="switch-row">
              <div>
                <b>必填</b>
                <span>保存条目时，这个字段必须有值</span>
              </div>
              <button
                type="button"
                class="switch"
                :class="{ on: block.必填 }"
                :disabled="readonly"
                @click="toggleRequired"
              >
                <i />
              </button>
            </div>
          </div>

          <!-- 类型专属配置 -->
          <div v-if="hasTypeConfig" class="sec">
            <div class="sec-title">{{ block.类型 }}设置</div>
            <TemplateBlockTypeConfig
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
          </div>

          <!-- 更多属性 -->
          <div class="sec">
            <button type="button" class="more-toggle" :class="{ open: moreOpen }" @click="moreOpen = !moreOpen">
              <span>更多属性</span>
              <span class="mt-hint">键 / 分组 / 单位 / 精确占宽 / 对齐 / 字号 / 加粗</span>
              <span class="caret">{{ moreOpen ? '▴' : '▾' }}</span>
            </button>
            <div v-if="moreOpen" class="more-body">
              <TemplateBlockExtra
                :block="block"
                :blocks="blocks"
                :active-index="activeIndex"
                :readonly="readonly"
                @changed="emit('changed')"
              />
            </div>
          </div>

          <div class="sec actions">
            <div class="move-row">
              <button
                type="button"
                class="wide-btn"
                :disabled="!canMove(-1)"
                @click="emit('move', activeIndex, -1)"
              >
                <ArrowUp class="bi" />上移
              </button>
              <button
                type="button"
                class="wide-btn"
                :disabled="!canMove(1)"
                @click="emit('move', activeIndex, 1)"
              >
                <ArrowDown class="bi" />下移
              </button>
            </div>
            <button
              type="button"
              class="wide-btn danger"
              :disabled="readonly"
              @click="emit('remove', activeIndex)"
            >
              <Delete class="bi" />删除字段
            </button>
          </div>
        </template>

        <div v-else class="insp-empty">
          点纸面上的字段或底部表格<br />在这里改它的属性
        </div>
      </template>

      <!-- ================= 模板设置 ================= -->
      <template v-else>
        <div class="hero">
          <span class="hero-ico"><span class="mini-ico">模</span></span>
          <div class="hero-copy">
            <b>{{ draft.名称 || '未命名模板' }}</b>
            <span>数据模板 · {{ blocks.length }} 个字段{{ table ? ' · 1 张表' : '' }}</span>
          </div>
        </div>

        <div class="sec">
          <div class="sec-title">模板信息</div>
          <div class="field">
            <label>名称 <em>也是模板文件名</em></label>
            <div class="inp">
              <input
                :value="draft.名称"
                :disabled="readonly"
                placeholder="模板名称"
                @input="setName"
              />
            </div>
          </div>
          <div class="field">
            <label>说明</label>
            <div class="inp">
              <input
                :value="draft.说明"
                :disabled="readonly"
                placeholder="这份模板用来录什么"
                @input="setDesc"
              />
            </div>
          </div>
          <div class="field">
            <label>默认单位</label>
            <div class="inp">
              <input
                :value="draft.单位"
                :disabled="readonly"
                placeholder="如：mm"
                @input="setUnit"
              />
            </div>
          </div>
        </div>

        <div class="sec">
          <div class="sec-title">文件与引用</div>
          <div class="info-list">
            <div class="info-row">
              <span>模板文件</span>
              <code>{{ savedName ? `${savedName}.json` : '尚未保存' }}</code>
            </div>
            <div class="info-row">
              <span>字段 / 表格</span>
              <b>{{ blocks.length }} 个字段 · {{ table ? `${tableColumns.length} 列` : '无表' }}</b>
            </div>
            <div class="info-row">
              <span>锁定状态</span>
              <b :class="{ amber: locked }">{{ locked ? '随工具页锁定' : '未锁定' }}</b>
            </div>
            <div class="info-row">
              <span>使用工具页</span>
              <b>{{ usedBy.length ? `${usedBy.length} 个：${usedBy.join('、')}` : '未被引用' }}</b>
            </div>
          </div>
        </div>

        <div class="sec">
          <div class="sec-title">校验结果</div>
          <div class="check-card" :class="{ bad: errorCount > 0, warn: errorCount === 0 && warnCount > 0 }">
            <CircleCheck v-if="errorCount === 0 && warnCount === 0" class="cc-ico" />
            <WarningFilled v-else class="cc-ico" />
            <div>
              <b v-if="errorCount === 0 && warnCount === 0">结构校验通过</b>
              <b v-else>{{ errorCount }} 个错误 · {{ warnCount }} 个提醒</b>
              <span v-if="errorCount === 0">保存前会再校验一次，有错误时拒绝写盘。</span>
              <span v-else>先改掉下面这些错误再保存。</span>
            </div>
          </div>
          <ul v-if="problems.length" class="problems">
            <li v-for="(problem, index) in problems" :key="index" :class="{ err: problem.error }">
              {{ problem.error ? '✕' : '!' }} {{ problem.text }}
            </li>
          </ul>
        </div>
      </template>
    </div>
  </aside>
</template>

<style scoped src="./TemplateInspector.css"></style>