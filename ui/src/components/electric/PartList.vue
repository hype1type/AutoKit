<script setup lang="ts">
/**
 * 电器库左栏目录：类别筛选段 + 件清单。
 *
 * **只画 + emit**：选中哪条、筛哪一档归 `ElectricView` —— 切换时可能要先
 * 「有未保存的改动，换一条就丢了」那次确认，那个判断只有视图做得来。
 *
 * 两行一条，不是一行：
 *   第一行  件号（等宽、完整）                          类别章
 *   第二行  名称（正文色，主信息）              名称没说过的补充（端子的线径）
 *
 * 行类名叫 `item` 不叫 `row`：`row` 是 `base.css` 里的**全局**工具类，带
 * `display:flex`，组件里不写 `display` 就压不掉它 —— 两行会被并成一行，
 * 件号与名称各截一半（电器库和线束目录都踩过这一脚）。
 */
import type { PartRow } from '../../api/electric'
import { extraSummary, kindChipClass, PART_KINDS } from '../../ui/electricForm'

/** `''` = 全部。与后端「空串表示不限类别」对齐。 */
const ALL = ''

defineProps<{
  rows: PartRow[]
  /** 当前选中的件号；`''` = 没选。 */
  active: string
  /** 当前类别筛子；`''` = 全部。 */
  kindFilter: string
  /** 各类别条数（按关键字过滤后，不含类别条件）。 */
  counts: Record<string, number>
  /** 关键字命中的总条数。 */
  total: number
  /** 列表为空时那句话（「这一档没有件」与「库里还没有件」不是一回事）。 */
  emptyText: string
}>()

const emit = defineEmits<{
  select: [code: string]
  pickKind: [kind: string]
}>()
</script>

<template>
  <div class="seg">
    <button
      type="button"
      class="seg-btn"
      :class="{ on: kindFilter === ALL }"
      @click="emit('pickKind', ALL)"
    >
      全部<b>{{ total }}</b>
    </button>
    <button
      v-for="kind in PART_KINDS"
      :key="kind"
      type="button"
      class="seg-btn"
      :class="{ on: kindFilter === kind, empty: (counts[kind] ?? 0) === 0 }"
      @click="emit('pickKind', kind)"
    >
      {{ kind }}<b>{{ counts[kind] ?? 0 }}</b>
    </button>
  </div>

  <div class="list scroll">
    <article
      v-for="row in rows"
      :key="row.code"
      class="item"
      :class="{ active: row.code === active }"
      @click="emit('select', row.code)"
    >
      <div class="l1">
        <span class="code mono" :title="row.code">{{ row.code }}</span>
        <span class="kind" :class="kindChipClass(row.kind)">{{ row.kind }}</span>
      </div>
      <div class="l2">
        <span class="name" :title="row.name">{{ row.name || '（无名）' }}</span>
        <span class="extra">{{ extraSummary(row) }}</span>
      </div>
    </article>
    <el-empty v-if="!rows.length" :description="emptyText" :image-size="70" />
  </div>
</template>

<style scoped>
/* 类别筛选：带计数，0 也留着（「盲堵 0」就是这库里没有） */
.seg {
  flex: none;
  display: flex;
  gap: 5px;
  padding: 6px 8px;
  border-bottom: 1px solid var(--border);
  overflow: hidden;
}

.seg-btn {
  flex: none;
  height: 22px;
  padding: 0 7px;
  border: 1px solid var(--border);
  border-radius: 11px;
  background: var(--panel);
  color: var(--muted);
  font: inherit;
  font-size: 11.5px;
  cursor: pointer;
}

.seg-btn b {
  margin-left: 3px;
  font-weight: 600;
  color: var(--sep-text);
}

.seg-btn:hover {
  background: var(--row-hover);
}

.seg-btn.on {
  border-color: transparent;
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.seg-btn.on b {
  color: var(--accent);
}

/* 这一档是 0：还能点（看到空列表也是答案），但先淡下去。
   正在选中的那一档不淡 —— 它现在是滤镜本身，淡了就看不出「我筛的是空的」。 */
.seg-btn.empty:not(.on) {
  opacity: 0.45;
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.item {
  padding: 5px 10px 6px;
  border-bottom: 1px solid var(--border);
  cursor: pointer;
  box-shadow: inset 2px 0 0 transparent;
}

.item:hover {
  background: var(--row-hover);
}

.item.active {
  background: var(--accent-soft);
  box-shadow: inset 2px 0 0 var(--row-mark);
}

.l1 {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.l2 {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
  margin-top: 1px;
}

/* 件号：第一行只放它和类别章，所以 380px 的栏里最长的 DJ621—E6.3B/BS2—H（112px）也读得全 */
.code {
  font-size: 12px;
  line-height: 17px;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 类别章靠右：几行竖着成一列，扫的时候不用横着找 */
.kind {
  flex: none;
  margin-left: auto;
  padding: 0 5px;
  border-radius: 3px;
  font-size: 11px;
  line-height: 16px;
}

.k-shield {
  background: var(--kind-shield-bg);
  color: var(--kind-shield-fg);
}

.k-term {
  background: var(--kind-term-bg);
  color: var(--kind-term-fg);
}

.k-seal {
  background: var(--kind-seal-bg);
  color: var(--kind-seal-fg);
}

.k-plug {
  background: var(--kind-plug-bg);
  color: var(--kind-plug-fg);
}

/* 名称是主信息（找件先认「几孔什么护套」），所以正文色、12px，不再是 11px 灰字 */
.name {
  font-size: 12px;
  line-height: 16px;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 右边只留名称没说过的（端子的线径区间）；护套的名称自带孔数/系列/公母，这里是空的 */
.extra {
  flex: none;
  margin-left: auto;
  font-family: var(--font-mono);
  font-size: 11px;
  line-height: 16px;
  color: var(--hint-text);
}

.mono {
  font-family: var(--font-mono);
}
</style>
