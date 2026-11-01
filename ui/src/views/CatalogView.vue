<script setup lang="ts">
/**
 * 标准件目录（旧版 tools/catalog）。
 *
 * 操作对齐旧版（迁移文档 §1.2）：
 *  - 无焦点 ↑↓ 挪选择、Ctrl+F 跳到搜索框；
 *  - 无焦点 Ctrl+V 把剪贴板图片贴到当前槽位、Ctrl+Z 撤销最近一次图片操作；
 *  - 双击图片 / 右键「看大图」→ 大图预览（Esc 关、←→ 换图）；
 *  - 列表右键：选型 / 并组 / 拆组 / 恢复自动分组 / 编辑条目 / 复制编号；
 *  - 体检面板、图片编辑历史面板。
 */
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { Delete, Edit, Picture, Refresh, Search, View } from '@element-plus/icons-vue'

import {
  catalogCategories,
  catalogDetail,
  listCatalog,
  searchCatalog,
  type CatalogDetail,
  type CatalogRow,
  type CategoryRow,
  type GroupRow
} from '../api/catalog'
import { clearGroup, mergeGroup, splitGroup, updateCatalogEntry } from '../api/catalogGroup'
import { undoLastImageEdit } from '../api/imageHistory'
import { useAppStore } from '../stores/app'
import { confirmAction, promptText, toastError, toastOk } from '../ui/feedback'
import { useHotkeys } from '../ui/hotkeys'
import AuditDialog from '../components/catalog/AuditDialog.vue'
import DedupeDialog from '../components/catalog/DedupeDialog.vue'
import TrashDialog from '../components/catalog/TrashDialog.vue'
import GroupShareDialog from '../components/catalog/GroupShareDialog.vue'
import ImageHistoryDialog from '../components/catalog/ImageHistoryDialog.vue'
import PreviewDialog from '../components/catalog/PreviewDialog.vue'
import SlotPanel from '../components/catalog/SlotPanel.vue'

const app = useAppStore()

const rows = ref<CatalogRow[]>([])
const groups = ref<GroupRow[]>([])
const slotNames = ref<string[]>(['标准件', '技术条件', '规格'])
const keyword = ref('')
const active = ref('')
const detail = ref<CatalogDetail | null>(null)
const loadingDetail = ref(false)
const split = ref(app.catalogSplit || 0.34)
/** 选型夹占左栏的高度比例（旧版 UiState.pick_ratio，拖下边界调整）。 */
const pickRatio = ref(0.42)
const pickOpen = ref(true)
const picks = ref<string[]>([])
const filter = ref<'all' | 'missing' | 'picked'>('all')
/** 类别筛选（旧版：编号第 2 个字符，Q1xx…Q9xx）。 */
const categories = ref<CategoryRow[]>([])
const category = ref<string | null>(null)
const showDedupe = ref(false)
const showTrash = ref(false)

const showAudit = ref(false)
const showHistory = ref(false)
const showGroupShare = ref(false)
const preview = ref<{ open: boolean; paths: string[]; start: number }>({
  open: false,
  paths: [],
  start: 0
})
const slotPanel = ref<InstanceType<typeof SlotPanel> | null>(null)

const shown = computed(() => {
  let list = rows.value
  if (category.value) list = list.filter((row) => row.category === category.value)
  if (filter.value === 'missing') return list.filter((row) => row.slots.some((on) => !on))
  if (filter.value === 'picked') return list.filter((row) => picks.value.includes(row.code))
  return list
})

const pickSet = computed(() => new Set(picks.value))
const missingCount = computed(() => rows.value.filter((row) => row.slots.some((on) => !on)).length)
const pickNames = computed(() => {
  const byCode = new Map(rows.value.map((row) => [row.code, row.name]))
  return picks.value.map((code) => ({ code, name: byCode.get(code) ?? '' }))
})

let searchTimer = 0

async function loadListing() {
  try {
    const listing = await listCatalog()
    rows.value = listing.rows
    categories.value = await catalogCategories().catch(() => [])
    groups.value = listing.groups
    slotNames.value = listing.slotNames
    app.setStatus(`目录已载入：${listing.total} 条（缺图 ${missingCount.value} 条）`, 'ok')
    // 从全库搜索跳过来时，直接定位到那一条
    const intent = app.consumeNav('catalog')
    if (intent?.code) {
      await selectCode(intent.code)
    } else if (!active.value && listing.rows[0]) {
      await selectCode(listing.rows[0].code)
    }
  } catch (err) {
    toastError(err, '读取目录失败')
  }
}

