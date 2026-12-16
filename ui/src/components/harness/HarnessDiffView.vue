<script setup lang="ts">
/**
 * 历史版本与当前版本的差异展示：**以当前版本为基准**。
 *
 * 方向固定为「当前版本（基准） → 选中的历史版本」，也就是「如果恢复到这个历史版本，
 * 会发生什么」：
 * - 左列「新增」：历史版本有、当前版本没有（恢复后会加上）；修改项展示恢复后的历史值。
 * - 右列「删减」：当前版本有、历史版本没有（恢复后会去掉）；修改项展示当前值。
 *
 * 后端 `harnessCompare(history, '')` 的左右是「历史 → 当前」，所以这里按恢复方向
 * 做符号映射：后端 removed（历史有当前无）→ 新增列，后端 added（当前有历史无）→ 删减列。
 * 修改项两边都列：新增列取 `before`（历史值），删减列取 `after`（当前值）。
 */
import { computed } from 'vue'
import type { HarnessDiff } from '../../api/harness'

const props = defineProps<{
  diff: HarnessDiff | null
  historyCaption: string
  loading: boolean
  hasActive: boolean
}>()

interface DiffFieldView {
  name: string
  value: string
}

interface DiffCard {
  change: 'added' | 'removed' | 'changed'
  tag: string
  label: string
  note: string
  fields: DiffFieldView[]
}

interface DiffGroup {
  key: string
  title: string
  items: DiffCard[]
}

/** 以当前版本为基准统计：新增 = 历史有当前无，删减 = 当前有历史无，修改 = 字段变化。 */
const summary = computed(() => {
  let add = 0
  let del = 0
  let mod = 0
  for (const section of props.diff?.sections ?? []) {
    add += section.removed
    del += section.added
    mod += section.changed
  }
  return { add, del, mod }
})

function buildGroups(side: 'add' | 'del'): DiffGroup[] {
  const groups: DiffGroup[] = []
  for (const section of props.diff?.sections ?? []) {
    const items: DiffCard[] = []
    for (const row of section.rows) {
      if (side === 'add') {
        if (row.change === 'removed') {
          items.push({ change: 'added', tag: '新增', label: row.label, note: row.note, fields: [] })
        } else if (row.change === 'changed') {
          items.push({
            change: 'changed',
            tag: '修改 · 恢复后',
            label: row.label,
            note: row.note,
            fields: row.fields.map((field) => ({ name: field.field, value: field.before || '（空）' }))
          })
        }
      } else {
        if (row.change === 'added') {
          items.push({ change: 'removed', tag: '删减', label: row.label, note: row.note, fields: [] })
        } else if (row.change === 'changed') {
          items.push({
            change: 'changed',
            tag: '修改 · 当前值',
            label: row.label,
            note: row.note,
            fields: row.fields.map((field) => ({ name: field.field, value: field.after || '（空）' }))
          })
        }
      }
    }
    if (items.length) groups.push({ key: section.key, title: section.title, items })
  }
  return groups
}

const addedGroups = computed(() => buildGroups('add'))
const removedGroups = computed(() => buildGroups('del'))
</script>

<template>
  <div class="diff-summary">
    <span class="summary-title">以当前版本为基准</span>
    <span class="summary-desc">恢复这个历史版本将：</span>
    <span class="summary-item add">新增 {{ summary.add }} 项</span>
    <span class="summary-item del">删减 {{ summary.del }} 项</span>
    <span class="summary-item mod">修改 {{ summary.mod }} 项</span>
  </div>

  <div class="diff-scroll" v-loading="loading">
    <div v-if="!hasActive" class="empty-tip">左边选一份历史版本开始对比。</div>
    <template v-else-if="diff">
      <div v-if="!diff.sections.length" class="same-box">
        历史版本与当前版本内容一致，无需恢复。
      </div>
      <div v-else class="diff-columns">
        <section class="diff-col add">
          <header class="col-head">
            <div class="col-title-row">
              <span class="col-title">新增</span>
              <span class="col-count">
                新增 {{ summary.add }}<template v-if="summary.mod"> · 含修改 {{ summary.mod }}</template>
              </span>
            </div>
            <span class="col-sub">历史版本有 · 当前版本没有（恢复后会加上）</span>
          </header>
          <div class="col-content">
            <div v-if="!addedGroups.length" class="col-empty">恢复不会新增内容</div>
            <template v-for="group in addedGroups" :key="group.key">
              <div class="group-title">{{ group.title }}</div>
              <div
                v-for="(item, index) in group.items"
                :key="`${group.key}-${item.label}-${index}`"
                class="diff-card"
                :class="item.change"
              >
                <div class="card-head">
                  <span class="badge">{{ item.tag }}</span>
                  <span class="label">{{ item.label }}</span>
                </div>
                <div v-if="item.note" class="note">{{ item.note }}</div>
                <div v-if="item.fields.length" class="fields">
                  <div v-for="field in item.fields" :key="field.name" class="field">
                    <span class="f-name">{{ field.name }}</span>
                    <span class="f-val">{{ field.value }}</span>
                  </div>
                </div>
              </div>
            </template>
          </div>
        </section>

        <section class="diff-col del">
          <header class="col-head">
            <div class="col-title-row">
              <span class="col-title">删减</span>
              <span class="col-count">
                删减 {{ summary.del }}<template v-if="summary.mod"> · 含修改 {{ summary.mod }}</template>
              </span>
            </div>
            <span class="col-sub">当前版本有 · 历史版本没有（恢复后会去掉）</span>
          </header>
          <div class="col-content">
            <div v-if="!removedGroups.length" class="col-empty">恢复不会删减内容</div>
            <template v-for="group in removedGroups" :key="group.key">
              <div class="group-title">{{ group.title }}</div>
              <div
                v-for="(item, index) in group.items"
                :key="`${group.key}-${item.label}-${index}`"
                class="diff-card"
                :class="item.change"
              >
                <div class="card-head">
                  <span class="badge">{{ item.tag }}</span>
                  <span class="label">{{ item.label }}</span>
                </div>
                <div v-if="item.note" class="note">{{ item.note }}</div>
                <div v-if="item.fields.length" class="fields">
                  <div v-for="field in item.fields" :key="field.name" class="field">
                    <span class="f-name">{{ field.name }}</span>
                    <span class="f-val">{{ field.value }}</span>
                  </div>
                </div>
              </div>
            </template>
          </div>
        </section>
      </div>
    </template>
  </div>
