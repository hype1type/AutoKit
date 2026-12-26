<script setup lang="ts">
/**
 * 电源分配 / 接地右栏检查器（方案 A）。
 *
 * 只画 + emit：改字段往 `PowerView` 回 patch（整行由它持有），删除 / 跳转也归它。
 * 本地未保存的行也能编辑，所以字段都从 `fuse` / `ground` 当前值渲染。
 */
import { computed, ref, watch } from 'vue'

import type {
  BoxRow,
  DeviceRow,
  FuseRow,
  FuseUseRow,
  GroundRow,
  PinUseRow
} from '../../api/harness'
import {
  FUSE_KINDS,
  GROUND_KINDS,
  GROUND_MOUNTS,
  SOURCE_CONSTANTS,
  ampText,
  effectiveBoxFeeds,
  emptyFuse,
  emptyGround,
  fuseTitle,
  groundCapacity,
  harnessCount,
  parseAmp,
  resolveFuseBoxFeed,
  sourceText
} from '../../ui/power'
import {
  rawPortRefWarning,
  resolveSourcePort,
  sourcePortLabel,
  sourcePortOptions
} from '../../ui/powerPorts'
import type { PowerTab } from '../../ui/powerWorkbench'

const props = defineProps<{
  kind: PowerTab
  fuse?: FuseRow | null
  ground?: GroundRow | null
  use?: FuseUseRow | null
  members: PinUseRow[]
  boxes: BoxRow[]
  fuses: FuseRow[]
  /** 器件清单：给「上游端口」下拉列器件端口，并解析已选端口。 */
  devices?: DeviceRow[]
  duplicate?: boolean
}>()

const emit = defineEmits<{
  'patch-fuse': [patch: Partial<FuseRow>]
  'patch-ground': [patch: Partial<GroundRow>]
  delete: []
  jump: [member: PinUseRow]
}>()

const fm = computed<FuseRow>(() => props.fuse ?? emptyFuse([]))
const gm = computed<GroundRow>(() => props.ground ?? emptyGround([]))
const u = computed<FuseUseRow>(() => {
  if (props.use) return props.use
  return {
    fuse: fm.value,
    members: [],
    loadMa: 0,
    chain: [fuseTitle(fm.value)],
    sourceText: sourceText(fm.value.upstream, props.fuses),
    overload: false
  }
})

const ratingText = computed(() =>
  fm.value.ratingMa === null || fm.value.ratingMa === undefined
    ? ''
    : String(fm.value.ratingMa / 1000)
)

const deviceList = computed<DeviceRow[]>(() => props.devices ?? [])
const upstreamPortOptions = computed(() => sourcePortOptions(deviceList.value, { includeNonSource: true }))
const upstreamPortLabel = computed(() => sourcePortLabel(fm.value.upstreamPort, deviceList.value))
const upstreamPortWarning = computed(() => {
  const raw = (fm.value.upstreamPort ?? '').trim()
  if (!raw) return ''
  const broken = rawPortRefWarning(raw, deviceList.value)
  if (broken) return broken
  return resolveSourcePort(raw, deviceList.value)?.warning ?? ''
})
const upstreamPortSelectOptions = computed(() => {
  const out = upstreamPortOptions.value.map((item) => ({
    value: item.value,
    label: item.roleOk ? item.label : `${item.label} · 非电源端`
  }))
  const raw = (fm.value.upstreamPort ?? '').trim()
  if (raw && !out.some((item) => item.value === raw)) {
    out.unshift({ value: raw, label: `${sourcePortLabel(raw, deviceList.value) || raw}（无法解析）` })
  }
  return out
})

/**
 * 输入框自己的文本草稿：不能在 `:model-value` 上直接绑 `ratingText`，
 * 否则每敲一个字都被算出来的旧值顶回去（界面表现为「填不进去」）。
 * 聚焦期间保留用户原文（`1.`、`.5` 这类中间态），失焦再回到规范显示。
 */
const ratingDraft = ref('')
const ratingEditing = ref(false)
watch(
  () => [props.fuse?.id, fm.value.ratingMa] as const,
  () => {
    if (!ratingEditing.value) ratingDraft.value = ratingText.value
  },
  { immediate: true }
)

const fuseLoadPct = computed(() => {
  const rating = fm.value.ratingMa
  if (rating === null || rating === undefined || rating <= 0) return 0
  return Math.max(0, Math.min(100, (u.value.loadMa / rating) * 100))
})

