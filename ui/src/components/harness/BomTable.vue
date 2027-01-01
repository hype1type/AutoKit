<script setup lang="ts">
/**
 * 物料清单（BOM）。
 *
 * **纯展示**：物料是后端从「孔位表 + 导线 + 接插件库」现算的，这里一行都不算 ——
 * 前端再算一遍就会和导出、和以后的批量导入算出不同结果。
 *
 * 缺项那块必须显示、不许折叠：少了几十颗端子的清单比没有清单更危险，
 * 用的人会以为那就是全部。
 *
 * 版式：按类别（护套 / 端子 / 防水栓 / 盲堵 / 导线）分成几段，每段一条浅底标题行，
 * 段内不再重复写「护套、护套、护套」—— 那一列原来占了 62px，只为说同一件事。
 */
import { computed } from 'vue'
import { Download, Refresh } from '@element-plus/icons-vue'

import type { BomRow, MaterialRow } from '../../api/harness'
import { totalLengthText } from '../../ui/harnessWire'

const props = defineProps<{
  /** 还没算过（或那条线束被删了）时是 null。 */
  bom: BomRow | null
  busy: boolean
  /** 上次重算的时刻（`HH:mm`）；父不管这个就不显示。 */
  stamped?: string
}>()

const emit = defineEmits<{ export: []; refresh: [] }>()

const rows = computed(() => props.bom?.materials ?? [])
const gaps = computed(() => props.bom?.gaps ?? [])
/** 导线合计（毫米）。没有导线就是空串，不显示「0 mm」。 */
const wireLength = computed(() => totalLengthText(props.bom?.wireLengthMm ?? 0))

/**
 * 按类别分段：类别只出现一次，作为段标题。
 *
 * 顺序取**后端给的顺序**（它按护套 → 端子 → 防水栓 → 盲堵 → 导线排），
 * 这里不自己排序 —— 清单的顺序是给人照着领料用的。
 */
const groups = computed(() => {
  const out: { kind: string; rows: MaterialRow[] }[] = []
  for (const row of rows.value) {
    const last = out[out.length - 1]
    if (last && last.kind === row.kind) last.rows.push(row)
    else out.push({ kind: row.kind, rows: [row] })
  }
  return out
})

/** 段内「几项」用条数，不用数量（数量是零件的个数，不是清单的行数）。 */
function countText(items: MaterialRow[]): string {
  return `${items.length} 项`
}
</script>

<template>
  <div class="bom">
    <div class="bom-head">
      <span class="s">物料 <b>{{ rows.length }}</b> 项</span>
      <span class="s">导线 <b>{{ bom?.wireCount ?? 0 }}</b> 根</span>
      <span v-if="wireLength" class="s">合计 <b>{{ wireLength }}</b> mm</span>
      <span v-if="stamped" class="s">上次重算 <b>{{ stamped }}</b></span>
      <div class="ops">
        <span class="s muted">改完孔位不会自己变</span>
        <el-button size="small" :icon="Refresh" :loading="busy" @click="emit('refresh')">
          重算
        </el-button>
        <el-button
          size="small"
          :icon="Download"
          :disabled="!rows.length"
          @click="emit('export')"
        >
          导出 CSV
        </el-button>
      </div>
    </div>

    <!-- 缺项：必须显示、不许折叠。少了几十颗端子的清单比没有清单更危险 -->
    <div v-if="gaps.length" class="gapbar">
      <span class="ic">!</span>
      <div class="gap-body">
        <div><b>{{ gaps.length }} 处没算进去</b> —— 这份清单不全，补完再发出去：</div>
        <ul class="gap-list">
          <li v-for="(gap, index) in gaps" :key="index">{{ gap }}</li>
        </ul>
      </div>
    </div>

    <div class="bom-wrap">
      <table class="grid">
        <colgroup>
          <col class="b-no" /><col class="b-name" /><col class="b-qty" /><col class="b-unit" />
          <col class="b-len" /><col class="b-used" /><col class="b-rm" />
        </colgroup>
        <thead>
          <tr>
            <th>件号</th>
            <th>名称</th>
            <th class="num">数量</th>
            <th>单位</th>
            <th class="num">长度</th>
            <th>用在哪</th>
            <th>备注</th>
          </tr>
        </thead>
        <tbody>
          <template v-for="group in groups" :key="group.kind">
            <tr class="cat">
              <td colspan="7">
                <b>{{ group.kind }}</b>
                <span class="cnum">{{ countText(group.rows) }}</span>
              </td>
            </tr>
            <tr v-for="(row, index) in group.rows" :key="`${row.code}-${index}`">
              <td class="b-no mono" :title="row.code">
                <span v-if="row.code">{{ row.code }}</span>
                <span v-else class="muted">—</span>
              </td>
              <td class="b-name" :title="row.name">{{ row.name }}</td>
              <td class="b-qty num">{{ row.qty }}</td>
              <td class="b-unit muted">{{ row.unit }}</td>
              <td class="b-len num">
                {{ row.lengthMm ? `${row.lengthMm} mm` : '' }}
              </td>
              <td class="b-used muted" :title="row.usedIn.join(' ')">
                {{ row.usedIn.join('、') }}
              </td>
              <td class="b-rm muted" :title="row.remark.join(' · ')">
                {{ row.remark.join(' · ') }}
              </td>
            </tr>
          </template>
          <tr v-if="!rows.length">
            <td class="empty" colspan="7">
              还没有物料 —— 先加接插件（选接插件库里的护套），再把孔位标成「已用」
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <div class="bom-foot">
      用量是从孔位表现算的，一个字节都不存 —— 存一份就总有一天对不上：
      护套 ×1、端子 = 已用孔数、防水栓按线径分组、盲堵 = 空置孔数（预留孔不装，不算）。
    </div>
  </div>
