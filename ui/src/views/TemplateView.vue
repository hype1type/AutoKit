<script setup lang="ts">
/**
 * 数据模板（旧版 tools/template）。
 *
 * 模板决定「一页能录什么」：块（表单字段）+ 可选的一张表。校验一律走 core 的
 * `Template::validate`（键重复、类型未知、表列为空…），前端不重写规则。
 *
 * 快捷键：Ctrl+S 保存模板（与旧版一致）。
 */
import { computed, onMounted, ref } from 'vue'
import { Delete, Plus, Refresh } from '@element-plus/icons-vue'

import {
  blockKinds,
  deleteTemplate,
  getTemplate,
  listTemplates,
  newTemplate,
  pagesUsingTemplate,
  renameTemplate,
  saveTemplate,
  validateTemplate,
  type BlockDef,
  type ColumnDef,
  type Problem,
  type Template,
  type TemplateMeta
} from '../api/pages'
import { useAppStore } from '../stores/app'
import { confirmAction, promptText, toastError, toastOk } from '../ui/feedback'
import { useHotkeys } from '../ui/hotkeys'

const app = useAppStore()

const metas = ref<TemplateMeta[]>([])
const current = ref<Template | null>(null)
const selected = ref('')
const draft = ref<Template | null>(null)
const problems = ref<Problem[]>([])
const kinds = ref<string[]>([])
const dirty = ref(false)

const locked = computed(() => current.value?.锁定 === true)
const table = computed(() => draft.value?.表 ?? null)

async function loadList() {
  try {
    metas.value = await listTemplates()
    if (!selected.value && metas.value[0]) await select(metas.value[0].name)
  } catch (err) {
    toastError(err, '读取模板列表失败')
  }
}

async function select(name: string) {
  selected.value = name
  try {
    const template = await getTemplate(name)
    current.value = template
    draft.value = JSON.parse(JSON.stringify(template)) as Template
    problems.value = await validateTemplate(draft.value).catch(() => [])
    dirty.value = false
  } catch (err) {
    current.value = null
    draft.value = null
    toastError(err, '读取模板失败')
  }
}

function touch() {
  dirty.value = true
}

async function refreshProblems() {
  if (!draft.value) return
  try {
    problems.value = await validateTemplate(draft.value)
  } catch {
    /* 校验失败不影响编辑 */
  }
}

async function saveCurrent() {
  if (!draft.value) return
  try {
    const path = await saveTemplate(draft.value)
    current.value = JSON.parse(JSON.stringify(draft.value)) as Template
    dirty.value = false
    await refreshProblems()
    await loadList()
    toastOk(`模板已保存：${path}`)
  } catch (err) {
    toastError(err, '保存模板失败')
  }
}

async function createTemplate() {
  const name = await promptText('新模板的名字', '新模板', { title: '新建模板' })
  if (!name) return
  try {
    const template = await newTemplate(name)
    selected.value = ''
    await loadList()
    await select(template.名称)
    toastOk(`已新建模板：${template.名称}`)
  } catch (err) {
    toastError(err, '新建模板失败')
  }
}

async function renameCurrent() {
  if (!current.value) return
  const name = await promptText('新的模板名', current.value.名称, { title: '模板改名' })
  if (!name || name === current.value.名称) return
  try {
    await renameTemplate(current.value.名称, name)
    selected.value = name
    await loadList()
    await select(name)
    toastOk(`模板已改名：${name}`)
  } catch (err) {
    toastError(err, '模板改名失败')
  }
}

async function removeCurrent() {
  if (!current.value) return
  try {
    const used = await pagesUsingTemplate(current.value.名称)
    if (used.length > 0) {
      app.setStatus(`模板「${current.value.名称}」被这些页面用着：${used.join('、')}，不能删`, 'error')
      return
    }
    const ok = await confirmAction(`删除模板「${current.value.名称}」？（进回收站，可还原）`, {
      title: '删除模板',
      danger: true,
      confirmText: '删除'
    })
    if (!ok) return
    await deleteTemplate(current.value.名称)
    selected.value = ''
    current.value = null
    draft.value = null
    await loadList()
    toastOk('模板已删除')
  } catch (err) {
    toastError(err, '删除模板失败')
  }
}

// ---- 块编辑 ----
function addBlock() {
  if (!draft.value) return
  const base = '新块'
  let key = base
  let index = 2
  while (draft.value.块.some((block) => block.键 === key)) key = `${base}${index++}`
  const block: BlockDef = {
    键: key,
    显示名: key,
    类型: '文字',
    分组: '',
    占宽: '半栏',
    必填: false,
    单位: '',
    选项: [],
    说明: '',
    对齐: '居左',
    字号: '正常'
  }
  draft.value.块.push(block)
  touch()
}

