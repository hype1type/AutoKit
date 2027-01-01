<script setup lang="ts">
/**
 * 导线表：一条线束一张（分片存在后端，界面只管这一屏）。
 *
 * **就地改父给的那份 `rows`**（与 `PinTable` / `EntryTable` 同一个理由）：
 * 保存单位是整张表，子组件再持一份副本，保存时必然漏。行内那 11 个格子交给
 * `WireRowCells`（并接点那几根要和普通行长得一模一样，一套格子写两遍必有一处漏改）。
 *
 * 三条录入约束在这里就挡住，不留给事后校核：
 * 1. **端点只能从「已用」孔里选** —— 不给自由文本（自由文本就是「写错孔号」）。
 * 2. 线号可以空着，**保存时后端按最大值分配**（人不用记到第几号了）。
 * 3. **填了长度就必须写来源**：实测 / 计算 / 估算。三者可信度差一个量级。
 *
 * 版式：顶上一条统计带（根数 / 合计毫米 / 最长 / 缺什么），下面一条工具条，
 * 再下面是表。并接点那几根**单列成一段**：它们是「线从哪儿来」的另一种答案。
 *
 * **只渲染看得见的那几十行**（行窗口化）：一屏放不下 195 行，而一行里有 10 个控件
 * （`el-input` + `el-select-v2`），195 行就是 2000 个控件实例 —— 进这一页要现挂 2000 次，
 * 那几秒全花在这儿。行高等高（30px，见下方样式），按滚动位置切片，上下用空行撑住总高。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import type {
  SpliceRow,
  TreeDoc,
  WireGroupRow,
  WireHistoryRow,
  WireRow,
  WireStatsRow
} from '../../api/harness'
import { uiExtraGet, uiExtraSet } from '../../api/uiExtra'
import type { EndpointGroup, EndpointOption, WireRowIssue } from '../../ui/harnessWire'
import { endpointTree, isExternalEndpoint, visibleRange } from '../../ui/harnessWire'
import {
  applyWireLength,
  buildWireLengthContext,
  canApplyWireLength,
  DEFAULT_WIRE_LENGTH_ALLOWANCE_MM,
  estimateWireLength,
  isWireLengthStale,
  normalizeAllowanceMm,
  type WireLengthEstimate
} from '../../ui/harnessWireLength'
import { confirmAction } from '../../ui/feedback'
import DraftInput from '../common/DraftInput.vue'
import WireRowCells from './WireRowCells.vue'

/** 一行的固定高度：td 里控件 24 + 上下内边距、1px 线（样式里 `box-sizing: border-box; height: 30px` 钉死）。 */
const ROW_H = 30
/** 视口上下各多渲染几行：快速滚动时不至于看见空白。 */
const OVERSCAN = 8

const props = defineProps<{
  rows: WireRow[]
  /** 本束的并接点：导线端点可以从里面选。 */
  splices: SpliceRow[]
  groups: EndpointGroup[]
  /** 本束的线组（导线只能从里面选，不给手填 —— 手填必错）。 */
  wireGroups: WireGroupRow[]
  options: EndpointOption[]
  history: WireHistoryRow[]
  issues: string[]
  /** 每一根线的问题清单（按行下标），把问题钉到具体那根线/那一格。 */
  rowIssues?: WireRowIssue[][]
  stats: WireStatsRow
  busy?: boolean
  /** 有未保存的改动。 */
  dirty?: boolean
  canUndo: boolean
  canRedo: boolean
  /** 跨页跳转要定位的导线 id（原理图 / 历史问题点「去导线修改」时传入）。 */
  focusWireId?: string
  /** 同一条导线再次跳过来也要重新定位：父每次导航 +1。 */
  focusKey?: number
  /** 当前线束的走向树：有它才算得出「走向路径 + 余量」的建议长度。 */
  tree?: TreeDoc | null
}>()

const emit = defineEmits<{
  (e: 'dirty'): void
  (e: 'checkpoint'): void
  (e: 'add'): void
  (e: 'remove', index: number): void
  (e: 'save'): void
  (e: 'undo'): void
  (e: 'redo'): void
  (e: 'restore', stamp: string): void
  /** 「去线组」：线组已经是独立分区，这里只负责跳过去。 */
  (e: 'groups'): void
  /** 「去并接点」：同上。 */
  (e: 'splices'): void
}>()

