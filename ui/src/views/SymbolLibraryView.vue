<script setup lang="ts">
import AppSelect from '../components/common/AppSelect.vue'
/**
 * 符号库（方案 B「检视工作台」）。
 *
 * 左侧紧凑符号列表 + 中间大检视画板 + 右侧符号检视器。
 * 内置符号只读，可「以此为模板绘制」；自定义符号可编辑 / 删除。
 */
import { computed, onMounted, ref, watch } from 'vue'

import SymbolDrawingEditor from '../components/symbols/SymbolDrawingEditor.vue'
import {
  deleteCustomSymbol,
  listCustomSymbols,
  saveCustomSymbol
} from '../api/symbols'
import { useMcpRefresh } from '../composables/useMcpRefresh'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import {
  BUILTIN_SYMBOLS,
  STATUS_DOT,
  STATUS_OPTIONS,
  emptySymbolDraft,
  filterSymbols,
  mergeSymbols,
  normalizeCustomSymbol,
  symbolInner,
  symbolSvgTag,
  type SymbolDef,
  type SymbolSort,
  type SymbolStatus
} from '../ui/symbolLibrary'

const loading = ref(false)
const customSymbols = ref<SymbolDef[]>([])
const query = ref('')
const category = ref('全部')
const statusFilter = ref<SymbolStatus | '全部'>('全部')
const sort = ref<SymbolSort>('usage')
const activeId = ref('connector')

const zoom = ref(1)
const rotation = ref(0)
const showGrid = ref(true)
const showPins = ref(false)
const showSpec = ref(false)
const tab = ref<'props' | 'pins' | 'info'>('props')

const editorOpen = ref(false)
const editorEditing = ref(false)
const editorDraft = ref<SymbolDef>(emptySymbolDraft())
const saving = ref(false)

const allSymbols = computed(() => mergeSymbols(BUILTIN_SYMBOLS, customSymbols.value))
const customIds = computed(() => new Set(customSymbols.value.map((s) => s.id)))
const categories = computed(() => {
  const set = new Set<string>()
  for (const s of allSymbols.value) set.add(s.category)
  return ['全部', ...set]
})
const filtered = computed(() =>
  filterSymbols(allSymbols.value, {
    query: query.value,
    category: category.value,
    status: statusFilter.value,
    sort: sort.value
  })
)
const active = computed<SymbolDef | null>(() => {
  const rows = allSymbols.value
  return rows.find((s) => s.id === activeId.value) ?? rows[0] ?? null
})
const isCustom = computed(() => !!active.value && customIds.value.has(active.value.id))

watch(filtered, (rows) => {
  if (rows.length > 0 && !rows.some((s) => s.id === activeId.value)) {
    activeId.value = rows[0].id
  }
})

watch(category, (c) => {
  if (!categories.value.includes(c)) category.value = '全部'
})

async function loadCustomSymbols(): Promise<void> {
  loading.value = true
  try {
    const list = await listCustomSymbols()
    customSymbols.value = list.map(normalizeCustomSymbol)
  } catch (err) {
    toastError(err, '读取符号库')
  } finally {
    loading.value = false
  }
}

useMcpRefresh(async (event) => {
  if (event.scope !== 'symbol' || loading.value || saving.value) return
  await loadCustomSymbols()
  toastOk('MCP 已修改符号库，已刷新')
})

onMounted(async () => {
  await loadCustomSymbols()
})

function zoomIn(): void {
  zoom.value = Math.min(2, Math.round((zoom.value + 0.25) * 100) / 100)
}
function zoomOut(): void {
  zoom.value = Math.max(0.5, Math.round((zoom.value - 0.25) * 100) / 100)
}
function resetView(): void {
  zoom.value = 1
  rotation.value = 0
}
function rotate90(): void {
  rotation.value = (rotation.value + 90) % 360
}

function selectSymbol(sym: SymbolDef): void {
  activeId.value = sym.id
  tab.value = 'props'
}

function openNew(): void {
  editorDraft.value = emptySymbolDraft()
  editorEditing.value = false
  editorOpen.value = true
}