const loadPart = computed(() => ampText(u.value.loadMa))
const ratingPart = computed(() => ampText(fm.value.ratingMa))

const boxHead = computed(() => {
  const id = fm.value.boxId
  if (!id) return '未进配电盒'
  const box = props.boxes.find((item) => item.id === id)
  if (!box) return '未知盒体'
  const slot = (fm.value.slot ?? '').trim()
  return `${box.code || '—'}${slot ? ` · 槽 ${slot}` : ''}`
})

const fuseCardNote = computed(() => {
  const rating = fm.value.ratingMa
  if (rating === null || rating === undefined) return '额定未填，算不出余量'
  if (rating <= 0) return '额定为 0：任何负载都会超载'
  if (u.value.overload) return `超出 ${ampText(u.value.loadMa - rating)}`
  return `余量 ${ampText(rating - u.value.loadMa)}`
})

const fusePill = computed(() => {
  if (u.value.overload) return { text: '超载', tone: 'danger' }
  if (!props.members.length) return { text: '未挂孔', tone: 'muted' }
  return { text: '正常', tone: 'ok' }
})

const upstreamOptions = computed(() => {
  const out = SOURCE_CONSTANTS.map((value) => ({
    value,
    label: sourceText(value, props.fuses)
  }))
  for (const item of props.fuses) {
    if (!item.id || item === props.fuse) continue
    out.push({ value: item.id, label: `上游 ${item.code || '未编号'}` })
  }
  const raw = (fm.value.upstream ?? '').trim()
  if (raw && !out.some((item) => item.value === raw)) {
    out.push({ value: raw, label: sourceText(raw, props.fuses) })
  }
  return out
})

const kindOptions = computed(() => {
  const base = props.kind === 'fuse' ? FUSE_KINDS : GROUND_KINDS
  const current = (props.kind === 'fuse' ? fm.value.kind : gm.value.kind ?? '').trim()
  const out = base.map((value) => ({ value, label: value }))
  if (current && !out.some((item) => item.value === current)) {
    out.push({ value: current, label: current })
  }
  return out
})

const mountOptions = computed(() => {
  const current = (gm.value.mount ?? '').trim()
  const out = GROUND_MOUNTS.map((value) => ({ value, label: value }))
  if (current && !out.some((item) => item.value === current)) {
    out.push({ value: current, label: current })
  }
  return out
})

const boxOptions = computed(() => {
  const out = props.boxes
    .filter((box) => Boolean(box.id))
    .map((box) => ({
      value: box.id,
      label: `${box.code || '—'} ${box.name || '未命名盒体'}`
    }))
  const current = fm.value.boxId ?? ''
  if (current && !out.some((item) => item.value === current)) {
    out.push({ value: current, label: '未知盒体' })
  }
  return out
})

const selectedBox = computed<BoxRow | null>(
  () => props.boxes.find((box) => box.id === (fm.value.boxId ?? '')) ?? null
)
const resolvedFeed = computed(() => resolveFuseBoxFeed(fm.value, selectedBox.value))
const feedOptions = computed(() => {
  const box = selectedBox.value
  if (!box) return []
  const out = effectiveBoxFeeds(box).map((feed) => ({
    value: feed.code,
    label: `${feed.code || '—'} ← ${sourceText(feed.upstream, props.fuses)}`
  }))
  const current = (fm.value.feed ?? '').trim()
  if (current && !out.some((item) => String(item.value ?? '').toLowerCase() === current.toLowerCase())) {
    out.push({ value: current, label: `${current}（不在盒内）` })
  }
  return out
})
const feedWarning = computed(() => {
  const box = selectedBox.value
  if (!box || resolvedFeed.value) return ''
  return `在配电盒 ${box.code || '未编号'} 里对不上任何馈电：补一路馈电或指定所属馈电`
})

