<script setup lang="ts">
/**
 * 现代线束图（端子线物理视图）· 新画板 SVG 图层。
 *
 * 绘制对象全部来自 `buildBoard` 的结构模型，但由公共画板引擎的 SVG 舞台承载：
 * - 主干分束：线宽按断面（束径）变化，分出支路后变细；
 * - 端子线：护套正视图孔位 → 彩色端子引线 → 汇总线 → 吊线 / 斜线 → 主干；
 * - 分支点空心环、并接点实心核 + 外环、二级分支、多主干桥接、未展开分支断口；
 * - 校验 / 走线追踪聚焦：不相干的护套 / 引线 / 束段隐藏或淡显。
 */
import { computed } from 'vue'

import type { Board } from '../../ui/harnessBoard/boardModel'
import { TRUNK_W } from '../../ui/harnessBoard/boardMetrics'
import { paletteFor as paletteFor_board, type BoardPalette } from '../../ui/harnessBoard/boardPalette'
import { runWidthAt } from '../../ui/harnessBoard/boardHit'
import type { PinFocus } from '../../ui/harnessBoard/issueFocus'
import { diagramFocusCuts, traceStrokeOf } from '../../ui/harnessBoard/diagramSvg'
import HarnessDiagramConnector from './HarnessDiagramConnector.vue'
import HarnessDiagramLegend from './HarnessDiagramLegend.vue'

const props = withDefaults(
  defineProps<{
    board: Board
    frame: { x1: number; y1: number; x2: number; y2: number }
    dark?: boolean
    selectedHouseId?: string
    branchFocus?: string
    spliceFocus?: string
    selectedRunId?: string
    checked?: string[]
    flagged?: string[]
    trace?: { focus: PinFocus; color: string; splices: Set<string> }
    linkStyle?: 'elbow' | 'diagonal'
    /** 孔位标注开关：隐藏孔号与端子线旁的文字，只保留孔位、空置标记和线色。 */
    showPinLabels?: boolean
    /** 结构编辑模式：接插件 / 分支点可按住拖动改上级。 */
    editStructure?: boolean
    reparentTargetHouseId?: string
    reparentTargetBranchId?: string
    /** 拖动中的光标位置（图纸世界坐标）。 */
    dragGhost?: { x: number; y: number } | null
  }>(),
  {
    dark: false,
    selectedHouseId: '',
    branchFocus: '',
    spliceFocus: '',
    selectedRunId: '',
    checked: () => [],
    flagged: () => [],
    trace: undefined,
    linkStyle: 'elbow',
    showPinLabels: true,
    editStructure: false,
    reparentTargetHouseId: '',
    reparentTargetBranchId: '',
    dragGhost: null
  }
)

const emit = defineEmits<{
  (e: 'pick-house', id: string): void
  (e: 'pick-pin', id: string, pin: string): void
  (e: 'pick-branch', id: string): void
  (e: 'pick-splice', id: string): void
  (e: 'pick-run', id: string): void
  (e: 'open-fork', segmentId: string): void
  (e: 'house-pointerdown', payload: { id: string; event: PointerEvent }): void
  (e: 'branch-pointerdown', payload: { id: string; event: PointerEvent }): void
  (e: 'house-dblclick', id: string): void
  (e: 'context-house', payload: { id: string; event: MouseEvent }): void
  (e: 'context-branch', payload: { id: string; event: MouseEvent }): void
  (e: 'context-splice', payload: { id: string; event: MouseEvent }): void
  (e: 'context-run', payload: { id: string; event: MouseEvent }): void
}>()

const pal = computed<BoardPalette>(() => paletteFor_board(props.dark))
const focus = computed<PinFocus | undefined>(() => props.trace?.focus)
const cuts = computed(() => diagramFocusCuts(props.board, focus.value))
const hotColor = computed(() => (props.trace ? traceStrokeOf(pal.value, props.trace.color) : pal.value.accent))
const checkedSet = computed(() => new Set(props.checked))
const flaggedSet = computed(() => new Set(props.flagged))
const diagonal = computed(() => props.linkStyle === 'diagonal')