/** 有的接插件一个「已用」孔都没有 —— 那是导线还填不下去，不是表格的错。 */
const hasEndpoint = computed(() => props.options.length > 0)
const badCount = computed(() => props.issues.length)

/** 删一根导线前先确认：表格是草稿，但一次删掉整行仍然不该只靠一次误点。 */
async function removeAt(index: number): Promise<void> {
  const row = props.rows[index]
  if (!row) return
  const name = (row.no ?? '').trim() || `第 ${index + 1} 根导线`
  const ok = await confirmAction(`删除导线「${name}」？`, {
    title: '删除导线',
    danger: true,
    confirmText: '删除'
  })
  if (ok) emit('remove', index)
}

/** 合计毫米数：只加填了长度的（缺长度的已经在统计带上单列，不混进去假算）。 */
const totalLength = computed(() => {
  const sum = props.rows.reduce((acc, wire) => acc + (wire.lengthMm ?? 0), 0)
  return sum > 0 ? String(Math.round(sum)) : ''
})

/** 最长的一根：下料时先看它，太长了就是走向没量对。 */
const longest = computed(() =>
  props.rows.reduce((max, wire) => Math.max(max, wire.lengthMm ?? 0), 0)
)

/**
 * 端点是不是并接点。
 *
 * 必须容错：老数据 / 后端漏字段时 `fromNode` 是 `undefined`，一个 `.trim()` 打在它上面
 * 就会把这个页面整个打崩（日志里那条 `Cannot read properties of undefined (reading 'trim')`
 * 就是这里，报在 `Array.filter` 里）。一行数据不完整，不该带走整张表。
 */
function spliceEnd(value: string | undefined): string {
  return (value ?? '').trim()
}

/**
 * 这一根线有没有端点落在并接点上。
 *
 * **只是给行加个记号，不再把整根线搬走。** 以前是把「一端是并接点」的线从主表里
 * 抽出来、放到表格最下面另起一段（`◇ 并接点 …`）—— 于是人在导线表里找不到那几根线，
 * 要滚到最底部才看见，第一反应是「我的导线跑到并接点页去了」。
 *
 * 一根线就是一个端点给孔、另一个端点给并接点，它仍然是一根导线，必须留在导线表里。
 * 并接点该显示什么，是「并接点」那一页的事。
 */
function onSpliceEnd(wire: WireRow): boolean {
  // 搭铁点 / 器件端口 / 保险丝端子也存左 fromNode/toNode 上（带前缀），
  // 但它们不是并接点，不能打并接点记号、也不能算进并接点行数。
  return [wire.fromNode, wire.toNode].some((value) => {
    const node = spliceEnd(value)
    return node !== '' && !isExternalEndpoint(node)
  })
}
/**
 * 端点选择的二级菜单：**先选接插件，再选孔**。在这里算一次、整表共用。
 *
 * 以前每行 `v-for` 一遍 `<el-option>`：195 行 × 2 个下拉 × 216 个选项 = 8 万多个节点，
 * 一进这一页就要现挂一遍，界面卡好几秒；换成虚拟列表之后不卡了，但**浏览**仍然难受 ——
 * 两百多条平铺在一个下拉里，找一个孔要滚很久，滚的时候还看不出那是哪一台的孔。
 * 分两级：第一列只放接插件（十几二十台，带孔数），点开才出第二列的几个孔。
 * 选项仍然是同一份数据，整表共用一份。
 */
const endpointTreeOptions = computed(() => endpointTree(props.groups))

/** 有多少根线的端点落在并接点上：只用来在统计带上说一句，不再把行搬走。 */
const spliceRowsCount = computed(() => props.rows.filter(onSpliceEnd).length)

/** 表格要画的东西：就是**全部导线**，一根不落，按表里的顺序。 */
type RowItem = { wire: WireRow; index: number; join: boolean; issues: WireRowIssue[] }

