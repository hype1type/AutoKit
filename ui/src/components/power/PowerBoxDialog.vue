<script setup lang="ts">
/**
 * 配电盒 / 保险丝盒管理弹窗（方案 A 左栏「管理」入口）。
 *
 * 只画 + emit：盒体的增删改都归 `PowerView`，这里不持副本。
 * 一只盒可以有**多路盒内馈电 / 虚拟母线**（BAT / IG / ACC），每路自己填上游；
 * 保险丝再按「配电盒 + 馈电 + 槽位」落位，避免把多路进线错误并成一根。
 */
import type { BoxFeedRow, BoxRow, DeviceRow, FuseRow } from '../../api/harness'
import { SOURCE_CONSTANTS, effectiveBoxFeeds, sourceText } from '../../ui/power'
import { resolveSourcePort, sourcePortOptions } from '../../ui/powerPorts'

const props = defineProps<{
  modelValue: boolean
  boxes: BoxRow[]
  fuses: FuseRow[]
  /** 器件清单：给每路馈电的「上游端口」下拉列源端口。 */
  devices?: DeviceRow[]
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  add: []
  patch: [index: number, patch: Partial<BoxRow>]
  remove: [index: number]
}>()

function feedsOf(box: BoxRow): BoxFeedRow[] {
  return effectiveBoxFeeds(box)
}

function upstreamOptions(box: BoxRow, current: string): Array<{ value: string; label: string }> {
  const out = SOURCE_CONSTANTS.map((value) => ({
    value,
    label: sourceText(value, props.fuses)
  }))
  for (const other of props.boxes) {
    if (other === box || !other.id) continue
    if (out.some((item) => item.value === other.id)) continue
    out.push({ value: other.id, label: `上游盒体 ${other.code || '未编号'}` })
  }
  for (const fuse of props.fuses) {
    if (!fuse.id || (box.id && fuse.boxId === box.id)) continue
    if (out.some((item) => item.value === fuse.id)) continue
    const owner = fuse.boxId ? props.boxes.find((item) => item.id === fuse.boxId) : null
    const suffix = owner?.code ? `（${owner.code}）` : ''
    out.push({ value: fuse.id, label: `上游保险丝 ${fuse.code || '未编号'}${suffix}` })
  }
  const raw = (current ?? '').trim()
  if (raw && !out.some((item) => item.value === raw)) {
    out.push({ value: raw, label: sourceText(raw, props.fuses) })
  }
  return out
}

function fuseCount(box: BoxRow): number {
  if (!box.id) return 0
  return props.fuses.filter((fuse) => fuse.boxId === box.id).length
}

function slotCountText(box: BoxRow): string {
  const count = Number(box.slotCount ?? 0) || 0
  return count > 0 ? String(Math.floor(count)) : ''
}

function patchSlotCount(index: number, raw: string): void {
  const parsed = Math.floor(Number(raw) || 0)
  emit('patch', index, { slotCount: Math.max(0, Math.min(200, parsed)) })
}

/** 每次改馈电都顺手同步旧版单路 `supply`，老数据/老版本读到的不至于为空。 */
function commitFeeds(index: number, next: BoxFeedRow[]): void {
  const clean = next.map((feed) => ({
    code: (feed.code ?? '').trim(),
    upstream: (feed.upstream ?? '').trim(),
    upstreamPort: (feed.upstreamPort ?? '').trim(),
    ratingMa: feed.ratingMa ?? null
  }))
  const first = clean.find((feed) => feed.code || feed.upstream || feed.upstreamPort)
  const supply = first ? first.upstream || first.code : ''
  emit('patch', index, { feeds: clean, supply })
}

/** 馈电额定（A）输入转 mA；空 = 未填。 */
function patchFeedRating(box: BoxRow, index: number, feedIndex: number, raw: string): void {
  const text = String(raw ?? '').trim()
  if (!text) {
    patchFeed(box, index, feedIndex, { ratingMa: null })
    return
  }
  const value = Number(text)
  if (!Number.isFinite(value) || value < 0) return
  patchFeed(box, index, feedIndex, { ratingMa: Math.round(value * 1000) })
}

function feedRatingText(feed: BoxFeedRow): string {
  const ma = feed.ratingMa
  if (ma === null || ma === undefined) return ''
  return ma % 1000 === 0 ? String(ma / 1000) : String((ma / 1000).toFixed(1))
}

