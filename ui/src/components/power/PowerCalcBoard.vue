<script setup lang="ts">
/**
 * 电源分配计算页签（只读核算结果）。
 *
 * 只画 + emit：读数据、草稿预览、保存都归 `PowerView`；点问题 / 保险丝 / 接地点
 * 通过事件回到电源页选中对应行。
 */
import { computed, ref, watch } from 'vue'
import { save as saveDialog } from '@tauri-apps/plugin-dialog'
import type { CalcIssueRow, FuseCalcRow, PowerCalcDoc } from '../../api/harness'
import { writeTextFile } from '../../api/system'
import { toastError, toastOk } from '../../ui/feedback'
import { ampText } from '../../ui/power'
import { buildPowerCalcCsv } from '../../ui/powerCalc'
import PowerCalcTable from './PowerCalcTable.vue'

const props = defineProps<{
  doc: PowerCalcDoc | null
  loading: boolean
  savingProfile: boolean
  error: string
  dirty: boolean
}>()

const emit = defineEmits<{
  jump: [issue: CalcIssueRow]
  'pick-fuse': [fuseId: string, code: string]
  'pick-ground': [groundId: string]
  'save-profile': [loadFactorPct: number]
}>()

const view = ref<'overview' | 'table' | 'fuses' | 'issues'>('overview')
const expanded = ref('')
const factorInput = ref(70)

watch(
  () => props.doc?.profile.loadFactorPct,
  (pct) => {
    if (pct) factorInput.value = pct
  },
  { immediate: true }
)

const factorInvalid = computed(
  () => !Number.isInteger(factorInput.value) || factorInput.value < 10 || factorInput.value > 100
)
const factorDirty = computed(() => factorInput.value !== props.doc?.profile.loadFactorPct)

function saveProfile(): void {
  if (factorInvalid.value || !factorDirty.value || props.savingProfile) return
  emit('save-profile', factorInput.value)
}

const doc = computed(() => props.doc)
const tableDoc = computed(() => doc.value as PowerCalcDoc)
const fuses = computed(() => doc.value?.fuses ?? [])
const boxes = computed(() => doc.value?.boxes ?? [])
const grounds = computed(() => doc.value?.grounds ?? [])
const issues = computed(() => doc.value?.issues ?? [])
const summary = computed(() => doc.value?.summary ?? null)

const statusText: Record<string, string> = {
  ok: '正常',
  overload: '过载',
  missingRating: '缺额定',
  unknown: '待补电流',
  spare: '备用'
}

function statusTone(status: string): string {
  if (status === 'overload') return 'danger'
  if (status === 'missingRating' || status === 'unknown') return 'warn'
  if (status === 'spare') return 'muted'
  return 'ok'
}

function fmt(ma: number | null | undefined): string {
  if (ma === null || ma === undefined) return '—'
  return ampText(ma)
}

function fmtWire(wire: number | null | undefined): string {
  if (wire === null || wire === undefined) return '未填'
  return `${(wire / 100).toFixed(wire % 10 === 0 ? 0 : 2)} mm²`
}

function fuseById(id: string): FuseCalcRow | null {
  return fuses.value.find((item) => item.fuse.id === id) ?? null
}

function fuseTitle(item: FuseCalcRow): string {
  return item.fuse.code.trim() || item.fuse.id
}

function pct(item: FuseCalcRow): number {
  const rating = item.fuse.ratingMa
  if (!rating || rating <= 0) return 0
  return Math.min(100, Math.round((item.totalMa / rating) * 100))
}

function feedPct(loadMa: number, ratingMa: number | null): number {
  if (!ratingMa || ratingMa <= 0) return 0
  return Math.min(100, Math.round((loadMa / ratingMa) * 100))
}

function toggleFuse(item: FuseCalcRow): void {
  const id = item.fuse.id
  expanded.value = expanded.value === id ? '' : id
}

function onIssue(issue: CalcIssueRow): void {
  emit('jump', issue)
}