const items = computed<RowItem[]>(() =>
  props.rows.map((wire, index) => ({
    wire,
    index,
    join: onSpliceEnd(wire),
    issues: props.rowIssues?.[index] ?? []
  }))
)

// ─── 走向长度建议：整表共用一份走向索引，每根线各自算路径 ──────────────────
const ALLOWANCE_KEY = 'wireLengthAllowanceMm'
const allowanceMm = ref(DEFAULT_WIRE_LENGTH_ALLOWANCE_MM)
const allowanceText = computed(() => String(allowanceMm.value))
const lengthContext = computed(() =>
  buildWireLengthContext(props.tree ?? null, props.rows, props.splices)
)
const lengthEstimates = computed<WireLengthEstimate[]>(() =>
  props.rows.map((wire) => estimateWireLength(wire, lengthContext.value, allowanceMm.value))
)
const staleCount = computed(() =>
  props.rows.reduce(
    (count, wire, index) => count + (isWireLengthStale(wire, lengthEstimates.value[index]) ? 1 : 0),
    0
  )
)
const actionableCount = computed(() =>
  props.rows.reduce(
    (count, wire, index) =>
      count + (canApplyWireLength(wire, lengthEstimates.value[index]) ? 1 : 0),
    0
  )
)

function persistAllowance(): void {
  try {
    void uiExtraSet(ALLOWANCE_KEY, allowanceMm.value).catch(() => undefined)
  } catch {
    // 界面偏好读不到不影响当下计算
  }
}

async function loadAllowance(): Promise<void> {
  try {
    const saved = await uiExtraGet<number>(ALLOWANCE_KEY)
    if (typeof saved === 'number') allowanceMm.value = normalizeAllowanceMm(saved)
  } catch {
    // 没有旧配置 / 纯前端测试环境读不到时，保留默认值 0
  }
}

/** 余量输入：非负整数毫米；输入非法时先不覆盖原值，失焦后 DraftInput 会回显规范值。 */
function onAllowance(value: string): void {
  const raw = String(value ?? '').trim()
  if (raw === '') {
    allowanceMm.value = 0
    persistAllowance()
    return
  }
  const num = Number(raw)
  if (!Number.isFinite(num) || num < 0) return
  const next = normalizeAllowanceMm(num)
  if (next === allowanceMm.value) return
  allowanceMm.value = next
  persistAllowance()
}

/**
 * 批量按走向填入 / 重算：只动「空白未填」和「来源=计算」的行；
 * 实测 / 估算 / 手填但没标来源的行保持不动。
 */
function applyAllEstimates(): void {
  const jobs = props.rows
    .map((wire, index) => ({ wire, estimate: lengthEstimates.value[index] }))
    .filter((job) => canApplyWireLength(job.wire, job.estimate))
  if (jobs.length === 0) return
  emit('checkpoint')
  let changed = false
  for (const job of jobs) {
    if (applyWireLength(job.wire, job.estimate)) changed = true
  }
  if (changed) emit('dirty')
}

const scroller = ref<HTMLElement | null>(null)
const scrollTop = ref(0)
/** 视口高度（px）。量不到（例如没有布局的测试环境）就按一屏 420 估。 */
const viewHeight = ref(420)

function onScroll(): void {
  const el = scroller.value
  if (el) scrollTop.value = el.scrollTop
}

let resizeObserver: ResizeObserver | null = null

async function focusRequestedWire(): Promise<void> {
  const id = (props.focusWireId ?? '').trim()
  if (!id) return
  await nextTick()
  const el = scroller.value
  if (!el) return
  const index = props.rows.findIndex((wire) => wire.id === id)
  if (index < 0) return
  const height = el.clientHeight || viewHeight.value || 420
  el.scrollTop = Math.max(0, index * ROW_H - height / 2 + ROW_H / 2)
  onScroll()
}

onMounted(() => {
  void loadAllowance()
  const el = scroller.value
  if (el) {
    viewHeight.value = el.clientHeight || 420
    el.addEventListener('scroll', onScroll, { passive: true })
  }
  if (typeof ResizeObserver !== 'undefined' && el) {
    resizeObserver = new ResizeObserver(() => {
      viewHeight.value = el.clientHeight || 420
    })
    resizeObserver.observe(el)
  }
  void focusRequestedWire()
})

