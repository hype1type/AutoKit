<script setup lang="ts">
/**
 * 回路图（线维图）：把导线表画成一张图。
 *
 * 这一页是**只读**的，理由在 `docs/harness-model.md` §22：图是数据的视图，
 * 改图 = 改导线表。所以这里没有任何保存按钮 —— 想改就点对端的接插件跳过去改。
 *
 * 三件在图上必须成立的事：
 *
 * 1. **画的每一根线都来自导线表**。图上没有一根「只在图上存在」的线；
 * 2. **备用孔与悬空孔分开**：预留画虚线标「备用」，空置不画（要装盲堵），
 *    已用却没接线的单独列出来 —— 三者混在一起，人就会以为那根线只是没画出来；
 * 3. **画不出来就说**：没有线径写 `?`，对端接插件找不到就标 id 并报一句，
 *    不拿孔号去凑一个像样的名字。
 */
import { computed, onMounted, ref } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import {
  harnessSchematic,
  listHarness,
  type HarnessRow,
  type SchematicDoc,
  type SchematicLine
} from '../api/harness'
import { useAppStore } from '../stores/app'
import { toastError } from '../ui/feedback'
import {
  GEOM,
  colorText,
  filterRows,
  layoutSchematic,
  outlineText,
  farText,
  pinText,
  spliceText,
  pillWidth,
  signalText,
  wireLabel
} from '../ui/schematic'

const app = useAppStore()

const harnesses = ref<HarnessRow[]>([])
const harnessId = ref('')
const doc = ref<SchematicDoc | null>(null)
/** 当前画的是哪个接插件（下拉的 v-model 要一个独立的引用，不能挂 `doc.x`）。 */
const connectorId = ref('')
const query = ref('')
/** 选中的线（`wire.id`）：详情在下面一行，不弹窗（图上要一直看得见）。 */
const picked = ref('')
const busy = ref(false)

/** 搜索时把备用行收起来：留着它们会让「只命中 1 根」的图下面挂一串虚线。 */
const rows = computed<SchematicLine[]>(() => filterRows(doc.value?.rows ?? [], query.value))

const layout = computed(() =>
  layoutSchematic(rows.value, query.value.trim() ? [] : (doc.value?.spare ?? []))
)

const pickedRow = computed(() => doc.value?.rows.find((row) => row.wire.id === picked.value) ?? null)

/** 中间线区的中心：功能描述与线号都挂在这条竖线上。 */
const midX = computed(() => (GEOM.nearX + GEOM.nearW + GEOM.farX) / 2)

async function load(id: string, connector = ''): Promise<void> {
  if (!id) {
    doc.value = null
    return
  }
  busy.value = true
  try {
    doc.value = await harnessSchematic(id, connector)
    connectorId.value = doc.value.connector
    picked.value = ''
  } catch (error) {
    toastError(error, '读回路图失败')
  } finally {
    busy.value = false
  }
}

async function boot(): Promise<void> {
  try {
    harnesses.value = await listHarness()
  } catch (error) {
    toastError(error, '读线束清单失败')
    return
  }
  if (!harnesses.value.length) return
  harnessId.value = harnesses.value[0].id
  await load(harnessId.value)
}

/** 换线束：接插件也让后端重新挑一个（上一个 id 在别的线束里未必存在）。 */
function onHarness(id: string): void {
  void load(id)
}

function onConnector(id: string): void {
  void load(harnessId.value, id)
}

/** 跳到那条接插件的孔位表：**改线要走这一条**（图只读）。 */
function openConnector(connector: string): void {
  if (!connector) return
  void app.requestNav({ tool: 'harness', harnessId: harnessId.value, connector })
}

/** 线用哪个色：电源一档、接地一档、其余中性 —— 颜色只是辅助，标注才是准的。 */
function tone(row: SchematicLine): string {
  if (row.near.kind === '电源') return 'wire power'
  if (row.near.kind === '接地') return 'wire ground'
  return 'wire'
}

onMounted(boot)
</script>

