<script setup lang="ts">
/**
 * 电源分配 / 接地中栏（方案 A）：按配电盒分组的保险丝清单 / 按型式分组的接地清单。
 *
 * 只画 + emit：搜索、筛选、新增、选中哪一行都由 `PowerView` 决定。
 * 负载 / 超载 / 上游链在本地行上重算（`localFuseUse`），不等存盘刷新。
 */
import { computed } from 'vue'
import { Search } from '@element-plus/icons-vue'

import type {
  BoxRow,
  FuseRow,
  FuseUseRow,
  GroundRow,
  GroundUseRow,
  PinUseRow
} from '../../api/harness'
import {
  GROUND_KINDS,
  effectiveBoxFeeds,
  groundCapacity,
  harnessCount,
  loadText,
  resolveFuseBoxFeed,
  slotKey
} from '../../ui/power'
import {
  NO_BOX,
  UNSAVED_BOX_PREFIX,
  fuseMatches,
  groundMatches,
  localFuseUse,
  type PowerFilter,
  type PowerTab
} from '../../ui/powerWorkbench'

interface FuseView {
  index: number
  fuse: FuseRow
  use: FuseUseRow
  box: BoxRow | null
}

interface FuseGroup {
  key: string
  code: string
  title: string
  rows: FuseView[]
}

interface GroundView {
  index: number
  ground: GroundRow
  members: PinUseRow[]
  cap: number
  count: number
  over: boolean
  full: boolean
  empty: boolean
  harnesses: number
}

interface GroundGroup {
  key: string
  title: string
  rows: GroundView[]
}

const props = defineProps<{
  tab: PowerTab
  fuses: FuseRow[]
  grounds: GroundRow[]
  boxes: BoxRow[]
  fuseUseMap: Map<string, FuseUseRow>
  groundUseMap: Map<string, GroundUseRow>
  query: string
  filter: PowerFilter
  boxFilter: string
  selectedKind: PowerTab | null
  selectedIndex: number
  dupFuses: string[]
  dupGrounds: string[]
  dupSlots?: string[]
}>()

const emit = defineEmits<{
  'update:query': [value: string]
  'update:filter': [value: PowerFilter]
  'pick-fuse': [index: number]
  'pick-ground': [index: number]
  add: []
}>()

const isFuse = computed(() => props.tab === 'fuse')

const validBoxes = computed(() => props.boxes.filter((box) => Boolean(box.id)))

const fuseViews = computed<FuseView[]>(() =>
  props.fuses.map((fuse, index) => {
    const base = fuse.id ? props.fuseUseMap.get(fuse.id) ?? null : null
    const use = localFuseUse(props.fuses, fuse, base)
    const box = fuse.boxId ? validBoxes.value.find((item) => item.id === fuse.boxId) ?? null : null
    return { index, fuse, use, box }
  })
)

const groundViews = computed<GroundView[]>(() =>
  props.grounds.map((ground, index) => {
    const members = ground.id ? props.groundUseMap.get(ground.id)?.members ?? [] : []
    const cap = groundCapacity(ground.mount)
    const count = members.length
    return {
      index,
      ground,
      members,
      cap,
      count,
      over: count > cap,
      full: count > 0 && count === cap,
      empty: count === 0,
      harnesses: harnessCount(members)
    }
  })
)

const fuseCounts = computed(() => ({
  all: fuseViews.value.length,
  warn: fuseViews.value.filter((item) => item.use.overload).length,
  empty: fuseViews.value.filter((item) => !item.use.members.length).length
}))

const groundCounts = computed(() => ({
  all: groundViews.value.length,
  warn: groundViews.value.filter((item) => item.over).length,
  empty: groundViews.value.filter((item) => item.empty).length
}))

function inBoxFilter(view: FuseView): boolean {
  const key = props.boxFilter
  if (!key) return true
  if (key === NO_BOX) return !view.box
  if (key.startsWith(UNSAVED_BOX_PREFIX)) return false
  return view.fuse.boxId === key
}

const visibleFuses = computed(() =>
  fuseViews.value.filter((view) => {
    if (!inBoxFilter(view)) return false
    if (!fuseMatches(view.fuse, view.use, view.box, props.query)) return false
    if (props.filter === 'warn' && !view.use.overload) return false
    if (props.filter === 'empty' && view.use.members.length > 0) return false
    return true
  })
)

