<script setup lang="ts">
/**
 * 配电盒槽位占用视图（电源页「配电盒槽位」tab）。
 *
 * 按盒体画槽位网格：已占 / 空槽 / 重复占用 / 越界槽位 / 未指定槽位 /
 * 未归属馈电；点任意保险丝跳回保险丝详情。槽位总数在「管理」弹窗里改。
 */
import { computed, ref } from 'vue'

import type { BoxRow, FuseRow } from '../../api/harness'
import { buildSlotBoard } from '../../ui/powerSlots'

const props = defineProps<{
  boxes: BoxRow[]
  fuses: FuseRow[]
}>()

const emit = defineEmits<{
  'pick-fuse': [index: number]
  manage: []
  /** 把 `fuses[index]` 挪到某只盒的某个槽位（同一盒内调槽 / 跨盒拖动都一样）。 */
  'move-fuse': [payload: { index: number; boxId: string; slot: string }]
  /** 在空槽上新建一条保险丝并落到该槽位。 */
  'create-fuse': [payload: { boxId: string; slot: string }]
}>()

const model = computed(() => buildSlotBoard(props.boxes, props.fuses))
/** 正在拖动的保险丝在 `fuses` 里的下标；-1 = 没在拖。 */
const dragIndex = ref(-1)
const dragOverKey = ref('')

function feedText(feed: string): string {
  return feed || '未填馈电'
}

function jump(index: number): void {
  emit('pick-fuse', index)
}

function cellKey(boxKey: string, slot: number): string {
  return `${boxKey}#${slot}`
}

function startDrag(index: number, event: DragEvent): void {
  dragIndex.value = index
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('text/plain', String(index))
  }
}

function endDrag(): void {
  dragIndex.value = -1
  dragOverKey.value = ''
}

function dragEnterCell(key: string, event: DragEvent): void {
  if (dragIndex.value < 0) return
  event.preventDefault()
  dragOverKey.value = key
}

function dragLeaveCell(key: string): void {
  if (dragOverKey.value === key) dragOverKey.value = ''
}

function dropOnCell(boxId: string, slot: number, event: DragEvent): void {
  event.preventDefault()
  let index = dragIndex.value
  if (index < 0 && event.dataTransfer) {
    const raw = event.dataTransfer.getData('text/plain')
    if (/^\d+$/.test(raw)) index = Number(raw)
  }
  endDrag()
  if (!boxId || index < 0 || !props.fuses[index]) return
  const current = props.fuses[index]
  if (current.boxId === boxId && (current.slot ?? '').trim() === String(slot)) return
  emit('move-fuse', { index, boxId, slot: String(slot) })
}

function createInCell(boxId: string, slot: number): void {
  if (!boxId) return
  emit('create-fuse', { boxId, slot: String(slot) })
}
</script>