<template>
  <div class="view">
    <header class="toolbar">
      <strong>回路图</strong>
      <span class="hint">图是导线表的视图，这一页只读</span>
      <span class="fill" />

      <el-select
        v-model="harnessId"
        size="small"
        class="pick"
        placeholder="选线束"
        @change="onHarness"
      >
        <el-option
          v-for="item in harnesses"
          :key="item.id"
          :label="`${item.code} ${item.name}`"
          :value="item.id"
        />
      </el-select>

      <el-select
        v-model="connectorId"
        size="small"
        class="pick wide"
        placeholder="接插件"
        @change="onConnector"
      >
        <el-option
          v-for="item in doc?.outline ?? []"
          :key="item.id"
          :label="`${item.code} · ${outlineText(item)}`"
          :value="item.id"
        />
      </el-select>

      <el-input
        v-model="query"
        size="small"
        class="search"
        clearable
        placeholder="线号 / 信号 / CN1.3"
      />
      <el-button size="small" :icon="Refresh" :loading="busy" @click="load(harnessId, connectorId)">
        刷新
      </el-button>
    </header>

    <p v-if="!harnesses.length" class="empty">还没有线束。先去「线束」建一条，再把导线录进去。</p>

    <template v-else-if="doc">
      <div class="sheet">
        <svg :viewBox="`0 0 ${layout.width} ${layout.height}`" class="canvas" role="img">
          <title>{{ doc.code }} 的回路图</title>
          <defs>
            <marker
              id="sch-arrow"
              viewBox="0 0 10 10"
              refX="8"
              refY="5"
              markerWidth="6"
              markerHeight="6"
              orient="auto-start-reverse"
            >
              <path d="M2 1L8 5L2 9" fill="none" stroke="currentColor" stroke-width="1.5" />
            </marker>
          </defs>

          <!-- 本端 -->
          <rect
            class="box"
            :x="layout.nearBox.x"
            :y="layout.nearBox.y"
            :width="layout.nearBox.w"
            :height="layout.nearBox.h"
            rx="4"
          />
          <text class="cap" :x="GEOM.nearX" :y="GEOM.top - 10">
            {{ doc.code }}{{ doc.model ? ` · ${doc.model}` : '' }}（{{ doc.cavities }} 孔）
          </text>
          <text
            v-for="(row, index) in rows"
            :key="`np-${row.wire.id}`"
            class="pin"
            :x="GEOM.nearX + 12"
            :y="layout.rowY[index]"
          >
            {{ pinText(doc.code, row.near.no) }}
          </text>
          <text
            v-for="(pin, index) in query.trim() ? [] : doc.spare"
            :key="`sp-${pin.no}`"
            class="pin spare-text"
            :x="GEOM.nearX + 12"
            :y="layout.spareY[index]"
          >
            {{ pinText(doc.code, pin.no) }}
          </text>

          <!-- 对端：连续同一个接插件合成一个框；并接点不画框（它是个圆点） -->
          <g v-for="block in layout.blocks" :key="`${block.connector || block.splice}-${block.y0}`">
            <template v-if="block.splice">
              <text
                class="cap far-cap junction-cap"
                :x="GEOM.farX + 16"
                :y="(block.y0 + block.y1) / 2 + 4"
              >
                {{ spliceText(block) }}
              </text>
            </template>
            <template v-else>
              <rect
                class="box far-box"
                :x="GEOM.farX"
                :y="block.y0"
                :width="GEOM.farW"
                :height="block.y1 - block.y0"
                rx="4"
              />
              <text
                class="cap far-cap"
                :x="GEOM.farX"
                :y="block.y0 - 10"
                @click="openConnector(block.connector)"
              >
                {{ block.code }}
              </text>
            </template>
          </g>
          <!-- 并接点：一枚圆点，几根线汇在这儿 -->
          <template v-for="(row, index) in rows" :key="`j-${row.wire.id}`">
            <circle
              v-if="row.farNode"
              class="junction"
              :cx="GEOM.farX"
              :cy="layout.rowY[index]"
              r="4.5"
            />
          </template>
          <template v-for="(row, index) in rows" :key="`fp-${row.wire.id}`">
            <text
              v-if="!row.farNode"
              class="pin"
              :x="GEOM.farX + 12"
              :y="layout.rowY[index]"
            >
              {{ farText(row) }}
            </text>
          </template>

          <!-- 线 -->
          <g v-for="(row, index) in rows" :key="`w-${row.wire.id}`">
            <rect
              class="hit"
              :x="GEOM.nearX + GEOM.nearW"
              :y="layout.rowY[index] - GEOM.rowH / 2"
              :width="GEOM.farX - GEOM.nearX - GEOM.nearW"
              :height="GEOM.rowH"
              @click="picked = row.wire.id === picked ? '' : row.wire.id"
            />
            <line
              :class="[tone(row), picked === row.wire.id ? 'on' : '']"
              :x1="GEOM.nearX + GEOM.nearW"
              :y1="layout.rowY[index]"
              :x2="GEOM.farX"
              :y2="layout.rowY[index]"
              :marker-end="row.outward ? 'url(#sch-arrow)' : undefined"
              :marker-start="row.outward ? undefined : 'url(#sch-arrow)'"
            />
            <text
              class="sig"
              :x="midX"
              :y="layout.rowY[index] - 7"
              text-anchor="middle"
            >
              {{ signalText(row.near) }}
            </text>
            <rect
              class="pill"
              :x="midX - pillWidth(wireLabel(row)) / 2"
              :y="layout.rowY[index] + 3"
              :width="pillWidth(wireLabel(row))"
              height="16"
              rx="3"
            />
            <text
              class="label"
              :x="midX"
              :y="layout.rowY[index] + 15"
              text-anchor="middle"
            >
              {{ wireLabel(row) }}
            </text>
          </g>

          <!-- 备用：预留孔画虚线（图上就该长这样），不是「数据缺了」 -->
          <g v-for="(pin, index) in query.trim() ? [] : doc.spare" :key="`s-${pin.no}`">
            <line
              class="spare-line"
              :x1="GEOM.nearX + GEOM.nearW"
              :y1="layout.spareY[index]"
              :x2="GEOM.nearX + GEOM.nearW + 76"
              :y2="layout.spareY[index]"
            />
            <text
              class="sig"
              :x="GEOM.nearX + GEOM.nearW + 84"
              :y="layout.spareY[index] + 4"
            >
              备用
            </text>
          </g>
        </svg>

        <p v-if="!rows.length" class="empty-inside">
          {{ query.trim() ? `没有命中「${query.trim()}」的线` : '这个接插件还没接线' }}
        </p>
      </div>

      <ul v-if="doc.notes.length" class="notes">
        <li v-for="(note, index) in doc.notes" :key="`n-${index}`">{{ note }}</li>
      </ul>

      <footer v-if="pickedRow" class="detail">
        <span class="no">{{ pickedRow.wire.no }}</span>
        <span>{{ wireLabel(pickedRow) }}</span>
        <span v-if="colorText(pickedRow)">· {{ colorText(pickedRow) }}线</span>
        <span v-if="pickedRow.wire.group" class="tag">线组 {{ pickedRow.wire.group }}</span>
        <span class="sep" />
        <span>{{ pinText(doc.code, pickedRow.near.no) }}</span>
        <span class="arrow">{{ pickedRow.outward ? '→' : '←' }}</span>
        <span>{{ pinText(pickedRow.farCode, pickedRow.far.no) }}</span>
        <span class="sep" />
        <span class="hint">{{ signalText(pickedRow.far) }}</span>
        <span class="fill" />
        <el-button size="small" link type="primary" @click="openConnector(connectorId)">
          去改孔位 / 导线
        </el-button>
      </footer>
    </template>
  </div>
