<script setup lang="ts">
/**
 * 读图左栏：搜索 / 线号匹配方式筛选 / 分类分组列表。
 * 分组展开、折叠与分批渲染都归这里；选中交给父组件去驱动跳转。
 */
import { computed, ref, watch } from 'vue'

import type { PdfReaderPage } from '../../api/pdf'
import type { ReaderCategoryBucket, ReaderGroup } from '../../ui/pdfReader'
import { filterReaderBuckets, type ReaderMatchFilter } from '../../ui/pdfReaderDisplay'

const props = defineProps<{
  page: PdfReaderPage | null
  buckets: ReaderCategoryBucket[]
  noTextNotice: string
  selectedKey: string
  compact?: boolean
}>()

const emit = defineEmits<{
  (e: 'select', group: ReaderGroup): void
  (e: 'close'): void
}>()

const GROUP_RENDER_STEP = 200

const filterQuery = ref('')
const matchFilter = ref<ReaderMatchFilter>('all')
const groupLimits = ref<Record<string, number>>({})
const collapsedIds = ref<string[]>([])

const visibleBuckets = computed(() =>
  filterReaderBuckets(props.buckets, filterQuery.value, matchFilter.value)
)

function shownGroups(bucket: ReaderCategoryBucket): ReaderGroup[] {
  const limit = groupLimits.value[bucket.category.id] ?? GROUP_RENDER_STEP
  if (bucket.groups.length <= limit) return bucket.groups
  return bucket.groups.slice(0, limit)
}

function showMoreGroups(categoryId: string): void {
  const cur = groupLimits.value[categoryId] ?? GROUP_RENDER_STEP
  groupLimits.value = { ...groupLimits.value, [categoryId]: cur + GROUP_RENDER_STEP }
}

watch([filterQuery, matchFilter], () => {
  groupLimits.value = {}
})

function isCollapsed(id: string): boolean {
  return collapsedIds.value.includes(id)
}

function toggleCategory(id: string): void {
  if (isCollapsed(id)) collapsedIds.value = collapsedIds.value.filter((x) => x !== id)
  else collapsedIds.value = [...collapsedIds.value, id]
}

function reset(): void {
  filterQuery.value = ''
  matchFilter.value = 'all'
  groupLimits.value = {}
  collapsedIds.value = []
}

defineExpose({ reset })
</script>

<template>
  <aside class="rd-left" :class="{ 'is-drawer': compact }">
    <header v-if="compact" class="rd-drawer-head">
      <b>分类</b>
      <button type="button" class="rd-panel-close" title="收起分类" aria-label="收起分类" @click="emit('close')">
        ×
      </button>
    </header>
    <div class="rd-search">
      <input
        v-model="filterQuery"
        type="search"
        placeholder="筛选文字 / 分类…"
        spellcheck="false"
      />
      <button
        v-if="filterQuery"
        type="button"
        class="clear-btn"
        title="清空筛选"
        @click="filterQuery = ''"
      >×</button>
    </div>
    <div class="rd-filters" role="group" aria-label="线号匹配方式筛选">
      <button
        type="button"
        class="rd-chip"
        :class="{ on: matchFilter === 'all' }"
        @click="matchFilter = 'all'"
      >全部</button>
      <button
        type="button"
        class="rd-chip"
        :class="{ on: matchFilter === 'exact' }"
        @click="matchFilter = 'exact'"
      >仅全匹配</button>
      <button
        type="button"
        class="rd-chip"
        :class="{ on: matchFilter === 'prefix' }"
        @click="matchFilter = 'prefix'"
      >仅前缀</button>
    </div>
    <div v-if="!page" class="rd-side-empty">导入 PDF 后在这里分类显示</div>
    <div v-else class="rd-cats">
      <div v-if="noTextNotice" class="rd-annot-warn">
        <strong>未读到可分类的 SHX 批注</strong>
        <span>{{ noTextNotice }}</span>
        <span>读图分类依赖 AutoCAD 导出的 SHX 批注；普通文字描边或矢量路径暂不支持。</span>
      </div>
      <section
        v-for="bucket in visibleBuckets"
        :key="bucket.category.id"
        class="rd-cat"
      >
        <button
          type="button"
          class="rd-cat-head"
          @click="toggleCategory(bucket.category.id)"
        >
          <span class="caret" :class="{ closed: isCollapsed(bucket.category.id) }">▸</span>
          <span class="cat-name">{{ bucket.category.name }}</span>
          <span v-if="bucket.category.kind === 'terminal'" class="cat-tag">端子</span>
          <span v-else-if="bucket.category.kind === 'fallback'" class="cat-tag muted">兜底</span>
          <span class="cat-count">{{ bucket.groups.length }} 组 / {{ bucket.total }} 处</span>
        </button>
        <div v-if="!isCollapsed(bucket.category.id)" class="rd-groups">
          <div v-if="!bucket.groups.length" class="rd-cat-empty">无匹配</div>
          <button
            v-for="group in shownGroups(bucket)"
            :key="group.key"
            type="button"
            class="rd-group"
            :class="{ active: selectedKey === group.key }"
            :title="group.text"
            @click="emit('select', group)"
          >
            <span class="group-text">{{ group.text }}</span>
            <span class="group-side">
              <span
                v-if="group.terminal?.mode === 'prefix'"
                class="match-tag prefix"
                :title="`前缀匹配：${group.terminal.prefix} + 流水号 ${group.terminal.serial}`"
              >前缀</span>
              <span v-else-if="group.terminal" class="match-tag">全匹配</span>
              <span class="group-count">{{ group.occurrences.length }}</span>
            </span>
          </button>
          <button
            v-if="bucket.groups.length > shownGroups(bucket).length"
            type="button"
            class="rd-more"
            @click="showMoreGroups(bucket.category.id)"
          >
            显示更多（还剩 {{ bucket.groups.length - shownGroups(bucket).length }} 组）
          </button>
        </div>
      </section>
      <div v-if="page && !visibleBuckets.length" class="rd-side-empty in-list">
        没有符合筛选条件的条目
      </div>
    </div>
  </aside>