function openTemplate(): void {
  const src = active.value
  if (!src) return
  const draft = emptySymbolDraft()
  const elements = src.elements ? (JSON.parse(JSON.stringify(src.elements)) as SymbolDef['elements']) : []
  Object.assign(draft, {
    name: src.name,
    en: src.en,
    category: src.category,
    standard: src.standard,
    clause: src.clause,
    description: src.description,
    keywords: [...(src.keywords ?? [])],
    pins: (src.pins ?? []).map((p) => ({ ...p })),
    elements
  })
  editorDraft.value = draft
  editorEditing.value = false
  editorOpen.value = true
}

function openEdit(): void {
  const src = active.value
  if (!src || !isCustom.value) return
  const copy = JSON.parse(JSON.stringify(src)) as SymbolDef
  delete copy.svg
  editorDraft.value = copy
  editorEditing.value = true
  editorOpen.value = true
}

async function onSave(symbol: SymbolDef): Promise<void> {
  saving.value = true
  try {
    const saved = normalizeCustomSymbol(await saveCustomSymbol(symbol))
    const list = [...customSymbols.value]
    const idx = list.findIndex((s) => s.id === saved.id)
    if (idx >= 0) list[idx] = saved
    else list.push(saved)
    customSymbols.value = list
    activeId.value = saved.id
    editorOpen.value = false
    toastOk(`${editorEditing.value ? '已更新' : '已新建'}符号「${saved.name}」`)
  } catch (err) {
    toastError(err, '保存符号')
  } finally {
    saving.value = false
  }
}