const FONT_MONO = "Consolas, 'Microsoft YaHei', monospace"
const DROP_W = 2
const HOT_LINK_W = Math.max(DROP_W / 2.4, 1.2)
const TRUNK_W_FALLBACK = TRUNK_W

function dimHouse(id: string): boolean {
  return cuts.value.dimHouses.has(id)
}
function hotHouse(id: string): boolean {
  return focus.value?.pins.has(id) ?? false
}
function stemHot(stem: Board['stems'][number]): boolean {
  return props.board.houses.some(
    (house) =>
      !dimHouse(house.id) &&
      house.feed !== null &&
      Math.abs(house.feed.x1 - stem.x1) < 0.5 &&
      Math.abs(house.feed.y1 - stem.y2) < 0.5 &&
      Math.abs(house.baseY - stem.y1) < 0.5
  )
}

const visibleRuns = computed(() => {
  const runs = cuts.value.runs
  return props.board.runs.filter((run) => runs === null || runs.has(run.id))
})
const runHighlighted = computed(() => focus.value !== undefined && cuts.value.runs !== null)

const visibleStems = computed(() => {
  if (diagonal.value) return []
  return props.board.stems.filter((stem) => cuts.value.others || stemHot(stem))
})

const visibleDrops = computed(() =>
  props.board.houses
    .filter((house) => !dimHouse(house.id) && house.drop !== null)
    .map((house) => ({ house, drop: house.drop! }))
)

const footDots = computed(() => {
  const out: { key: string; x: number; y: number; r: number; alpha: number }[] = []
  for (const house of props.board.houses) {
    if (dimHouse(house.id)) continue
    const drop = house.drop
    if (drop === null) continue
    const footX = house.feed === null ? drop.x : house.feed.x1
    const footY = diagonal.value ? house.baseY : drop.y2
    const onTrunk =
      props.board.runs.some((run) => Math.abs(run.y - house.baseY) < 1) ||
      Math.abs(house.baseY - 600) < 1
    const onBranch = onTrunk
      ? props.board.branches.some((item) => Math.abs(item.x - footX) < 1 && Math.abs(item.y - house.baseY) < 1)
      : house.feed === null &&
        props.board.sideBranches.some(
          (item) => Math.abs(item.x - footX) < 1 && Math.abs(item.y - footY) < 1
        )
    if (onBranch) continue
    const r = Math.max(2.2, onTrunk ? runWidthAt(props.board, footX, footY) / 2 + 1.2 : 2.4)
    out.push({ key: `${house.id}:foot`, x: footX, y: footY, r, alpha: dimHouse(house.id) ? 0.12 : 1 })
  }
  return out
})

const dropLabels = computed(() => {
  const out: {
    key: string
    text: string
    transform: string
    anchor: 'middle'
    rotate: number
  }[] = []
  for (const house of props.board.houses) {
    if (dimHouse(house.id)) continue
    const drop = house.drop
    if (drop === null || drop.text === '') continue
    const slant = diagonal.value && house.feed !== null && Math.abs(drop.x - house.feed.x1) > 16
    if (slant) {
      const originX = house.feed!.x1
      const originY = house.baseY
      let angle = Math.atan2(drop.y1 - originY, drop.x - originX)
      if (Math.abs(angle) > Math.PI / 2) angle += Math.PI
      const deg = (angle * 180) / Math.PI
      out.push({
        key: `${house.id}:drop`,
        text: drop.text,
        transform: `translate(${(originX + drop.x) / 2} ${(originY + drop.y1) / 2}) rotate(${deg})`,
        anchor: 'middle',
        rotate: deg
      })
    } else {
      out.push({
        key: `${house.id}:drop`,
        text: drop.text,
        transform: `translate(${drop.x + 5} ${(drop.y1 + drop.y2) / 2}) rotate(-90)`,
        anchor: 'middle',
        rotate: -90
      })
    }
  }
  return out
})

