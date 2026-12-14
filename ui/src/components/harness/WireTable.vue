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
 * 版式：顶上一条统计带（根数 / 合计米 / 最长 / 缺什么），下面一条工具条，
 * 再下面是表。并接点那几根**单列成一段**：它们是「线从哪儿来」的另一种答案。
 *
 * **只渲染看得见的那几十行**（行窗口化）：一屏放不下 195 行，而一行里有 10 个控件
 * （`el-input` + `el-select-v2`），195 行就是 2000 个控件实例 —— 进这一页要现挂 2000 次，
 * 那几秒全花在这儿。行高等高（30px，见下方样式），按滚动位置切片，上下用空行撑住总高。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import type {
  SpliceRow,
  WireGroupRow,
  WireHistoryRow,
  WireRow,
  WireStatsRow
} from '../../api/harness'
import type { EndpointGroup, EndpointOption } from '../../ui/harnessWire'
import { visibleRange } from '../../ui/harnessWire'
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
  stats: WireStatsRow
  busy?: boolean
  /** 有未保存的改动。 */
  dirty?: boolean
  canUndo: boolean
  canRedo: boolean
}>()

const emit = defineEmits<{
  (e: 'dirty'): void
  (e: 'checkpoint'): void
  (e: 'add'): void
  (e: 'remove', index: number): void
  (e: 'add-splice'): void
  (e: 'remove-splice', index: number): void
  (e: 'save'): void
  (e: 'undo'): void
  (e: 'redo'): void
  (e: 'restore', stamp: string): void
  (e: 'groups'): void
}>()

/** 有的接插件一个「已用」孔都没有 —— 那是导线还填不下去，不是表格的错。 */
const hasEndpoint = computed(() => props.options.length > 0)
const badCount = computed(() => props.issues.length)

/** 合计米数：只加填了长度的（缺长度的已经在统计带上单列，不混进去假算）。 */
const meters = computed(() => {
  const sum = props.rows.reduce((acc, wire) => acc + (wire.lengthMm ?? 0), 0)
  return sum > 0 ? (sum / 1000).toFixed(2) : ''
})

/** 最长的一根：下料时先看它，太长了就是走向没量对。 */
const longest = computed(() =>
  props.rows.reduce((max, wire) => Math.max(max, wire.lengthMm ?? 0), 0)
)

/** 并接点的图上标号（端点上只存 id）。 */
function spliceName(id: string): string {
  const hit = props.splices.find((row) => row.id === id)
  return hit?.name?.trim() || '（未起名）'
}

/** 带行号的视图：并接点那几根要单独排在后面，但删的时候得按原下标删。 */
const indexed = computed(() => props.rows.map((wire, index) => ({ wire, index })))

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

const plainRows = computed(() =>
  indexed.value.filter(({ wire }) => !spliceEnd(wire.fromNode) && !spliceEnd(wire.toNode))
)
const spliceRows = computed(() =>
  indexed.value.filter(({ wire }) => spliceEnd(wire.fromNode) || spliceEnd(wire.toNode))
)
/**
 * 端点下拉的选项：**在这里算一次、整表共用**。
 *
 * 以前是每行自己 `v-for` 一遍 `<el-option>`：195 行 × 2 个下拉 × 216 个选项 = 8 万多个节点，
 * 一进这一页就要现挂一遍，界面卡好几秒。选项本身是同一份数据，没有理由每行复制一份。
 * 下拉换成 `el-select-v2`（虚拟列表）之后，渲染量和行数脱钩。
 */
const endpointSelectOptions = computed(() =>
  props.groups.map((group) => ({
    label: group.label,
    options: group.options.map((option) => ({ value: option.value, label: option.label }))
  }))
)

/** 这一段里各并接点汇入几根：`466 × 3、J2 × 2`。 */
const spliceSummary = computed(() => {
  const counts = new Map<string, number>()
  for (const { wire } of spliceRows.value) {
    for (const id of [spliceEnd(wire.fromNode), spliceEnd(wire.toNode)]) {
      if (id) counts.set(id, (counts.get(id) ?? 0) + 1)
    }
  }
  return [...counts.entries()].map(([id, n]) => `${spliceName(id)} × ${n}`).join('、')
})

/**
 * 表格要画的东西，拍平成一条列表：普通行 → （并接点小标题）→ 并接点行。
 * 窗口化按「第几条」切片，所以小标题也得占一格（它也是一行，也是 30px 高）。
 */