const visibleGrounds = computed(() =>
  groundViews.value.filter((view) => {
    if (!groundMatches(view.ground, view.members, props.query)) return false
    if (props.filter === 'warn' && !view.over) return false
    if (props.filter === 'empty' && !view.empty) return false
    return true
  })
)

function boxGroupTitle(box: BoxRow): string {
  const name = box.name || '未命名盒体'
  const feeds = effectiveBoxFeeds(box)
  const supply = feeds.length ? ` · 馈电 ${feeds.map((feed) => feed.code || '—').join(' / ')}` : ''
  return `${name}${supply}`
}

function fuseFeedText(view: FuseView): string {
  if (!view.box) return ''
  const feed = resolveFuseBoxFeed(view.fuse, view.box)
  return feed ? `馈电 ${feed.code || '—'}` : '馈电未归属'
}

const fuseGroups = computed<FuseGroup[]>(() => {
  const list = visibleFuses.value
  const key = props.boxFilter
  if (key) {
    const box = key.startsWith(UNSAVED_BOX_PREFIX)
      ? props.boxes[Number(key.slice(UNSAVED_BOX_PREFIX.length))] ?? null
      : validBoxes.value.find((item) => item.id === key) ?? null
    if (!list.length) return []
    return [
      {
        key,
        code: box?.code || '—',
        title: key === NO_BOX
          ? '未进配电盒'
          : key.startsWith(UNSAVED_BOX_PREFIX)
            ? '新盒体（保存后才能挂保险丝）'
            : boxGroupTitle(box!),
        rows: list
      }
    ]
  }
  const groups: FuseGroup[] = []
  for (const box of validBoxes.value) {
    const rows = list.filter((view) => view.box?.id === box.id)
    if (!rows.length) continue
    groups.push({ key: box.id, code: box.code || '—', title: boxGroupTitle(box), rows })
  }
  const loose = list.filter((view) => !view.box)
  if (loose.length) {
    groups.push({ key: NO_BOX, code: '—', title: '未进配电盒', rows: loose })
  }
  return groups
})

const groundGroups = computed<GroundGroup[]>(() => {
  const list = visibleGrounds.value
  const order: string[] = []
  const buckets = new Map<string, GroundView[]>()
  for (const kind of GROUND_KINDS) {
    order.push(kind)
    buckets.set(kind, [])
  }
  for (const view of list) {
    const key = (view.ground.kind ?? '').trim() || '未填型式'
    if (!buckets.has(key)) {
      buckets.set(key, [])
      order.push(key)
    }
    buckets.get(key)!.push(view)
  }
  return order
    .map((key) => ({ key, title: key, rows: buckets.get(key) ?? [] }))
    .filter((group) => group.rows.length > 0)
})

const mainTitle = computed(() => {
  if (!isFuse.value) return '接地点'
  const key = props.boxFilter
  if (!key) return '保险丝'
  if (key === NO_BOX) return '保险丝 · 未进配电盒'
  if (key.startsWith(UNSAVED_BOX_PREFIX)) {
    const box = props.boxes[Number(key.slice(UNSAVED_BOX_PREFIX.length))]
    return `保险丝 · ${box?.code || '新盒体'}`
  }
  const box = validBoxes.value.find((item) => item.id === key)
  return `保险丝 · ${box?.code || '配电盒'}`
})

const mainSub = computed(() =>
  isFuse.value
    ? '按配电盒分组，行内直接看负载 / 额定'
    : '按接地型式分组，看容量与跨线束数量'
)

const addLabel = computed(() => (isFuse.value ? '+ 新增保险丝' : '+ 新增接地点'))

const searchPlaceholder = computed(() =>
  isFuse.value ? '搜索编号 / 位置 / 上游 / 孔…' : '搜索编号 / 位置 / 固定形式 / 孔…'
)

const emptyText = computed(() => {
  if (props.boxFilter.startsWith(UNSAVED_BOX_PREFIX)) {
    return '新盒体保存后才能挂保险丝：先把盒体存下来，再给保险丝选盒体与槽位。'
  }
  if (props.query.trim() || props.filter !== 'all') {
    return isFuse.value ? '没有匹配的保险丝' : '没有匹配的接地点'
  }
  return isFuse.value
    ? '还没有保险丝。点「新增保险丝」，再去孔位表把电源孔指过来。'
    : '还没有接地点。点「新增接地点」（车身螺柱上的记号，G1）。'
})

