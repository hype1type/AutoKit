<script setup lang="ts">
/**
 * 数据模板（旧版 tools/template）。
 *
 * 模板决定「一页能录什么」：块（表单字段）+ 可选的一张表。这里提供编辑它们
 * 需要的最小集合：增删块 / 改键与显示名 / 类型 / 单位 / 选项 / 占宽，以及表的
 * 列定义、行键列、统一列宽、行高、表格线、按值合并。
 *
 * 校验一律走 core 的 `Template::validate`（键重复、类型未知、表列为空…），
 * 前端不重写规则。
 */
import { computed, onMounted, ref } from 'vue'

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
import { errorText } from '../api/ipc'
import { useAppStore } from '../stores/app'

const app = useAppStore()

const metas = ref<TemplateMeta[]>([])
const current = ref<Template | null>(null)
const selected = ref('')
const draft = ref<Template | null>(null)
const problems = ref<Problem[]>([])
const kinds = ref<string[]>([])
const dirty = ref(false)

const locked = computed(() => current.value?.锁定 === true)
const table = computed(() => {
  if (!draft.value) return null
  if (!draft.value.表) return null
  return draft.value.表
})

async function loadList() {
  try {
    metas.value = await listTemplates()
    if (!selected.value && metas.value[0]) await select(metas.value[0].name)
  } catch (err) {
    app.fail(err, '读取模板列表失败')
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
    app.fail(err, '读取模板失败')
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
    app.setStatus(`模板已保存：${path}`, 'ok')
  } catch (err) {
    app.fail(err, '保存模板失败')
  }
}

async function createTemplate() {
  const name = window.prompt('新模板的名字', '新模板')
  if (!name) return
  try {
    const template = await newTemplate(name)
    await loadList()
    await select(template.名称)
    app.setStatus(`已新建模板：${template.名称}`, 'ok')
  } catch (err) {
    app.fail(err, '新建模板失败')
  }
}

