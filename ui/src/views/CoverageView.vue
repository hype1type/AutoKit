<script setup lang="ts">
/**
 * 挂图进度（旧版 TOOL_COVERAGE）：三栏覆盖率 + 分组进度卡片。
 *
 * 统计口径全在 core（`standards::coverage_of_effective`）：同一个编号在
 * 「标准件 / 技术条件 / 规格」三栏里各自算不算有图，含同组借用。
 */
import { computed, onMounted, ref } from 'vue'

import { coverageBoard, type CoverageBoard } from '../api/parser'
import { useAppStore } from '../stores/app'

const app = useAppStore()
const board = ref<CoverageBoard | null>(null)
const loading = ref(false)
const onlyMissing = ref(false)

const groups = computed(() => {
  const list = board.value?.groups ?? []
  return onlyMissing.value ? list.filter((g) => g.missing > 0) : list
})

const percent = (have: number, total: number) =>
  total === 0 ? 0 : Math.round((have / total) * 100)

async function reload() {
  loading.value = true
  try {
    board.value = await coverageBoard()
    app.setStatus(
      `挂图进度：${board.value.any}/${board.value.total} 条至少有图（${Math.round(board.value.ratio * 100)}%）`,
      'ok'
    )
  } catch (err) {
    app.fail(err, '读取挂图进度失败')
  } finally {
    loading.value = false
  }
}

onMounted(() => void reload())
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <button :disabled="loading" @click="reload">刷新</button>
      <label class="check">
        <input v-model="onlyMissing" type="checkbox" />
        <span>只看有缺口的组</span>
      </label>
      <span class="fill" />
      <span class="hint">{{ groups.length }} 个分组</span>
    </div>

    <div v-if="!board" class="empty hint">读取中…</div>
    <div v-else class="content scroll">
      <div class="summary panel">
        <div class="stat">
          <span class="num">{{ board.total }}</span>
          <span class="label">目录编号</span>
        </div>
        <div class="stat">
          <span class="num">{{ board.any }}</span>
          <span class="label">至少有一张图</span>
        </div>
        <div class="stat">
          <span class="num warn">{{ board.missing }}</span>
          <span class="label">一张都没有</span>
        </div>
        <div class="stat">
          <span class="num">{{ Math.round(board.ratio * 100) }}%</span>
          <span class="label">三栏完成度</span>
        </div>
        <div class="slots">
          <div v-for="(slot, i) in board.slotNames" :key="slot" class="slot">
            <span class="slot-name">{{ slot }}</span>
            <div class="bar">
              <i :style="{ width: `${percent(board.slotHave[i], board.total)}%` }" />
            </div>
            <span class="slot-num mono">{{ board.slotHave[i] }} / {{ board.total }}</span>
          </div>
        </div>
      </div>

      <div class="grid">
        <div v-for="group in groups" :key="group.key" class="card panel">
          <header>
            <span class="key mono">P{{ group.page || '—' }}</span>
            <span class="title">{{ group.title }}</span>
            <span class="fill" />
            <span v-if="group.missing > 0" class="badge warn">缺 {{ group.missing }}</span>
            <span v-else class="badge ok">齐了</span>
          </header>
          <div class="codes mono">{{ group.codes.slice(0, 6).join(' ') }}{{ group.codes.length > 6 ? ' …' : '' }}</div>
          <div class="slots compact">
            <div v-for="(slot, i) in board.slotNames" :key="slot" class="slot">
              <span class="slot-name">{{ slot }}</span>
              <div class="bar">
                <i :style="{ width: `${percent(group.slotHave[i], group.total)}%` }" />
              </div>
              <span class="slot-num mono">{{ group.slotHave[i] }}/{{ group.total }}</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.view {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

.content {
  flex: 1;
  padding: 10px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.summary {
  display: flex;
  align-items: center;
  gap: 22px;
  padding: 10px 14px;
  flex-wrap: wrap;
}

.stat {
  display: flex;
  flex-direction: column;
}

.stat .num {
  font-size: 20px;
  font-weight: 700;
  color: var(--accent-deep);
}

.stat .num.warn {
  color: var(--card-warn);
}

.stat .label {
  font-size: 11px;
  color: var(--muted);
}

.slots {
  flex: 1;
  min-width: 240px;
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.slot {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 11px;
}

.slot-name {
  width: 52px;
  flex: none;
  color: var(--muted);
}

.bar {
  flex: 1;
  height: 6px;
  border-radius: 3px;
  background: var(--sheet-bg);
  border: 1px solid var(--border);
  overflow: hidden;
}

.bar i {
  display: block;
  height: 100%;
  background: var(--spec-ok);
}

.slot-num {
  width: 72px;
  flex: none;
  text-align: right;
  color: var(--muted);
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
  gap: 8px;
}

.card {
  padding: 8px 10px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

header {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
}

.key {
  color: var(--hint-text);
  font-size: 11px;
}

.title {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.codes {
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.badge {
  font-size: 10px;
  padding: 0 6px;
  border-radius: 8px;
}

.badge.ok {
  background: var(--card-bg-marked);
  color: var(--spec-ok);
}

.badge.warn {
  background: var(--card-bg-warn);
  color: var(--spec-attention);
}

.empty {
  margin: auto;
}

.fill {
  flex: 1;
}
</style>