const filterChips = computed(() => {
  if (isFuse.value) {
    return [
      { value: 'all' as PowerFilter, label: '全部', count: fuseCounts.value.all },
      { value: 'warn' as PowerFilter, label: '超载', count: fuseCounts.value.warn },
      { value: 'empty' as PowerFilter, label: '未挂孔', count: fuseCounts.value.empty }
    ]
  }
  return [
    { value: 'all' as PowerFilter, label: '全部', count: groundCounts.value.all },
    { value: 'warn' as PowerFilter, label: '超限', count: groundCounts.value.warn },
    { value: 'empty' as PowerFilter, label: '未接孔', count: groundCounts.value.empty }
  ]
})

function fusePct(use: FuseUseRow): number {
  const rating = use.fuse.ratingMa
  if (rating === null || rating === undefined || rating <= 0) return 0
  return Math.max(0, Math.min(100, (use.loadMa / rating) * 100))
}

function fuseTone(use: FuseUseRow): 'danger' | 'warn' | 'ok' {
  if (use.overload) return 'danger'
  return use.members.length ? 'ok' : 'warn'
}

function fusePercentText(use: FuseUseRow): string {
  const rating = use.fuse.ratingMa
  if (use.overload) return '超载'
  if (rating === null || rating === undefined) return '未填额定'
  if (rating <= 0) return '额定为 0'
  return `${Math.round((use.loadMa / rating) * 100)}%`
}

function isDupFuse(fuse: FuseRow): boolean {
  const code = (fuse.code ?? '').trim().toLowerCase()
  return Boolean(code) && props.dupFuses.includes(code)
}

function isDupSlot(fuse: FuseRow): boolean {
  const key = slotKey(fuse.boxId, fuse.slot)
  return Boolean(key) && (props.dupSlots ?? []).includes(key)
}

function isDupGround(ground: GroundRow): boolean {
  const code = (ground.code ?? '').trim().toLowerCase()
  return Boolean(code) && props.dupGrounds.includes(code)
}

function groundPct(view: GroundView): number {
  if (view.cap <= 0) return 0
  return Math.max(0, Math.min(100, (view.count / view.cap) * 100))
}

function onQuery(value: string): void {
  emit('update:query', value ?? '')
}
</script>