async function onDelete(): Promise<void> {
  const sym = active.value
  if (!sym || !isCustom.value) return
  const ok = await confirmAction(`删除自定义符号「${sym.name}」？会从符号库移除，并在回收站「资料库」留一份快照，可在那里还原。`, {
    title: '删除符号',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  try {
    await deleteCustomSymbol(sym.id)
    customSymbols.value = customSymbols.value.filter((s) => s.id !== sym.id)
    toastOk(`已删除符号「${sym.name}」，可在回收站「资料库」还原`)
  } catch (err) {
    toastError(err, '删除符号')
  }
}

async function copySvg(): Promise<void> {
  const sym = active.value
  if (!sym) return
  try {
    await navigator.clipboard.writeText(symbolSvgTag(sym))
    toastOk(`已复制「${sym.name}」的 SVG 标记`)
  } catch (err) {
    toastError(err, '复制 SVG')
  }
}

function statusText(sym: SymbolDef): string {
  return `${sym.status} · ${sym.category}`
}
</script>

<template>
  <div class="view symbol-view">
    <header class="sym-top">
      <div class="brand">
        <span class="brand-badge">符</span>
        <div class="brand-text">
          <h1>标准符号库</h1>
          <p>GB/T 4728 摘编 + 项目自定义 · 原理图与线束图共用</p>
        </div>
      </div>
      <div class="top-tools">
        <div class="search-box">
          <span class="search-ico">⌕</span>
          <input v-model="query" type="search" placeholder="搜索名称 / 关键词 / 标准号" />
        </div>
        <AppSelect v-model="statusFilter" class="filter-select" title="按状态筛选">
          <option value="全部">全部状态</option>
          <option v-for="s in STATUS_OPTIONS" :key="s" :value="s">{{ s }}</option>
        </AppSelect>
        <AppSelect v-model="sort" class="filter-select" title="排序方式">
          <option value="usage">按使用频次</option>
          <option value="name">按名称</option>
          <option value="standard">按标准号</option>
        </AppSelect>
        <button class="new-btn" type="button" @click="openNew">＋ 绘制新符号</button>
      </div>
    </header>

    <div class="sym-body">
      <aside class="sym-list">
        <div class="list-head">
          <span>符号列表</span>
          <em>{{ filtered.length }} / {{ allSymbols.length }}</em>
        </div>
        <div class="cat-row">
          <button
            v-for="c in categories"
            :key="c"
            class="cat-chip"
            :class="{ active: category === c }"
            type="button"
            @click="category = c"
          >
            {{ c }}
          </button>
        </div>
        <div class="list-scroll">
          <div v-if="loading" class="list-empty">正在读取自定义符号…</div>
          <div v-else-if="filtered.length === 0" class="list-empty">
            没有匹配的符号。<br />换个关键词，或者点右上角「绘制新符号」。
          </div>
          <button
            v-for="sym in filtered"
            :key="sym.id"
            class="row"
            :class="{ active: sym.id === activeId }"
            type="button"
            @click="selectSymbol(sym)"
          >
            <span class="thumb">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" v-html="symbolInner(sym)" />
            </span>
            <span class="row-main">
              <span class="row-name">
                {{ sym.name }}
                <i v-if="customIds.has(sym.id)" class="custom-tag">自绘</i>
              </span>
              <span class="row-sub">{{ sym.standard || '—' }} · {{ sym.category }}</span>
            </span>
            <span class="dot" :class="STATUS_DOT[sym.status]" :title="statusText(sym)" />
          </button>
        </div>
      </aside>

      <main class="sym-stage">
        <template v-if="active">
          <div class="stage-bar">
            <div class="bar-group">
              <button class="bar-btn" type="button" title="缩小" @click="zoomOut">−</button>
              <span class="zoom-val">{{ Math.round(zoom * 100) }}%</span>
              <button class="bar-btn" type="button" title="放大" @click="zoomIn">＋</button>
              <button class="bar-btn" type="button" title="旋转 90°" @click="rotate90">旋转 90°</button>
              <button class="bar-btn" type="button" title="恢复默认视图" @click="resetView">重置</button>
            </div>
            <div class="bar-group">
              <button class="bar-btn toggle" :class="{ on: showGrid }" type="button" @click="showGrid = !showGrid">网格</button>
              <button class="bar-btn toggle" :class="{ on: showPins }" type="button" @click="showPins = !showPins">引脚标注</button>
              <button class="bar-btn toggle" :class="{ on: showSpec }" type="button" @click="showSpec = !showSpec">规格信息</button>
            </div>
          </div>

          <div class="stage-area" :class="{ 'no-grid': !showGrid }">
            <div class="stage-inner">
              <div class="paper" :class="{ rotated: rotation === 90 || rotation === 270 }">
                <span class="p-corner tl" /><span class="p-corner tr" /><span class="p-corner bl" /><span class="p-corner br" />
                <div class="paper-tag left">{{ active.category }}</div>
                <div class="paper-tag right">
                  {{ active.standard || '项目约定' }}<template v-if="active.clause"> · {{ active.clause }}</template>
                </div>
                <div v-if="showSpec" class="spec-chip">
                  {{ active.version }} · {{ active.source }} · 使用 {{ active.usage }} 次
                </div>

                <div class="symbol-wrap" :style="{ transform: `scale(${zoom}) rotate(${rotation}deg)` }">
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" v-html="symbolInner(active)" />
                </div>

                <div v-if="showPins && active.pins.length > 0" class="pin-strip">
                  <span v-for="p in active.pins" :key="p.code" class="pin-chip">
                    <b>{{ p.code || '—' }}</b>{{ p.name }}
                    <template v-if="p.defaultTarget"> → {{ p.defaultTarget }}</template>
                  </span>
                </div>
                <div v-else-if="showPins" class="pin-strip empty">该符号未定义端子</div>
                <div class="paper-id"># {{ active.id }}</div>
              </div>

              <div class="stage-caption">
                <div class="cap-name">
                  {{ active.name }}
                  <span>{{ active.en }}</span>
                </div>
                <div class="cap-desc">{{ active.description || '暂无说明' }}</div>
                <div class="cap-tags">
                  <span class="tag status"><i class="dot inline" :class="STATUS_DOT[active.status]" />{{ active.status }}</span>
                  <span v-for="k in active.keywords.slice(0, 6)" :key="k" class="tag">{{ k }}</span>
                </div>
              </div>
            </div>
          </div>
        </template>
      </main>

      <aside class="sym-inspector">
        <template v-if="active">
          <div class="insp-head">
            <span>符号检视</span>
            <span class="insp-src" :class="{ custom: isCustom }">{{ isCustom ? '项目自定义' : '内置只读' }}</span>
          </div>
          <div class="tabs">
            <button type="button" :class="{ active: tab === 'props' }" @click="tab = 'props'">属性</button>
            <button type="button" :class="{ active: tab === 'pins' }" @click="tab = 'pins'">
              端子 <em>{{ active.pins.length }}</em>
            </button>
            <button type="button" :class="{ active: tab === 'info' }" @click="tab = 'info'">版本</button>
          </div>

          <div class="insp-scroll">
            <template v-if="tab === 'props'">
              <div class="kv"><span>符号名称</span><b>{{ active.name }}</b></div>
              <div class="kv"><span>英文名</span><b>{{ active.en || '—' }}</b></div>
              <div class="kv"><span>分类</span><b>{{ active.category }}</b></div>
              <div class="kv"><span>标准</span><b>{{ active.standard || '—' }}</b></div>
              <div class="kv"><span>条款</span><b>{{ active.clause || '—' }}</b></div>
              <div class="kv">
                <span>状态</span>
                <b><i class="dot inline" :class="STATUS_DOT[active.status]" />{{ active.status }}</b>
              </div>
              <div class="kv"><span>关键词</span><div class="kw-list"><span v-for="k in active.keywords" :key="k" class="tag">{{ k }}</span><em v-if="active.keywords.length === 0">—</em></div></div>
              <div class="kv block"><span>说明</span><p>{{ active.description || '暂无说明' }}</p></div>
              <div class="kv"><span>符号 id</span><b class="mono">{{ active.id }}</b></div>
            </template>

            <template v-else-if="tab === 'pins'">
              <div v-if="active.pins.length === 0" class="insp-empty">
                该符号还没有定义端子。<br />
                <template v-if="isCustom">点下方「编辑符号」可以在右侧表单里补端子定义。</template>
                <template v-else>点下方「以此为模板绘制」新建一个自定义版本后再补。</template>
              </div>
              <table v-else class="pin-table">
                <thead>
                  <tr><th>代号</th><th>功能名</th><th>默认去向</th></tr>
                </thead>
                <tbody>
                  <tr v-for="p in active.pins" :key="p.code">
                    <td class="mono">{{ p.code || '—' }}</td>
                    <td>{{ p.name || '—' }}</td>
                    <td>{{ p.defaultTarget || '—' }}</td>
                  </tr>
                </tbody>
              </table>
            </template>

            <template v-else>
              <div class="kv"><span>版本</span><b>{{ active.version }}</b></div>
              <div class="kv"><span>来源</span><b>{{ active.source }}</b></div>
              <div class="kv"><span>使用次数</span><b>{{ active.usage }}</b></div>
              <div class="kv"><span>创建时间</span><b>{{ active.createdAt || '—' }}</b></div>
              <div class="kv"><span>更新时间</span><b>{{ active.updatedAt || '—' }}</b></div>
              <p class="insp-tip">
                {{ isCustom
                  ? '自定义符号保存在用户数据目录的 symbol_library.json，跨项目共用；删除会立即从磁盘移除。'
                  : '内置符号随程序发布，只读。需要调整时点「以此为模板绘制」生成自己的版本。' }}
              </p>
            </template>
          </div>

          <div class="insp-actions">
            <template v-if="isCustom">
              <button class="btn primary" type="button" @click="openEdit">编辑符号</button>
              <button class="btn" type="button" @click="openTemplate">复制为新符号</button>
              <button class="btn danger" type="button" @click="onDelete">删除</button>
            </template>
            <template v-else>
              <button class="btn primary" type="button" @click="openTemplate">以此为模板绘制</button>
              <button class="btn" type="button" @click="copySvg">复制 SVG</button>
            </template>
          </div>
        </template>
      </aside>
    </div>

    <SymbolDrawingEditor
      v-if="editorOpen"
      :draft="editorDraft"
      :editing="editorEditing"
      :saving="saving"
      @save="onSave"
      @cancel="editorOpen = false"
    />
  </div>
</template>

<style scoped src="./SymbolLibraryView.css"></style>