async function selectCode(code: string) {
  active.value = code
  loadingDetail.value = true
  try {
    detail.value = await catalogDetail(code)
  } catch (err) {
    detail.value = null
    toastError(err, `打开 ${code}`)
  } finally {
    loadingDetail.value = false
  }
}

function togglePick(code: string) {
  const index = picks.value.indexOf(code)
  if (index >= 0) picks.value.splice(index, 1)
  else picks.value.push(code)
  app.setStatus(`选型夹：${picks.value.length} 条`)
}

async function copyPicks() {
  if (picks.value.length === 0) return
  // 旧版格式：一行一个「编号<Tab>产品名称」，粘进 Excel 正好两列
  const text = pickNames.value.map((item) => `${item.code}\t${item.name}`).join('\r\n')
  try {
    await navigator.clipboard.writeText(text)
    toastOk(`已复制 ${picks.value.length} 条选型清单`)
  } catch (err) {
    toastError(err, '复制失败')
  }
}

async function runSearch(value: string) {
  const term = value.trim()
  if (!term) {
    await loadListing()
    return
  }
  try {
    rows.value = await searchCatalog(term)
    app.setStatus(`搜索「${term}」：命中 ${rows.value.length} 条`)
  } catch (err) {
    toastError(err, '搜索失败')
  }
}

watch(keyword, (value) => {
  window.clearTimeout(searchTimer)
  searchTimer = window.setTimeout(() => void runSearch(value), 140)
})

// ---- 键盘：↑↓ 挪选择 ----
function moveSelection(delta: number) {
  const list = shown.value
  if (list.length === 0) return
  const current = list.findIndex((row) => row.code === active.value)
  const next = Math.min(Math.max(0, (current < 0 ? -1 : current) + delta), list.length - 1)
  void selectCode(list[next].code)
  document
    .querySelector(`.row[data-code="${list[next].code}"]`)
    ?.scrollIntoView({ block: 'nearest' })
}

function focusSearch() {
  void nextTick(() => {
    const el = document.querySelector<HTMLInputElement>('.catalog-search input')
    el?.focus()
    el?.select()
  })
}

async function pasteImage() {
  await slotPanel.value?.pasteToActive()
}

async function undoImage() {
  try {
    const summary = await undoLastImageEdit()
    if (!summary) {
      app.setStatus('没有可撤销的图片操作', 'error')
      return
    }
    toastOk(`已撤销：${summary}`)
    if (active.value) await selectCode(active.value)
  } catch (err) {
    toastError(err, '撤销失败')
  }
}

// ---- 右键菜单 ----
const menu = ref<{ row: CatalogRow; x: number; y: number } | null>(null)

function onRowContext(row: CatalogRow, event: MouseEvent) {
  menu.value = { row, x: event.clientX, y: event.clientY }
}

function closeMenu() {
  menu.value = null
}

/** 并组/拆组的目标：当前行 + 选型夹里勾上的（旧版是把勾选的并成一组）。 */
function groupTargets(row: CatalogRow): string[] {
  const picked = picks.value.filter((code) => code !== row.code)
  return picked.length > 0 ? [row.code, ...picked] : [row.code]
}

function openPreview(paths: string[], start: number) {
  preview.value = { open: true, paths, start }
}

function previewActive() {
  const paths = slotPanel.value?.paths() ?? []
  if (paths.length === 0) {
    app.setStatus(`${active.value} 三栏都还没挂图`, 'error')
    return
  }
  openPreview(paths, 0)
}

async function editEntry(row: CatalogRow) {
  const name = await promptText('产品名称', row.name, { title: `编辑 ${row.code}` })
  if (name === null) return
  const standard = await promptText('采用标准', row.standard, { title: `编辑 ${row.code}` })
  if (standard === null) return
  const remark = await promptText('备注（可空）', row.remark, { title: `编辑 ${row.code}` })
  if (remark === null) return
  try {
    await updateCatalogEntry({ code: row.code, name, standard, remark, page: row.page })
    toastOk(`已更新目录条目：${row.code}`)
    await loadListing()
    await selectCode(row.code)
  } catch (err) {
    toastError(err, '保存目录条目失败')
  }
}