// 定位目标导线：行窗口化只渲染视口附近，先把它滚到视口中间再高亮。
watch(
  [() => props.focusWireId, () => props.focusKey, () => props.rows],
  () => {
    void focusRequestedWire()
  },
  { immediate: true, flush: 'post' }
)

onBeforeUnmount(() => {
  scroller.value?.removeEventListener('scroll', onScroll)
  resizeObserver?.disconnect()
  resizeObserver = null
})

/** 加了一行就滚到底：新行在最末尾，看不见就等于没加上。 */
watch(
  () => props.rows.length,
  (now, before) => {
    // `before === 0` 是首次读盘：不要一打开就滚到最底，否则长表看不到第一行，也会压过跨页定位。
    if (now <= before || before === 0) return
    nextTick(() => {
      const el = scroller.value
      if (el) el.scrollTop = el.scrollHeight
      onScroll()
    })
  }
)

const totalHeight = computed(() => items.value.length * ROW_H)
const range = computed(() =>
  visibleRange(items.value.length, scrollTop.value, viewHeight.value, ROW_H, OVERSCAN)
)
const visibleRows = computed(() =>
  items.value.slice(range.value.first, range.value.first + range.value.count)
)
/** 上面垫的空行高度：被切掉的那些行合起来多高。 */
const padTop = computed(() => range.value.first * ROW_H)
/** 下面垫的空行高度：剩下没渲染的行合起来多高。 */
const padBottom = computed(() =>
  Math.max(0, totalHeight.value - padTop.value - visibleRows.value.length * ROW_H)
)

function rowKey(item: RowItem): string {
  return item.wire.id || `new-${item.index}`
}

function stampText(item: WireHistoryRow): string {
  return `${item.at || item.stamp} · ${item.rows} 根`
}
</script>