type RowItem =
  | { kind: 'group'; text: string }
  | { kind: 'wire'; wire: WireRow; index: number; join: boolean }

const items = computed<RowItem[]>(() => {
  const list: RowItem[] = plainRows.value.map(({ wire, index }) => ({
    kind: 'wire',
    wire,
    index,
    join: false
  }))
  if (spliceRows.value.length) {
    list.push({ kind: 'group', text: spliceSummary.value })
    for (const { wire, index } of spliceRows.value) {
      list.push({ kind: 'wire', wire, index, join: true })
    }
  }
  return list
})

const scroller = ref<HTMLElement | null>(null)
const scrollTop = ref(0)
/** 视口高度（px）。量不到（例如没有布局的测试环境）就按一屏 420 估。 */
const viewHeight = ref(420)

function onScroll(): void {
  const el = scroller.value
  if (el) scrollTop.value = el.scrollTop
}

let resizeObserver: ResizeObserver | null = null

onMounted(() => {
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
})

onBeforeUnmount(() => {
  scroller.value?.removeEventListener('scroll', onScroll)
  resizeObserver?.disconnect()
  resizeObserver = null
})

/** 加了一行就滚到底：新行在最末尾，看不见就等于没加上。 */
watch(
  () => props.rows.length,
  (now, before) => {
    if (now <= before) return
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
  return item.kind === 'group' ? 'group' : item.wire.id || `new-${item.index}`
}

/** 并接点改名：图上标的就是这串字，改了图就变。 */
function onSpliceName(row: SpliceRow, text: string): void {
  row.name = String(text ?? '')
  emit('dirty')
}

function stampText(item: WireHistoryRow): string {
  return `${item.at || item.stamp} · ${item.rows} 根`
}
</script>

<template>
  <div class="wire-table">
    <div class="statbar">
      <span class="s"><b>{{ stats.total }}</b> 根</span>
      <span v-if="meters" class="s">合计 <b>{{ meters }}</b> m</span>
      <span v-if="longest" class="s">最长 <b>{{ longest }}</b> mm</span>
      <span class="s" :class="{ bad: stats.noWire > 0 }">缺线径 <b>{{ stats.noWire }}</b></span>
      <span class="s" :class="{ warn: stats.noLength > 0 }">缺长度 <b>{{ stats.noLength }}</b></span>
      <span class="s" :class="{ bad: stats.duplicateNo > 0 }">
        线号重复 <b>{{ stats.duplicateNo }}</b>
      </span>
      <span class="s" :class="{ bad: stats.dangling > 0 }">
        端点失效 <b>{{ stats.dangling }}</b>
      </span>
      <span class="s" :class="{ warn: stats.noLengthSrc > 0 }">
        有长度没来源 <b>{{ stats.noLengthSrc }}</b>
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
        <el-popover trigger="click" :width="280" placement="bottom-end">
          <template #reference>
            <el-button size="small">
              并接点{{ splices.length ? `（${splices.length}）` : '' }}
            </el-button>
          </template>
          <div class="splice-box">
            <p class="splice-tip">
              几根线在这里是通的（图上画成一枚圆点）。端点选「并接点」就接到这儿。
            </p>
            <div
              v-for="(row, index) in splices"
              :key="row.id || `new-splice-${index}`"
              class="splice-row"
            >
              <el-input
                :model-value="row.name"
                size="small"
                placeholder="466"
                @focus="emit('checkpoint')"
                @update:model-value="(value: string) => onSpliceName(row, value)"
              />
              <span class="close" title="删掉这个并接点" @click="emit('remove-splice', index)">✕</span>
            </div>
            <p v-if="!splices.length" class="splice-empty">还没有并接点</p>
            <el-button size="small" link type="primary" @click="emit('add-splice')">
              加一个
            </el-button>
            <p class="splice-tip">改完点「保存导线」—— 并接点和导线一起存。</p>
          </div>
        </el-popover>
        <el-button size="small" @click="emit('add')">加一行</el-button>
        <el-button size="small" type="primary" :loading="busy" @click="emit('save')">
          保存导线
        </el-button>
      </div>
    </div>

    <p v-if="badCount" class="issue">
      {{ issues[0] }}<span v-if="badCount > 1">（还有 {{ badCount - 1 }} 条）</span>
    </p>
    <p v-else-if="!hasEndpoint" class="issue muted">
      还没有「已用」孔：先到「接插件 / 孔位」把孔位标成「已用」并填上信号名，导线才有地方落。
    </p>

    <div ref="scroller" class="wire-scroll">
      <table class="grid">
        <colgroup>
          <col class="c-no" /><col class="c-end" /><col class="c-end" /><col class="c-num2" />
          <col class="c-color" /><col class="c-c2" /><col class="c-num2" /><col class="c-src" />
          <col class="c-group" /><col class="c-remark" /><col class="c-del" />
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
            <th>线组</th>
            <th>备注</th>
            <th />
          </tr>
        </thead>
        <tbody>
          <!-- 被切掉的上面那截：用一条撑高的空行顶住，滚动条总高才和「全画出来」一样 -->
          <tr v-if="padTop > 0" class="pad">
            <td colspan="11" :style="{ height: padTop + 'px' }" />
          </tr>

          <template v-for="item in visibleRows" :key="rowKey(item)">
            <!-- 并接点那几根单列一段：它们是「线从哪儿来」的另一种答案 -->
            <tr v-if="item.kind === 'group'" class="group-row" :title="item.text">
              <td colspan="11">
                ◇ 并接点 {{ item.text }} —— <span class="warnish">并接点不分方向</span>，
                靠这几根线的线号对图纸
              </td>
            </tr>
            <WireRowCells
              v-else
              :class="{ join: item.join }"
              :wire="item.wire"
              :index="item.index"
              :options="options"
              :select-options="endpointSelectOptions"
              :wire-groups="wireGroups"
              @dirty="emit('dirty')"
              @checkpoint="emit('checkpoint')"
              @remove="emit('remove', $event)"
            />
          </template>

          <tr v-if="padBottom > 0" class="pad">
            <td colspan="11" :style="{ height: padBottom + 'px' }" />
          </tr>

          <tr v-if="!rows.length">
            <td colspan="11" class="empty">
              还没有导线。点右上「加一行」，端点从已用的孔里选；线号留空，保存时自动编号。
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <div class="wire-foot">
      线号自动发号、删号不复用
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
  font-size: 11.5px;
  color: var(--muted);
  white-space: nowrap;
}