async function menuAct(kind: 'pick' | 'merge' | 'split' | 'auto' | 'edit' | 'copy' | 'preview' | 'share' | 'dedupe') {
  const target = menu.value
  menu.value = null
  if (!target) return
  const row = target.row
  switch (kind) {
    case 'pick':
      togglePick(row.code)
      return
    case 'copy':
      await navigator.clipboard.writeText(row.code)
      toastOk(`已复制编号 ${row.code}`)
      return
    case 'preview':
      await selectCode(row.code)
      void nextTick(previewActive)
      return
    case 'edit':
      await editEntry(row)
      return
    case 'merge': {
      const codes = groupTargets(row)
      if (codes.length < 2) {
        app.setStatus('并组至少要两个编号：先在列表里勾上其它编号（勾选 = 选型夹）', 'error')
        return
      }
      try {
        const key = await mergeGroup(codes)
        toastOk(`已并成新组 ${key}：${codes.join('、')}`)
        await loadListing()
        await selectCode(row.code)
      } catch (err) {
        toastError(err, '并组失败')
      }
      return
    }
    case 'split': {
      const codes = groupTargets(row)
      const ok = await confirmAction(`把 ${codes.length} 个编号各自拆成单条？`, {
        title: '拆组',
        confirmText: '拆开'
      })
      if (!ok) return
      try {
        await splitGroup(codes)
        toastOk(`已拆开：${codes.join('、')}`)
        await loadListing()
        await selectCode(row.code)
      } catch (err) {
        toastError(err, '拆组失败')
      }
      return
    }
    case 'share': {
      await selectCode(row.code)
      showGroupShare.value = true
      return
    }
    case 'dedupe': {
      await selectCode(row.code)
      showDedupe.value = true
      return
    }
    case 'auto': {
      try {
        await clearGroup([row.code])
        toastOk(`已恢复「${row.code}」的按页次自动分组`)
        await loadListing()
        await selectCode(row.code)
      } catch (err) {
        toastError(err, '恢复分组失败')
      }
      return
    }
  }
}

