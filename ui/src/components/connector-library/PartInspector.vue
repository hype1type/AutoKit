<script setup lang="ts">
/**
 * 接插件库右侧固定检查器（方案 B）。
 *
 * 表单编辑的是父组件那唯一一份 `draft`：子组件不持副本，写入统一发 `update:part`
 * 整对象（改哪个字段就展开旧值只换那一项，避免把别的字段冲掉）。
 * 已有条目默认只读，只有父组件把 `editable` 置真（点击「编辑」或新增条目）才允许
 * 改字段；件号解析 / 保存 / 取消编辑 / 删除这些动作仍由 `ConnectorLibraryView` 做。
 */
import { computed } from 'vue'

import type { PartRow, PartUsageDoc } from '../../api/connectorLibrary'
import Mm2Input from '../common/Mm2Input.vue'
import { KIND_HINTS, kindChipClass, PART_KINDS } from '../../ui/connectorLibraryForm'
import PartGlyph from './PartGlyph.vue'
import PartRelations from './PartRelations.vue'
import PartUsage from './PartUsage.vue'

const props = defineProps<{
  part: PartRow
  isNew: boolean
  dirty: boolean
  /** 当前是否为可编辑状态：仅新增或点击「编辑」后允许修改字段。 */
  editable: boolean
  guessInfo: { ok: boolean; title: string; detail: string } | null
  mates: Record<string, PartRow[]>
  hosts: PartRow[]
  groupOptions: string[]
  seriesOptions: string[]
  fitsText: string
  usage: PartUsageDoc | null
  usageLoading: boolean
  usageError: string
}>()

const emit = defineEmits<{
  'update:part': [part: PartRow]
  'update:fitsText': [value: string]
  'code-change': []
  'kind-change': []
  parse: []
  copy: []
  edit: []
  'cancel-edit': []
  select: [code: string]
}>()

function patch<K extends keyof PartRow>(key: K, value: PartRow[K]): void {
  emit('update:part', { ...props.part, [key]: value })
}

function useField<K extends keyof PartRow>(key: K) {
  return computed<PartRow[K]>({
    get: () => props.part[key],
    set: (value) => patch(key, value)
  })
}

const code = useField('code')
const name = useField('name')
const group = useField('group')
const series = useField('series')
const cavities = useField('cavities')
const gender = useField('gender')
const sealing = useField('sealing')
const wireLo = useField('wireLo')
const wireHi = useField('wireHi')
const remark = useField('remark')

const kind = computed<string>({
  get: () => props.part.kind,
  set: (value: string) => {
    patch('kind', value)
    emit('kind-change')
  }
})

const currentAmp = computed<number | undefined>({
  get: () =>
    props.part.currentMa === null || props.part.currentMa === undefined
      ? undefined
      : props.part.currentMa / 1000,
  set: (value) => {
    patch('currentMa', value === null || value === undefined ? null : Math.round(Number(value) * 1000))
  }
})

const fits = computed<string>({
  get: () => props.fitsText,
  set: (value) => emit('update:fitsText', value)
})
</script>