<template>
  <div class="wire-table">
    <div class="statbar">
      <span class="s"><b>{{ stats.total }}</b> 根</span>
      <span v-if="totalLength" class="s">合计 <b>{{ totalLength }}</b> mm</span>
      <span v-if="longest" class="s">最长 <b>{{ longest }}</b> mm</span>
      <span class="s" :class="{ bad: stats.noWire > 0 }" title="有导线没填截面积（mm²），会挡住保存">
        缺线径 <b>{{ stats.noWire }}</b>
      </span>
      <span class="s" :class="{ warn: stats.noLength > 0 }" title="有导线没填长度（mm）；不挡保存，但下料算不了">
        缺长度 <b>{{ stats.noLength }}</b>
      </span>
      <span
        class="s"
        :class="{ bad: stats.duplicateNo > 0 }"
        title="两根及以上导线用了同一个线号；会挡住保存"
      >
        线号重复 <b>{{ stats.duplicateNo }}</b>
      </span>
      <span
        class="s"
        :class="{ bad: stats.dangling > 0 }"
        title="导线的起点或终点指向不存在的接插件孔位或并接点；会挡住保存"
      >
        端点失效 <b>{{ stats.dangling }}</b>
      </span>
      <span
        class="s"
        :class="{ warn: stats.noLengthSrc > 0 }"
        title="填了长度却没选来源（实测 / 计算 / 估算）"
      >
        有长度没来源 <b>{{ stats.noLengthSrc }}</b>
      </span>
      <!-- 端点落在并接点上的行就在表里（带 ◇），这里只报个数，点一下去并接点页 -->
      <span
        v-if="spliceRowsCount"
        class="s link"
        title="这些线的一端接在并接点上（行首带 ◇）。点这里去并接点页"
        @click="emit('splices')"
      >
        接在并接点 <b>{{ spliceRowsCount }}</b> 根
      </span>
      <span
        v-if="staleCount"
        class="s warn"
        title="来源为「计算」的导线长度与当前走向算出的建议值不一致；不会自动改，点工具条「按走向重算」"
      >
        走向已过期 <b>{{ staleCount }}</b>
      </span>
      <span class="fill" />
      <span class="s" :class="{ warn: dirty }">{{ dirty ? '改动未保存' : '与磁盘一致' }}</span>
    </div>

    <div class="pane-bar">
      <div class="ctx">导线表 · 保存单位是整张表</div>
      <div class="ops">
        <el-button size="small" text :disabled="!canUndo" @click="emit('undo')">撤销</el-button>
        <el-button size="small" text :disabled="!canRedo" @click="emit('redo')">重做</el-button>
        <span class="sep">|</span>
        <el-dropdown
          trigger="click"
          :disabled="!history.length"
          @command="(stamp: string | number | object) => emit('restore', String(stamp))"
        >
          <el-button size="small" :disabled="!history.length">
            历史{{ history.length ? `（${history.length}）` : '' }}
          </el-button>
          <template #dropdown>
            <el-dropdown-menu>
              <el-dropdown-item v-for="item in history" :key="item.stamp" :command="item.stamp">
                {{ stampText(item) }}
              </el-dropdown-item>
            </el-dropdown-menu>
          </template>
        </el-dropdown>
        <el-button size="small" @click="emit('groups')">
          线组{{ wireGroups.length ? `（${wireGroups.length}）` : '' }}
        </el-button>
        <!-- 并接点：这里只跳分区。它自己那页要显示「进几根 / 出几根 / 哪几根线」，
             塞在工具条的浮层里根本看不全 —— 以前那一版只有一串名字。 -->
        <el-button size="small" @click="emit('splices')">
          并接点{{ splices.length ? `（${splices.length}）` : '' }}
        </el-button>
        <span
          class="len-allow"
          title="按走向计算时，每根导线在路径理论长之外统一加上的两端余量（压接、剥线、弯曲、包扎、维修预留）；不改走向段长"
        >
          <span class="len-allow-label">余量</span>
          <DraftInput
            class="len-allow-input"
            :model-value="allowanceText"
            size="small"
            @update:model-value="onAllowance"
          />
          <span class="len-allow-unit">mm</span>
        </span>
        <el-button
          size="small"
          :disabled="actionableCount === 0"
          :title="actionableCount === 0
            ? '没有可填入的行（实测 / 估算 / 手填未标来源 / 算不出路径的都不动）'
            : '只更新空白长度和来源为「计算」的行，不覆盖实测 / 估算'"
          @click="applyAllEstimates"
        >
          {{ staleCount ? `按走向重算（${staleCount}）` : '按走向填入' }}
        </el-button>
        <el-button size="small" @click="emit('add')">加一行</el-button>
        <el-button size="small" type="primary" :loading="busy" @click="emit('save')">
          保存导线
        </el-button>
      </div>
    </div>

    <p v-if="badCount" class="issue" :title="issues.join('\n')">
      {{ issues[0] }}<span v-if="badCount > 1">（还有 {{ badCount - 1 }} 条，悬停看全部）</span>
    </p>
    <p v-else-if="!hasEndpoint" class="issue muted">
      还没有「已用」孔：先到「接插件 / 孔位」把孔位标成「已用」并填上端子代号，导线才有地方落。
    </p>

    <div ref="scroller" class="wire-scroll">
      <table class="grid">
        <colgroup>
          <col class="c-no" /><col class="c-end" /><col class="c-end" /><col class="c-num2" />
          <col class="c-color" /><col class="c-c2" /><col class="c-num2" /><col class="c-src" />
          <col class="c-length-est" /><col class="c-group" /><col class="c-remark" /><col class="c-flag" /><col class="c-del" />
        </colgroup>
        <thead>
          <tr>
            <th>线号</th>
            <th>起点</th>
            <th>终点</th>
            <th class="num">线径</th>
            <th>颜色</th>
            <th>条色</th>
            <th class="num">长度 mm</th>
            <th>长度来源</th>
            <th>走向建议</th>
            <th>线组</th>
            <th class="c-remark">备注</th>
            <th class="c-flag">问题</th>
            <th />
          </tr>
        </thead>
        <tbody>
          <!-- 被切掉的上面那截：用一条撑高的空行顶住，滚动条总高才和「全画出来」一样 -->
          <tr v-if="padTop > 0" class="pad">
            <td colspan="13" :style="{ height: padTop + 'px' }" />
          </tr>

          <!-- 全部导线都在这一张表里，一根不落。端点落在并接点上的那几行左边带个 ◇，
               它们仍然是导线（一端孔、一端并接点），不该被搬到别处去 -->
          <WireRowCells
            v-for="item in visibleRows"
            :key="rowKey(item)"
            :class="{ join: item.join, focus: item.wire.id === focusWireId }"
            :wire="item.wire"
            :index="item.index"
            :join="item.join"
            :issues="item.issues"
            :options="options"
            :tree-options="endpointTreeOptions"
            :wire-groups="wireGroups"
            :estimate="lengthEstimates[item.index]"
            @dirty="emit('dirty')"
            @checkpoint="emit('checkpoint')"
            @remove="removeAt($event)"
          />

          <tr v-if="padBottom > 0" class="pad">
            <td colspan="13" :style="{ height: padBottom + 'px' }" />
          </tr>

          <tr v-if="!rows.length">
            <td colspan="13" class="empty">
              还没有导线。点右上「加一行」，端点从已用的孔里选；线号留空，保存时自动编号。
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <div class="wire-foot">
      线号自动发号、删号不复用
      <span class="sep">|</span>
      行首 ◇ = 这根线一端接在并接点上
      <span class="sep">|</span>
      填了长度就必须选来源：实测 / 计算 / 估算差一个量级
      <span class="sep">|</span>
      撤销只活在这次会话里，存过之后才能从「历史」翻回去
    </div>
  </div>
