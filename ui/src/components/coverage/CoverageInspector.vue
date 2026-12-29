<script setup lang="ts">
/**
 * 资料进度右栏检查器（304px）：选中分组的挂图状态、组内编号、图来源、
 * 校核文件与分组动作。
 *
 * 纯展示：所有动作 emit 给 CoverageView（导航走唯一入口 `requestNav`）。
 */
import { computed } from 'vue'
import { ArrowRight, Check, CopyDocument, FolderOpened } from '@element-plus/icons-vue'

import type { CheckOverview } from '../../api/checks'
import type { GroupCoverage } from '../../api/parser'
import { groupGap, hasSlot } from '../../ui/coverage'
import CoverageCheckRow from './CoverageCheckRow.vue'

const props = defineProps<{
  group: GroupCoverage | null
  slotNames: string[]
  check: CheckOverview | null
  picked: ReadonlySet<string>
  groupMode: boolean
  /** Android 安装端：分组重置动作（拆成独立 / 恢复自动分组）不暴露。 */
  android?: boolean
}>()

const emit = defineEmits<{
  (e: 'navigate', code: string): void
  (e: 'pick', code: string): void
  (e: 'dedupe'): void
  (e: 'split'): void
  (e: 'auto'): void
  (e: 'import-check'): void
  (e: 'delete-check'): void
}>()

const gap = computed(() =>
  props.group ? groupGap(props.group) : { kind: 'ok' as const, missing: [] }
)

const statusText = computed(() => {
  if (!props.group) return ''
  if (gap.value.kind === 'ok') return '齐全'
  if (gap.value.kind === 'empty') return '未挂图'
  return `待补 ${gap.value.missing.length}`
})

const statusClass = computed(() => {
  if (gap.value.kind === 'ok') return 'ok'
  if (gap.value.kind === 'empty') return 'bad'
  return 'warn'
})

function pageText(group: GroupCoverage): string {
  return group.page > 0 ? `P${group.page}` : '无页次'
}

function onChip(code: string) {
  if (props.groupMode) emit('pick', code)
  else emit('navigate', code)
}

function chipTitle(code: string): string {
  return props.groupMode ? `勾选 / 取消 ${code}` : `在标准件目录中打开 ${code}`
}
</script>

