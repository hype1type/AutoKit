<script setup lang="ts">
/**
 * 端子代号 · 条目区右栏（检查器）：选中那一条的完整表单。
 *
 * 一次只管一条：代号 / 名称 / 别名（可增删的标签）/ 分组 / 线径 / 类型 / 方向 / 备注，
 * 底部「删除这一条」。和「端子查询」页是同一种左右结构，只是右栏可编辑。
 *
 * 字段**直接改父组件传进来的那条对象**（不另存副本）：保存单位是整册草稿，
 * 这里再持一份，保存时必然漏 —— 同 `EntryTable` 的口径（AGENTS §1.2）。
 * 每次改动 emit `dirty`，由父组件标脏。
 */
import { ref } from 'vue'
import { ArrowDown, ArrowUp, Delete } from '@element-plus/icons-vue'
import type { InputInstance } from 'element-plus'

import type { TerminalEntry } from '../../api/terminal'
import DraftInput from '../common/DraftInput.vue'

const props = defineProps<{
  entry: TerminalEntry
  /** 第几条 / 共几条（筛选后的序号：改着改着能知道翻到哪了）。 */
  pos: number
  total: number
}>()

const emit = defineEmits<{
  (e: 'dirty'): void
  (e: 'remove'): void
  /** 上一条 / 下一条（-1 / +1）：边界由父组件夹住。 */
  (e: 'step', delta: number): void
}>()

/** 别名输入框里还没回车的半截文字。 */
const aliasInput = ref('')
const codeInput = ref<InputInstance | null>(null)

/**
 * 把别名输入框里的文字落进 `entry.aliases`（回车 / 逗号 / 点走 / 切条目前都调）。
 *
 * 去重不分大小写（和后端「册内唯一，不分大小写」同一个口径），重复的静默跳过。
 */
function commitAlias(raw: string = aliasInput.value) {
  aliasInput.value = ''
  const parts = String(raw ?? '')
    .split(/[,，、;；]+/)
    .map((item) => item.trim())
    .filter(Boolean)
  if (!parts.length) return
  if (!props.entry.aliases) props.entry.aliases = []
  const aliases = props.entry.aliases
  let added = false
  for (const part of parts) {
    if (!aliases.some((a) => String(a ?? '').toLowerCase() === part.toLowerCase())) {
      aliases.push(part)
      added = true
    }
  }
  if (added) emit('dirty')
}

function onAliasKeydown(ev: KeyboardEvent) {
  if (ev.isComposing) return
  if (ev.key === 'Enter' || ev.key === ',' || ev.key === '，') {
    ev.preventDefault()
    commitAlias()
  }
}

function removeAlias(index: number) {
  if (!props.entry.aliases) return
  props.entry.aliases.splice(index, 1)
  emit('dirty')
}

/** 线径一格：空就是没建议值（`null`，不是 0）。 */
function wireText(entry: TerminalEntry): string {
  return typeof entry.wire === 'number' ? String(entry.wire) : ''
}

function onWire(value: string): void {
  const raw = String(value ?? '').trim()
  if (!raw) {
    props.entry.wire = null
  } else {
    const num = Number(raw)
    // `0.` 这类半截字先别清掉旧值，草稿由输入框留着；认成有效正数才回写
    if (Number.isFinite(num) && num > 0) props.entry.wire = num
  }
  emit('dirty')
}

function touch() {
  emit('dirty')
}

/** 「加一条」之后把光标放到代号那格（父组件在 nextTick 后调）。 */
function focusCode() {
  codeInput.value?.focus()
}

defineExpose({ commitAlias, focusCode })
</script>