const segmentLabels = computed(() => (cuts.value.others ? props.board.segments.filter((seg) => seg.text !== '') : []))
const visibleSplices = computed(() => props.board.splices.filter((item) => item.placed))
const traceSplices = computed(() => {
  if (cuts.value.others || props.trace === undefined) return []
  return visibleSplices.value.filter((item) => props.trace!.splices.has(item.id))
})
const showOthers = computed(() => cuts.value.others)
const selectedBranchName = computed(() =>
  props.branchFocus ? props.board.branches.find((item) => item.id === props.branchFocus)?.short ?? '' : ''
)

function branchFocusText(item: Board['branches'][number]): string {
  const full = item.name !== '' && item.name !== item.short && !item.name.endsWith(item.short) ? item.name : ''
  const devs = item.devices.length > 4 ? `${item.devices.slice(0, 4).join(' ')} …` : item.devices.join(' ')
  return full !== '' && devs !== '' ? `${full} · ${devs}` : full !== '' ? full : devs
}
function sideBranchStroke(label: string): string {
  return selectedBranchName.value === label ? pal.value.accent : pal.value.ink
}
function sideOwnerId(label: string): string {
  return props.board.branches.find((item) => item.short === label)?.id ?? ''
}
function spliceLabel(item: Board['splices'][number]): string {
  const head = item.name === '' ? item.id : item.name
  return item.incoming + item.outgoing > 0 ? `${head} ${item.incoming}→${item.outgoing}` : head
}
function spliceLabelY(item: Board['splices'][number]): number {
  return item.labelY + 3
}
function legendX(): number {
  return props.frame.x1 + 24
}
function legendY(): number {
  return props.frame.y2 - 24
}
</script>