<template>
  <section class="slot-board">
    <header class="sb-head">
      <div class="sb-title">
        <b>配电盒槽位占用</b>
        <span v-if="model.totals.boxes">
          {{ model.totals.occupied }} 已占 / {{ model.totals.capacity }} 槽位
          <template v-if="model.totals.empty"> · {{ model.totals.empty }} 空槽</template>
          <template v-if="model.totals.conflicts"> · {{ model.totals.conflicts }} 重复占用</template>
          <template v-if="model.totals.outOfRange"> · {{ model.totals.outOfRange }} 越界</template>
          <template v-if="model.totals.unassigned"> · {{ model.totals.unassigned }} 未指定槽位</template>
          <template v-if="model.totals.feedMissing"> · {{ model.totals.feedMissing }} 馈电未归属</template>
          <template v-if="model.totals.loose"> · {{ model.totals.loose }} 未进配电盒</template>
        </span>
        <span v-else>还没有配电盒</span>
      </div>
      <span class="fill" />
      <div class="sb-legend">
        <span><i class="dot used" />已占</span>
        <span><i class="dot empty" />空槽</span>
        <span><i class="dot conflict" />重复</span>
        <span><i class="dot out" />越界</span>
        <span><i class="dot warn" />馈电未归属</span>
        <span class="sb-drag-hint">拖动保险丝调槽 · 点空槽新建</span>
      </div>
      <button type="button" class="sb-manage" @click="emit('manage')">管理配电盒</button>
    </header>

    <div v-if="model.boxes.length" class="sb-scroll">
      <article v-for="box in model.boxes" :key="box.key" class="sb-box">
        <div class="sb-box-head">
          <span class="sb-code">{{ box.code }}</span>
          <span class="sb-name">{{ box.name }}</span>
          <span class="fill" />
          <span class="sb-stat" :class="{ bad: box.conflictSlots > 0 || box.outOfRangeSlots > 0 }">
            {{ box.totalFuses }} 条保险丝
          </span>
          <span
            class="sb-stat"
            :class="{ bad: box.conflictSlots > 0, warn: box.conflictSlots === 0 && box.emptyCells === 0 }"
          >
            <template v-if="box.slotCount">
              {{ box.occupiedCells }} / {{ box.slotCount }} 槽位 · {{ box.emptyCells }} 空
            </template>
            <template v-else>未设置槽位总数</template>
          </span>
          <span v-if="box.conflictSlots" class="sb-stat bad">{{ box.conflictSlots }} 处重复</span>
          <span v-if="box.outOfRangeSlots" class="sb-stat bad">{{ box.outOfRangeSlots }} 处越界</span>
          <span v-if="box.feedMissingCount" class="sb-stat warn">
            {{ box.feedMissingCount }} 条馈电未归属
          </span>
        </div>

        <template v-if="box.slotCount">
          <div class="sb-grid" :style="{ '--sb-cols': Math.min(box.slotCount, 12) }">
            <div
              v-for="cell in box.cells"
              :key="cell.slot"
              class="sb-cell"
              :class="[
                cell.status,
                {
                  warn: cell.feedMissing,
                  'drop-ok': dragIndex >= 0,
                  'drop-over': dragOverKey === cellKey(box.key, cell.slot)
                }
              ]"
              :data-slot="cell.slot"
              @dragenter="dragEnterCell(cellKey(box.key, cell.slot), $event)"
              @dragover="dragEnterCell(cellKey(box.key, cell.slot), $event)"
              @dragleave="dragLeaveCell(cellKey(box.key, cell.slot))"
              @drop="dropOnCell(box.boxId, cell.slot, $event)"
            >
              <span class="sb-slot">{{ cell.label }}</span>
              <template v-if="cell.fuses.length">
                <button
                  v-for="item in cell.fuses"
                  :key="item.index"
                  type="button"
                  class="sb-fuse"
                  :class="{ bad: item.feedMissing, dragging: dragIndex === item.index }"
                  draggable="true"
                  :title="`${item.label} · ${feedText(item.feed)}${item.feedMissing ? '（馈电未归属）' : ''}；拖到别的槽位可调整`"
                  @dragstart="startDrag(item.index, $event)"
                  @dragend="endDrag"
                  @click="jump(item.index)"
                >
                  <b>{{ item.label }}</b>
                  <em>{{ feedText(item.feed) }}</em>
                </button>
              </template>
              <button
                v-else
                type="button"
                class="sb-empty"
                :class="{ disabled: !box.boxId }"
                :disabled="!box.boxId"
                :title="box.boxId ? `在槽位 ${cell.slot} 新建保险丝` : '盒体还没保存，保存后才能往槽位里放保险丝'"
                @click="createInCell(box.boxId, cell.slot)"
              ><i class="sb-plus">＋</i>新建</button>
            </div>
          </div>
          <div v-if="box.extras.length || box.unassignedCount" class="sb-extra">
            <div v-if="box.extras.length" class="sb-extra-row">
              <span class="sb-extra-title">额外 / 越界槽位</span>
              <button
                v-for="extra in box.extras"
                :key="extra.slot"
                type="button"
                class="sb-chip"
                :class="{ bad: extra.outOfRange || extra.feedMissing || extra.fuses.length > 1 }"
                :title="extra.outOfRange ? `槽位 ${extra.slot} 超出 1~${box.slotCount}` : `槽位 ${extra.slot}`"
                @click="jump(extra.fuses[0].index)"
              >
                <b>{{ extra.slot }}</b>
                <span v-for="item in extra.fuses" :key="item.index">{{ item.label }}</span>
                <i v-if="extra.fuses.length > 1">×{{ extra.fuses.length }}</i>
                <i v-if="extra.outOfRange">越界</i>
              </button>
            </div>
            <div v-if="box.unassignedCount" class="sb-extra-row">
              <span class="sb-extra-title">未指定槽位</span>
              <button
                v-for="item in box.unassigned"
                :key="item.index"
                type="button"
                class="sb-chip"
                :class="{ bad: item.feedMissing, dragging: dragIndex === item.index }"
                draggable="true"
                :title="`${item.label} 没填槽位；可拖到上方槽位里`"
                @dragstart="startDrag(item.index, $event)"
                @dragend="endDrag"
                @click="jump(item.index)"
              >
                <b>{{ item.label }}</b>
                <span>{{ feedText(item.feed) }}</span>
                <i v-if="item.feedMissing">馈电未归属</i>
              </button>
            </div>
          </div>
        </template>
        <template v-else>
          <div v-if="box.extras.length || box.unassignedCount" class="sb-extra">
            <div v-if="box.extras.length" class="sb-extra-row">
              <span class="sb-extra-title">已用槽位</span>
              <button
                v-for="extra in box.extras"
                :key="extra.slot"
                type="button"
                class="sb-chip"
                :class="{ bad: extra.feedMissing || extra.fuses.length > 1 }"
                @click="jump(extra.fuses[0].index)"
              >
                <b>{{ extra.slot }}</b>
                <span v-for="item in extra.fuses" :key="item.index">{{ item.label }}</span>
                <i v-if="extra.fuses.length > 1">×{{ extra.fuses.length }}</i>
              </button>
            </div>
            <div v-if="box.unassignedCount" class="sb-extra-row">
              <span class="sb-extra-title">未指定槽位</span>
              <button
                v-for="item in box.unassigned"
                :key="item.index"
                type="button"
                class="sb-chip"
                :class="{ bad: item.feedMissing, dragging: dragIndex === item.index }"
                draggable="true"
                :title="`${item.label} 没填槽位`"
                @dragstart="startDrag(item.index, $event)"
                @dragend="endDrag"
                @click="jump(item.index)"
              >
                <b>{{ item.label }}</b>
                <span>{{ feedText(item.feed) }}</span>
                <i v-if="item.feedMissing">馈电未归属</i>
              </button>
            </div>
          </div>
          <div v-else class="sb-box-empty">这只盒还没有保险丝；在「管理」里填槽位总数后会出现空槽网格。</div>
        </template>
      </article>
    </div>

    <div v-else class="sb-empty-all">
      还没有配电盒。到「管理」里新建一只（如 IP-1 仪表板保险丝盒），并填槽位总数，再回来查看槽位占用。
    </div>

    <div v-if="model.loose.length" class="sb-loose">
      <div class="sb-loose-head">未进配电盒的保险丝（{{ model.loose.length }}）</div>
      <div class="sb-loose-list">
        <button
          v-for="item in model.loose"
          :key="item.index"
          type="button"
          class="sb-chip"
          :class="{ dragging: dragIndex === item.index }"
          draggable="true"
          :title="`${item.label} 没有归属配电盒；可拖到盒体槽位里`"
          @dragstart="startDrag(item.index, $event)"
          @dragend="endDrag"
          @click="jump(item.index)"
        >
          <b>{{ item.label }}</b>
          <span>{{ feedText(item.feed) }}</span>
        </button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.slot-board {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
}