<template>
  <section class="pane inspector">
    <header class="hero">
      <div class="hero-top">
        <span class="kind" :class="kindChipClass(part.kind)">{{ part.kind }}</span>
        <span class="group-badge" :title="`分组：${part.group || '未分组'}`">{{ part.group || '未分组' }}</span>
        <span v-if="isNew" class="tag new">新增</span>
        <span v-else-if="dirty" class="tag dirty">未保存</span>
        <span v-else-if="editable" class="tag edit">编辑中</span>
        <span v-else class="tag readonly">只读</span>
        <span class="fill" />
        <div class="hero-actions">
          <button
            type="button"
            class="mini"
            :disabled="!part.code.trim()"
            title="复制件号到剪贴板"
            @click="emit('copy')"
          >
            复制件号
          </button>
          <button
            v-if="editable"
            type="button"
            class="mini"
            title="放弃当前未保存的改动"
            @click="emit('cancel-edit')"
          >
            {{ isNew ? '取消新增' : '取消编辑' }}
          </button>
          <button
            v-else
            type="button"
            class="mini"
            :disabled="!part.code.trim()"
            title="进入编辑模式后才能修改字段"
            @click="emit('edit')"
          >
            编辑
          </button>
        </div>
      </div>
      <div class="hero-main">
        <PartGlyph :kind="part.kind" :cavities="part.cavities" />
        <div class="hero-text">
          <div class="hero-name" :title="part.name">{{ part.name || '（未命名）' }}</div>
          <div class="hero-code mono" :title="part.code">{{ part.code || '待填写件号' }}</div>
          <div class="hero-hint">{{ KIND_HINTS[part.kind] || '厂家件，规格按实际填写' }}</div>
        </div>
      </div>
    </header>

    <div class="inspector-scroll scroll">
      <div class="section-title">基本信息</div>
      <div class="form-grid">
        <label class="field wide">
          <span>件号</span>
          <div class="code-line">
            <el-input
              v-model="code"
              size="small"
              :disabled="!editable || !isNew"
              placeholder="DJ7021-6.3-21"
              @change="emit('code-change')"
            />
            <el-button
              size="small"
              :disabled="!editable || !isNew || !part.code.trim()"
              title="按 DJ 接插件规则把件号拆开，能确定的字段直接填上"
              @click="emit('parse')"
            >
              解析
            </el-button>
          </div>
        </label>

        <label class="field wide">
          <span>分组 <em class="req">必填</em></span>
          <el-select
            v-model="group"
            size="small"
            :disabled="!editable"
            filterable
            allow-create
            default-first-option
            placeholder="DG / 安普 …"
          >
            <el-option v-for="item in groupOptions" :key="item" :label="item" :value="item" />
          </el-select>
        </label>

        <label class="field">
          <span>类别</span>
          <el-select v-model="kind" size="small" :disabled="!editable">
            <el-option v-for="item in PART_KINDS" :key="item" :label="item" :value="item" />
          </el-select>
        </label>
        <label class="field">
          <span>系列 <em v-if="part.kind !== '其它'" class="req">必填</em></span>
          <el-select
            v-model="series"
            size="small"
            :disabled="!editable"
            filterable
            allow-create
            default-first-option
            placeholder="6.3 / 4.8 / 2.8 …"
          >
            <el-option v-for="item in seriesOptions" :key="item" :label="item" :value="item" />
          </el-select>
        </label>

        <label class="field wide">
          <span>名称</span>
          <el-input v-model="name" size="small" :disabled="!editable" placeholder="插座护套 / 片形插座端子" />
        </label>
        <label class="field wide">
          <span>备注</span>
          <el-input v-model="remark" size="small" :disabled="!editable" type="textarea" :rows="2" />
        </label>
      </div>

      <p v-if="guessInfo" class="guess" :class="{ bad: !guessInfo.ok }">
        <span class="guess-title">{{ guessInfo.ok ? '按件号填' : '未解析' }}</span>
        <span class="guess-body">
          {{ guessInfo.title }}<template v-if="guessInfo.detail"> —— {{ guessInfo.detail }}</template>
        </span>
      </p>

      <div class="section-title">{{ part.kind }}参数</div>
      <div v-if="part.kind === '护套'" class="form-grid">
        <label class="field">
          <span>孔数 <em class="req">必填</em></span>
          <el-input-number
            v-model="cavities"
            size="small"
            :disabled="!editable"
            :min="1"
            :max="200"
            controls-position="right"
          />
        </label>
        <label class="field">
          <span>公母</span>
          <el-select v-model="gender" size="small" :disabled="!editable" clearable placeholder="插头 / 插座">
            <el-option label="插头" value="插头" />
            <el-option label="插座" value="插座" />
            <el-option label="无线" value="无线" />
          </el-select>
        </label>
        <label class="field wide">
          <span>防护等级</span>
          <el-input v-model="sealing" size="small" :disabled="!editable" placeholder="IP67 / 非防水" />
        </label>
      </div>

      <div v-else-if="part.kind === '端子'" class="form-grid">
        <label class="field">
          <span>公母</span>
          <el-select v-model="gender" size="small" :disabled="!editable" clearable placeholder="插头 / 插座">
            <el-option label="插头" value="插头" />
            <el-option label="插座" value="插座" />
          </el-select>
        </label>
        <label class="field">
          <span>额定电流 (A)</span>
          <el-input-number
            v-model="currentAmp"
            size="small"
            :disabled="!editable"
            :min="0"
            :max="300"
            :step="0.5"
            :precision="1"
            controls-position="right"
          />
        </label>
        <label class="field">
          <span>线径下限 (mm²) <em class="req">必填</em></span>
          <Mm2Input v-model="wireLo" :disabled="!editable" placeholder="0.35" />
        </label>
        <label class="field">
          <span>线径上限 (mm²)</span>
          <Mm2Input v-model="wireHi" :disabled="!editable" placeholder="1.5" />
        </label>
      </div>

      <div v-else-if="part.kind === '防水栓'" class="form-grid">
        <label class="field">
          <span>线径下限 (mm²) <em class="req">必填</em></span>
          <Mm2Input v-model="wireLo" :disabled="!editable" placeholder="0.35" />
        </label>
        <label class="field">
          <span>线径上限 (mm²)</span>
          <Mm2Input v-model="wireHi" :disabled="!editable" placeholder="1.5" />
        </label>
      </div>

      <p v-else-if="part.kind === '盲堵'" class="kind-note">
        盲堵不按线径分型：按分组 + 系列匹配护套即可；需要跨系列/跨分组指定时，填下方「适配覆盖」。
      </p>
      <p v-else class="kind-note">
        其它类别没有专属规格参数，按基本信息中的名称 / 系列 / 备注记录即可。
      </p>

      <template v-if="part.kind === '端子' || part.kind === '防水栓' || part.kind === '盲堵'">
        <div class="section-title">适配覆盖</div>
        <div class="form-grid">
          <label class="field wide">
            <span>适配件号</span>
            <el-input
              v-model="fits"
              size="small"
              :disabled="!editable"
              placeholder="点名这些件号就一定算（跨系列也认），用、或空格分隔"
            />
          </label>
        </div>
      </template>

      <template v-if="part.kind !== '其它'">
        <div class="section-title">适配关系</div>
        <PartRelations
          :kind="part.kind"
          :code="part.code"
          :mates="mates"
          :hosts="hosts"
          @select="(value) => emit('select', value)"
        />
      </template>

      <PartUsage :usage="usage" :loading="usageLoading" :error="usageError" :kind="part.kind" />
    </div>
  </section>