</template>

<style scoped>
.bom {
  display: flex;
  flex-direction: column;
  min-height: 0;
  flex: 1;
  width: 100%;
  overflow: hidden;
}

.bom-head {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 7px 12px;
  border-bottom: 1px solid var(--border);
}

.bom-head .s {
  font-size: var(--font-size-sm);
  color: var(--muted);
  white-space: nowrap;
}

.bom-head .s b {
  font-family: var(--font-mono);
  font-size: var(--font-size-md);
  color: var(--text);
  font-weight: var(--font-weight-semibold);
}

.bom-head .muted {
  color: var(--hint-text);
}

.bom-head .ops {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 6px;
}

/* Android 窄屏：顶部统计与按钮允许换行，避免被 detail-pane 裁掉 */
html.is-android .bom-head {
  flex-wrap: wrap;
  gap: 6px 10px;
  padding: 7px 9px;
}

html.is-android .bom-head .ops {
  margin-left: 0;
  flex-wrap: wrap;
}

html.is-android .gapbar {
  flex-wrap: wrap;
  max-height: min(28vh, 200px);
  overflow-y: auto;
  -webkit-overflow-scrolling: touch;
  overscroll-behavior: contain;
  padding: 6px 9px;
}

html.is-android .bom-wrap {
  -webkit-overflow-scrolling: touch;
  overscroll-behavior: contain;
}

/* 安卓触屏没有 hover 提示：名称 / 用在哪 / 备注允许换行显示全文，不再靠省略号隐藏 */
html.is-android .grid td.b-name,
html.is-android .grid td.b-used,
html.is-android .grid td.b-rm {
  height: auto;
  padding-top: 5px;
  padding-bottom: 5px;
  white-space: normal;
  overflow: visible;
  text-overflow: clip;
  overflow-wrap: anywhere;
  line-height: 1.45;
}

.gapbar {
  flex: 0 0 auto;
  display: flex;
  gap: 7px;
  padding: 7px 12px;
  background: var(--card-bg-warn);
  border-bottom: 1px solid var(--card-bg-warn);
  color: var(--card-title-warn);
  font-size: var(--font-size-sm);
  line-height: 1.55;
}

.gap-body {
  min-width: 0;
}

.gap-list {
  margin: 4px 0 0;
  padding-left: 18px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.gap-list li {
  overflow-wrap: anywhere;
}

.gapbar .ic {
  font-weight: var(--font-weight-bold);
}

.bom-wrap {
  flex: 1;
  min-height: 0;
  overflow: auto;
  -webkit-overflow-scrolling: touch;
  overscroll-behavior: contain;
}

.grid {
  width: 100%;
  /* 列宽合计约 828px：窄屏不能再压成 100%，让 .bom-wrap 横向滚动，避免各列被省略号吞掉 */
  min-width: 860px;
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

.grid td {
  height: 28px;
  padding: 0 8px;
  border-bottom: 1px solid var(--row-hover);
  font-size: var(--font-size-sm);
  vertical-align: middle;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.grid tbody tr:hover td {
  background: var(--row-hover);
}

/* 段标题：类别只出现一次，段内不再重复 */
tr.cat td {
  height: 24px;
  background: var(--sheet-bg);
  border-bottom: 1px solid var(--border);
  font-size: var(--font-size-xs);
  color: var(--muted);
}

tr.cat td b {
  color: var(--text);
  font-weight: var(--font-weight-semibold);
}

tr.cat td:hover {
  background: var(--sheet-bg);
}

.cnum {
  float: right;
  color: var(--hint-text);
  font-variant-numeric: tabular-nums;
}

.b-no {
  width: 118px;
  font-family: var(--font-mono);
}

.b-name {
  width: auto;
  min-width: 170px;
}

.b-qty {
  width: 74px;
}

.b-unit {
  width: 52px;
}

.b-len {
  width: 84px;
}

.b-used {
  width: 210px;
}

.b-rm {
  width: auto;
  min-width: 120px;
}

.num {
  text-align: right;
}

.muted {
  color: var(--muted);
}

.empty {
  height: auto;
  padding: 18px;
  text-align: center;
  color: var(--muted);
}

.bom-foot {
  flex: 0 0 auto;
  padding: 6px 12px;
  border-top: 1px solid var(--border);
  background: var(--toolbar-bg);
  font-size: var(--font-size-sm);
  color: var(--hint-text);
  line-height: 1.55;
}
</style>