function clickFuse(item: FuseCalcRow): void {
  emit('pick-fuse', item.fuse.id, fuseTitle(item))
}

async function exportCsv(): Promise<void> {
  if (!doc.value) return
  try {
    const path = await saveDialog({
      defaultPath: '电源分配核算.csv',
      filters: [{ name: 'CSV 表格', extensions: ['csv'] }]
    })
    if (!path) return
    await writeTextFile(path, buildPowerCalcCsv(doc.value))
    toastOk(`已导出电源分配核算：${path}`)
  } catch (err) {
    toastError(err, '导出电源分配核算')
  }
}
</script>

<template>
  <section class="pc-board">
    <div class="pc-top">
      <div class="pc-top-l">
        <b>电源分配核算</b>
        <span v-if="doc" class="pc-hint">
          必要额定 = 累计负载 ÷ 负载率
        </span>
        <span v-if="doc" class="pc-factor" :title="`项目级负载率（10%–100%），当前已保存 ${doc.profile.loadFactorPct}%`">
          <label for="pc-factor-input">负载率</label>
          <input
            id="pc-factor-input"
            v-model.number="factorInput"
            type="number"
            min="10"
            max="100"
            step="1"
            :disabled="savingProfile"
            :class="{ invalid: factorInvalid }"
          />
          <span>%</span>
          <button
            type="button"
            class="pc-factor-save"
            :disabled="factorInvalid || !factorDirty || savingProfile"
            @click="saveProfile"
          >
            {{ savingProfile ? '保存中…' : '保存为项目默认' }}
          </button>
        </span>
        <span v-if="loading" class="pc-state loading">正在核算…</span>
        <span v-else-if="dirty" class="pc-state draft">草稿预览</span>
      </div>
      <div class="pc-top-r">
        <div class="pc-seg">
          <button type="button" :class="{ on: view === 'overview' }" @click="view = 'overview'">总览</button>
          <button type="button" :class="{ on: view === 'table' }" @click="view = 'table'">明细表</button>
          <button type="button" :class="{ on: view === 'fuses' }" @click="view = 'fuses'">
            保险丝 {{ fuses.length }}
          </button>
          <button type="button" :class="{ on: view === 'issues' }" @click="view = 'issues'">
            问题 {{ issues.length }}
          </button>
        </div>
        <button type="button" class="pc-export" :disabled="!doc" @click="exportCsv">导出 CSV</button>
      </div>
    </div>

    <p v-if="error" class="pc-banner danger">核算失败：{{ error }}</p>
    <p v-if="doc?.unreadable.length" class="pc-banner warn">
      {{ doc.unreadable.join('；') }} —— 少一条线束，下面核算不完整
    </p>

    <div v-if="!doc && loading" class="pc-empty">正在扫描全部线束与接插件库…</div>
    <div v-else-if="!doc" class="pc-empty">还没拿到核算结果。切到「保险丝 / 接地点」补数据后会自动重算。</div>

    <template v-else>
      <div v-if="summary" class="pc-metrics">
        <div class="pc-metric">
          <span>在用保险丝</span>
          <b>{{ summary.loadedFuseCount }}<i>/{{ summary.fuseCount }}</i></b>
        </div>
        <div class="pc-metric" :class="{ danger: summary.overloadedFuses > 0 }">
          <span>过载保险丝</span>
          <b>{{ summary.overloadedFuses }}</b>
        </div>
        <div class="pc-metric" :class="{ warn: summary.missingRatingFuses > 0 }">
          <span>缺额定</span>
          <b>{{ summary.missingRatingFuses }}</b>
        </div>
        <div class="pc-metric" :class="{ warn: summary.unknownFuses > 0 }">
          <span>待补电流</span>
          <b>{{ summary.unknownFuses }}</b>
        </div>
        <div class="pc-metric" :class="{ danger: summary.overloadedFeeds > 0 }">
          <span>过载馈电</span>
          <b>{{ summary.overloadedFeeds }}</b>
        </div>
        <div class="pc-metric" :class="{ danger: summary.crowdedGrounds > 0 }">
          <span>拥挤搭铁</span>
          <b>{{ summary.crowdedGrounds }}</b>
        </div>
        <div class="pc-metric" :class="{ danger: summary.errorCount > 0 }">
          <span>错误</span>
          <b>{{ summary.errorCount }}</b>
        </div>
        <div class="pc-metric" :class="{ warn: summary.warningCount > 0 }">
          <span>提醒</span>
          <b>{{ summary.warningCount }}</b>
        </div>
      </div>

      <section v-if="doc" class="pc-formulas" aria-label="计算公式与口径">
        <div class="pc-formulas-head">
          <b>计算公式（当前口径）</b>
          <span>后端 carre-core 统一计算；下表把每条保险丝的数值代入过程也列了出来</span>
        </div>
        <div class="pc-formula-grid">
          <span><b>负载电流</b><em>I = P ÷ U（优先用实测 / 规格电流；仅给功率时按 12 V 标称电压算）</em></span>
          <span><b>累计负载</b><em>累计 = 本路直接负载 + 下游保险丝子树（同一负载只算一次）</em></span>
          <span><b>必要额定</b><em>必要额定 = 累计负载 ÷ 负载率（当前 {{ doc.profile.loadFactorPct }}%），向上取整到 mA</em></span>
          <span><b>推荐保险丝</b><em>≥ 必要额定的最小标准档（5 / 7.5 / 10 / 15 / … / 200 A）</em></span>
          <span><b>利用率</b><em>利用率 = 累计负载 ÷ 保险丝额定 × 100%</em></span>
          <span><b>推荐线径</b><em>首个 成束载流量 ≥ 孔位电流 的标准档（薄壁单根 30℃ × 成束系数 0.7）</em></span>
          <span><b>端子校核</b><em>孔位电流 &gt; 端子系列额定 → 端子过流</em></span>
          <span><b>馈电 / 搭铁</b><em>馈电总负载 &gt; 馈电额定 → 过载；搭铁并接根数 &gt; 固定形式上限 → 拥挤</em></span>
        </div>
      </section>

      <!-- 总览：馈电 + 保险丝摘要 + 接地点 -->
      <template v-if="view === 'overview'">
        <div v-if="boxes.length" class="pc-sec">
          <div class="pc-sec-head"><b>配电盒 / 馈电汇总</b></div>
          <div class="pc-feeds">
            <div v-for="box in boxes" :key="box.boxId" class="pc-box">
              <div class="pc-box-head">
                <b>{{ box.code || '未编号' }}</b>
                <span>{{ box.name }}</span>
                <em>{{ box.fuseCount }} 条保险丝 · {{ fmt(box.totalMa) }}</em>
              </div>
              <div v-for="feed in box.feeds" :key="`${box.boxId}-${feed.code}`" class="pc-feed" :class="{ danger: feed.overloaded }">
                <div class="pc-feed-top">
                  <b>{{ feed.code || '未命名馈电' }}</b>
                  <span class="src">← {{ feed.upstream || feed.upstreamPort || '上游未填' }}</span>
                  <span class="pc-pill" :class="feed.overloaded ? 'danger' : feed.missingCurrent ? 'warn' : 'ok'">
                    {{ feed.overloaded ? '总通道过载' : feed.missingCurrent ? '待补电流' : '正常' }}
                  </span>
                </div>
                <div class="pc-feed-nums">
                  <b>{{ fmt(feed.totalMa) }}</b>
                  <span>/ {{ feed.ratingMa ? fmt(feed.ratingMa) : '额定未填' }}</span>
                  <em v-if="feed.requiredMa">必要 {{ fmt(feed.requiredMa) }}</em>
                  <em v-if="feed.missingCurrent">{{ feed.missingCurrent }} 孔缺电流</em>
                </div>
                <div class="pc-bar" :class="feed.overloaded ? 'danger' : feed.missingCurrent ? 'warn' : 'ok'">
                  <i :style="{ width: `${feedPct(feed.totalMa, feed.ratingMa)}%` }" />
                </div>
                <div class="pc-feed-fuses">
                  <button
                    v-for="fid in feed.fuseIds"
                    :key="fid"
                    type="button"
                    class="pc-fuse-chip"
                    @click="fuseById(fid) && clickFuse(fuseById(fid)!)"
                  >
                    {{ fuseById(fid) ? fuseTitle(fuseById(fid)!) : fid }}
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>

        <div class="pc-sec">
          <div class="pc-sec-head">
            <b>保险丝核算</b>
            <button type="button" class="pc-link" @click="view = 'fuses'">查看全部 {{ fuses.length }}</button>
          </div>
          <div v-if="!fuses.length" class="pc-empty small">还没有保险丝</div>
          <div v-else class="pc-list">
            <button
              v-for="item in fuses.slice(0, 8)"
              :key="item.fuse.id"
              type="button"
              class="pc-row"
              @click="clickFuse(item)"
            >
              <span class="pc-code">{{ fuseTitle(item) }}</span>
              <span class="pc-where">{{ item.boxCode || '未进盒' }}{{ item.feedCode ? ` · ${item.feedCode}` : '' }}</span>
              <span class="pc-nums">
                <b>{{ fmt(item.totalMa) }}</b>
                <i>/ {{ item.fuse.ratingMa ? fmt(item.fuse.ratingMa) : '未填额定' }}</i>
              </span>
              <span class="pc-pill" :class="statusTone(item.status)">{{ statusText[item.status] ?? item.status }}</span>
            </button>
          </div>
        </div>

        <div v-if="grounds.length" class="pc-sec">
          <div class="pc-sec-head"><b>接地点核算</b></div>
          <div class="pc-grounds">
            <button
              v-for="item in grounds"
              :key="item.ground.id"
              type="button"
              class="pc-ground"
              :class="{ danger: item.crowded }"
              @click="emit('pick-ground', item.ground.id)"
            >
              <div class="pc-ground-top">
                <b>{{ item.ground.code || item.ground.id }}</b>
                <span>{{ item.ground.mount || '螺栓搭铁' }}</span>
              </div>
              <div class="pc-ground-nums">
                <b>{{ item.count }}</b><span>/ 上限 {{ item.capacity }} 根</span>
              </div>
              <div class="pc-bar" :class="item.crowded ? 'danger' : 'ok'">
                <i :style="{ width: `${Math.min(100, Math.round((item.count / Math.max(1, item.capacity)) * 100))}%` }" />
              </div>
              <div class="pc-ground-members">{{ item.members.slice(0, 3).map((m) => m.title).join('、') || '还没接孔' }}</div>
            </button>
          </div>
        </div>
      </template>

      <!-- 明细表：保险丝 / 馈电 / 搭铁逐行摊开 -->
      <template v-else-if="view === 'table'">
        <PowerCalcTable
          :doc="tableDoc"
          @pick-fuse="(fuseId: string, code: string) => emit('pick-fuse', fuseId, code)"
          @pick-ground="(groundId: string) => emit('pick-ground', groundId)"
        />
      </template>

      <!-- 保险丝明细 -->
      <template v-else-if="view === 'fuses'">
        <div v-if="!fuses.length" class="pc-empty">还没有保险丝</div>
        <div v-else class="pc-fuses">
          <div
            v-for="item in fuses"
            :key="item.fuse.id"
            class="pc-fuse-card"
            :class="statusTone(item.status)"
          >
            <button type="button" class="pc-fuse-main" @click="toggleFuse(item)">
              <span class="pc-code">{{ fuseTitle(item) }}</span>
              <span class="pc-fuse-meta">
                {{ item.fuse.kind || '型式未填' }} · {{ item.boxCode || item.fuse.place || '未进配电盒' }}
                <template v-if="item.feedCode"> · 馈电 {{ item.feedCode }}</template>
                · 上游 {{ item.upstream || '未填' }}
              </span>
              <span class="pc-pill" :class="statusTone(item.status)">{{ statusText[item.status] ?? item.status }}</span>
              <span class="pc-caret">{{ expanded === item.fuse.id ? '▾' : '▸' }}</span>
            </button>
            <div class="pc-fuse-nums">
              <div><span>本路直接</span><b>{{ fmt(item.loadMa) }}</b></div>
              <div><span>含下游累计</span><b>{{ fmt(item.totalMa) }}</b></div>
              <div><span>额定</span><b>{{ item.fuse.ratingMa ? fmt(item.fuse.ratingMa) : '未填' }}</b></div>
              <div><span>必要额定</span><b>{{ item.requiredMa ? fmt(item.requiredMa) : '—' }}</b></div>
              <div><span>推荐档位</span><b>{{ item.recommendedFuseMa ? fmt(item.recommendedFuseMa) : '—' }}</b></div>
              <div><span>利用率</span><b>{{ item.utilizationPermille !== null ? `${(item.utilizationPermille / 10).toFixed(1)}%` : '—' }}</b></div>
            </div>
            <div class="pc-bar" :class="statusTone(item.status)">
              <i :style="{ width: `${pct(item)}%` }" />
            </div>
            <div v-if="item.missingCurrent" class="pc-missing-note">{{ item.missingCurrent }} 个孔缺负载电流，累计不完整</div>
            <div v-if="item.childFuses.length" class="pc-children">
              下游保险丝：
              <button
                v-for="cid in item.childFuses"
                :key="cid"
                type="button"
                class="pc-fuse-chip"
                @click="fuseById(cid) && clickFuse(fuseById(cid)!)"
              >
                {{ fuseById(cid) ? fuseTitle(fuseById(cid)!) : cid }}
              </button>
            </div>
            <div v-if="expanded === item.fuse.id" class="pc-members">
              <div v-if="!item.members.length" class="pc-empty small">这条保险丝下还没有电源孔</div>
              <div v-for="m in item.members" :key="`${m.harnessId}:${m.connectorId}:${m.pin}`" class="pc-member">
                <span class="pc-member-title">{{ m.title }}</span>
                <span class="pc-member-cur" :class="{ warn: m.currentMa === null }">
                  {{ m.currentMa === null ? '缺电流' : fmt(m.currentMa) }}
                </span>
                <span
                  class="pc-member-spec"
                  :class="{ warn: m.wire !== null && m.recommendedWire !== null && m.recommendedWire > m.wire }"
                >
                  端子 {{ m.terminal || '未填' }}{{ m.terminalRatingMa ? `（${fmt(m.terminalRatingMa)}）` : '' }}
                  · 线径 {{ fmtWire(m.wire) }}{{ m.wireAmpacityMa ? `（载流 ${fmt(m.wireAmpacityMa)}）` : '' }}
                  <template v-if="m.recommendedWire !== null">
                    · 建议线径 {{ fmtWire(m.recommendedWire) }}
                  </template>
                </span>
              </div>
              <button type="button" class="pc-link" @click="clickFuse(item)">去编辑这条保险丝</button>
            </div>
          </div>
        </div>
      </template>

      <!-- 问题清单 -->
      <template v-else>
        <div v-if="!issues.length" class="pc-empty">没有核算问题。添加或修改数据后会自动重算。</div>
        <div v-else class="pc-issues">
          <button
            v-for="issue in issues"
            :key="issue.key"
            type="button"
            class="pc-issue"
            :class="issue.severity"
            @click="onIssue(issue)"
          >
            <span class="pc-issue-dot" />
            <span class="pc-issue-body">
              <b>{{ issue.title }}</b>
              <span>{{ issue.detail }}</span>
              <em>{{ issue.rule }} · {{ issue.key }}</em>
            </span>
            <span class="pc-issue-go">定位 ›</span>
          </button>
        </div>
      </template>
    </template>
  </section>
</template>

<style scoped src="./PowerCalcBoard.css"></style>