.sb-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--pw-line);
  background: var(--color-surface);
  min-width: 0;
  flex-wrap: wrap;
}

.sb-title {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
}

.sb-title b {
  font-size: var(--font-size-md);
  font-weight: 650;
}

.sb-title span {
  font-size: var(--font-size-xs);
  color: var(--pw-faint);
}

.fill {
  flex: 1;
}

.sb-legend {
  display: flex;
  align-items: center;
  gap: 9px;
  font-size: var(--font-size-2xs);
  color: var(--pw-muted);
  flex-wrap: wrap;
}

.sb-legend > span {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.dot {
  width: 8px;
  height: 8px;
  border-radius: var(--radius-micro);
  display: inline-block;
}

.dot.used { background: var(--pw-accent); }
.dot.empty { background: var(--pw-line-soft); border: 1px dashed var(--pw-muted); }
.dot.conflict { background: var(--pw-danger); }
.dot.out { background: var(--pw-warn); }
.dot.warn { background: linear-gradient(135deg, var(--pw-warn) 50%, var(--pw-danger) 50%); }

.sb-manage {
  height: 26px;
  padding: 0 10px;
  border-radius: var(--radius-control);
  border: 1px solid var(--pw-line);
  background: var(--color-surface);
  color: var(--pw-text2);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.sb-manage:hover {
  border-color: var(--pw-accent-border);
  color: var(--pw-accent-ink);
  background: var(--pw-accent-soft);
}

.sb-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 10px 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.sb-box {
  border: 1px solid var(--pw-line);
  border-radius: var(--radius-panel);
  background: var(--color-surface-subtle);
  padding: 9px 10px 10px;
  display: flex;
  flex-direction: column;
  gap: 9px;
}

.sb-box-head {
  display: flex;
  align-items: center;
  gap: 7px;
  flex-wrap: wrap;
}

.sb-code {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
  color: var(--pw-accent-ink);
  padding: 1px 6px;
  border-radius: var(--radius-micro);
  background: var(--pw-accent-soft);
  border: 1px solid var(--pw-accent-border);
}

.sb-name {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--pw-text);
}

.sb-stat {
  font-size: var(--font-size-2xs);
  color: var(--pw-muted);
  padding: 1px 6px;
  border-radius: var(--radius-pill);
  border: 1px solid var(--pw-line-soft);
  background: var(--color-surface);
  white-space: nowrap;
}

.sb-stat.bad {
  color: var(--pw-danger);
  border-color: var(--pw-danger-border);
  background: var(--pw-danger-soft);
}

.sb-stat.warn {
  color: var(--pw-warn);
  border-color: var(--pw-warn-border);
  background: var(--pw-warn-soft);
}

.sb-grid {
  display: grid;
  grid-template-columns: repeat(var(--sb-cols, 8), minmax(64px, 1fr));
  gap: 6px;
}

.sb-cell {
  min-height: 54px;
  border-radius: var(--radius-control);
  border: 1px solid var(--pw-line);
  background: var(--color-surface);
  padding: 5px 6px;
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
  transition: border-color var(--transition-fast), background var(--transition-fast);
}

.sb-cell.empty {
  border-style: dashed;
  border-color: var(--pw-line-soft);
  background: transparent;
}

.sb-cell.conflict {
  border-color: var(--pw-danger-border);
  background: var(--pw-danger-soft);
}

.sb-cell.out {
  border-color: var(--pw-warn-border);
  background: var(--pw-warn-soft);
}

.sb-cell.warn {
  box-shadow: inset 3px 0 0 var(--pw-warn);
}

.sb-cell.drop-ok {
  border-style: dashed;
  border-color: var(--pw-accent-border);
}

.sb-cell.drop-over {
  border-style: solid;
  border-color: var(--pw-accent);
  background: var(--pw-accent-soft);
  box-shadow: 0 0 0 2px var(--pw-accent-border);
}

.sb-slot {
  font-family: var(--font-mono);
  font-size: 9.5px;
  color: var(--pw-faint);
}

.sb-empty {
  margin: auto;
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 1px 4px;
  border: 0;
  border-radius: var(--radius-micro);
  background: transparent;
  font-size: var(--font-size-2xs);
  color: var(--pw-faint);
  cursor: pointer;
}

.sb-empty:hover:not(:disabled) {
  color: var(--pw-accent-ink);
  background: var(--pw-accent-soft);
}

.sb-empty.disabled,
.sb-empty:disabled {
  cursor: not-allowed;
  opacity: 0.55;
}

.sb-plus {
  font-style: normal;
  font-size: var(--font-size-xs);
  line-height: 1;
}

.sb-drag-hint {
  color: var(--pw-faint);
}

.dragging {
  opacity: 0.45;
}

.sb-fuse {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 1px;
  padding: 2px 4px;
  border-radius: var(--radius-micro);
  border: 1px solid transparent;
  background: transparent;
  cursor: pointer;
  text-align: left;
  max-width: 100%;
}

.sb-fuse:hover {
  border-color: var(--pw-accent-border);
  background: var(--pw-accent-soft);
}

.sb-fuse b {
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--pw-text);
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sb-fuse em {
  font-style: normal;
  font-size: 9.5px;
  color: var(--pw-muted);
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sb-fuse.bad b,
.sb-fuse.bad em {
  color: var(--pw-danger);
}

.sb-extra {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding-top: 2px;
  border-top: 1px dashed var(--pw-line-soft);
}

.sb-extra-row {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.sb-extra-title {
  font-size: var(--font-size-2xs);
  color: var(--pw-muted);
  min-width: 86px;
}

.sb-chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 24px;
  padding: 0 7px;
  border-radius: var(--radius-control);
  border: 1px solid var(--pw-line);
  background: var(--color-surface);
  color: var(--pw-text2);
  font-size: var(--font-size-xs);
  cursor: pointer;
  max-width: 100%;
}

.sb-chip:hover {
  border-color: var(--pw-accent-border);
  background: var(--pw-accent-soft);
}

.sb-chip b {
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--pw-text);
}

.sb-chip i {
  font-style: normal;
  font-size: 9px;
  color: var(--pw-warn);
}

.sb-chip.bad {
  border-color: var(--pw-danger-border);
  background: var(--pw-danger-soft);
}

.sb-chip.bad i {
  color: var(--pw-danger);
  font-weight: var(--font-weight-bold);
}

.sb-box-empty,
.sb-empty-all {
  padding: 13px 12px;
  border: 1px dashed var(--pw-line);
  border-radius: var(--radius-panel);
  color: var(--pw-muted);
  font-size: var(--font-size-sm);
  line-height: 1.7;
  text-align: center;
}

.sb-empty-all {
  margin: 16px 12px;
  background: var(--color-surface-subtle);
}

.sb-loose {
  flex: none;
  border-top: 1px solid var(--pw-line);
  padding: 8px 12px 10px;
  background: var(--color-surface-subtle);
  max-height: 30%;
  overflow: auto;
}

.sb-loose-head {
  font-size: var(--font-size-xs);
  font-weight: 650;
  color: var(--pw-muted);
  margin-bottom: 6px;
}

.sb-loose-list {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
</style>