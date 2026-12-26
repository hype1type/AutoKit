<script setup lang="ts">
/**
 * 端子查询右栏：选中代号的详情检查器。
 *
 * 大代号 + 名称 + 命中提示 + 属性 2×2 卡片 + 别名 / 备注 + 同组其他代号 + 来源说明。
 * 纯展示：选中的条目由父组件持有，复制 / 点同组条目只 emit。
 */
import { computed } from 'vue'
import { CopyDocument } from '@element-plus/icons-vue'

import type { TerminalEntry } from '../../api/terminal'
import {
  groupNameOf,
  groupToneOf,
  type GroupStat
} from '../../ui/terminalQuery'

const props = defineProps<{
  entry: TerminalEntry | null
  hitNote: string
  bookName: string
  bookId: string
  groups: GroupStat[]
  siblings: TerminalEntry[]
}>()

const emit = defineEmits<{
  (e: 'copy'): void
  (e: 'pick', code: string): void
}>()

const groupName = computed(() => (props.entry ? groupNameOf(props.entry) : ''))
const groupTone = computed(() => `gt-${groupToneOf(groupName.value, props.groups)}`)
const aliases = computed(() => props.entry?.aliases ?? [])
const wireText = computed(() => {
  const wire = props.entry?.wire
  return typeof wire === 'number' ? `${wire} mm²` : '—'
})
</script>

<template>
  <aside class="term-detail">
    <template v-if="entry">
      <div class="detail-scroll">
        <div class="crumbs">
          <i class="rail-dot" :class="groupTone" />
          <span>{{ groupName }}</span>
          <template v-if="entry.kind">
            <span class="sep">·</span>
            <span>{{ entry.kind }}</span>
          </template>
        </div>

        <div class="hero">
          <div class="code-big">{{ entry.code }}</div>
          <button type="button" class="btn-copy" @click="emit('copy')">
            <el-icon class="btn-ico"><CopyDocument /></el-icon>
            复制代号
          </button>
        </div>
        <div class="name-big">{{ entry.name || '（没写名称）' }}</div>

        <div v-if="hitNote" class="hit-note">
          <i class="hi">i</i>
          <span>{{ hitNote }}</span>
        </div>

        <div class="stat-grid">
          <div class="stat">
            <span class="k">分组</span>
            <span class="v" :title="entry.group || '—'">{{ entry.group || '—' }}</span>
          </div>
          <div class="stat">
            <span class="k">类型</span>
            <span class="v" :title="entry.kind || '—'">{{ entry.kind || '—' }}</span>
          </div>
          <div class="stat">
            <span class="k">方向</span>
            <span class="v">{{ entry.dir || '—' }}</span>
          </div>
          <div class="stat">
            <span class="k">建议线径</span>
            <span class="v">{{ wireText }}</span>
          </div>
        </div>

        <div class="section">
          <h3>
            别名
            <em v-if="aliases.length">{{ aliases.length }}</em>
          </h3>
          <div class="chips">
            <template v-if="aliases.length">
              <span v-for="alias in aliases" :key="alias" class="chip mono">{{ alias }}</span>
            </template>
            <span v-else class="muted">—</span>
          </div>
        </div>

        <div class="section">
          <h3>备注</h3>
          <div v-if="entry.note" class="note-card">{{ entry.note }}</div>
          <div v-else class="note-card is-empty">—</div>
        </div>

        <template v-if="siblings.length">
          <div class="divider" />
          <div class="section related-sec">
            <h3>
              同组其他代号
              <em>{{ siblings.length }}</em>
            </h3>
            <div class="related">
              <button
                v-for="item in siblings"
                :key="item.code"
                type="button"
                class="rel"
                @click="emit('pick', item.code)"
              >
                <code>{{ item.code }}</code>
                <span>{{ item.name || '—' }}</span>
              </button>
            </div>
          </div>
        </template>
      </div>

      <div class="detail-foot">
        这一条来自「{{ bookName }}」· 代号表在
        <code>carre/data/terminal-codes/{{ bookId }}.json</code>，可直接用记事本改。
      </div>
    </template>

    <div v-else class="empty">
      <span class="empty-ico">
        <svg
          viewBox="0 0 24 24"
          width="19"
          height="19"
          fill="none"
          stroke="currentColor"
          stroke-width="1.9"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M8 4v4M12 4v4M16 4v4M8 16v4M12 16v4M16 16v4" />
          <rect x="4" y="8" width="16" height="8" rx="2" />
        </svg>
      </span>
      <b>没有选中的代号</b>
      <p>在中间列表选一条，或调整左边的分组 / 类型。</p>
    </div>
  </aside>
</template>

<style scoped>
.term-detail {
  min-width: 0;
  min-height: 0;
  height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
}

.detail-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 17px 20px;
}

.crumbs {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 7px;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.crumbs .sep {
  opacity: 0.5;
}

.rail-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex: none;
  display: inline-block;
}

