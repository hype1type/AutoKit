<script setup lang="ts">
/**
 * 电源分配核算明细表：把保险丝、馈电、搭铁的每一行结果和代入过程直接摊开。
 *
 * 只画 + emit：核算结果由 core 生成，点击对象回到电源页定位。
 */
import { computed } from 'vue'
import type { FuseCalcRow, PowerCalcDoc } from '../../api/harness'
import { ampText } from '../../ui/power'
import {
  POWER_STATUS_TEXT,
  ampCalc,
  feedFormulaText,
  fuseFormulaText,
  fuseVerdict
} from '../../ui/powerCalc'

const props = defineProps<{
  doc: PowerCalcDoc
}>()

const emit = defineEmits<{
  'pick-fuse': [fuseId: string, code: string]
  'pick-ground': [groundId: string]
}>()

const factorPct = computed(() => props.doc.profile.loadFactorPct)
const fuses = computed(() => props.doc.fuses)
const feedRows = computed(() =>
  props.doc.boxes.flatMap((box) =>
    box.feeds.map((feed) => ({
      key: `${box.boxId}:${feed.code}`,
      box: box.code || box.name || box.boxId,
      feed
    }))
  )
)
const grounds = computed(() => props.doc.grounds)

function fuseTitle(item: FuseCalcRow): string {
  return item.fuse.code.trim() || item.fuse.id
}

function fuseWireHint(item: FuseCalcRow): string {
  const wires = item.members
    .map((member) => member.recommendedWire)
    .filter((wire): wire is number => wire !== null && wire !== undefined)
  if (!wires.length) return '—'
  const max = Math.max(...wires)
  return `${(max / 100).toFixed(2).replace(/\.?0+$/, '')} mm²`
}

function statusTone(status: string): string {
  if (status === 'overload') return 'danger'
  if (status === 'missingRating' || status === 'unknown') return 'warn'
  if (status === 'spare') return 'muted'
  return 'ok'
}

function feedTone(overloaded: boolean, missingCurrent: number, ratingMa: number | null): string {
  if (overloaded) return 'danger'
  if (missingCurrent > 0) return 'warn'
  if (!ratingMa) return 'warn'
  return 'ok'
}

function feedText(overloaded: boolean, missingCurrent: number, ratingMa: number | null): string {
  if (overloaded) return '过载'
  if (!ratingMa) return '缺额定'
  if (missingCurrent > 0) return '待补电流'
  return '正常'
}
</script>