const deviceList = (): DeviceRow[] => props.devices ?? []
const feedPortOptions = () =>
  sourcePortOptions(deviceList(), { includeNonSource: true }).map((item) => ({
    value: item.value,
    label: item.roleOk ? item.label : `${item.label} · 非电源端`
  }))
const feedPortWarning = (raw?: string): string => {
  const text = (raw ?? '').trim()
  if (!text) return ''
  return resolveSourcePort(text, deviceList())?.warning ?? ''
}

function patchFeed(
  box: BoxRow,
  index: number,
  feedIndex: number,
  patch: Partial<BoxFeedRow>
): void {
  const next = feedsOf(box).map((feed) => ({ ...feed }))
  const target = next[feedIndex]
  if (!target) return
  Object.assign(target, patch)
  commitFeeds(index, next)
}

function removeFeed(box: BoxRow, index: number, feedIndex: number): void {
  const next = feedsOf(box).filter((_, i) => i !== feedIndex)
  commitFeeds(index, next)
}

function addFeed(box: BoxRow, index: number): void {
  const feeds = feedsOf(box).map((feed) => ({ ...feed }))
  const taken = new Set(feeds.map((feed) => String(feed.code ?? '').trim().toLowerCase()))
  const preferred = SOURCE_CONSTANTS.find((code) => !taken.has(code.toLowerCase()))
  let code = preferred ?? ''
  if (!code) {
    let number = feeds.length + 1
    while (taken.has(`feed-${number}`)) number += 1
    code = `FEED-${number}`
  }
  feeds.push({ code, upstream: code, upstreamPort: '', ratingMa: null })
  commitFeeds(index, feeds)
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    width="780px"
    append-to-body
    :show-close="false"
    class="pw-box-dialog"
    @update:model-value="(value: boolean) => emit('update:modelValue', value)"
  >
    <template #header>
      <div class="dlg-head">
        <div>
          <b>配电盒 / 保险丝盒</b>
          <span>一只盒可有多路盒内馈电 / 母线；保险丝用「配电盒 + 馈电 + 槽位」落位</span>
        </div>
        <span class="fill" />
        <button type="button" class="add-btn" @click="emit('add')">+ 新增配电盒</button>
      </div>
    </template>

    <div v-if="boxes.length" class="box-list">
      <div v-for="(box, index) in boxes" :key="box.id || `new-${index}`" class="box-card">
        <div class="box-top">
          <el-input
            :model-value="box.code"
            size="small"
            placeholder="IP-1"
            @update:model-value="(value: string) => emit('patch', index, { code: value })"
          />
          <el-input
            :model-value="box.name"
            size="small"
            placeholder="仪表板保险丝盒"
            @update:model-value="(value: string) => emit('patch', index, { name: value })"
          />
          <el-input
            :model-value="slotCountText(box)"
            size="small"
            type="number"
            min="0"
            max="200"
            title="槽位总数：填 10 就按 1~10 排槽位网格；0 = 不设"
            placeholder="槽位总数"
            @update:model-value="(value: string) => patchSlotCount(index, value)"
          />
          <span class="slot-count">
            {{ box.id ? `${fuseCount(box)} 条保险丝` : '保存后挂保险丝' }}
          </span>
          <button
            type="button"
            class="del-btn"
            title="删除配电盒"
            @click="emit('remove', index)"
          >
            ✕
          </button>
        </div>

        <div class="feed-head">
          <span>盒内馈电 / 虚拟母线</span>
          <button type="button" class="feed-add" @click="addFeed(box, index)">+ 加一路馈电</button>
        </div>
        <div v-if="feedsOf(box).length" class="feed-list">
          <div v-for="(feed, feedIndex) in feedsOf(box)" :key="feedIndex" class="feed-row">
            <el-input
              :model-value="feed.code"
              size="small"
              placeholder="馈电代号 BAT / IG / ACC"
              @update:model-value="(value: string) => patchFeed(box, index, feedIndex, { code: value })"
            />
            <span class="arrow">←</span>
            <el-select
              :model-value="feed.upstream"
              size="small"
              filterable
              allow-create
              default-first-option
              placeholder="上游来源"
              @update:model-value="(value: string) => patchFeed(box, index, feedIndex, { upstream: value })"
            >
              <el-option
                v-for="item in upstreamOptions(box, feed.upstream)"
                :key="item.value"
                :label="item.label"
                :value="item.value"
              />
            </el-select>
            <el-input
              :model-value="feedRatingText(feed)"
              size="small"
              type="number"
              min="0"
              placeholder="额定 A（可选）"
              title="这一路馈电 / 母线的额定电流；填了才判总通道过载"
              @update:model-value="(value: string) => patchFeedRating(box, index, feedIndex, value)"
            />
            <el-select
              :model-value="feed.upstreamPort ?? ''"
              size="small"
              clearable
              filterable
              placeholder="上游端口（可选，优先）"
              @update:model-value="(value: string) => patchFeed(box, index, feedIndex, { upstreamPort: value || '' })"
            >
              <el-option
                v-for="item in feedPortOptions()"
                :key="item.value"
                :label="item.label"
                :value="item.value"
              />
            </el-select>
            <button
              type="button"
              class="feed-del"
              title="删除这一路馈电"
              @click="removeFeed(box, index, feedIndex)"
            >
              ✕
            </button>
            <div v-if="feedPortWarning(feed.upstreamPort)" class="feed-port-note">
              {{ feedPortWarning(feed.upstreamPort) }}
            </div>
          </div>
        </div>
        <div v-else class="feed-empty">
          这只盒还没有馈电进线；加一路（如 BAT）或在保险丝里按上游自动匹配。
        </div>
      </div>
    </div>
    <div v-else class="dlg-empty">
      还没有配电盒。点「新增配电盒」建一个（比如 IP-1 仪表板保险丝盒），保险丝的配电盒字段才有得选。
    </div>

    <template #footer>
      <el-button size="small" @click="emit('update:modelValue', false)">关闭</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.dlg-head {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.dlg-head > div {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.dlg-head b {
  font-size: var(--font-size-lg);
  color: var(--color-text);
}

.dlg-head span {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.fill {
  flex: 1;
}

.add-btn {
  height: 28px;
  padding: 0 10px;
  border-radius: var(--radius-control);
  border: 1px solid var(--color-border);
  background: var(--color-surface);
  color: var(--color-text);
  font-size: var(--font-size-sm);
  cursor: pointer;
  white-space: nowrap;
}

.add-btn:hover {
  border-color: var(--color-accent-border);
  color: var(--color-accent-soft-fg);
  background: var(--color-accent-soft);
}

.box-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-height: 56vh;
  overflow: auto;
  padding-right: 2px;
}

.box-card {
  display: flex;
  flex-direction: column;
  gap: 7px;
  padding: 8px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface-subtle);
}

.box-top {
  display: grid;
  grid-template-columns: 92px minmax(120px, 1fr) 104px 92px 28px;
  gap: 6px;
  align-items: center;
}

.feed-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-top: 2px;
  border-top: 1px dashed var(--color-border-subtle);
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.feed-add {
  height: 24px;
  padding: 0 8px;
  border-radius: var(--radius-control);
  border: 1px solid var(--color-border);
  background: var(--color-surface);
  color: var(--color-text);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.feed-add:hover {
  border-color: var(--color-accent-border);
  color: var(--color-accent-soft-fg);
  background: var(--color-accent-soft);
}

.feed-list {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.feed-row {
  display: grid;
  grid-template-columns: 150px 18px minmax(140px, 1fr) minmax(160px, 1fr) 26px;
  gap: 6px;
  align-items: center;
}

.feed-port-note {
  grid-column: 1 / -1;
  margin-top: -2px;
  font-size: var(--font-size-2xs);
  color: var(--pw-warn, #b26a00);
}

.arrow {
  text-align: center;
  color: var(--color-text-faint);
  font-size: var(--font-size-xs);
}

.feed-empty {
  padding: 6px 8px;
  border: 1px dashed var(--color-border-subtle);
  border-radius: var(--radius-control);
  color: var(--color-text-faint);
  font-size: var(--font-size-xs);
}

.box-card :deep(.el-input__wrapper),
.box-card :deep(.el-select__wrapper) {
  border-radius: var(--radius-control);
  min-height: 27px;
  font-size: var(--font-size-sm);
}

.box-card :deep(.el-select) {
  width: 100%;
}

.slot-count {
  font-size: var(--font-size-2xs);
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.del-btn,
.feed-del {
  width: 26px;
  height: 26px;
  border-radius: var(--radius-control);
  border: 1px solid var(--color-border);
  background: var(--color-surface);
  color: var(--color-text-faint);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.del-btn:hover,
.feed-del:hover {
  color: var(--color-danger);
  border-color: var(--color-danger);
  background: var(--color-danger-soft);
}

.dlg-empty {
  padding: 20px 14px;
  border: 1px dashed var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
  line-height: 1.7;
  text-align: center;
}
</style>