<template>
  <aside class="cov-right">
    <div v-if="!group" class="empty">
      <el-empty description="从左侧清单选一个分组" :image-size="60" />
    </div>
    <template v-else>
      <div class="ins-scroll">
        <div class="ins-head">
          <div class="ih-tags">
            <span class="page-badge">{{ pageText(group) }}</span>
            <span class="tag" :class="{ manual: group.manual }">
              {{ group.manual ? '手动分组' : '自动分组' }}
            </span>
            <span class="fill" />
            <span class="tag" :class="statusClass">
              {{ gap.kind === 'ok' ? '✓ ' : '! ' }}{{ statusText }}
            </span>
          </div>
          <h2>
            {{ group.codes[0] }}
            <small :title="group.title">{{ group.title || group.key }}</small>
          </h2>
          <div class="ih-sub">{{ group.codes.length }} 个编号 · 图来源 {{ group.source || '—' }}</div>
        </div>

        <div class="sec">
          <div class="sec-t">
            挂图状态<span>{{ slotNames.join(' / ') }}</span>
          </div>
          <div
            v-for="(slot, i) in slotNames"
            :key="slot"
            class="ins-slot"
            :class="{ miss: !hasSlot(group, i) }"
          >
            <template v-if="hasSlot(group, i)">
              <span class="is-ico"><el-icon><Check /></el-icon></span>
              <div class="is-main">
                <b>{{ slot }}</b>
                <span>已挂图 · 本组 {{ group.slotHave[i] ?? 0 }} / {{ group.total || group.codes.length }} 个编号</span>
              </div>
              <button
                type="button"
                class="ibtn"
                :title="`在目录中查看 ${group.source || group.codes[0]}`"
                @click="emit('navigate', group.source || group.codes[0])"
              >
                <el-icon><ArrowRight /></el-icon>
              </button>
            </template>
            <template v-else>
              <span class="is-ico">!</span>
              <div class="is-main">
                <b>{{ slot }}</b>
                <span>缺图 · 待补齐</span>
              </div>
              <button type="button" class="mini-btn" @click="emit('navigate', group.codes[0])">去补图</button>
            </template>
          </div>
        </div>

        <div class="sec">
          <div class="sec-t">
            组内编号<span>{{ group.codes.length }} 个{{ groupMode ? ' · 点选以并组 / 拆组' : '' }}</span>
          </div>
          <div class="chips">
            <button
              v-for="code in group.codes"
              :key="code"
              type="button"
              class="code-chip"
              :class="{ picked: picked.has(code) }"
              :title="chipTitle(code)"
              @click="onChip(code)"
            >
              <i v-if="group.codes.length > 1 && group.source === code" class="src-dot" />{{ code }}
            </button>
          </div>
        </div>

        <div class="sec">
          <div class="sec-t">图来源</div>
          <div class="source-box">
            <el-icon><FolderOpened /></el-icon>
            <div class="sb-main">
              <b v-if="group.source">
                {{
                  group.codes.length > 1
                    ? `图来自 ${group.source}，同组 ${group.codes.length} 个编号共用`
                    : `图存在 ${group.source} 自己的目录里`
                }}
              </b>
              <b v-else>这一组还没有挂图来源</b>
              <span>{{ group.source ? `组内图片实际存放在 ${group.source} 的目录` : '补齐任意一栏后会在这里显示来源编号' }}</span>
            </div>
          </div>
        </div>

        <div class="sec">
          <div class="sec-t">校核文件<span>按组 · 同页共用</span></div>
          <CoverageCheckRow
            :check="check"
            @import="emit('import-check')"
            @delete="emit('delete-check')"
          />
        </div>
      </div>

      <div class="ins-actions">
        <button type="button" class="act primary wide" @click="emit('navigate', group.codes[0])">
          <el-icon><ArrowRight /></el-icon>在目录中打开原图
        </button>
        <button type="button" class="act" @click="emit('dedupe')">
          <el-icon><CopyDocument /></el-icon>组内去重…
        </button>
        <button v-if="!android" type="button" class="act" @click="emit('split')">拆成独立</button>
        <button v-if="!android" type="button" class="act" @click="emit('auto')">恢复自动分组</button>
      </div>
    </template>
  </aside>
</template>

<style scoped>
.cov-right {
  width: 304px;
  flex: none;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
}

.empty {
  flex: 1;
  display: grid;
  place-items: center;
}

.ins-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.ins-head {
  padding: 13px 14px 10px;
  border-bottom: 1px solid var(--color-border-lighter);
}

.ih-tags {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-bottom: 6px;
}

.fill {
  flex: 1;
}

.page-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 32px;
  height: 20px;
  padding: 0 5px;
  border-radius: var(--radius-control);
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
}

.tag {
  display: inline-flex;
  align-items: center;
  height: 19px;
  padding: 0 6px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.tag.manual {
  color: var(--color-accent-soft-fg);
  background: var(--color-accent-soft-subtle);
  border-color: var(--color-accent-border);
}

.tag.ok {
  color: var(--color-success);
  background: var(--color-success-soft);
  border-color: color-mix(in srgb, var(--color-success) 28%, transparent);
}

.tag.warn {
  color: var(--color-warning);
  background: var(--color-warning-soft);
  border-color: color-mix(in srgb, var(--color-warning) 28%, transparent);
}

.tag.bad {
  color: var(--color-danger);
  background: var(--color-danger-soft);
  border-color: color-mix(in srgb, var(--color-danger) 28%, transparent);
}

.ins-head h2 {
  margin: 0;
  display: flex;
  align-items: baseline;
  gap: 6px;
  font-family: var(--font-mono);
  font-size: 17px;
  font-weight: var(--font-weight-bold);
  letter-spacing: -0.2px;
}

.ins-head h2 small {
  font-family: var(--font-ui);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-medium);
  color: var(--color-text-muted);
  letter-spacing: 0;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.ih-sub {
  margin-top: 4px;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.sec {
  padding: 10px 14px;
  border-bottom: 1px solid var(--color-border-lighter);
}

.sec-t {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 7px;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-secondary);
}

.sec-t span {
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-normal);
  color: var(--color-text-faint);
}