</template>

<style scoped>
.inspector {
  width: clamp(292px, 27vw, 336px);
  flex: none;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  overflow: hidden;
}

.hero {
  flex: none;
  padding: 10px 11px 9px;
  border-bottom: 1px solid var(--border);
  background: linear-gradient(180deg, var(--panel), var(--panel-2));
}

.hero-top {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 5px;
  row-gap: 5px;
  margin-bottom: 8px;
}

.hero-actions {
  display: flex;
  align-items: center;
  gap: 5px;
  flex: none;
  margin-left: auto;
}

.fill {
  flex: 1;
}

.kind {
  display: inline-flex;
  align-items: center;
  height: 19px;
  padding: 0 6px;
  border-radius: var(--radius-micro);
  font-size: var(--font-size-xs);
  font-weight: 650;
}

.k-shield {
  background: var(--kind-shield-bg);
  color: var(--kind-shield-fg);
}

.k-term {
  background: var(--kind-term-bg);
  color: var(--kind-term-fg);
}

.k-seal {
  background: var(--kind-seal-bg);
  color: var(--kind-seal-fg);
}

.k-plug {
  background: var(--kind-plug-bg);
  color: var(--kind-plug-fg);
}

.tag {
  display: inline-flex;
  align-items: center;
  height: 19px;
  padding: 0 6px;
  border-radius: var(--radius-micro);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
}

.tag.new {
  background: var(--accent-soft);
  color: var(--accent-deep, var(--accent));
}

.group-badge {
  max-width: 92px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  display: inline-flex;
  align-items: center;
  height: 19px;
  padding: 0 6px;
  border: 1px solid var(--border);
  border-radius: var(--radius-micro);
  background: var(--panel);
  color: var(--muted);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
}

.req {
  font-style: normal;
  font-weight: var(--font-weight-semibold);
  color: var(--accent-deep, var(--accent));
}

.tag.dirty {
  background: color-mix(in srgb, var(--card-warn) 14%, transparent);
  color: var(--card-warn);
}

.tag.edit {
  background: var(--accent-soft);
  color: var(--accent-deep, var(--accent));
}

.tag.readonly {
  background: var(--panel-2);
  color: var(--hint-text, var(--muted));
}

.mini {
  height: 22px;
  padding: 0 7px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  color: var(--muted);
  font: inherit;
  font-size: var(--font-size-2xs);
  cursor: pointer;
  white-space: nowrap;
}

.mini:hover:not(:disabled) {
  border-color: var(--border-strong, var(--line-strong));
  color: var(--text);
}

.mini:disabled {
  opacity: 0.45;
  cursor: default;
}

.hero-main {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.hero-text {
  min-width: 0;
  flex: 1;
}

.hero-name {
  font-size: var(--font-size-md);
  font-weight: 650;
  line-height: 1.3;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.hero-code {
  margin-top: 2px;
  font-size: var(--font-size-xs);
  color: var(--accent-deep, var(--accent));
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.hero-hint {
  margin-top: 3px;
  font-size: var(--font-size-2xs);
  line-height: 1.4;
  color: var(--hint-text, var(--muted));
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.inspector-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 10px 11px 16px;
}

.section-title {
  margin: 13px 0 7px;
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-bold);
  letter-spacing: 0.5px;
  color: var(--hint-text, var(--muted));
}

.section-title:first-child {
  margin-top: 0;
}

.form-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.field.wide {
  grid-column: 1 / -1;
}

.field > span {
  font-size: var(--font-size-xs);
  color: var(--muted);
  line-height: 1.2;
}

.field :deep(.el-input-number),
.field :deep(.el-select),
.field :deep(.el-input) {
  width: 100%;
}

.field :deep(.el-input-number .el-input__inner) {
  text-align: left;
}

.code-line {
  display: flex;
  gap: 5px;
  min-width: 0;
}

.code-line .el-input {
  flex: 1;
  min-width: 0;
}

.code-line .el-button {
  flex: none;
}

.guess {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin: 8px 0 0;
  padding: 7px 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel-2);
  font-size: var(--font-size-xs);
  line-height: 1.5;
  color: var(--text2, var(--text));
}

.guess.bad {
  border-color: color-mix(in srgb, var(--card-warn) 45%, var(--border));
  background: color-mix(in srgb, var(--card-warn) 8%, var(--panel));
}

.guess-title {
  flex: none;
  font-weight: 650;
  color: var(--accent-deep, var(--accent));
}

.guess.bad .guess-title {
  color: var(--card-warn);
}

.guess-body {
  min-width: 0;
  word-break: break-word;
}

.kind-note {
  margin: 0 0 8px;
  font-size: var(--font-size-xs);
  line-height: 1.6;
  color: var(--hint-text, var(--muted));
}
</style>