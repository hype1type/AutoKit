<script setup lang="ts">
/**
 * 资料进度中栏：紧凑分组清单。
 *
 * 一行 = 一个分组：页次 / 主编号 + 品名 / 三栏状态圆点 / 右侧箭头。
 * 分组模式下行首出现方框（勾选整组编号），右侧检查器里还能按编号细选。
 * 纯展示：选中、勾选、搜索、分组模式都 emit 给 CoverageView。
 */
import { ArrowRight, Check, Search } from '@element-plus/icons-vue'
import type { GroupCoverage } from '../../api/parser'

const props = defineProps<{
  groups: GroupCoverage[]
  activeKey: string
  groupMode: boolean
  picked: ReadonlySet<string>
  keyword: string
  slotNames: string[]
  total: number
  /** 已有校核文件的组键（行上标一个小「校核」）。 */
  checkedKeys: ReadonlySet<string>
}>()

const emit = defineEmits<{
  (e: 'select', key: string): void
  (e: 'pick-group', group: GroupCoverage): void
  (e: 'update:keyword', value: string): void
  (e: 'update:groupMode', value: boolean): void
}>()

function pageText(group: GroupCoverage): string {
  return group.page > 0 ? `P${group.page}` : '无页次'
}

function slotOn(group: GroupCoverage, i: number): boolean {
  return (group.slotHave[i] ?? 0) > 0
}

function pickedState(group: GroupCoverage): '' | 'mid' | 'on' {
  const n = group.codes.filter((code) => props.picked.has(code)).length
  if (n === 0) return ''
  return n === group.codes.length ? 'on' : 'mid'
}

function onInput(e: Event) {
  emit('update:keyword', (e.target as HTMLInputElement).value)
}
</script>

<template>
  <section class="cov-mid panel">
    <div class="mid-head">
      <h3>分组清单</h3>
      <span class="cnt">{{ groups.length }} / {{ total }}</span>
      <div class="search">
        <el-icon><Search /></el-icon>
        <input :value="keyword" placeholder="筛编号 / 名称" @input="onInput" />
      </div>
      <button
        type="button"
        class="mode-toggle"
        :class="{ on: groupMode }"
        title="分组模式：勾选编号后可并组 / 拆组"
        @click="emit('update:groupMode', !groupMode)"
      >
        分组<span class="sw" />
      </button>
    </div>

    <div class="mid-list">
      <div
        v-for="group in groups"
        :key="group.key"
        class="row"
        :class="{ active: group.key === activeKey }"
        @click="emit('select', group.key)"
      >
        <button
          v-if="groupMode"
          type="button"
          class="rowck"
          :class="pickedState(group)"
          :title="`勾选本组 ${group.codes.length} 个编号`"
          @click.stop="emit('pick-group', group)"
        >
          <el-icon><Check /></el-icon>
        </button>
        <span class="page-badge">{{ pageText(group) }}</span>
        <div class="main">
          <div class="l1">
            <span v-for="code in group.codes" :key="code" class="code">{{ code }}</span>
            <span v-if="group.manual" class="tag manual">手动</span>
            <span v-if="checkedKeys.has(group.key)" class="tag ok">校核</span>
          </div>
          <div class="name">{{ group.title || group.key }}</div>
        </div>
        <div class="dots" :title="slotNames.join(' / ')">
          <i v-for="(slot, i) in slotNames" :key="slot" :class="{ off: !slotOn(group, i) }" />
        </div>
        <el-icon class="chev"><ArrowRight /></el-icon>
      </div>
      <el-empty v-if="groups.length === 0" description="没有符合筛选的分组" :image-size="60" />
    </div>

    <div class="mid-foot">
      <span>{{ groupMode ? '点左侧方框勾选整组，右侧可细选编号' : '点一行在右侧查看挂图与校核资料' }}</span>
    </div>
  </section>
</template>

<style scoped>
.cov-mid {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
}

.mid-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 10px;
  border-bottom: 1px solid var(--color-border-lighter);
}

.mid-head h3 {
  margin: 0;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
}

.cnt {
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.search {
  position: relative;
  width: 148px;
  margin-left: auto;
}

.search .el-icon {
  position: absolute;
  left: 7px;
  top: 50%;
  transform: translateY(-50%);
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  pointer-events: none;
}

.search input {
  width: 100%;
  height: 26px;
  padding: 0 8px 0 24px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: var(--color-text);
  font-size: var(--font-size-xs);
  outline: none;
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast), background var(--transition-fast);
}

.search input::placeholder {
  color: var(--color-text-placeholder);
}

.search input:focus {
  border-color: var(--color-accent);
  background: var(--color-surface);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent) 14%, transparent);
}

.mode-toggle {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 26px;
  padding: 0 7px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  white-space: nowrap;
}

.mode-toggle:hover {
  background: var(--color-surface-hover);
}

.mode-toggle .sw {
  width: 24px;
  height: 14px;
  border-radius: var(--radius-pill);
  background: var(--color-border-strong);
  position: relative;
  transition: background var(--transition-fast);
}

.mode-toggle .sw::after {
  content: '';
  position: absolute;
  left: 2px;
  top: 2px;
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: #fff;
  transition: transform var(--transition-fast);
}

.mode-toggle.on .sw {
  background: var(--color-accent);
}

.mode-toggle.on .sw::after {
  transform: translateX(10px);
}

.mid-list {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.row {
  position: relative;
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 46px;
  padding: 5px 8px 5px 10px;
  border-bottom: 1px solid var(--color-border-lighter);
  cursor: pointer;
  transition: background var(--transition-fast);
}

.row:hover {
  background: var(--color-row-hover);
}

.row.active {
  background: var(--color-accent-soft-subtle);
}

.row.active::before {
  content: '';
  position: absolute;
  left: 0;
  top: 7px;
  bottom: 7px;
  width: 2.5px;
  border-radius: var(--radius-micro);
  background: var(--color-accent);
}

.rowck {
  width: 15px;
  height: 15px;
  flex: none;
  margin-left: 1px;
  padding: 0;
  border-radius: var(--radius-micro);
  border: 1.4px solid var(--color-border-strong);
  background: var(--color-surface);
  display: grid;
  place-items: center;
  font-size: var(--font-size-2xs);
}

.rowck .el-icon {
  opacity: 0;
  color: var(--color-text-on-accent);
}

.rowck.on {
  background: var(--color-accent);
  border-color: var(--color-accent);
}

.rowck.on .el-icon {
  opacity: 1;
}

.rowck.mid {
  background: var(--color-accent-soft);
  border-color: var(--color-accent);
}

.rowck.mid::after {
  content: '';
  width: 7px;
  height: 2px;
  border-radius: var(--radius-micro);
  background: var(--color-accent);
}

.page-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 34px;
  height: 20px;
  padding: 0 5px;
  flex: none;
  border-radius: var(--radius-control);
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
}

.main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.l1 {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 2px 5px;
  min-width: 0;
}

.code {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
}

.name {
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.tag {
  display: inline-flex;
  align-items: center;
  height: 16px;
  padding: 0 3px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-micro);
  font-size: 9.5px;
  line-height: 1;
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

.dots {
  display: flex;
  gap: 3px;
  flex: none;
}

.dots i {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--color-success);
}

.dots i.off {
  background: transparent;
  border: 1.3px solid var(--color-warning);
}

.chev {
  width: 12px;
  height: 12px;
  color: var(--color-text-faint);
}

.mid-foot {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 10px;
  border-top: 1px solid var(--color-border-lighter);
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}
</style>