// ---- 分隔条 ----
function startDrag(event: MouseEvent) {
  const startX = event.clientX
  const startSplit = split.value
  const width = (event.currentTarget as HTMLElement).parentElement?.getBoundingClientRect().width ?? 1
  const move = (e: MouseEvent) => {
    split.value = Math.min(0.7, Math.max(0.16, startSplit + (e.clientX - startX) / width))
  }
  const up = () => {
    void app.persistSplit(split.value)
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

/** 拖选型夹的下边界（比例存 core 的 ui.pick_ratio）。 */
function startPickDrag(event: MouseEvent) {
  const startY = event.clientY
  const startRatio = pickRatio.value
  const pane = (event.currentTarget as HTMLElement).parentElement?.parentElement
  const height = pane?.getBoundingClientRect().height ?? 1
  const move = (e: MouseEvent) => {
    pickRatio.value = Math.min(0.75, Math.max(0.12, startRatio + (e.clientY - startY) / height))
  }
  const up = () => {
    void app.persistPickRatio(pickRatio.value)
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

useHotkeys(() => [
  { key: 'arrowdown', handler: () => moveSelection(1) },
  { key: 'arrowup', handler: () => moveSelection(-1) },
  { key: 'f', ctrl: true, inEditable: true, handler: focusSearch },
  { key: 'v', ctrl: true, handler: () => void pasteImage() },
  { key: 'z', ctrl: true, handler: () => void undoImage() }
])

onMounted(async () => {
  try {
    const { uiState } = await import('../api/settings')
    const ui = await uiState()
    if (ui.pickRatio > 0) pickRatio.value = ui.pickRatio
  } catch {
    /* 读不到就用默认比例 */
  }
  void loadListing()
})

// 已经在本页时，全库搜索再跳一次也要动（工具页没换，onMounted 不会再跑）
watch(
  () => app.pendingNav,
  (intent) => {
    if (intent?.tool === 'catalog' && intent.code) {
      app.consumeNav('catalog')
      void selectCode(intent.code)
    }
  }
)
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <el-input
        v-model="keyword"
        class="catalog-search"
        :prefix-icon="Search"
        placeholder="搜编号 / 名称 / 标准 / 备注（空格分隔多个词）"
        clearable
      />
      <span class="sep" />
      <el-button :icon="Refresh" @click="loadListing()">刷新</el-button>
      <el-button :icon="View" @click="showAudit = true">体检</el-button>
      <el-button :icon="Picture" @click="previewActive">看大图</el-button>
      <el-button @click="showHistory = true">图片历史</el-button>
      <el-button :icon="Delete" @click="showTrash = true">回收站</el-button>
      <span class="sep" />
      <span class="hint">选型夹 {{ picks.length }}</span>
      <el-button :disabled="picks.length === 0" @click="copyPicks">复制清单</el-button>
      <el-button :icon="Delete" :disabled="picks.length === 0" @click="picks = []">清空</el-button>
      <span class="fill" />
      <span class="hint">↑↓ 选择 · Ctrl+F 搜索 · Ctrl+V 贴图 · Ctrl+Z 撤销图片操作</span>
    </div>

    <div class="body">
      <div class="pane-left" :style="{ width: `${split * 100}%` }">
        <!-- 选型夹（旧版占左栏 pick_ratio 高度；拖下边界调比例） -->
        <div v-if="picks.length > 0 && pickOpen" class="pick" :style="{ height: `${pickRatio * 100}%` }">
          <div class="pick-head">
            <span class="pick-title">选型夹 {{ picks.length }} 条</span>
            <span class="fill" />
            <el-button size="small" text @click="copyPicks">复制清单</el-button>
            <el-button size="small" text type="danger" @click="picks = []">清空</el-button>
            <el-button size="small" text @click="pickOpen = false">收起</el-button>
          </div>
          <div class="pick-list scroll">
            <div
              v-for="item in pickNames"
              :key="item.code"
              class="pick-row"
              @click="selectCode(item.code)"
            >
              <span class="mono code">{{ item.code }}</span>
              <span class="name">{{ item.name }}</span>
              <span class="fill" />
              <el-button size="small" text @click.stop="togglePick(item.code)">×</el-button>
            </div>
          </div>
          <div class="pick-drag" @mousedown.prevent="startPickDrag" title="拖动调整选型夹高度" />
        </div>
        <div v-else-if="picks.length > 0" class="pick-collapsed" @click="pickOpen = true">
          选型夹 {{ picks.length }} 条（点开）
        </div>

        <div v-if="categories.length > 1" class="cats">
          <span class="hint">类别</span>
          <el-button size="small" text :type="category === null ? 'primary' : 'default'" @click="category = null">
            全部
          </el-button>
          <el-button
            v-for="cat in categories"
            :key="cat.key"
            size="small"
            text
            :type="category === cat.key ? 'primary' : 'default'"
            :title="cat.name ? `${cat.name} · ${cat.count} 条` : `${cat.count} 条`"
            @click="category = cat.key"
          >
            {{ cat.label }}<span class="count">{{ cat.count }}</span>
          </el-button>
        </div>

        <div class="chips">
          <el-radio-group v-model="filter" size="small">
            <el-radio-button value="all">全部 {{ rows.length }}</el-radio-button>
            <el-radio-button value="missing">缺图 {{ missingCount }}</el-radio-button>
            <el-radio-button value="picked">选型 {{ picks.length }}</el-radio-button>
          </el-radio-group>
          <span class="fill" />
        </div>

        <div class="head">
          <span class="c-check" />
          <span class="c-code">编号</span>
          <span class="c-name">产品名称</span>
          <span class="c-dots">挂图</span>
        </div>

        <div class="list scroll" @click="closeMenu">
          <div
            v-for="row in shown"
            :key="row.code"
            class="row"
            :class="{ active: row.code === active, picked: pickSet.has(row.code) }"
            :data-code="row.code"
            @click="selectCode(row.code)"
            @dblclick="previewActive"
            @contextmenu.prevent="onRowContext(row, $event)"
          >
            <span class="c-check" @click.stop="togglePick(row.code)">
              <input type="checkbox" :checked="pickSet.has(row.code)" />
            </span>
            <span class="c-code mono">{{ row.code }}</span>
            <span class="c-name">{{ row.name }}</span>
            <span class="c-dots">
              <i
                v-for="(slot, i) in slotNames"
                :key="slot"
                class="dot"
                :class="{ on: row.slots[i] }"
                :title="`${slot}：${row.slots[i] ? '已挂图' : '缺图'}`"
              />
            </span>
          </div>
          <el-empty v-if="shown.length === 0" description="没有符合筛选的编号" :image-size="60" />
        </div>
      </div>

      <div class="splitter" @mousedown.prevent="startDrag" />

      <div class="pane-right">
        <div class="detail-wrap scroll">
          <div v-if="loadingDetail" class="hint pad">读取中…</div>
          <el-empty v-else-if="!detail" description="从左边的目录里挑一个编号" :image-size="70" />
          <div v-else class="detail">
            <div class="title-row">
              <h2 class="code mono">{{ detail.row.code }}</h2>
              <span class="name">{{ detail.row.name }}</span>
              <el-tag v-if="detail.row.page > 0" size="small" effect="plain">
                页次 {{ detail.row.page }}
              </el-tag>
              <el-tag size="small" effect="plain" type="info">分组 {{ detail.row.group }}</el-tag>
              <span class="fill" />
              <el-button size="small" :icon="Edit" @click="editEntry(detail.row)">编辑条目</el-button>
            </div>

            <el-descriptions :column="2" size="small" border class="desc">
              <el-descriptions-item label="采用标准" :span="2">
                {{ detail.row.standard || '—' }}
              </el-descriptions-item>
              <el-descriptions-item label="备注" :span="2">
                {{ detail.row.remark || '—' }}
              </el-descriptions-item>
              <el-descriptions-item label="挂图状态" :span="2">
                <el-tag
                  v-for="(slot, i) in slotNames"
                  :key="slot"
                  size="small"
                  :type="detail.hasFile[i] ? 'success' : 'info'"
                  effect="plain"
                  class="slot-tag"
                >
                  {{ slot }}{{ detail.hasFile[i] ? ' 已挂' : ' 缺图' }}
                </el-tag>
              </el-descriptions-item>
              <template v-if="detail.spec">
                <el-descriptions-item label="规格部件">
                  <span class="mono">{{ detail.spec.partKey }}</span>
                </el-descriptions-item>
                <el-descriptions-item label="尺寸代号">
                  <span class="mono">{{ detail.spec.sizeCode || '—' }}</span>
                </el-descriptions-item>
                <el-descriptions-item label="规格核对" :span="2">
                  <span :class="detail.spec.checkStatus === '符合' ? 'ok' : 'warn'">
                    {{ detail.spec.checkStatus || '—' }}
                    <span v-if="detail.spec.checkText" class="hint">
                      · {{ detail.spec.checkText }}
                    </span>
                  </span>
                </el-descriptions-item>
                <el-descriptions-item v-if="detail.spec.summary" label="规格明细" :span="2">
                  <span class="selectable">{{ detail.spec.summary }}</span>
                </el-descriptions-item>
              </template>
            </el-descriptions>
          </div>
        </div>

        <SlotPanel
          v-if="active"
          ref="slotPanel"
          :code="active"
          @changed="selectCode(active)"
          @preview="openPreview"
        />
      </div>
    </div>

    <PreviewDialog
      v-model="preview.open"
      :paths="preview.paths"
      :start="preview.start"
      :title="`看大图 · ${active}`"
    />
    <AuditDialog v-model="showAudit" @changed="loadListing()" @locate="selectCode" />
    <ImageHistoryDialog v-model="showHistory" :code="active" @changed="active && selectCode(active)" />
    <TrashDialog v-model="showTrash" @changed="loadListing()" />
    <DedupeDialog v-model="showDedupe" :code="active" @changed="active && selectCode(active)" />
    <GroupShareDialog
      v-model="showGroupShare"
      :code="active"
      @changed="active && selectCode(active)"
    />

    <teleport to="body">
      <div v-if="menu" class="ctx-mask" @click="closeMenu" @contextmenu.prevent="closeMenu" />
      <ul v-if="menu" class="ctx" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }">
        <li @click="menuAct('pick')">
          {{ pickSet.has(menu.row.code) ? '移出选型夹' : '加入选型夹' }}
        </li>
        <li @click="menuAct('copy')">复制编号</li>
        <li class="sep" />
        <li @click="menuAct('preview')">看大图</li>
        <li @click="menuAct('edit')">编辑目录条目…</li>
        <li class="sep" />
        <li @click="menuAct('merge')">
          并成一组{{ picks.length > 1 ? `（含选型 ${picks.length} 条）` : '' }}
        </li>
        <li @click="menuAct('split')">各自拆成单条</li>
        <li @click="menuAct('auto')">恢复按页次自动分组</li>
        <li @click="menuAct('share')">组共用…</li>
        <li @click="menuAct('dedupe')">组内去重…</li>
      </ul>
    </teleport>
  </div>
</template>

<style scoped>
.catalog-search {
  max-width: 380px;
}

.body {
  flex: 1;
  display: flex;
  min-height: 0;
}

.pane-left {
  flex: none;
  min-width: 0;
  height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--panel);
  border-right: 1px solid var(--border);
}

.pick {
  flex: none;
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-bottom: 1px solid var(--border);
  background: var(--sheet-bg);
}

.pick-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 2px 6px;
  border-bottom: 1px solid var(--border);
}

.pick-title {
  font-size: 11px;
  color: var(--muted);
  font-weight: 600;
}

.pick-list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 2px 4px;
}