const groundCap = computed(() => groundCapacity(gm.value.mount))
const groundCount = computed(() => props.members.length)
const groundOver = computed(() => groundCount.value > groundCap.value)
const groundFull = computed(() => groundCount.value > 0 && groundCount.value === groundCap.value)
const groundPipCount = computed(() => Math.max(groundCap.value, groundCount.value))
const groundPips = computed(() => Array.from({ length: groundPipCount.value }, (_, index) => index))
const groundRemainText = computed(() => {
  if (groundOver.value) {
    return `超过「${gm.value.mount || '螺栓搭铁'}」上限 ${groundCap.value} 根`
  }
  if (!groundCount.value) return '还没接孔'
  if (groundFull.value) return `已满载（上限 ${groundCap.value} 根）`
  return `还可以接 ${groundCap.value - groundCount.value} 根`
})
const groundPill = computed(() => {
  if (groundOver.value) return { text: '超过容量', tone: 'danger' }
  if (groundFull.value) return { text: '满载', tone: 'warn' }
  if (!groundCount.value) return { text: '未接孔', tone: 'muted' }
  return { text: '正常', tone: 'ok' }
})

function patchFuse(patch: Partial<FuseRow>): void {
  emit('patch-fuse', patch)
}

function patchGround(patch: Partial<GroundRow>): void {
  emit('patch-ground', patch)
}

function onRatingInput(value: string | number): void {
  const text = String(value ?? '')
  ratingDraft.value = text
  if (!text.trim()) {
    patchFuse({ ratingMa: null })
    return
  }
  const parsed = parseAmp(text)
  if (parsed !== null) patchFuse({ ratingMa: parsed })
}

function onRatingFocus(): void {
  ratingEditing.value = true
}

function onRatingBlur(): void {
  ratingEditing.value = false
  ratingDraft.value = ratingText.value
}

function onBoxChange(value: string): void {
  patchFuse({ boxId: value || undefined, feed: undefined })
}

function isSourceChip(index: number): boolean {
  return index > 0 && index === u.value.chain.length - 1
}
</script>