<template>
  <g class="hd-layer" :class="{ 'hd-editing': editStructure }" data-diagram-layer :style="{ fontFamily: FONT_MONO }">
    <!-- 主干分束（粗细=断面） -->
    <g
      v-for="run in visibleRuns"
      :key="run.id"
      class="hd-run"
      :class="{ selected: selectedRunId === run.id }"
      @click.stop="emit('pick-run', run.id)"
      @contextmenu.stop="emit('context-run', { id: run.id, event: $event })"
    >
      <line
        :x1="run.x1"
        :y1="run.y"
        :x2="run.x2"
        :y2="run.y"
        :stroke="pal.ink"
        :stroke-width="run.width"
        stroke-linecap="butt"
        pointer-events="none"
      />
      <line
        v-if="runHighlighted || selectedRunId === run.id"
        :x1="run.x1"
        :y1="run.y"
        :x2="run.x2"
        :y2="run.y"
        :stroke="runHighlighted ? hotColor : pal.accent"
        :stroke-width="Math.max(run.width / 2.6, 1.4)"
        stroke-linecap="butt"
        pointer-events="none"
      />
      <line
        :x1="run.x1"
        :y1="run.y"
        :x2="run.x2"
        :y2="run.y"
        stroke="transparent"
        stroke-width="14"
        class="hd-hit"
      />
    </g>

    <!-- 无分束数据时退回一条等粗主干 -->
    <line
      v-if="board.runs.length === 0 && board.trunk.x2 > board.trunk.x1"
      :x1="board.trunk.x1"
      :y1="board.trunk.y"
      :x2="board.trunk.x2"
      :y2="board.trunk.y"
      :stroke="pal.ink"
      :stroke-width="TRUNK_W_FALLBACK"
      pointer-events="none"
    />

    <!-- 多主干分叉桥接线 -->
    <line
      v-for="(bridge, idx) in board.bridges ?? []"
      :key="`bridge:${idx}`"
      :x1="bridge.x"
      :y1="bridge.y1"
      :x2="bridge.x"
      :y2="bridge.y2"
      :stroke="pal.ink"
      :stroke-width="TRUNK_W_FALLBACK * 0.72"
      pointer-events="none"
    />

    <!-- 分支点出口竖段（折线画法） -->
    <g v-for="(stem, idx) in visibleStems" :key="`stem:${idx}`" pointer-events="none">
      <line
        :x1="stem.x1"
        :y1="stem.y1"
        :x2="stem.x2"
        :y2="stem.y2"
        :stroke="pal.ink"
        :stroke-width="DROP_W"
      />
      <line
        v-if="!cuts.others"
        :x1="stem.x1"
        :y1="stem.y1"
        :x2="stem.x2"
        :y2="stem.y2"
        :stroke="hotColor"
        :stroke-width="HOT_LINK_W"
      />
    </g>

    <!-- 吊线 / 斜线（接插件到主干） -->
    <g v-for="{ house, drop } in visibleDrops" :key="`drop:${house.id}`" pointer-events="none">
      <template v-if="diagonal && house.feed !== null">
        <line
          :x1="house.feed.x1"
          :y1="house.baseY"
          :x2="drop.x"
          :y2="drop.y1"
          :stroke="pal.ink"
          :stroke-width="DROP_W"
        />
        <line
          v-if="hotHouse(house.id)"
          :x1="house.feed.x1"
          :y1="house.baseY"
          :x2="drop.x"
          :y2="drop.y1"
          :stroke="hotColor"
          :stroke-width="HOT_LINK_W"
        />
      </template>
      <template v-else>
        <line
          v-if="house.feed !== null"
          :x1="house.feed.x1"
          :y1="house.feed.y1"
          :x2="house.feed.x2"
          :y2="house.feed.y2"
          :stroke="pal.ink"
          :stroke-width="DROP_W"
        />
        <line
          :x1="drop.x"
          :y1="drop.y1"
          :x2="drop.x"
          :y2="drop.y2"
          :stroke="pal.ink"
          :stroke-width="DROP_W"
        />
        <template v-if="hotHouse(house.id)">
          <line
            v-if="house.feed !== null"
            :x1="house.feed.x1"
            :y1="house.feed.y1"
            :x2="house.feed.x2"
            :y2="house.feed.y2"
            :stroke="hotColor"
            :stroke-width="HOT_LINK_W"
          />
          <line
            :x1="drop.x"
            :y1="drop.y1"
            :x2="drop.x"
            :y2="drop.y2"
            :stroke="hotColor"
            :stroke-width="HOT_LINK_W"
          />
        </template>
      </template>
    </g>

    <!-- 落点圆头 -->
    <circle
      v-for="dot in footDots"
      :key="dot.key"
      :cx="dot.x"
      :cy="dot.y"
      :r="dot.r"
      :fill="pal.ink"
      :opacity="dot.alpha"
      pointer-events="none"
    />

    <!-- 段长（主干上方） -->
    <text
      v-for="(seg, idx) in segmentLabels"
      :key="`seg:${idx}`"
      :x="seg.x"
      :y="seg.y"
      text-anchor="middle"
      :fill="pal.dimText"
      font-size="9"
      pointer-events="none"
    >{{ seg.text }}</text>

    <!-- 吊线长 -->
    <text
      v-for="label in dropLabels"
      :key="label.key"
      :transform="label.transform"
      x="0"
      :y="label.rotate > -90 && label.rotate < 90 && label.rotate !== 0 ? -3 : 0"
      :text-anchor="label.anchor"
      :fill="pal.dimText"
      font-size="9"
      pointer-events="none"
    >{{ label.text }}</text>

    <!-- 接插件护套 + 端子线 -->
    <HarnessDiagramConnector
      v-for="house in board.houses"
      :key="house.id"
      :house="house"
      :palette="pal"
      :selected="selectedHouseId === house.id"
      :dimmed="dimHouse(house.id)"
      :focus-active="focus !== undefined"
      :hot-pins="focus?.pins.get(house.id) ?? null"
      :trace-color="trace?.color ?? ''"
      :flagged="flaggedSet.has(house.id)"
      :show-pin-labels="showPinLabels"
      :drop-target="reparentTargetHouseId === house.id"
      @pick-house="emit('pick-house', $event)"
      @pick-pin="(id, pin) => emit('pick-pin', id, pin)"
      @house-pointerdown="(id, event) => emit('house-pointerdown', { id, event })"
      @house-dblclick="(id) => emit('house-dblclick', id)"
      @contextmenu.stop="emit('context-house', { id: house.id, event: $event })"
    />

    <!-- 分支点 / 二级分支 / 并接点 / 断口（聚焦时整层不画） -->
    <template v-if="showOthers">
      <g
        v-for="item in board.branches"
        :key="`branch:${item.id}`"
        class="hd-branch"
        :class="{ selected: branchFocus === item.id, 'drop-target': reparentTargetBranchId === item.id }"
        @click.stop="emit('pick-branch', item.id)"
        @pointerdown="emit('branch-pointerdown', { id: item.id, event: $event })"
        @contextmenu.stop="emit('context-branch', { id: item.id, event: $event })"
      >
        <circle
          :cx="item.x"
          :cy="item.y"
          r="4.6"
          :fill="checkedSet.has(item.id) ? pal.ok : pal.sheet"
          :stroke="
            checkedSet.has(item.id)
              ? pal.ok
              : branchFocus === item.id
                ? pal.accent
                : item.level === 'warn'
                  ? pal.danger
                  : item.level === 'info'
                    ? pal.info
                    : pal.ink
          "
          :stroke-width="branchFocus === item.id ? 2.2 : 1.6"
        />
        <text
          :x="item.labelX"
          :y="item.labelY + 8"
          :fill="item.level === 'ok' || checkedSet.has(item.id) ? pal.dimText : pal.ink"
          font-size="9"
        >{{ checkedSet.has(item.id) ? '✓' : '' }}{{ item.short }} {{ item.own }}·{{ item.along }}</text>
        <text
          v-if="item.remark.trim() !== ''"
          :x="item.remarkX"
          :y="item.remarkY + 8"
          :fill="pal.muted"
          font-size="9"
        >{{ item.remark.trim() }}</text>
        <text
          v-if="branchFocus === item.id && branchFocusText(item) !== ''"
          :x="item.x"
          :y="item.y - 9"
          text-anchor="middle"
          :fill="pal.muted"
          font-size="9"
        >{{ branchFocusText(item) }}</text>
        <circle :cx="item.x" :cy="item.y" r="10" fill="transparent" class="hd-hit" />
        <circle
          v-if="reparentTargetBranchId === item.id"
          :cx="item.x"
          :cy="item.y"
          r="14"
          fill="none"
          :stroke="pal.accent"
          stroke-width="2.2"
          stroke-dasharray="5 3"
          pointer-events="none"
        />
      </g>

      <g
        v-for="item in board.sideBranches"
        :key="`side:${item.label}:${item.parent}`"
        class="hd-side-branch"
        @click.stop="sideOwnerId(item.label) && emit('pick-branch', sideOwnerId(item.label))"
      >
        <line
          :x1="item.x"
          :y1="item.fromY"
          :x2="item.x"
          :y2="item.y"
          :stroke="sideBranchStroke(item.label)"
          stroke-width="1.5"
        />
        <line
          v-if="item.dxs.length > 1"
          :x1="item.x + Math.min(...item.dxs)"
          :y1="item.y"
          :x2="item.x + Math.max(...item.dxs)"
          :y2="item.y"
          :stroke="sideBranchStroke(item.label)"
          stroke-width="1.4"
        />
        <circle
          :cx="item.x"
          :cy="item.y"
          r="3.4"
          :fill="pal.sheet"
          :stroke="sideBranchStroke(item.label)"
          :stroke-width="selectedBranchName === item.label ? 2 : 1.5"
        />
        <text
          :x="item.labelX"
          :y="item.labelY + 8"
          :fill="selectedBranchName === item.label ? pal.accent : pal.dimText"
          font-size="9"
        >{{ item.mm === null ? item.label : `${item.label} ${item.mm}` }}</text>
        <text
          v-if="item.remark.trim() !== ''"
          :x="item.remarkX"
          :y="item.remarkY + 8"
          :fill="selectedBranchName === item.label ? pal.accent : pal.muted"
          font-size="9"
        >{{ item.remark.trim() }}</text>
      </g>

      <g
        v-for="item in visibleSplices"
        :key="`splice:${item.id}`"
        class="hd-splice"
        :class="{ selected: spliceFocus === item.id }"
        @click.stop="emit('pick-splice', item.id)"
        @contextmenu.stop="emit('context-splice', { id: item.id, event: $event })"
      >
        <circle
          :cx="item.x"
          :cy="item.y"
          :r="spliceFocus === item.id ? 5.4 : 4.6"
          fill="none"
          :stroke="spliceFocus === item.id ? pal.accent : pal.splice"
          :stroke-width="spliceFocus === item.id ? 2 : 1.7"
        />
        <circle
          :cx="item.x"
          :cy="item.y"
          :r="spliceFocus === item.id ? 2.5 : 2.1"
          :fill="spliceFocus === item.id ? pal.accent : pal.splice"
        />
        <text
          :x="item.x + 6"
          :y="spliceLabelY(item)"
          :fill="spliceFocus === item.id ? pal.accent : pal.splice"
          font-size="9"
        >{{ spliceLabel(item) }}</text>
        <circle :cx="item.x" :cy="item.y" r="10" fill="transparent" class="hd-hit" />
      </g>

      <g
        v-for="(item, idx) in board.forks"
        :key="`fork:${idx}`"
        class="hd-fork"
        @click.stop="item.segments[0] && emit('open-fork', item.segments[0])"
      >
        <line
          :x1="item.x + 1"
          :y1="item.y - 4"
          :x2="item.x + 20"
          :y2="item.y - 30"
          :stroke="pal.info"
          stroke-width="1.3"
          stroke-dasharray="4 3.5"
        />
        <circle :cx="item.x + 20" :cy="item.y - 30" r="3.2" :fill="pal.sheet" :stroke="pal.info" stroke-width="1.3" />
        <text :x="item.x + 27" :y="item.y - 27" :fill="pal.info" font-size="9">{{ item.label }}</text>
      </g>
    </template>

    <!-- 走线追踪：沿线端点的并接点 -->
    <g v-else-if="traceSplices.length > 0">
      <g v-for="item in traceSplices" :key="`trace-splice:${item.id}`" pointer-events="none">
        <circle :cx="item.x" :cy="item.y" r="4.4" :fill="hotColor" />
        <circle :cx="item.x" :cy="item.y" r="6.4" fill="none" :stroke="hotColor" stroke-width="1.4" opacity="0.35" />
        <text :x="item.x + 7" :y="spliceLabelY(item)" :fill="hotColor" font-size="9">{{ spliceLabel(item) }}</text>
      </g>
    </g>

    <!-- 结构编辑：拖动改上级时的光标提示 -->
    <g v-if="dragGhost" class="hd-drag-ghost" pointer-events="none">
      <circle
        :cx="dragGhost.x"
        :cy="dragGhost.y"
        r="9"
        :fill="pal.accent"
        fill-opacity="0.12"
        :stroke="pal.accent"
        stroke-width="1.4"
        stroke-dasharray="4 3"
      />
      <line :x1="dragGhost.x - 12" :y1="dragGhost.y" :x2="dragGhost.x + 12" :y2="dragGhost.y" :stroke="pal.accent" stroke-width="1" />
      <line :x1="dragGhost.x" :y1="dragGhost.y - 12" :x2="dragGhost.x" :y2="dragGhost.y + 12" :stroke="pal.accent" stroke-width="1" />
    </g>

    <!-- 现代线束图图例（图框左下角，单行） -->
    <HarnessDiagramLegend :palette="pal" :x="legendX()" :y="legendY()" />
  </g>
</template>

<style scoped>
.hd-hit {
  cursor: pointer;
}
.hd-run,
.hd-branch,
.hd-splice,
.hd-side-branch,
.hd-fork {
  cursor: pointer;
}
.hd-branch.selected circle:first-child,
.hd-splice.selected circle:first-child {
  filter: drop-shadow(0 0 3px var(--color-accent, #4a69bd));
}
.hd-editing .hd-connector,
.hd-editing .hd-branch {
  cursor: grab;
}
.hd-editing .hd-connector:active,
.hd-editing .hd-branch:active {
  cursor: grabbing;
}
</style>