.pick-row {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 22px;
  padding: 0 4px;
  border-radius: 3px;
  font-size: 12px;
  cursor: default;
}

.pick-row:hover {
  background: var(--accent-soft);
}

.pick-row .code {
  color: var(--accent-deep);
  font-weight: 600;
  flex: none;
}

.pick-row .name {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.pick-drag {
  flex: none;
  height: 5px;
  cursor: row-resize;
}

.pick-drag:hover {
  background: var(--accent-soft);
}

.pick-collapsed {
  flex: none;
  padding: 3px 8px;
  font-size: 11px;
  color: var(--accent-deep);
  background: var(--accent-soft);
  border-bottom: 1px solid var(--border);
  cursor: pointer;
}

.cats {
  flex: none;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 2px 8px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
  overflow-x: auto;
  white-space: nowrap;
}

.cats .count {
  margin-left: 3px;
  font-size: 10px;
  color: var(--hint-text);
}

.chips {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 8px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.chips :deep(.el-radio-group) {
  flex-wrap: nowrap;
}

.chips :deep(.el-radio-button__inner) {
  padding: 4px 10px;
}

.head,
.row {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 8px;
  font-size: 12px;
}

.head {
  flex: none;
  height: 24px;
  color: var(--muted);
  font-size: 11px;
  border-bottom: 1px solid var(--border);
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding-bottom: 8px;
}

.row {
  height: 25px;
  cursor: default;
}

.row:hover {
  background: var(--row-hover);
}

.row.active {
  background: var(--accent-soft);
}

.row.picked .c-code {
  color: var(--spec-ok);
}

.c-check {
  width: 16px;
  flex: none;
  display: flex;
  align-items: center;
}

.c-check input {
  width: 12px;
  height: 12px;
  margin: 0;
  padding: 0;
  cursor: pointer;
}

.c-code {
  width: 64px;
  flex: none;
  color: var(--accent-deep);
  font-weight: 600;
}

.c-name {
  flex: 1;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.c-dots {
  width: 46px;
  flex: none;
  display: flex;
  gap: 4px;
  align-items: center;
  justify-content: flex-end;
}

.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--border);
  display: inline-block;
}

.dot.on {
  background: var(--spec-ok);
}

.splitter {
  width: 5px;
  flex: none;
  cursor: col-resize;
}

.splitter:hover {
  background: var(--accent-soft);
}

.pane-right {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  background: var(--panel);
}

.detail-wrap {
  flex: none;
  max-height: 46%;
  min-height: 0;
  display: flex;
  overflow: auto;
}

.pad {
  padding: 16px;
}

.detail {
  flex: 1;
  padding: 10px 14px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.title-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
  flex-wrap: wrap;
}

.code {
  margin: 0;
  font-size: 19px;
  letter-spacing: 0.4px;
  color: var(--accent-deep);
}

.name {
  font-size: 14px;
  font-weight: 600;
}

.slot-tag {
  margin-right: 6px;
}

.desc :deep(.el-descriptions__label) {
  width: 78px;
}

.ok {
  color: var(--spec-ok);
}

.warn {
  color: var(--spec-attention);
}

.ctx-mask {
  position: fixed;
  inset: 0;
  z-index: 4000;
}

.ctx {
  position: fixed;
  z-index: 4001;
  margin: 0;
  padding: 4px;
  min-width: 200px;
  list-style: none;
  background: var(--el-bg-color-overlay);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  box-shadow: var(--el-box-shadow);
  font-size: 12.5px;
}

.ctx li {
  padding: 6px 10px;
  border-radius: 3px;
  cursor: pointer;
  color: var(--text);
}

.ctx li:hover {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.ctx li.sep {
  height: 1px;
  padding: 0;
  margin: 3px 6px;
  background: var(--border);
  cursor: default;
}

.fill {
  flex: 1;
}
</style>