async function removeBlock(index: number) {
  if (!draft.value) return
  const block = draft.value.块[index]
  const ok = await confirmAction(
    `删掉块「${block.显示名 || block.键}」？\n（页面上已经录的值会变成孤儿数据，仍然保留在文件里）`,
    { title: '删块', danger: true, confirmText: '删除' }
  )
  if (!ok) return
  draft.value.块.splice(index, 1)
  touch()
}

function moveBlock(index: number, delta: number) {
  if (!draft.value) return
  const next = index + delta
  if (next < 0 || next >= draft.value.块.length) return
  const list = draft.value.块
  const [item] = list.splice(index, 1)
  list.splice(next, 0, item)
  touch()
}

// ---- 表编辑 ----
async function toggleTable() {
  if (!draft.value) return
  if (draft.value.表) {
    const ok = await confirmAction(
      '去掉这张表？表定义会丢，页面上已经录的表数据仍保留在条目里。',
      { title: '去掉表', danger: true, confirmText: '去掉' }
    )
    if (!ok) return
    delete draft.value.表
  } else {
    draft.value.表 = {
      键: '尺寸',
      行键列: '',
      列不固定: false,
      列: [{ 键: '规格', 表头: ['规格'], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 }],
      统一列宽: 0,
      行高: 0,
      显示表格线: true,
      内容对齐: '居中',
      列宽自适应: false,
      默认合并单元格: true
    }
  }
  touch()
}

async function addColumn() {
  if (!table.value) return
  const key = await promptText('新列的键', '新列', { title: '加一列' })
  if (!key) return
  const column: ColumnDef = { 键: key, 表头: [key], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 }
  table.value.列.push(column)
  touch()
}

