<script setup lang="ts">
/**
 * 物料清单（BOM）。
 *
 * **纯展示**：物料是后端从「孔位表 + 导线 + 电器库」现算的，这里一行都不算 ——
 * 前端再算一遍就会和导出、和以后的批量导入算出不同结果。
 *
 * 缺项那块必须显示、不许折叠：少了几十颗端子的清单比没有清单更危险，
 * 用的人会以为那就是全部。
 */
import { computed } from 'vue'
import { Download, Refresh } from '@element-plus/icons-vue'

import type { BomRow } from '../../api/harness'
import { metersText } from '../../ui/harnessWire'

const props = defineProps<{
  /** 还没算过（或那条线束被删了）时是 null。 */
  bom: BomRow | null
  busy: boolean
}>()

const emit = defineEmits<{ export: []; refresh: [] }>()

const rows = computed(() => props.bom?.materials ?? [])
const gaps = computed(() => props.bom?.gaps ?? [])
/** 导线合计（米）。没有导线就是空串，不显示「0.00」。 */
const wireMeters = computed(() => metersText(props.bom?.wireLengthMm ?? 0))
</script>

<template>
  <div class="bom">
    <header class="bom-head">
      <span class="stat">物料 {{ rows.length }} 项</span>
      <span class="stat">导线 {{ bom?.wireCount ?? 0 }} 根</span>
      <span v-if="wireMeters" class="stat">合计 {{ wireMeters }} m</span>
      <span v-if="gaps.length" class="warn">缺项 {{ gaps.length }} 条</span>
      <span class="fill" />
      <el-button size="small" :icon="Refresh" :loading="busy" @click="emit('refresh')">重算</el-button>
      <el-button
        size="small"
        type="primary"
        :icon="Download"
        :disabled="!rows.length"
        @click="emit('export')"
      >
        导出 CSV
      </el-button>
    </header>

    <div v-if="gaps.length" class="gaps">
      <div class="gaps-title">
        下面 {{ gaps.length }} 项没算进去 —— 这份清单不全，补完再发出去
      </div>
      <ul class="gaps-list">
        <li v-for="(gap, index) in gaps" :key="index">{{ gap }}</li>
      </ul>
    </div>

    <div class="scroll">
      <table class="grid">
        <thead>
          <tr>
            <th class="c-kind">类别</th>
            <th class="c-code">件号</th>
            <th class="c-name">名称</th>
            <th class="c-num">数量</th>
            <th class="c-unit">单位</th>
            <th class="c-num">长度</th>
            <th class="c-used">用在哪</th>
            <th class="c-remark">备注</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(row, index) in rows" :key="`${row.kind}-${row.code}-${index}`">
            <td>{{ row.kind }}</td>
            <td class="mono">{{ row.code }}</td>
            <td class="name">{{ row.name }}</td>
            <td class="num">{{ row.qty }}</td>
            <td class="muted">{{ row.unit }}</td>
            <td class="num">{{ row.lengthMm ? `${metersText(row.lengthMm)} m` : '' }}</td>
            <td class="used">{{ row.usedIn.join(' ') }}</td>
            <td class="remark">{{ row.remark.join(' ') }}</td>
          </tr>
          <tr v-if="!rows.length">
            <td class="empty" colspan="8">
              还没有物料 —— 先加接插件（选电器库里的护套），再把孔位标成「已用」
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <p class="note">
      用量是从孔位表现算的，不落盘：护套 ×1、端子 = 已用孔数、防水栓按线径分组、
      盲堵 = 空置孔数（预留孔不装，不算）。改孔位后点「重算」。
    </p>
  </div>
</template>

<style scoped>
.bom {
  display: flex;
  flex-direction: column;
  min-height: 0;
  flex: 1;
  gap: 6px;
}

.bom-head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 2px;
  font-size: 12px;
  color: var(--muted);
  flex-wrap: wrap;
}

.stat {
  font-size: 12px;
}

.warn {
  color: var(--card-warn);
  font-size: 12px;
}

.fill {
  flex: 1;
}

.gaps {
  border: 1px solid var(--card-warn);
  border-radius: var(--radius-sm);
  background: var(--sheet-bg);
  padding: 6px 10px;
  max-height: 30%;
  overflow: auto;
}

.gaps-title {
  font-size: 12px;
  font-weight: 600;
  color: var(--card-warn);
  margin-bottom: 2px;
}

.gaps-list {
  margin: 0;
  padding-left: 18px;
  font-size: 12px;
  line-height: 1.7;
}

.scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--panel);
}

.grid {
  width: 100%;
  border-collapse: collapse;
  table-layout: fixed;
}

.grid th {
  position: sticky;
  top: 0;
  z-index: 1;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
  font-size: 12px;
  font-weight: 600;
  color: var(--muted);
  text-align: left;
  padding: 6px 8px;
}

.grid td {
  border-bottom: 1px solid var(--border);
  padding: 4px 8px;
  font-size: 12px;
  vertical-align: middle;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.c-kind {
  width: 62px;
}

.c-code {
  width: 168px;
}

.c-name {
  width: auto;
}

.c-num {
  width: 68px;
  text-align: right;
}

.c-unit {
  width: 48px;
}

.c-used {
  width: 200px;
}

.c-remark {
  width: 130px;
}

.mono {
  font-family: var(--mono, ui-monospace, Consolas, monospace);
}

.num {
  text-align: right;
}

.muted {
  color: var(--muted);
}

.used,
.remark {
  color: var(--muted);
}

.empty {
  padding: 18px 8px;
  text-align: center;
  color: var(--muted);
}

.note {
  margin: 0;
  padding: 2px 6px;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.7;
}
</style>