.gt-0 {
  background: var(--tag-tone-0-fg);
}
.gt-1 {
  background: var(--tag-tone-1-fg);
}
.gt-2 {
  background: var(--tag-tone-2-fg);
}
.gt-3 {
  background: var(--tag-tone-3-fg);
}
.gt-4 {
  background: var(--tag-tone-4-fg);
}

.hero {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.code-big {
  min-width: 0;
  margin-top: 2px;
  font-family: var(--font-mono);
  font-size: 34px;
  font-weight: 800;
  line-height: 1.1;
  letter-spacing: 0.01em;
  color: var(--color-text);
  word-break: break-all;
}

.btn-copy {
  flex: none;
  height: 28px;
  padding: 0 11px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font: 600 12px/1 var(--font-ui);
  display: inline-flex;
  align-items: center;
  gap: 6px;
  cursor: pointer;
  white-space: nowrap;
  transition: background var(--transition-fast), border-color var(--transition-fast);
}

.btn-copy:hover {
  background: var(--color-surface-hover);
  border-color: var(--color-border-strong);
  color: var(--color-text);
}

.btn-ico {
  font-size: var(--font-size-md);
}

.name-big {
  margin-top: 8px;
  font-size: 16px;
  font-weight: var(--font-weight-semibold);
  line-height: 1.5;
  color: var(--color-text);
}

.hit-note {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  margin-top: 10px;
  padding: 7px 9px;
  border-radius: var(--radius-md);
  background: var(--color-accent-soft);
  border: 1px solid var(--color-accent-border);
  color: var(--color-accent-soft-fg);
  font-size: var(--font-size-sm);
  line-height: 1.55;
}

.hit-note .hi {
  flex: none;
  width: 15px;
  height: 15px;
  margin-top: 1px;
  border-radius: 50%;
  background: var(--color-accent);
  color: var(--color-text-on-accent);
  display: grid;
  place-items: center;
  font-size: var(--font-size-2xs);
  font-weight: 800;
  font-style: normal;
  line-height: 1;
}

.stat-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 7px;
  margin-top: 14px;
}

.stat {
  min-width: 0;
  padding: 7px 9px;
  border-radius: var(--radius-md);
  background: var(--color-surface-subtle);
  border: 1px solid var(--color-border-subtle);
}

.stat .k {
  display: block;
  margin-bottom: 2px;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.stat .v {
  display: block;
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.section {
  margin-top: 15px;
}

.section h3 {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0 0 7px;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
  color: var(--color-text-muted);
  letter-spacing: 0.02em;
}

.section h3 em {
  font-style: normal;
  font-weight: var(--font-weight-semibold);
  font-size: var(--font-size-xs);
  padding: 1px 6px;
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.chip {
  display: inline-flex;
  align-items: center;
  height: 22px;
  padding: 0 8px;
  border-radius: var(--radius-md);
  background: var(--color-chip-bg);
  border: 1px solid var(--color-border-subtle);
  color: var(--color-chip-text);
  font-size: var(--font-size-sm);
  line-height: 1;
  white-space: nowrap;
}

.chip.mono {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
}

.muted {
  color: var(--color-text-muted);
}

.note-card {
  padding: 9px 10px;
  border-radius: var(--radius-md);
  background: var(--color-surface-subtle);
  border: 1px solid var(--color-border-subtle);
  border-left: 3px solid var(--color-accent-border);
  font-size: var(--font-size-sm);
  line-height: 1.75;
  color: var(--color-text-secondary);
  word-break: break-word;
}

.note-card.is-empty {
  color: var(--color-text-muted);
  border-left-color: var(--color-border);
}

.divider {
  height: 1px;
  margin: 15px 0;
  background: var(--color-border-subtle);
}

.related-sec {
  margin-top: 0;
}

.related {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 6px;
}

.rel {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  padding: 7px 9px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-md);
  background: var(--color-surface-subtle);
  cursor: pointer;
  text-align: left;
  transition: border-color var(--transition-fast), background var(--transition-fast);
}

.rel:hover {
  border-color: var(--color-accent-border);
  background: var(--color-surface-hover);
}

.rel code {
  flex: none;
  max-width: 62px;
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
  line-height: 1.3;
  color: var(--color-accent-soft-fg);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rel span {
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.detail-foot {
  flex: none;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  padding: 9px 20px;
  border-top: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
  font-size: var(--font-size-xs);
  line-height: 1.5;
  color: var(--color-text-muted);
}

.detail-foot code {
  padding: 1px 4px;
  border-radius: var(--radius-xs);
  background: var(--color-surface-muted);
  color: var(--color-text-secondary);
  font-family: var(--font-mono);
  font-size: var(--font-size-2xs);
}

.empty {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 28px 22px;
  text-align: center;
  color: var(--color-text-muted);
}

.empty-ico {
  width: 40px;
  height: 40px;
  margin-bottom: 2px;
  border-radius: var(--radius-xl);
  background: var(--color-surface-muted);
  color: var(--color-text-faint);
  display: grid;
  place-items: center;
}

.empty b {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.empty p {
  margin: 0;
  max-width: 280px;
  font-size: var(--font-size-sm);
  line-height: 1.75;
  color: var(--color-text-muted);
}
</style>