async function renameCurrent() {
  if (!current.value) return
  const name = window.prompt('新的模板名', current.value.名称)
  if (!name || name === current.value.名称) return
  try {
    await renameTemplate(current.value.名称, name)
    await loadList()
    await select(name)
    app.setStatus(`模板已改名：${current.value?.名称}`, 'ok')
  } catch (err) {
    app.fail(err, '模板改名失败')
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
    if (!window.confirm(`删除模板「${current.value.名称}」？（进回收站，可还原）`)) return
    await deleteTemplate(current.value.名称)
    selected.value = ''
    current.value = null
    draft.value = null
    await loadList()
    app.setStatus('模板已删除', 'ok')
  } catch (err) {
    app.fail(err, '删除模板失败')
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

function removeBlock(index: number) {
  if (!draft.value) return
  const block = draft.value.块[index]
  if (!window.confirm(`删掉块「${block.显示名 || block.键}」？\n（页面上已经录的值会变成孤儿数据，仍然保留在文件里）`)) return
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

function toggleTable() {
  if (!draft.value) return
  if (draft.value.表) {
    if (!window.confirm('去掉这张表？表定义会丢，页面上已经录的表数据仍保留在条目里。')) return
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

function addColumn() {
  if (!table.value) return
  const key = window.prompt('新列的键', '新列')
  if (!key) return
  const column: ColumnDef = { 键: key, 表头: [key], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 }
  table.value.列.push(column)
  touch()
}

function removeColumn(index: number) {
  if (!table.value) return
  const column = table.value.列[index]
  if (!window.confirm(`删掉列「${column.键}」？`)) return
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

onMounted(async () => {
  kinds.value = await blockKinds().catch(() => ['文字', '长文本', '数值', '日期', '下拉', '链接', '图片', '小标题', '分隔线'])
  await loadList()
})
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <strong>数据模板</strong>
      <span class="sep" />
      <button @click="createTemplate">新建模板</button>
      <button :disabled="!current" @click="renameCurrent">改名</button>
      <button :disabled="!current" class="danger" @click="removeCurrent">删除</button>
      <span class="sep" />
      <button :disabled="!draft || locked" class="primary" @click="saveCurrent">保存</button>
      <span v-if="dirty" class="hint">未保存</span>
      <span class="fill" />
      <span v-if="locked" class="hint">这个模板随工具页锁定，不能改</span>
    </div>

    <div class="body">
      <aside class="tpl-list">
        <div class="list-head">模板 {{ metas.length }}</div>
        <div class="list scroll">
          <button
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
          </button>
        </div>
      </aside>

      <section v-if="draft" class="editor scroll">
        <div class="basic">
          <label class="field">
            <span>名称</span>
            <input v-model="draft.名称" @input="touch()" />
          </label>
          <label class="field">
            <span>默认单位</span>
            <input v-model="draft.单位" placeholder="mm" @input="touch()" />
          </label>
          <label class="field wide">
            <span>说明</span>
            <input v-model="draft.说明" @input="touch()" />
          </label>
        </div>

        <div v-if="problems.length" class="problems">
          <div v-for="(problem, index) in problems" :key="index" :class="{ error: problem.error }">
            {{ problem.error ? '✕' : '!' }} {{ problem.text }}
          </div>
        </div>

        <section class="block-section">
          <header>
            <h4>块（表单字段）{{ draft.块.length }}</h4>
            <span class="fill" />
            <button class="mini" :disabled="locked" @click="addBlock">＋ 加块</button>
          </header>
          <div class="blocks">
            <div v-for="(block, index) in draft.块" :key="index" class="block">
              <div class="block-row">
                <input v-model="block.键" class="w-key mono" placeholder="键" :disabled="locked" @input="touch()" />
                <input v-model="block.显示名" class="w-label" placeholder="显示名" :disabled="locked" @input="touch()" />
                <select v-model="block.类型" class="w-kind" :disabled="locked" @change="touch()">
                  <option v-for="kind in kinds" :key="kind" :value="kind">{{ kind }}</option>
                </select>
                <input v-model="block.分组" class="w-group" placeholder="分组" :disabled="locked" @input="touch()" />
                <input v-model="block.单位" class="w-unit" placeholder="单位" :disabled="locked" @input="touch()" />
                <select v-model="block.占宽" class="w-width" :disabled="locked" @change="touch()">
                  <option value="半栏">半栏</option>
                  <option value="整栏">整栏</option>
                </select>
                <label class="check">
                  <input v-model="block.必填" type="checkbox" :disabled="locked" @change="touch()" />
                  <span>必填</span>
                </label>
                <span class="fill" />
                <button class="mini ghost" :disabled="locked || index === 0" @click="moveBlock(index, -1)">↑</button>
                <button
                  class="mini ghost"
                  :disabled="locked || index === draft.块.length - 1"
                  @click="moveBlock(index, 1)"
                >
                  ↓
                </button>
                <button class="mini danger" :disabled="locked" @click="removeBlock(index)">×</button>
              </div>
              <div v-if="block.类型 === '下拉'" class="block-row second">
                <input
                  class="w-options"
                  :value="block.选项.join('、')"
                  placeholder="候选值，用「、」或逗号分隔"
                  :disabled="locked"
                  @input="
                    block.选项 = ($event.target as HTMLInputElement).value
                      .split(/[、,，]/)
                      .map((s) => s.trim())
                      .filter(Boolean)
                      ; touch()
                  "
                />
              </div>
            </div>
            <div v-if="draft.块.length === 0" class="hint">还没有块，点「＋ 加块」</div>
          </div>
        </section>

        <section class="block-section">
          <header>
            <h4>表</h4>
            <span class="fill" />
            <button class="mini" :disabled="locked" @click="toggleTable">
              {{ draft.表 ? '去掉表' : '加一张表' }}
            </button>
          </header>
          <div v-if="!draft.表" class="hint">这个模板没有表（只用块录文字/数值）。</div>
          <template v-else>
            <div class="basic">
              <label class="field">
                <span>表名（键）</span>
                <input v-model="draft.表.键" :disabled="locked" @input="touch()" />
              </label>
              <label class="field">
                <span>行键列</span>
                <input
                  v-model="draft.表.行键列"
                  placeholder="留空 = 每条自己选"
                  :disabled="locked"
                  @input="touch()"
                />
              </label>
              <label class="field">
                <span>统一列宽（px，0=默认 90）</span>
                <input v-model.number="draft.表.统一列宽" type="number" min="0" :disabled="locked" @input="touch()" />
              </label>
              <label class="field">
                <span>行高（px，0=默认）</span>
                <input v-model.number="draft.表.行高" type="number" min="0" :disabled="locked" @input="touch()" />
              </label>
              <label class="check">
                <input v-model="draft.表.列不固定" type="checkbox" :disabled="locked" @change="touch()" />
                <span>列不固定（每条自己定列）</span>
              </label>
              <label class="check">
                <input v-model="draft.表.显示表格线" type="checkbox" :disabled="locked" @change="touch()" />
                <span>显示表格线</span>
              </label>
              <label class="check">
                <input v-model="draft.表.列宽自适应" type="checkbox" :disabled="locked" @change="touch()" />
                <span>列宽自适应内容</span>
              </label>
              <label class="check">
                <input v-model="draft.表.默认合并单元格" type="checkbox" :disabled="locked" @change="touch()" />
                <span>按值合并相邻单元格</span>
              </label>
              <label class="field">
                <span>内容对齐</span>
                <select v-model="draft.表.内容对齐" :disabled="locked" @change="touch()">
                  <option value="居左">居左</option>
                  <option value="居中">居中</option>
                  <option value="居右">居右</option>
                </select>
              </label>
            </div>

            <div class="columns">
              <div class="col-head">
                <span class="w-key">键</span>
                <span class="w-label">表头（多段用 / 分隔）</span>
                <span class="w-unit">单位</span>
                <span class="w-unit">宽度</span>
                <span class="fill" />
                <button class="mini" :disabled="locked" @click="addColumn">＋ 列</button>
              </div>
              <div v-for="(column, index) in draft.表.列" :key="index" class="col-row">
                <input v-model="column.键" class="w-key mono" :disabled="locked" @input="touch()" />
                <input
                  class="w-label"
                  :value="headerOf(column)"
                  :disabled="locked"
                  @input="setHeader(column, ($event.target as HTMLInputElement).value)"
                />
                <input v-model="column.单位" class="w-unit" :disabled="locked" @input="touch()" />
                <input v-model.number="column.宽度" class="w-unit" type="number" min="0" :disabled="locked" @input="touch()" />
                <span class="fill" />
                <button class="mini danger" :disabled="locked" @click="removeColumn(index)">×</button>
              </div>
              <div v-if="draft.表.列.length === 0" class="hint">还没有列</div>
            </div>
          </template>
        </section>
      </section>
      <section v-else class="editor empty">
        <div class="hint">左边挑一个模板，或者「新建模板」</div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.view {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

.body {
  flex: 1;
  display: flex;
  min-height: 0;
}

.tpl-list {
  width: 200px;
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
  background: transparent;
  text-align: left;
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

.editor.empty {
  align-items: center;
  justify-content: center;
}

.basic {
  display: flex;
  flex-wrap: wrap;
  gap: 10px 16px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 150px;
}

.field.wide {
  flex: 1;
  min-width: 240px;
}

.field span {
  font-size: 11px;
  color: var(--muted);
}

.problems {
  border: 1px solid var(--card-warn);
  background: var(--card-bg-warn);
  border-radius: var(--radius-sm);
  padding: 6px 10px;
  font-size: 12px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.problems .error {
  color: var(--danger);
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
  width: 130px;
  flex: none;
}

.w-group {
  width: 90px;
  flex: none;
}

.w-unit {
  width: 64px;
  flex: none;
}

.w-width {
  width: 78px;
  flex: none;
}

.w-kind {
  width: 90px;
  flex: none;
}

.w-options {
  flex: 1;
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
  width: 220px;
}

.mini {
  font-size: 11px;
  padding: 1px 8px;
}

.mini.ghost {
  border-color: transparent;
  background: transparent;
  color: var(--muted);
}

.mini.danger {
  color: var(--danger);
}

.empty {
  margin: auto;
  padding: 40px;
}

.fill {
  flex: 1;
}
</style>