</template>

<style scoped>
.rd-left {
  width: 236px;
  flex: none;
  display: flex;
  flex-direction: column;
  border-right: 1px solid var(--rd-line);
  background: var(--rd-panel);
  min-height: 0;
}
.rd-left.is-drawer {
  position: absolute;
  top: 0;
  bottom: 0;
  left: 0;
  /* 在遮罩(z5)之上，顶栏(z7)之下。 */
  z-index: 6;
  width: min(56vw, 236px);
  box-shadow: 0 8px 26px rgba(20, 30, 50, 0.18);
}
.rd-drawer-head {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-height: 38px;
  padding: 4px 6px 4px 12px;
  border-bottom: 1px solid var(--rd-line-soft);
  background: var(--rd-panel);
  box-sizing: border-box;
}
.rd-drawer-head b {
  font-size: 13px;
  color: var(--rd-text);
}
.rd-panel-close {
  flex: none;
  width: 30px;
  height: 30px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--rd-muted);
  font-size: 19px;
  line-height: 1;
  cursor: pointer;
}
.rd-panel-close:hover {
  background: var(--rd-hover);
  color: var(--rd-text);
}
.rd-search {
  position: relative;
  padding: 8px 10px;
  border-bottom: 1px solid var(--rd-line-soft);
  flex: none;
}
.rd-search input {
  width: 100%;
  box-sizing: border-box;
  height: 28px;
  padding: 0 24px 0 8px;
  border: 1px solid var(--rd-line);
  border-radius: var(--radius-control);
  background: var(--rd-panel-2);
  color: var(--rd-text);
  font-size: 12px;
  outline: none;
}
.rd-search input:focus {
  border-color: var(--rd-accent);
  background: var(--rd-panel);
}
.clear-btn {
  position: absolute;
  right: 15px;
  top: 13px;
  width: 18px;
  height: 18px;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--rd-muted);
  cursor: pointer;
  line-height: 1;
}
.rd-side-empty {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px 18px;
  color: var(--rd-muted);
  text-align: center;
  font-size: 12px;
  line-height: 1.7;
}
.rd-cats {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 0 6px 14px;
}
.rd-filters {
  flex: none;
  display: flex;
  gap: 4px;
  padding: 0 10px 8px;
}
.rd-chip {
  height: 22px;
  padding: 0 8px;
  border: 1px solid var(--rd-line);
  border-radius: var(--radius-pill);
  background: var(--rd-panel);
  color: var(--rd-muted);
  font-size: 11px;
  cursor: pointer;
  white-space: nowrap;
}
.rd-chip:hover {
  border-color: var(--rd-accent);
  color: var(--rd-accent-ink);
}
.rd-chip.on {
  background: var(--rd-accent-soft);
  border-color: var(--rd-accent-border);
  color: var(--rd-accent-ink);
}
.rd-cat {
  margin-bottom: 0;
}
.rd-cat-head {
  position: sticky;
  top: 0;
  z-index: 2;
  width: 100%;
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 7px 6px;
  border: 0;
  border-bottom: 1px solid var(--rd-line-soft);
  border-radius: 0;
  background: var(--rd-panel);
  color: var(--rd-text);
  cursor: pointer;
  text-align: left;
  box-sizing: border-box;
}
.rd-cat-head:hover {
  background: var(--rd-hover);
}
.caret {
  display: inline-block;
  width: 12px;
  font-size: 11px;
  color: var(--rd-muted);
  transform: rotate(90deg);
  transition: transform var(--transition-fast);
}
.caret.closed {
  transform: rotate(0deg);
}
.cat-name {
  font-weight: var(--font-weight-semibold);
  font-size: 12px;
}
.cat-tag {
  font-size: 10px;
  padding: 0 4px;
  border-radius: var(--radius-micro);
  background: var(--rd-accent-soft);
  color: var(--rd-accent-ink);
}
.cat-tag.muted {
  background: var(--rd-hover);
  color: var(--rd-muted);
}
.cat-count {
  margin-left: auto;
  font-size: 11px;
  color: var(--rd-faint);
  white-space: nowrap;
}
.rd-groups {
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding: 1px 0 4px 14px;
}
.rd-cat-empty {
  padding: 4px 8px 6px;
  font-size: 11px;
  color: var(--rd-faint);
}
.rd-group {
  width: 100%;
  min-height: 30px;
  box-sizing: border-box;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 7px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--rd-text2);
  cursor: pointer;
  text-align: left;
  content-visibility: auto;
  contain-intrinsic-size: auto 30px;
}
.rd-more {
  width: 100%;
  height: 28px;
  margin-top: 2px;
  border: 1px dashed var(--rd-line);
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--rd-accent-ink);
  font-size: 11px;
  cursor: pointer;
}
.rd-more:hover {
  border-color: var(--rd-accent);
  background: var(--rd-accent-soft);
}
.rd-side-empty.in-list {
  min-height: 120px;
}
.rd-annot-warn {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin: 0 4px 8px;
  padding: 8px 10px;
  border: 1px solid #ecd7ac;
  border-radius: var(--radius-control);
  background: var(--rd-warn-soft);
  color: var(--rd-warn);
  font-size: 11px;
  line-height: 1.55;
}
.rd-annot-warn span {
  color: var(--rd-muted);
}
.rd-group:hover {
  background: var(--rd-hover);
}
.rd-group.active {
  background: var(--rd-accent-soft);
  border-color: var(--rd-accent-border);
  color: var(--rd-accent-ink);
}
.group-text {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
}
.group-side {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: none;
}
.group-count {
  min-width: 16px;
  padding: 0 4px;
  border-radius: var(--radius-pill);
  background: var(--rd-hover);
  color: var(--rd-muted);
  font-size: 10px;
  text-align: center;
}
.rd-group.active .group-count {
  background: var(--rd-panel);
}
.match-tag {
  font-size: 10px;
  padding: 0 4px;
  border-radius: var(--radius-micro);
  background: var(--rd-ok-soft);
  color: var(--rd-ok);
  white-space: nowrap;
}
.match-tag.prefix {
  background: var(--rd-warn-soft);
  color: var(--rd-warn);
}
:global(html.is-android .reader-workbench .rd-drawer-head) {
  min-height: 44px;
  padding: 4px 8px 4px 14px;
}
:global(html.is-android .reader-workbench .rd-panel-close) {
  width: 36px;
  height: 36px;
  font-size: 22px;
}
:global(html.is-android .reader-workbench .rd-search input) {
  height: 34px;
  font-size: 13px;
}
:global(html.is-android .reader-workbench .clear-btn) {
  top: 12px;
  width: 26px;
  height: 26px;
}
:global(html.is-android .reader-workbench .rd-chip) {
  height: 30px;
  padding: 0 10px;
  font-size: 12px;
}
:global(html.is-android .reader-workbench .rd-group) {
  min-height: 38px;
}
@media (max-width: 1080px) {
  .rd-left:not(.is-drawer) {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    z-index: 4;
    width: min(56vw, 236px);
    box-shadow: 0 8px 26px rgba(20, 30, 50, 0.18);
  }
}
</style>