.statbar .s b {
  font-family: var(--font-mono);
  font-size: 12.5px;
  color: var(--text);
  font-weight: 600;
}

.statbar .s.bad b {
  color: var(--danger);
}

.statbar .s.warn b {
  color: var(--card-title-warn);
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
  font-size: 12px;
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
  font-size: 11.5px;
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
  font-size: 11px;
  font-weight: 600;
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
  width: 66px;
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
  width: 92px;
}

.c-c2 {
  width: 62px;
}

.c-src {
  width: 68px;
}

.c-group {
  /* 选中值显示的是「组号 种类」（如 `HX-01 绞线`），68px 会被截成半截 */
  width: 118px;
}

.c-remark {
  width: auto;
  min-width: 120px;
}

.c-del {
  width: 26px;
}

/* 并接点那一段：一整行浅底标题，把两类端点分开。
   高度和普通行一样钉死（30px）：窗口化按行高算偏移，这里一变就会错位 */
tr.group-row td {
  box-sizing: border-box;
  height: 30px;
  padding: 0 10px;
  line-height: 28px;
  background: var(--sheet-bg);
  border-bottom: 1px solid var(--border);
  font-size: 11.5px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* 上下垫高的空行：只占高，不画东西 */
tr.pad td {
  padding: 0;
  border: 0;
  line-height: 0;
}

.warnish {
  color: var(--card-title-warn);
}

/* 并接点那几根：左边一道蓝杠，标出「这段是从别处汇过来的」 */
.grid :deep(tr.wire-row.join td:first-child) {
  box-shadow: inset 2px 0 0 var(--selection);
}

.empty {
  height: auto;
  padding: 18px;
  text-align: center;
  color: var(--muted);
  font-size: 12px;
}

.wire-foot {
  flex: 0 0 auto;
  padding: 6px 12px;
  border-top: 1px solid var(--border);
  background: var(--toolbar-bg);
  font-size: 11.5px;
  color: var(--hint-text);
}

.splice-box {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.splice-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.splice-tip {
  margin: 0;
  font-size: 11px;
  color: var(--hint-text);
  line-height: 1.5;
}

.splice-empty {
  margin: 0;
  font-size: 12px;
  color: var(--muted);
}

.close {
  color: var(--hint-text);
  font-size: 11px;
  cursor: pointer;
}

.close:hover {
  color: var(--danger);
}
</style>