<template>
  <main class="pw-main">
    <div class="pw-main-head">
      <div class="title-wrap">
        <b>{{ mainTitle }}</b>
        <span>{{ mainSub }}</span>
      </div>
      <span class="fill" />
      <el-input
        class="pw-search"
        size="small"
        :model-value="query"
        :prefix-icon="Search"
        clearable
        :placeholder="searchPlaceholder"
        @update:model-value="onQuery"
        @clear="emit('update:query', '')"
      />
      <button type="button" class="pw-add" @click="emit('add')">{{ addLabel }}</button>
    </div>

    <div class="pw-filters">
      <button
        v-for="item in filterChips"
        :key="item.value"
        type="button"
        class="pw-chip"
        :class="{ on: filter === item.value }"
        @click="emit('update:filter', item.value)"
      >
        {{ item.label }} <em>{{ item.count }}</em>
      </button>
      <span class="fill" />
      <span class="filter-hint">点击条目在右侧检查器编辑</span>
    </div>

    <div class="pw-list">
      <template v-if="isFuse">
        <template v-if="fuseGroups.length">
          <template v-for="group in fuseGroups" :key="group.key">
            <div class="pw-group-label">
              <span class="bc">{{ group.code }}</span>
              <span>{{ group.title }}</span>
              <em>{{ group.rows.length }} 条</em>
            </div>
            <div
              v-for="view in group.rows"
              :key="view.index"
              class="pw-row"
              :class="{
                active: selectedKind === 'fuse' && selectedIndex === view.index,
                over: view.use.overload,
                dup: isDupFuse(view.fuse) || isDupSlot(view.fuse)
              }"
              @click="emit('pick-fuse', view.index)"
            >
              <div class="pw-row-code">
                <span class="pw-code-badge" :class="{ danger: view.use.overload }">
                  <svg viewBox="0 0 24 24">
                    <rect x="4" y="8" width="16" height="8" rx="2" />
                    <path d="M8 8V6m8 2V6M8 18v-2m8 2v-2M9 12h6" />
                  </svg>
                </span>
                <b :title="view.fuse.code">{{ view.fuse.code || '未编号' }}</b>
              </div>
              <div class="pw-row-main">
                <div class="pw-row-title">
                  {{ view.fuse.kind || '型式未填' }} · {{ view.fuse.place || '位置未填' }}
                  <span class="pw-up">← {{ view.use.sourceText }}</span>
                </div>
                <div class="pw-row-sub">
                  {{ view.box ? `${view.box.code}${view.fuse.slot ? ` · 槽 ${view.fuse.slot}` : ''}` : '未进配电盒' }}<template v-if="view.box"> · {{ fuseFeedText(view) }}</template>
                  <em v-if="isDupSlot(view.fuse)" class="pw-slot-dup">槽位重复</em>
                  · {{ view.use.members.length }} 个孔
                </div>
              </div>
              <div class="pw-meter" :class="fuseTone(view.use)">
                <div class="nums" :class="{ danger: view.use.overload }">
                  <b>{{ loadText(view.use) }}</b>
                  <span>{{ fusePercentText(view.use) }}</span>
                </div>
                <div class="track">
                  <i :style="{ width: `${fusePct(view.use)}%` }" />
                </div>
              </div>
              <div class="pw-row-side">
                <span
                  class="pw-pill"
                  :class="view.use.overload ? 'danger' : view.use.members.length ? 'ok' : 'muted'"
                >
                  {{ view.use.overload ? '超载' : view.use.members.length ? '正常' : '未挂孔' }}
                </span>
                <span class="members">{{ view.use.members.length }} 孔</span>
              </div>
            </div>
          </template>
        </template>
        <div v-else class="pw-empty">
          <b>{{ emptyText }}</b>
          <template v-if="query.trim() || filter !== 'all'">
            <br />换个筛选条件或清空搜索词
          </template>
        </div>
      </template>

      <template v-else>
        <template v-if="groundGroups.length">
          <template v-for="group in groundGroups" :key="group.key">
            <div class="pw-group-label">
              <span class="bc">{{ group.title }}</span>
              <em>{{ group.rows.length }} 个</em>
            </div>
            <div
              v-for="view in group.rows"
              :key="view.index"
              class="pw-row"
              :class="{
                active: selectedKind === 'ground' && selectedIndex === view.index,
                over: view.over,
                dup: isDupGround(view.ground)
              }"
              @click="emit('pick-ground', view.index)"
            >
              <div class="pw-row-code">
                <span class="pw-code-badge ground" :class="{ danger: view.over }">
                  <svg viewBox="0 0 24 24">
                    <path d="M12 3v9M5 12h14M8 16h8M10.5 20h3" />
                  </svg>
                </span>
                <b :title="view.ground.code">{{ view.ground.code || '未编号' }}</b>
              </div>
              <div class="pw-row-main">
                <div class="pw-row-title">{{ view.ground.place || '位置未填' }}</div>
                <div class="pw-row-sub">
                  {{ view.ground.kind || '型式未填' }} ·
                  {{ view.ground.mount || '固定形式未填' }} · 跨 {{ view.harnesses }} 条线束
                </div>
              </div>
              <div class="pw-meter" :class="view.over ? 'danger' : view.full || view.empty ? 'warn' : 'ok'">
                <div class="nums" :class="{ danger: view.over }">
                  <b>{{ view.count }} / {{ view.cap }} 根</b>
                  <span>{{ view.over ? '超限' : view.full ? '满载' : view.empty ? '未接孔' : '容量' }}</span>
                </div>
                <div class="track">
                  <i :style="{ width: `${groundPct(view)}%` }" />
                </div>
              </div>
              <div class="pw-row-side">
                <span
                  class="pw-pill"
                  :class="view.over ? 'danger' : view.full ? 'warn' : view.empty ? 'muted' : 'ok'"
                >
                  {{ view.over ? '超限' : view.full ? '满载' : view.empty ? '未接孔' : '正常' }}
                </span>
                <span class="members">{{ view.count }} 根</span>
              </div>
            </div>
          </template>
        </template>
        <div v-else class="pw-empty">
          <b>{{ emptyText }}</b>
          <template v-if="query.trim() || filter !== 'all'">
            <br />换个筛选条件或清空搜索词
          </template>
        </div>
      </template>
    </div>
  </main>
</template>

<style scoped src="./PowerList.css"></style>