<template>
  <aside class="split-insp">
    <div class="ins-head">
      <span class="ins-code">{{ entry.code || '—' }}</span>
      <span class="ins-pos">第 {{ pos + 1 }} 条 / {{ total }}</span>
      <span class="ins-nav">
        <el-button
          size="small"
          text
          :icon="ArrowUp"
          :disabled="pos <= 0"
          title="上一条（↑）"
          @click="emit('step', -1)"
        />
        <el-button
          size="small"
          text
          :icon="ArrowDown"
          :disabled="pos >= total - 1"
          title="下一条（↓）"
          @click="emit('step', 1)"
        />
      </span>
    </div>

    <label class="fld">
      <span class="fld-l">代号 <i>册内唯一，是键</i></span>
      <el-input
        ref="codeInput"
        v-model="entry.code"
        size="small"
        class="mono"
        placeholder="如 15a"
        @update:model-value="touch"
      />
    </label>

    <label class="fld">
      <span class="fld-l">名称 <i>填进孔位的「功能描述」</i></span>
      <el-input
        v-model="entry.name"
        size="small"
        placeholder="这个代号是干什么的"
        @update:model-value="touch"
      />
    </label>

    <div class="fld">
      <span class="fld-l">别名 <i>回车添加，可多个</i></span>
      <div class="chips-edit">
        <span v-for="(alias, index) in entry.aliases ?? []" :key="alias + index" class="chip">
          {{ alias }}
          <button
            type="button"
            class="chip-x"
            title="移除别名"
            @mousedown.prevent
            @click="removeAlias(index)"
          >
            ×
          </button>
        </span>
        <input
          v-model="aliasInput"
          class="chip-input"
          type="text"
          :placeholder="entry.aliases?.length ? '再加一个…' : '+ 别名，如 常电'"
          spellcheck="false"
          @keydown="onAliasKeydown"
          @blur="commitAlias()"
        />
      </div>
    </div>

    <div class="fld-row">
      <label class="fld">
        <span class="fld-l">分组</span>
        <el-input v-model="entry.group" size="small" placeholder="—" @update:model-value="touch" />
      </label>
      <label class="fld">
        <span class="fld-l">线径 mm²</span>
        <DraftInput
          :model-value="wireText(entry)"
          size="small"
          placeholder="—"
          inputmode="decimal"
          @update:model-value="onWire"
        />
      </label>
    </div>

    <div class="fld-row">
      <label class="fld">
        <span class="fld-l">类型 <i>电源 / 信号…</i></span>
        <el-input v-model="entry.kind" size="small" placeholder="—" @update:model-value="touch" />
      </label>
      <label class="fld">
        <span class="fld-l">方向</span>
        <el-input
          v-model="entry.dir"
          size="small"
          placeholder="入 / 出 / —"
          @update:model-value="touch"
        />
      </label>
    </div>

    <label class="fld">
      <span class="fld-l">备注</span>
      <el-input v-model="entry.note" size="small" placeholder="—" @update:model-value="touch" />
    </label>

    <div class="ins-foot">
      <el-button size="small" type="danger" plain :icon="Delete" @click="emit('remove')">
        删除这一条
      </el-button>
    </div>
  </aside>
</template>

<style scoped>
.split-insp {
  width: 322px;
  flex: none;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 11px 14px 12px;
  background: var(--color-surface-subtle);
  border-left: 1px solid var(--color-border-subtle);
}

.ins-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding-bottom: 9px;
  margin-bottom: 1px;
  border-bottom: 1px solid var(--color-border-subtle);
}

.ins-code {
  flex: 1;
  min-width: 0;
  font-family: var(--font-mono);
  font-size: var(--font-size-2xl);
  font-weight: var(--font-weight-bold);
  line-height: 1.1;
  color: var(--color-text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ins-pos {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.ins-nav {
  display: flex;
  gap: 2px;
}

.ins-nav :deep(.el-button) {
  width: 22px;
  height: 22px;
  margin: 0;
  padding: 0;
}

.fld {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.fld-l {
  display: flex;
  align-items: baseline;
  gap: 6px;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
}

.fld-l i {
  font-style: normal;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  overflow: hidden;
  text-overflow: ellipsis;
}

.fld-row {
  display: flex;
  gap: 8px;
}

.fld-row > .fld {
  flex: 1;
}

.chips-edit {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
  align-items: center;
  min-height: 28px;
  padding: 3px 6px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.chips-edit:focus-within {
  border-color: var(--color-accent);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent) 14%, transparent);
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  height: 20px;
  padding: 0 2px 0 7px;
  border-radius: var(--radius-control);
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.chip-x {
  width: 15px;
  height: 15px;
  padding: 0;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: var(--radius-micro);
  background: transparent;
  color: inherit;
  opacity: 0.65;
  font-size: var(--font-size-sm);
  line-height: 1;
  cursor: pointer;
}

.chip-x:hover {
  opacity: 1;
  background: color-mix(in srgb, var(--color-accent) 18%, transparent);
}

.chip-input {
  flex: 1;
  min-width: 76px;
  height: 20px;
  padding: 0 2px;
  border: 0;
  outline: 0;
  background: transparent;
  font: inherit;
  font-size: var(--font-size-sm);
  color: var(--color-text);
}

.chip-input::placeholder {
  color: var(--color-text-placeholder);
}

.ins-foot {
  margin-top: auto;
  padding-top: 9px;
  border-top: 1px dashed var(--color-border-subtle);
  display: flex;
}

.mono :deep(input) {
  font-family: var(--font-mono);
  font-weight: var(--font-weight-semibold);
}
</style>