.ins-slot {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px;
  margin-bottom: 5px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
}

.ins-slot:last-child {
  margin-bottom: 0;
}

.ins-slot.miss {
  border-color: color-mix(in srgb, var(--color-warning) 30%, var(--color-border-subtle));
  background: var(--color-warning-soft);
}

.is-ico {
  width: 18px;
  height: 18px;
  flex: none;
  border-radius: 50%;
  display: grid;
  place-items: center;
  background: var(--color-success-soft);
  color: var(--color-success);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-bold);
  font-family: var(--font-mono);
}

.is-ico .el-icon {
  font-size: var(--font-size-xs);
}

.ins-slot.miss .is-ico {
  background: var(--color-warning-soft);
  border: 1px solid color-mix(in srgb, var(--color-warning) 35%, transparent);
  color: var(--color-warning);
}

.is-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  line-height: 1.3;
}

.is-main b {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
}

.is-main span {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.ins-slot.miss .is-main span {
  color: var(--color-warning);
}

.ibtn {
  width: 22px;
  height: 22px;
  flex: none;
  padding: 0;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
}

.ibtn:hover {
  background: var(--color-surface-hover);
  color: var(--color-text);
}


.mini-btn {
  height: 23px;
  flex: none;
  padding: 0 7px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.mini-btn:hover {
  border-color: var(--color-border-strong);
  background: var(--color-surface-hover);
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.code-chip {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 23px;
  padding: 0 6px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: var(--color-text);
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  line-height: 1;
  white-space: nowrap;
  transition: all var(--transition-fast);
}

.code-chip:hover {
  border-color: var(--color-accent);
  color: var(--color-accent-soft-fg);
  background: var(--color-accent-soft-subtle);
}

.code-chip.picked {
  background: var(--color-accent);
  border-color: var(--color-accent);
  color: var(--color-text-on-accent);
}

.src-dot {
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: var(--color-accent);
}

.code-chip.picked .src-dot {
  background: var(--color-text-on-accent);
}

.source-box {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 7px 9px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface-subtle);
}

.source-box > .el-icon {
  font-size: var(--font-size-lg);
  color: var(--color-text-faint);
}

.sb-main {
  min-width: 0;
  display: flex;
  flex-direction: column;
  line-height: 1.35;
}

.sb-main b {
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
}

.sb-main span {
  font-size: var(--font-size-2xs);
  color: var(--color-text-muted);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.ins-actions {
  flex: none;
  padding: 10px 14px 12px;
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 6px;
  border-top: 1px solid var(--color-border-lighter);
  background: var(--color-surface);
}

.act {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  height: 28px;
  padding: 0 8px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  white-space: nowrap;
}

.act:hover {
  background: var(--color-surface-hover);
  border-color: var(--color-border-strong);
}

.act .el-icon {
  font-size: var(--font-size-sm);
}

.act.primary {
  background: var(--color-accent);
  border-color: var(--color-accent);
  color: var(--color-text-on-accent);
  font-weight: var(--font-weight-medium);
}

.act.primary:hover {
  background: var(--color-accent-deep);
  border-color: var(--color-accent-deep);
}

.act.wide {
  grid-column: 1 / -1;
}

@media (max-width: 1180px) {
  .cov-right {
    width: 280px;
  }
}
</style>