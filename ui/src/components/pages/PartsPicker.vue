<script setup lang="ts">
/**
 * 标准件块的左栏：搜索 + 候选 + 已加清单。
 *
 * 从 `PartsField.vue` 拆出来的：那一个文件已经 770 多行，左栏的排版细节
 * （窄窗口换行、名称占中间）就占了小一半样式，和右栏、螺纹名混在一起改不动。
 *
 * 纯展示：所有状态和取数都在父组件，这里只把点击翻成事件。
 */
import type { CatalogRow } from '../../api/catalog'
import type { PartRow } from './partRows'

const props = defineProps<{
  readonly: boolean
  keyword: string
  /** 「整串当件号」那一条的目录信息（只要编号和名称）。 */
  direct: { code: string; name: string } | null
  hits: CatalogRow[]
  rows: PartRow[]
  picked: string
  /** 型号 → 目录里的产品名称（父组件的 `nameOf`）。 */
  nameOf: (row: PartRow) => string
}>()

const emit = defineEmits<{
  (e: 'search', text: string): void
  (e: 'add-first'): void
  (e: 'add-direct'): void
  (e: 'add-model', code: string): void
  (e: 'pick', model: string): void
  (e: 'jump', row: PartRow): void
  (e: 'copy-model', row: PartRow): void
  (e: 'copy-name', row: PartRow): void
  (e: 'remove', model: string): void
}>()
</script>

<template>
  <div class="left">
    <template v-if="!readonly">
      <el-input
        :model-value="keyword"
        size="small"
        placeholder="输型号 / 完整件号（YQ257B1016TF2）/ 名称，回车加入"
        clearable
        @update:model-value="emit('search', String($event ?? ''))"
        @keyup.enter="emit('add-first')"
      />
      <div v-if="direct || hits.length" class="hits">
        <div
          v-if="direct"
          class="hit"
          :title="`整串当件号加入（目录里是 ${direct.code}）`"
          @click="emit('add-direct')"
        >
          <span class="mono code">{{ keyword.trim() }}</span>
          <span class="hint name">
            {{ direct.name }}
            <span class="via">· {{ direct.code }}</span>
          </span>
          <span class="plus">＋</span>
        </div>
        <div
          v-for="hit in hits"
          :key="hit.code"
          class="hit"
          :title="`加入 ${hit.code}`"
          @click="emit('add-model', hit.code)"
        >
          <span class="mono code">{{ hit.code }}</span>
          <span class="hint name">{{ hit.name }}</span>
          <span class="plus">＋</span>
        </div>
      </div>
    </template>

    <div class="added">
      <div v-if="rows.length === 0" class="hint empty">
        {{ readonly ? '（还没挂标准件）' : '空的：上面搜型号，点一条就进来' }}
      </div>
      <div
        v-for="row in rows"
        :key="`add-${row.model}`"
        class="added-row"
        :class="{ active: row.model === picked }"
        :title="readonly ? `看这一件的图 / 双击去目录` : '点一行选中'"
        @click="emit('pick', row.model)"
        @dblclick="emit('jump', row)"
      >
        <span class="mono code">{{ row.model }}</span>
        <span class="hint name">{{ props.nameOf(row) }}</span>
        <el-button
          size="small"
          text
          title="复制件号（只有型号）"
          @click.stop="emit('copy-model', row)"
        >
          件号
        </el-button>
        <el-button
          size="small"
          text
          title="复制「型号 名称」"
          @click.stop="emit('copy-name', row)"
        >
          名称
        </el-button>
        <el-button
          size="small"
          text
          title="去目录看这一件"
          @click.stop="emit('jump', row)"
        >
          ↗
        </el-button>
        <el-button
          v-if="!readonly"
          size="small"
          text
          type="danger"
          title="从清单里移出"
          @click.stop="emit('remove', row.model)"
        >
          ×
        </el-button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.left {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.hits,
.added {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  overflow: hidden;
}

.hits {
  max-height: 170px;
  overflow-y: auto;
}

.hit,
.added-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 3px 8px;
  font-size: var(--font-size-sm);
  cursor: pointer;
  /* 窄的时候让它换行（按钮掉到下一行），而不是把名称挤没 */
  flex-wrap: wrap;
  row-gap: 2px;
}

.hit:hover,
.added-row:hover {
  background: var(--row-hover);
}

.added-row.active {
  background: var(--accent-soft);
}

/* 「整串加进来」那一行末尾的目录编号：小一号、压暗，别和名称抢注意力 */
.via {
  color: var(--muted);
  font-size: var(--font-size-xs);
}

.code {
  flex: none;
  font-weight: var(--font-weight-bold);
  color: var(--accent-deep);
}

.name {
  /* 名称占中间：件号在左、按钮在右，中间的余量都归名称（用户实测要求的排版）。
     `min-width` 兜住下限，窗口很窄时靠整行换行（.added-row 是 flex-wrap）而不是被压没。 */
  flex: 1 1 auto;
  min-width: 6em;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.plus {
  flex: none;
  color: var(--accent);
}

.empty {
  padding: 8px;
}
</style>