</template>

<style scoped>
.wire-table {
  display: flex;
  flex-direction: column;
  min-height: 0;
  flex: 1;
}

/* 统计带：缺什么就写在最上面，数字永远看得见（不折叠） */
.statbar {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--panel);
  overflow: hidden;
}

.statbar .s {
  font-size: var(--font-size-sm);
  color: var(--muted);
  white-space: nowrap;
}

.statbar .s b {
  font-family: var(--font-mono);
  font-size: var(--font-size-md);
  color: var(--text);
  font-weight: var(--font-weight-semibold);
}

.statbar .s.bad b {
  color: var(--danger);
}

.statbar .s.warn b {
  color: var(--card-title-warn);
}

/* 可点的统计项（「接在并接点 N 根」→ 去并接点页） */
.statbar .s.link {
  cursor: pointer;
  text-decoration: underline dotted var(--sep-text);
  text-underline-offset: 3px;
}

.statbar .s.link:hover {
  color: var(--accent);
}

/* Android 窄屏：统计项与工具栏允许换行，避免右侧内容被裁掉 */
html.is-android .statbar {
  flex-wrap: wrap;
  gap: 4px 12px;
  padding: 6px 9px;
  overflow: visible;
}

html.is-android .pane-bar {
  height: auto;
  min-height: 40px;
  flex-wrap: wrap;
  gap: 5px 6px;
  padding: 5px 9px;
}

html.is-android .pane-bar .ctx {
  white-space: normal;
}

html.is-android .pane-bar .ops {
  margin-left: 0;
  flex-wrap: wrap;
}

html.is-android .wire-scroll {
  -webkit-overflow-scrolling: touch;
  overscroll-behavior: contain;
}

.fill {
  flex: 1;
}