</template>

<style scoped>
.view {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 12px;
}

.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.fill {
  flex: 1;
}

.hint {
  color: var(--hint-text);
  font-size: 11px;
}

.pick {
  width: 168px;
}

.pick.wide {
  width: 232px;
}

.search {
  width: 170px;
}

.sheet {
  flex: 1;
  min-height: 0;
  overflow: auto;
  position: relative;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--sheet-bg);
}

.canvas {
  display: block;
  width: 100%;
  height: auto;
  font-family: var(--font-mono, ui-monospace, monospace);
}

.box {
  fill: var(--panel);
  stroke: var(--border);
  stroke-width: 1;
}

.far-box {
  fill: var(--panel);
}

.cap {
  font-size: 12px;
  fill: var(--muted);
}

.far-cap {
  cursor: pointer;
  text-decoration: underline dotted;
}

.pin {
  font-size: 12px;
  fill: var(--text);
  dominant-baseline: central;
}

/* 并接点：一枚实心圆点。图纸上就是这么画的，它代表「这几根线是通的」 */
.junction {
  fill: var(--text);
}

.junction-cap {
  font-weight: 600;
}

.spare-text {
  fill: var(--hint-text);
}

.wire {
  stroke: var(--text);
  stroke-width: 1.2;
  color: var(--text);
}

.wire.on {
  stroke-width: 2.4;
  stroke: var(--accent);
  color: var(--accent);
}

.hit {
  fill: transparent;
  cursor: pointer;
}

.hit:hover {
  fill: var(--row-hover);
}

.pill {
  fill: var(--sheet-bg);
  stroke: var(--border);
  stroke-width: 0.5;
}

.sig {
  font-size: 11px;
  fill: var(--muted);
}

.label {
  font-size: 12px;
  fill: var(--text);
}

.spare-line {
  stroke: var(--hint-text);
  stroke-width: 1;
  stroke-dasharray: 4 3;
}

.notes {
  margin: 0;
  padding: 6px 10px;
  list-style: none;
  font-size: 12px;
  line-height: 1.7;
  border-radius: var(--radius-sm);
  color: var(--muted);
  background: var(--panel);
  border: 1px solid var(--border);
}

.detail {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  font-size: 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--panel);
}

.detail .no {
  font-weight: 500;
}

.detail .sep {
  width: 1px;
  height: 12px;
  background: var(--border);
}

.detail .tag {
  padding: 0 6px;
  border-radius: 3px;
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.detail .arrow {
  color: var(--hint-text);
}

.empty,
.empty-inside {
  margin: 0;
  color: var(--hint-text);
  font-size: 12px;
}

.empty-inside {
  position: absolute;
  left: 50%;
  top: 50%;
  transform: translate(-50%, -50%);
}
</style>