<template>
  <div class="pt-wrap">
    <section class="pt-block">
      <div class="pt-head">
        <b>保险丝核算明细表</b>
        <span>共 {{ fuses.length }} 条 · 点击保险丝编号可定位编辑 · 公式中的电流精确到 mA</span>
      </div>
      <div v-if="!fuses.length" class="pt-empty">还没有保险丝</div>
      <div v-else class="pt-scroll">
        <table class="pt-table">
          <thead>
            <tr>
              <th>序号</th>
              <th>配电盒</th>
              <th>馈电</th>
              <th>保险丝</th>
              <th>上游</th>
              <th>额定</th>
              <th>本路直接</th>
              <th>含下游累计</th>
              <th>必要额定</th>
              <th>推荐档位</th>
              <th>利用率</th>
              <th>建议线径</th>
              <th>状态</th>
              <th>结论</th>
              <th>计算过程</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(item, index) in fuses" :key="item.fuse.id" :class="`st-${item.status}`">
              <td class="pt-num">{{ index + 1 }}</td>
              <td>{{ item.boxCode || item.fuse.place || '—' }}</td>
              <td>{{ item.feedCode || '—' }}</td>
              <td>
                <button
                  type="button"
                  class="pt-link"
                  @click="emit('pick-fuse', item.fuse.id, fuseTitle(item))"
                >
                  {{ fuseTitle(item) }}
                </button>
              </td>
              <td>{{ item.upstream || '未填' }}</td>
              <td class="pt-num">{{ item.fuse.ratingMa ? ampText(item.fuse.ratingMa) : '未填' }}</td>
              <td class="pt-num">{{ ampText(item.loadMa) }}</td>
              <td class="pt-num" :class="{ danger: item.status === 'overload' }">
                {{ ampText(item.totalMa) }}
              </td>
              <td class="pt-num">{{ item.requiredMa !== null ? ampCalc(item.requiredMa) : '—' }}</td>
              <td class="pt-num">
                {{ item.recommendedFuseMa !== null ? ampCalc(item.recommendedFuseMa) : '—' }}
              </td>
              <td class="pt-num">
                {{ item.utilizationPermille !== null ? `${(item.utilizationPermille / 10).toFixed(1)}%` : '—' }}
              </td>
              <td class="pt-num">{{ fuseWireHint(item) }}</td>
              <td>
                <span class="pt-pill" :class="statusTone(item.status)">
                  {{ POWER_STATUS_TEXT[item.status] ?? item.status }}
                </span>
              </td>
              <td>{{ fuseVerdict(item) }}</td>
              <td class="pt-formula">{{ fuseFormulaText(item, factorPct) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>

    <section v-if="feedRows.length" class="pt-block">
      <div class="pt-head">
        <b>配电盒馈电汇总表</b>
        <span>共 {{ feedRows.length }} 路 · 馈电额定与累计负载对比</span>
      </div>
      <div class="pt-scroll">
        <table class="pt-table">
          <thead>
            <tr>
              <th>配电盒</th>
              <th>馈电</th>
              <th>上游</th>
              <th>额定</th>
              <th>累计负载</th>
              <th>必要额定</th>
              <th>利用率</th>
              <th>缺电流孔数</th>
              <th>状态</th>
              <th>计算过程</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in feedRows" :key="row.key">
              <td>{{ row.box }}</td>
              <td>{{ row.feed.code || '—' }}</td>
              <td>{{ row.feed.upstream || row.feed.upstreamPort || '未填' }}</td>
              <td class="pt-num">{{ row.feed.ratingMa ? ampText(row.feed.ratingMa) : '未填' }}</td>
              <td class="pt-num" :class="{ danger: row.feed.overloaded }">{{ ampText(row.feed.totalMa) }}</td>
              <td class="pt-num">{{ row.feed.requiredMa !== null ? ampCalc(row.feed.requiredMa) : '—' }}</td>
              <td class="pt-num">
                {{
                  row.feed.ratingMa && row.feed.ratingMa > 0
                    ? `${((row.feed.totalMa / row.feed.ratingMa) * 100).toFixed(1)}%`
                    : '—'
                }}
              </td>
              <td class="pt-num">{{ row.feed.missingCurrent }}</td>
              <td>
                <span
                  class="pt-pill"
                  :class="feedTone(row.feed.overloaded, row.feed.missingCurrent, row.feed.ratingMa)"
                >
                  {{ feedText(row.feed.overloaded, row.feed.missingCurrent, row.feed.ratingMa) }}
                </span>
              </td>
              <td class="pt-formula">{{ feedFormulaText(row.feed, factorPct) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>

    <section v-if="grounds.length" class="pt-block">
      <div class="pt-head">
        <b>接地点核算表</b>
        <span>共 {{ grounds.length }} 个 · 按并接根数校核</span>
      </div>
      <div class="pt-scroll">
        <table class="pt-table">
          <thead>
            <tr>
              <th>接地点</th>
              <th>位置 / 型式</th>
              <th>固定形式</th>
              <th>已接根数</th>
              <th>上限</th>
              <th>状态</th>
              <th>已接孔位</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="item in grounds" :key="item.ground.id">
              <td>
                <button
                  type="button"
                  class="pt-link"
                  @click="emit('pick-ground', item.ground.id)"
                >
                  {{ item.ground.code || item.ground.id }}
                </button>
              </td>
              <td>{{ item.ground.place || '—' }}</td>
              <td>{{ item.ground.mount || '未填' }}</td>
              <td class="pt-num">{{ item.count }}</td>
              <td class="pt-num">{{ item.capacity }}</td>
              <td>
                <span class="pt-pill" :class="item.crowded ? 'danger' : 'ok'">
                  {{ item.crowded ? '拥挤' : '正常' }}
                </span>
              </td>
              <td class="pt-formula">{{ item.members.map((m) => m.title).join('、') || '还没接孔' }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  </div>
</template>

<style scoped src="./PowerCalcTable.css"></style>
