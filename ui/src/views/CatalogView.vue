<script setup lang="ts">
/**
 * 标准件目录（旧版 tools/catalog）。
 *
 * 左：目录列表（勾选 = 选型夹；搜索走 command，不在前端重写检索规则）
 * 右：编号详情（阶段 2 会在下面接三栏图片查看器）
 */
import { computed, onMounted, ref, watch } from 'vue'

import {
  catalogDetail,
  listCatalog,
  searchCatalog,
  type CatalogDetail,
  type CatalogRow,
  type GroupRow
} from '../api/catalog'
import { errorText } from '../api/ipc'
import { useAppStore } from '../stores/app'
import CatalogDetailView from '../components/catalog/CatalogDetail.vue'
import CatalogList from '../components/catalog/CatalogList.vue'
import SlotPanel from '../components/catalog/SlotPanel.vue'

const app = useAppStore()

const rows = ref<CatalogRow[]>([])
const groups = ref<GroupRow[]>([])
const slotNames = ref<string[]>(['标准件', '技术条件', '规格'])
const total = ref(0)
const keyword = ref('')
const searching = computed(() => keyword.value.trim().length > 0)
const active = ref('')
const detail = ref<CatalogDetail | null>(null)
const loadingDetail = ref(false)
const split = ref(app.catalogSplit || 0.34)
/** 选型夹：勾中的编号（纯界面状态，不落盘 —— 旧版也是内存态）。 */
const picks = ref<string[]>([])

let searchTimer = 0

const pickNames = computed(() => {
  const byCode = new Map(rows.value.map((row) => [row.code, row.name]))
  return picks.value.map((code) => ({ code, name: byCode.get(code) ?? '' }))
})

async function loadListing() {
  try {
    const listing = await listCatalog()
    rows.value = listing.rows
    groups.value = listing.groups
    slotNames.value = listing.slotNames
    total.value = listing.total
    const first = listing.rows[0]
    if (first && !active.value) await selectCode(first.code)
    app.setStatus(`目录已载入：${listing.total} 条`, 'ok')
  } catch (err) {
    app.fail(err, '读取目录失败')
  }
}

async function selectCode(code: string) {
  active.value = code
  loadingDetail.value = true
  try {
    detail.value = await catalogDetail(code)
  } catch (err) {
    detail.value = null
    app.setStatus(`打开 ${code} 失败：${errorText(err)}`, 'error')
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
    app.setStatus(`已复制 ${picks.value.length} 条选型清单`, 'ok')
  } catch (err) {
    app.fail(err, '复制失败')
  }
}

watch(keyword, (value) => {
  window.clearTimeout(searchTimer)
  searchTimer = window.setTimeout(() => void runSearch(value), 140)
})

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
    app.fail(err, '搜索失败')
  }
}

// ---- 两栏比例（存 core 的 UiState.catalog_split，重启保持） ----
function startDrag(event: MouseEvent) {
  const startX = event.clientX
  const startSplit = split.value
  const width = (event.currentTarget as HTMLElement).parentElement?.getBoundingClientRect().width ?? 1
  const move = (e: MouseEvent) => {
    split.value = Math.min(0.7, Math.max(0.16, startSplit + (e.clientX - startX) / width))
  }
  const up = () => {
    // 松手才落盘：拖动过程中每帧写一次 config.json 没必要
    void app.persistSplit(split.value)
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

onMounted(() => void loadListing())
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <input
        v-model="keyword"
        type="search"
        class="search"
        placeholder="搜编号 / 名称 / 标准 / 备注（空格分隔多个词）"
      />
      <span class="sep" />
      <span class="hint">选型夹 {{ picks.length }}</span>
      <button :disabled="picks.length === 0" @click="copyPicks">复制清单</button>
      <button :disabled="picks.length === 0" @click="picks = []">清空</button>
      <span class="fill" />
      <button @click="loadListing()">刷新</button>
    </div>
    <div class="body">
      <div class="pane-left" :style="{ width: `${split * 100}%` }">
        <CatalogList
          :rows="rows"
          :slot-names="slotNames"
          :active="active"
          :picks="picks"
          @select="selectCode"
          @toggle-pick="togglePick"
        />
      </div>
      <div class="splitter" @mousedown.prevent="startDrag" />
      <div class="pane-right">
        <div class="detail-wrap">
          <CatalogDetailView :detail="detail" :slot-names="slotNames" :loading="loadingDetail" />
        </div>
        <SlotPanel v-if="active" :code="active" @changed="selectCode(active)" />
      </div>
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

.search {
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
  max-height: 42%;
  min-height: 0;
  display: flex;
  overflow: auto;
}

.fill {
  flex: 1;
}
</style>