</template>

<style scoped>
.diff-summary {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 12px;
  padding: 7px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
  font-size: 11.5px;
  color: var(--muted);
}

.summary-title {
  font-weight: 700;
  color: var(--text);
}

.summary-item {
  display: inline-flex;
  align-items: center;
  padding: 0 7px;
  border-radius: 3px;
  font-weight: 600;
  line-height: 19px;
  white-space: nowrap;
}

.summary-item.add {
  color: var(--ok);
  background: color-mix(in srgb, var(--ok) 14%, transparent);
}

.summary-item.del {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 14%, transparent);
}

.summary-item.mod {
  color: var(--card-title-warn);
  background: color-mix(in srgb, var(--card-title-warn) 16%, transparent);
}

.diff-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 12px;
}

.empty-tip {
  padding: 10px 6px;
  font-size: 12px;
  line-height: 1.7;
  color: var(--muted);
}

.same-box {
  padding: 18px;
  border: 1px dashed var(--border);
  border-radius: 6px;
  text-align: center;
  font-size: 12.5px;
  color: var(--ok);
}

.diff-columns {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: 12px;
  align-items: start;
}

.diff-col {
  min-width: 0;
  border: 1px solid var(--border);
  border-radius: 6px;
  overflow: hidden;
  background: var(--panel);
}

.diff-col.add {
  border-color: color-mix(in srgb, var(--ok) 38%, var(--border));
}

.diff-col.del {
  border-color: color-mix(in srgb, var(--danger) 38%, var(--border));
}

.col-head {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 8px 10px;
  border-bottom: 1px solid var(--border);
}

.diff-col.add .col-head {
  background: color-mix(in srgb, var(--ok) 9%, transparent);
}

.diff-col.del .col-head {
  background: color-mix(in srgb, var(--danger) 9%, transparent);
}

.col-title-row {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
}

.col-title {
  font-size: 13px;
  font-weight: 700;
}

.diff-col.add .col-title {
  color: var(--ok);
}

.diff-col.del .col-title {
  color: var(--danger);
}

.col-count {
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
}

.col-sub {
  font-size: 10.5px;
  color: var(--muted);
}

.col-content {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px;
}

.col-empty {
  padding: 16px 8px;
  text-align: center;
  font-size: 12px;
  color: var(--hint-text);
}

.group-title {
  padding: 2px 2px 0;
  font-size: 11px;
  font-weight: 600;
  color: var(--muted);
}

.diff-card {
  min-width: 0;
  padding: 7px 8px;
  border-left: 3px solid transparent;
  border-radius: 4px;
}

.diff-col.add .diff-card {
  border-left-color: var(--ok);
  background: color-mix(in srgb, var(--ok) 8%, transparent);
}

.diff-col.del .diff-card {
  border-left-color: var(--danger);
  background: color-mix(in srgb, var(--danger) 8%, transparent);
}

.card-head {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 6px;
  min-width: 0;
}

.badge {
  flex: 0 0 auto;
  padding: 1px 6px;
  border-radius: 3px;
  font-size: 10.5px;
  font-weight: 600;
  line-height: 17px;
}

.diff-col.add .badge {
  color: var(--ok);
  background: color-mix(in srgb, var(--ok) 16%, transparent);
  border: 1px solid color-mix(in srgb, var(--ok) 50%, transparent);
}

.diff-col.del .badge {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 16%, transparent);
  border: 1px solid color-mix(in srgb, var(--danger) 50%, transparent);
}

.diff-card.changed .badge {
  color: var(--card-title-warn);
  background: color-mix(in srgb, var(--card-title-warn) 16%, transparent);
  border-color: color-mix(in srgb, var(--card-title-warn) 50%, transparent);
}

.label {
  font-size: 12px;
  color: var(--text);
  word-break: break-all;
}

.note {
  margin-top: 3px;
  font-size: 11px;
  color: var(--muted);
  word-break: break-all;
}

.fields {
  display: flex;
  flex-direction: column;
  gap: 3px;
  margin-top: 5px;
  padding-top: 4px;
  border-top: 1px dashed var(--border);
}

.field {
  display: grid;
  grid-template-columns: 74px minmax(0, 1fr);
  gap: 6px;
  font-size: 11.5px;
}

.f-name {
  color: var(--muted);
}

.f-val {
  padding: 1px 4px;
  border-radius: 3px;
  word-break: break-all;
}

.diff-col.add .f-val {
  color: var(--ok);
  background: color-mix(in srgb, var(--ok) 10%, transparent);
}

.diff-col.del .f-val {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 10%, transparent);
}
</style>