async function removeColumn(index: number) {
  if (!table.value) return
  const column = table.value.列[index]
  const ok = await confirmAction(`删掉列「${column.键}」？`, {
    title: '删列',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  table.value.列.splice(index, 1)
  touch()
}

function setHeader(column: ColumnDef, text: string) {
  column.表头 = text.split('/').map((part) => part.trim())
  touch()
}

function headerOf(column: ColumnDef): string {
  return (column.表头 ?? []).join(' / ')
}

function setOptions(block: BlockDef, text: string) {
  block.选项 = text
    .split(/[、,，]/)
    .map((item) => item.trim())
    .filter(Boolean)
  touch()
}

useHotkeys(() => [{ key: 's', ctrl: true, inEditable: true, handler: () => void saveCurrent() }])

onMounted(async () => {
  kinds.value = await blockKinds().catch(() => [
    '文字',
    '长文本',
    '数值',
    '日期',
    '下拉',
    '链接',
    '图片',
    '小标题',
    '分隔线'
  ])
  await loadList()
})
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <strong>数据模板</strong>
      <span class="sep" />
      <el-button type="primary" :icon="Plus" @click="createTemplate">新建模板</el-button>
      <el-button :disabled="!current" @click="renameCurrent">改名</el-button>
      <el-button :icon="Delete" :disabled="!current" @click="removeCurrent">删除</el-button>
      <span class="sep" />
      <el-button :disabled="!draft || locked" @click="saveCurrent">
        保存{{ dirty ? '（未保存）' : '' }}
      </el-button>
      <el-button :icon="Refresh" @click="draft && refreshProblems()">重新校验</el-button>
      <span class="fill" />
      <el-tag v-if="locked" size="small" type="info" effect="plain">随工具页锁定，不能改</el-tag>
      <span class="hint">Ctrl+S 保存</span>
    </div>

    <div class="body">
      <aside class="tpl-list">
        <div class="list-head">模板 {{ metas.length }}</div>
        <div class="list scroll">
          <div
            v-for="meta in metas"
            :key="meta.name"
            class="item"
            :class="{ active: meta.name === selected }"
            @click="select(meta.name)"
          >
            <span class="name">{{ meta.title }}</span>
            <span class="meta hint">
              {{ meta.blocks }} 块{{ meta.hasTable ? ' · 有表' : '' }}{{ meta.locked ? ' · 锁定' : '' }}
            </span>
            <span v-if="meta.error" class="err">{{ meta.error }}</span>
          </div>
          <el-empty v-if="metas.length === 0" description="还没有模板" :image-size="56" />
        </div>
      </aside>

      <section v-if="draft" class="editor scroll">
        <div class="basic">
          <label class="field">
            <span>名称</span>
            <el-input v-model="draft.名称" size="small" @input="touch()" />
          </label>
          <label class="field">
            <span>默认单位</span>
            <el-input v-model="draft.单位" size="small" placeholder="mm" @input="touch()" />
          </label>
          <label class="field wide">
            <span>说明</span>
            <el-input v-model="draft.说明" size="small" @input="touch()" />
          </label>
        </div>

        <el-alert
          v-if="problems.length"
          :title="`校验：${problems.length} 个问题`"
          type="warning"
          :closable="false"
          show-icon
        >
          <div v-for="(problem, index) in problems" :key="index" class="problem">
            {{ problem.error ? '✕' : '!' }} {{ problem.text }}
          </div>
        </el-alert>

        <section class="block-section">
          <header>
            <h4>块（表单字段）{{ draft.块.length }}</h4>
            <span class="fill" />
            <el-button size="small" :icon="Plus" :disabled="locked" @click="addBlock">加块</el-button>
          </header>
          <div class="blocks">
            <div v-for="(block, index) in draft.块" :key="index" class="block">
              <div class="block-row">
                <el-input v-model="block.键" class="w-key mono" size="small" placeholder="键" :disabled="locked" @input="touch()" />
                <el-input v-model="block.显示名" class="w-label" size="small" placeholder="显示名" :disabled="locked" @input="touch()" />
                <el-select v-model="block.类型" class="w-kind" size="small" :disabled="locked" @change="touch()">
                  <el-option v-for="kind in kinds" :key="kind" :label="kind" :value="kind" />
                </el-select>
                <el-input v-model="block.分组" class="w-group" size="small" placeholder="分组" :disabled="locked" @input="touch()" />
                <el-input v-model="block.单位" class="w-unit" size="small" placeholder="单位" :disabled="locked" @input="touch()" />
                <el-select v-model="block.占宽" class="w-width" size="small" :disabled="locked" @change="touch()">
                  <el-option label="半栏" value="半栏" />
                  <el-option label="整栏" value="整栏" />
                </el-select>
                <el-checkbox v-model="block.必填" :disabled="locked" @change="touch()">必填</el-checkbox>
                <span class="fill" />
                <el-button size="small" text :disabled="locked || index === 0" @click="moveBlock(index, -1)">↑</el-button>
                <el-button
                  size="small"
                  text
                  :disabled="locked || index === draft.块.length - 1"
                  @click="moveBlock(index, 1)"
                >
                  ↓
                </el-button>
                <el-button size="small" text type="danger" :disabled="locked" @click="removeBlock(index)">
                  ×
                </el-button>
              </div>
              <div v-if="block.类型 === '下拉'" class="block-row second">
                <el-input
                  size="small"
                  :model-value="block.选项.join('、')"
                  placeholder="候选值，用「、」或逗号分隔"
                  :disabled="locked"
                  @update:model-value="setOptions(block, String($event ?? ''))"
                />
              </div>
              <div
                v-else-if="block.类型 !== '小标题' && block.类型 !== '分隔线'"
                class="block-row second"
              >
                <el-input
                  v-model="block.说明"
                  size="small"
                  placeholder="表单里输入框下方的灰色小字（可空）"
                  :disabled="locked"
                  @input="touch()"
                />
              </div>
            </div>
            <el-empty v-if="draft.块.length === 0" description="还没有块，点「加块」" :image-size="56" />
          </div>
        </section>

        <section class="block-section">
          <header>
            <h4>表</h4>
            <span class="fill" />
            <el-button size="small" :disabled="locked" @click="toggleTable">
              {{ draft.表 ? '去掉表' : '加一张表' }}
            </el-button>
          </header>
          <div v-if="!draft.表" class="hint">这个模板没有表（只用块录文字/数值）。</div>
          <template v-else-if="table">
            <div class="basic">
              <label class="field">
                <span>表名（键）</span>
                <el-input v-model="table.键" size="small" :disabled="locked" @input="touch()" />
              </label>
              <label class="field">
                <span>行键列</span>
                <el-input
                  v-model="table.行键列"
                  size="small"
                  placeholder="留空 = 每条自己选"
                  :disabled="locked"
                  @input="touch()"
                />
              </label>
              <label class="field">
                <span>统一列宽（px，0=默认 90）</span>
                <el-input-number
                  v-model="table.统一列宽"
                  size="small"
                  :min="0"
                  :step="10"
                  :disabled="locked"
                  @change="touch()"
                />
              </label>
              <label class="field">
                <span>行高（px，0=默认）</span>
                <el-input-number
                  v-model="table.行高"
                  size="small"
                  :min="0"
                  :step="2"
                  :disabled="locked"
                  @change="touch()"
                />
              </label>
              <label class="field">
                <span>内容对齐</span>
                <el-select v-model="table.内容对齐" size="small" :disabled="locked" @change="touch()">
                  <el-option label="居左" value="居左" />
                  <el-option label="居中" value="居中" />
                  <el-option label="居右" value="居右" />
                </el-select>
              </label>
            </div>

            <div class="switches">
              <el-checkbox v-model="table.列不固定" :disabled="locked" @change="touch()">
                列不固定（每条自己定列）
              </el-checkbox>
              <el-checkbox v-model="table.显示表格线" :disabled="locked" @change="touch()">
                显示表格线
              </el-checkbox>
              <el-checkbox v-model="table.列宽自适应" :disabled="locked" @change="touch()">
                列宽自适应内容
              </el-checkbox>
              <el-checkbox v-model="table.默认合并单元格" :disabled="locked" @change="touch()">
                按值合并相邻单元格
              </el-checkbox>
            </div>

            <div class="columns">
              <div class="col-head">
                <span class="w-key">键</span>
                <span class="w-label">表头（多段用 / 分隔）</span>
                <span class="w-unit">单位</span>
                <span class="w-unit">宽度</span>
                <span class="fill" />
                <el-button size="small" :icon="Plus" :disabled="locked" @click="addColumn">列</el-button>
              </div>
              <div v-for="(column, index) in table.列" :key="index" class="col-row">
                <el-input v-model="column.键" class="w-key mono" size="small" :disabled="locked" @input="touch()" />
                <el-input
                  class="w-label"
                  size="small"
                  :model-value="headerOf(column)"
                  :disabled="locked"
                  @update:model-value="setHeader(column, String($event ?? ''))"
                />
                <el-input v-model="column.单位" class="w-unit" size="small" :disabled="locked" @input="touch()" />
                <el-input-number
                  v-model="column.宽度"
                  class="w-unit"
                  size="small"
                  :min="0"
                  :step="10"
                  :disabled="locked"
                  @change="touch()"
                />
                <span class="fill" />
                <el-button size="small" text type="danger" :disabled="locked" @click="removeColumn(index)">
                  ×
                </el-button>
              </div>
              <el-empty v-if="table.列.length === 0" description="还没有列" :image-size="48" />
            </div>
          </template>
        </section>

        <div class="footer-hint hint">
          块键定下就别改（改键等于迁移存量数据）；想换字段就新建一个模板 / 工具页。
        </div>
      </section>
      <el-empty v-else description="左边挑一个模板，或者「新建模板」" class="center" />
    </div>
  </div>
</template>

<style scoped>
.body {
  flex: 1;
  display: flex;
  min-height: 0;
}

.tpl-list {
  width: 205px;
  flex: none;
  display: flex;
  flex-direction: column;
  background: var(--panel);
  border-right: 1px solid var(--border);
  min-height: 0;
}

.list-head {
  flex: none;
  padding: 4px 8px;
  font-size: 11px;
  color: var(--muted);
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 4px;
}

.item {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 1px;
  width: 100%;
  padding: 5px 8px;
  margin-bottom: 2px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  cursor: default;
}

.item:hover {
  background: var(--row-hover);
}

.item.active {
  background: var(--accent-soft);
  border-color: var(--accent);
}

.item .name {
  font-size: 12px;
}

.item .meta {
  font-size: 10px;
}

.item .err {
  font-size: 10px;
  color: var(--danger);
}

.editor {
  flex: 1;
  min-width: 0;
  overflow: auto;
  padding: 10px 14px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  background: var(--panel);
}

.center {
  flex: 1;
}

.basic {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 16px;
  align-items: flex-end;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 150px;
}

.field > span {
  font-size: 11px;
  color: var(--muted);
}

.field.wide {
  flex: 1;
  min-width: 240px;
}

.problem {
  font-size: 12px;
}

.block-section {
  border-top: 1px solid var(--border);
  padding-top: 8px;
}

.block-section header {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 6px;
}

.block-section h4 {
  margin: 0;
  font-size: 12px;
  color: var(--muted);
}

.blocks,
.columns {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.block {
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: 4px 6px;
  background: var(--sheet-bg);
}

.block-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.block-row.second {
  margin-top: 4px;
}

.w-key {
  width: 110px;
  flex: none;
}

.w-label {
  width: 150px;
  flex: none;
}

.w-group {
  width: 90px;
  flex: none;
}

.w-unit {
  width: 78px;
  flex: none;
}

.w-width {
  width: 86px;
  flex: none;
}

.w-kind {
  width: 96px;
  flex: none;
}

.col-head,
.col-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.col-head {
  font-size: 11px;
  color: var(--muted);
  padding: 0 2px;
}

.col-head .w-label {
  width: 230px;
}

.switches {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 16px;
  margin: 4px 0 8px;
}

.footer-hint {
  border-top: 1px solid var(--border);
  padding-top: 8px;
}

.fill {
  flex: 1;
}
</style>