.pane-bar {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 8px;
  height: 36px;
  padding: 0 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.ctx {
  font-size: var(--font-size-sm);
  color: var(--muted);
  white-space: nowrap;
}

.ops {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 4px;
}

.sep {
  color: var(--sep-text);
}

.issue {
  flex: 0 0 auto;
  margin: 0;
  padding: 6px 12px;
  font-size: var(--font-size-sm);
  color: var(--card-title-warn);
  background: var(--card-bg-warn);
  border-bottom: 1px solid var(--card-bg-warn);
}

.issue.muted {
  color: var(--muted);
  background: var(--sheet-bg);
  border-bottom-color: var(--border);
}

.wire-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.grid {
  width: 100%;
  /* 13 列固定宽合计约 1346px：窄屏由 .wire-scroll 横向滚动，否则列会被压扁 */
  min-width: 1360px;
  border-collapse: separate;
  border-spacing: 0;
  table-layout: fixed;
}

.grid th {
  position: sticky;
  top: 0;
  z-index: 2;
  height: 28px;
  padding: 0 8px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  color: var(--muted);
  text-align: left;
  white-space: nowrap;
}

.grid th.num {
  text-align: right;
}

/* 行是子组件（`WireRowCells`）画的，td 的样式在它自己的 scoped 里 */
.grid :deep(tr.wire-row:hover td) {
  background: var(--row-hover);
}

/* 控件默认无框：这张表九成时间是读的 */
.grid :deep(.el-input__wrapper),
.grid :deep(.el-select__wrapper) {
  min-height: 24px;
  padding: 0 5px;
  background: transparent;
  box-shadow: none;
}

.grid :deep(.el-input__wrapper:hover),
.grid :deep(.el-select__wrapper:hover) {
  background: var(--row-hover);
}

.grid :deep(.el-input__wrapper.is-focus),
.grid :deep(.el-select__wrapper.is-focused) {
  background: var(--panel);
  box-shadow: 0 0 0 1px var(--accent) inset;
}

.c-no {
  width: 80px;
}

.c-end {
  /* 起点/终点是「接插件 · 孔 信号名」的下拉；窄了信号名只剩半截，
     全名靠单元格的 title 兜底 */
  width: 170px;
}

.c-num2 {
  width: 62px;
}

.c-color {
  width: 150px;
}

.c-c2 {
  width: 130px;
}

.c-src {
  width: 68px;
}

.c-length-est {
  width: 150px;
}

.len-allow {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  margin: 0 2px;
  font-size: var(--font-size-xs);
  color: var(--muted);
  white-space: nowrap;
}

.len-allow-input {
  width: 52px;
}

.len-allow-input :deep(.el-input__wrapper) {
  padding: 1px 6px;
}

.len-allow-unit {
  color: var(--hint-text);
}

.c-group {
  /* 选中值显示的是「组号 种类」（如 `HX-01 绞线`），68px 会被截成半截 */
  width: 118px;
}

.c-remark {
  width: auto;
  min-width: 120px;
}

.c-flag {
  width: 40px;
}

.c-del {
  width: 26px;
}

/* 上下垫高的空行：只占高，不画东西 */
tr.pad td {
  padding: 0;
  border: 0;
  line-height: 0;
}

/* 端点落在并接点上的行：线号前面一个 ◇，左边一道蓝杠。
   它们就在表里原来的位置 —— 只是让人知道「这根的终点不是孔，是 J1」。
   ◇ 绝对定位、不占输入框宽度：以前是行内字符，把线号挤成省略号了。 */
.grid :deep(tr.wire-row.join td:first-child) {
  position: relative;
  box-shadow: inset 2px 0 0 var(--selection);
  padding-left: 15px;
}

.grid :deep(tr.wire-row.join td.c-no)::before {
  content: '◇';
  position: absolute;
  left: 4px;
  top: 50%;
  transform: translateY(-50%);
  margin: 0;
  font-size: 9px;
  line-height: 1;
  color: var(--accent);
}

/* 从图纸 / 反查跳过来定位到的那一根线：整行浅强调底 + 左侧强调条 */
.grid :deep(tr.wire-row.focus td) {
  background: var(--color-accent-soft);
}

.grid :deep(tr.wire-row.focus td:first-child) {
  box-shadow: inset 2px 0 0 var(--accent);
}

.empty {
  height: auto;
  padding: 18px;
  text-align: center;
  color: var(--muted);
  font-size: var(--font-size-sm);
}

.wire-foot {
  flex: 0 0 auto;
  padding: 6px 12px;
  border-top: 1px solid var(--border);
  background: var(--toolbar-bg);
  font-size: var(--font-size-sm);
  color: var(--hint-text);
}

.close {
  color: var(--hint-text);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.close:hover {
  color: var(--danger);
}
</style>