<template>
  <aside class="pw-inspector">
    <template v-if="kind === 'fuse'">
      <div class="insp-head">
        <span class="insp-badge">
          <svg viewBox="0 0 24 24">
            <rect x="4" y="8" width="16" height="8" rx="2" />
            <path d="M8 8V6m8 2V6M8 18v-2m8 2v-2M9 12h6" />
          </svg>
        </span>
        <div class="insp-title">
          <div class="insp-title-row">
            <b>{{ fm.code || '未编号' }}</b>
            <span class="pw-pill" :class="fusePill.tone">{{ fusePill.text }}</span>
          </div>
          <span class="insp-sub">{{ fm.kind || '型式未填' }} · {{ fm.place || '位置未填' }}</span>
        </div>
        <button type="button" class="insp-del" title="删除保险丝" @click="emit('delete')">✕</button>
      </div>

      <div class="insp-body">
        <div class="load-card">
          <div class="load-head">负载 / 额定 <b>{{ boxHead }}</b></div>
          <div class="big-nums" :class="{ danger: u.overload }">
            <b>{{ loadPart }}</b><span> / {{ ratingPart }}</span>
          </div>
          <div class="pw-bar" :class="u.overload ? 'danger' : !members.length ? 'warn' : 'ok'">
            <i :style="{ width: `${fuseLoadPct}%` }" />
          </div>
          <div class="load-foot">
            <span :class="{ danger: u.overload }">{{ fuseCardNote }}</span>
            <span class="right">{{ members.length }} 孔 · {{ harnessCount(members) }} 束</span>
          </div>
        </div>

        <div class="sec-head"><b>上游链路</b></div>
        <div class="chain">
          <template v-for="(item, index) in u.chain" :key="`${item}-${index}`">
            <span v-if="index > 0" class="arrow">→</span>
            <span
              class="chain-chip"
              :class="{ current: index === 0, src: isSourceChip(index) }"
              :title="item"
            >
              {{ item }}
            </span>
          </template>
          <span v-if="!fm.upstream.trim() && !(fm.upstreamPort ?? '').trim()" class="chain-none">未写上游</span>
        </div>
        <div v-if="(fm.upstreamPort ?? '').trim()" class="chain-port-line">
          上游端口：<b>{{ upstreamPortLabel || fm.upstreamPort }}</b>
        </div>
        <div v-if="upstreamPortWarning" class="pw-warn-line">{{ upstreamPortWarning }}</div>

        <div class="sec-head"><b>属性</b></div>
        <div v-if="duplicate" class="pw-warn-line">编号与另一条重复：孔会指混，保存前先改开。</div>
        <div v-if="feedWarning" class="pw-warn-line">{{ feedWarning }}</div>
        <div class="pw-form">
          <label class="fld">
            <span>编号</span>
            <el-input
              :model-value="fm.code"
              class="mono"
              :class="{ dup: duplicate }"
              size="small"
              @update:model-value="(value: string) => patchFuse({ code: value })"
            />
          </label>
          <label class="fld">
            <span>额定 (A)</span>
            <el-input
              :model-value="ratingDraft"
              class="mono"
              size="small"
              placeholder="空 = 没填"
              @focus="onRatingFocus"
              @blur="onRatingBlur"
              @update:model-value="onRatingInput"
            />
          </label>
          <label class="fld">
            <span>型式</span>
            <el-select
              :model-value="fm.kind"
              size="small"
              filterable
              allow-create
              default-first-option
              @update:model-value="(value: string) => patchFuse({ kind: value })"
            >
              <el-option v-for="item in kindOptions" :key="item.value" :label="item.label" :value="item.value" />
            </el-select>
          </label>
          <label class="fld">
            <span>上游</span>
            <el-select
              :model-value="fm.upstream"
              size="small"
              filterable
              allow-create
              default-first-option
              @update:model-value="(value: string) => patchFuse({ upstream: value })"
            >
              <el-option v-for="item in upstreamOptions" :key="item.value" :label="item.label" :value="item.value" />
            </el-select>
          </label>
          <label class="fld span2">
            <span>上游端口</span>
            <el-select
              :model-value="fm.upstreamPort ?? ''"
              size="small"
              clearable
              filterable
              placeholder="可选：从器件供电端口直接取电（优先于上游标签）"
              @update:model-value="(value: string) => patchFuse({ upstreamPort: value || undefined })"
            >
              <el-option
                v-for="item in upstreamPortSelectOptions"
                :key="item.value"
                :label="item.label"
                :value="item.value"
              />
            </el-select>
          </label>
          <label class="fld">
            <span>配电盒</span>
            <el-select
              :model-value="fm.boxId ?? ''"
              size="small"
              clearable
              filterable
              placeholder="未进配电盒"
              @update:model-value="onBoxChange"
            >
              <el-option v-for="item in boxOptions" :key="item.value" :label="item.label" :value="item.value" />
            </el-select>
          </label>
          <label class="fld">
            <span>盒内馈电</span>
            <el-select
              :model-value="fm.feed ?? ''"
              size="small"
              clearable
              filterable
              :disabled="!selectedBox"
              :placeholder="selectedBox ? '自动按上游匹配' : '先选配电盒'"
              @update:model-value="(value: string) => patchFuse({ feed: value || undefined })"
            >
              <el-option v-for="item in feedOptions" :key="item.value" :label="item.label" :value="item.value" />
            </el-select>
          </label>
          <label class="fld">
            <span>槽位</span>
            <el-input
              :model-value="fm.slot ?? ''"
              class="mono"
              size="small"
              placeholder="12"
              @update:model-value="(value: string) => patchFuse({ slot: value || undefined })"
            />
          </label>
          <label class="fld span2">
            <span>位置</span>
            <el-input
              :model-value="fm.place"
              size="small"
              placeholder="发动机舱左前"
              @update:model-value="(value: string) => patchFuse({ place: value })"
            />
          </label>
          <label class="fld span2">
            <span>备注</span>
            <el-input
              :model-value="fm.remark"
              size="small"
              @update:model-value="(value: string) => patchFuse({ remark: value })"
            />
          </label>
        </div>

        <div class="sec-head">
          <b>挂在这儿的孔</b>
          <span>{{ members.length }} 个</span>
        </div>
        <div v-if="members.length" class="member-list">
          <button
            v-for="(member, index) in members"
            :key="`${member.harnessId}-${member.connectorId}-${member.pin}-${index}`"
            type="button"
            class="member-row"
            @click="emit('jump', member)"
          >
            <span class="member-dot" />
            <div class="mrow-main">
              <b>{{ member.title }}</b>
              <span>{{ member.desc || member.signal || '—' }}</span>
            </div>
            <div class="mrow-side">
              <span class="harness-pill">{{ member.harnessCode }}</span>
              <em>{{ member.currentMa === null ? '—' : ampText(member.currentMa) }}</em>
            </div>
          </button>
        </div>
        <div v-else class="pw-empty-mini">还没挂孔。去线束的孔位表，把「类型」设成电源，再选上这条保险丝。</div>
        <div class="insp-hint">点一行跳到那条线束；归属在孔位表里改。</div>
      </div>
    </template>

    <template v-else>
      <div class="insp-head">
        <span class="insp-badge ground">
          <svg viewBox="0 0 24 24">
            <path d="M12 3v9M5 12h14M8 16h8M10.5 20h3" />
          </svg>
        </span>
        <div class="insp-title">
          <div class="insp-title-row">
            <b>{{ gm.code || '未编号' }}</b>
            <span class="pw-pill" :class="groundPill.tone">{{ groundPill.text }}</span>
          </div>
          <span class="insp-sub">{{ gm.place || '位置未填' }} · {{ gm.kind || '型式未填' }}</span>
        </div>
        <button type="button" class="insp-del" title="删除接地点" @click="emit('delete')">✕</button>
      </div>

      <div class="insp-body">
        <div class="load-card">
          <div class="load-head">接地容量 <b>{{ groundCount }} / {{ groundCap }} 根</b></div>
          <div class="big-nums" :class="{ danger: groundOver, warn: groundFull }">
            <b>{{ groundCount }}</b><span> / {{ groundCap }} 根线</span>
          </div>
          <div class="pips" :class="{ danger: groundOver, warn: groundFull }">
            <i v-for="index in groundPips" :key="index" class="pip" :class="{ fill: index < groundCount }" />
          </div>
          <div class="load-foot">
            <span>{{ gm.mount || '固定形式未填' }}</span>
            <span class="right">跨 {{ harnessCount(members) }} 条线束</span>
          </div>
          <div v-if="groundOver" class="load-note danger">{{ groundRemainText }}</div>
        </div>

        <div class="sec-head"><b>属性</b></div>
        <div v-if="duplicate" class="pw-warn-line">编号与另一条重复：孔会指混，保存前先改开。</div>
        <div class="pw-form">
          <label class="fld">
            <span>编号</span>
            <el-input
              :model-value="gm.code"
              class="mono"
              :class="{ dup: duplicate }"
              size="small"
              @update:model-value="(value: string) => patchGround({ code: value })"
            />
          </label>
          <label class="fld">
            <span>型式</span>
            <el-select
              :model-value="gm.kind"
              size="small"
              filterable
              allow-create
              default-first-option
              @update:model-value="(value: string) => patchGround({ kind: value })"
            >
              <el-option v-for="item in kindOptions" :key="item.value" :label="item.label" :value="item.value" />
            </el-select>
          </label>
          <label class="fld span2">
            <span>位置</span>
            <el-input
              :model-value="gm.place"
              size="small"
              placeholder="左前轮罩螺柱"
              @update:model-value="(value: string) => patchGround({ place: value })"
            />
          </label>
          <label class="fld">
            <span>固定形式</span>
            <el-select
              :model-value="gm.mount"
              size="small"
              clearable
              filterable
              allow-create
              default-first-option
              placeholder="未填（按螺栓上限）"
              @update:model-value="(value: string) => patchGround({ mount: value ?? '' })"
            >
              <el-option v-for="item in mountOptions" :key="item.value" :label="item.label" :value="item.value" />
            </el-select>
          </label>
          <label class="fld">
            <span>备注</span>
            <el-input
              :model-value="gm.remark"
              size="small"
              @update:model-value="(value: string) => patchGround({ remark: value })"
            />
          </label>
        </div>

        <div class="sec-head">
          <b>压在这儿的孔</b>
          <span>{{ members.length }} 个</span>
        </div>
        <div v-if="members.length" class="member-list">
          <button
            v-for="(member, index) in members"
            :key="`${member.harnessId}-${member.connectorId}-${member.pin}-${index}`"
            type="button"
            class="member-row ground"
            @click="emit('jump', member)"
          >
            <span class="member-dot" />
            <div class="mrow-main">
              <b>{{ member.title }}</b>
              <span>{{ member.desc || member.signal || '—' }}</span>
            </div>
            <div class="mrow-side">
              <span class="harness-pill">{{ member.harnessCode }}</span>
              <em>{{ member.currentMa === null ? '—' : ampText(member.currentMa) }}</em>
            </div>
          </button>
        </div>
        <div v-else class="pw-empty-mini">还没接孔。去线束的孔位表，把「类型」设成接地，再选上这个接地点。</div>
        <div class="insp-hint">点一行跳到那条线束；归属在孔位表里改。</div>
      </div>
    </template>
  </aside>
</template>

<style scoped src="./PowerInspector.css"></style>
