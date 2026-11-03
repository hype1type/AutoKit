<!--
  「知识工程」块的显示：一个 CATPart 一张卡片。

  数据来自 Python 脚本（读当前 CATIA 的知识工程参数），形状是
  `{ 文件名, 路径, 参数: { 名: 值 }, 读取时间 }`。参数名是**不定长**的
  （D / da / S / c / dc / m / r / 零件编号 … 每个品种都不一样），所以不做表，
  按「参数名 + 值」排成一张自适应的小卡片：名字小一号灰一点，值正常。
-->
<script setup lang="ts">
import { computed } from 'vue'
import { Document } from '@element-plus/icons-vue'

const props = defineProps<{
  /** 块的值（对象）；老数据或者是空值时也能安全显示。 */
  value: unknown
}>()

interface KbValue {
  文件名?: string
  路径?: string
  参数?: Record<string, string>
  读取时间?: string
}

const data = computed<KbValue>(() => {
  const raw = props.value
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {}
  return raw as KbValue
})

/** 参数名 → 值；`零件编号` 提到最前面（它是这条数据的身份）。 */
const params = computed<[string, string][]>(() => {
  const map = data.value.参数 ?? {}
  const entries = Object.entries(map).map(([key, value]) => [key, String(value ?? '')] as [string, string])
  entries.sort((a, b) => {
    const rank = (name: string) => (name === '零件编号' ? 0 : 1)
    return rank(a[0]) - rank(b[0])
  })
  return entries
})

const code = computed(() => data.value.参数?.零件编号 ?? '')
const fileName = computed(() => data.value.文件名 ?? '')
</script>

<template>
  <div class="kb-card">
    <header>
      <el-icon class="icon"><Document /></el-icon>
      <span class="code mono">{{ code || fileName || '未读取' }}</span>
      <span v-if="code && fileName" class="hint file mono">{{ fileName }}</span>
      <span class="fill" />
      <span v-if="params.length" class="hint count">{{ params.length }} 个参数</span>
    </header>

    <div v-if="params.length" class="chips">
      <div v-for="[name, value] in params" :key="name" class="chip">
        <span class="name">{{ name }}</span>
        <span class="value mono" :title="value">{{ value === '' ? '—' : value }}</span>
      </div>
    </div>
    <div v-else class="hint empty">
      还没有数据：在工具页点「读取知识工程」（先打开 CATIA 和零件）
    </div>

    <footer v-if="data.路径 || data.读取时间" class="hint">
      <span v-if="data.路径" class="path mono" :title="data.路径">{{ data.路径 }}</span>
      <span v-if="data.读取时间" class="time">· {{ data.读取时间 }}</span>
    </footer>
  </div>
</template>

<style scoped>
.kb-card {
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--panel);
  padding: 10px 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-width: 0;
}

header {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.icon {
  color: var(--accent);
  flex: none;
}

.code {
  font-size: 13px;
  font-weight: 600;
  color: var(--text);
  flex: none;
}

.file {
  font-size: 11px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

.fill {
  flex: 1;
}

.count {
  font-size: 11px;
  flex: none;
}

.chips {
  display: grid;
  /* 跟着面板宽度自动排：参数少时一行放得下，多了自动换行 */
  grid-template-columns: repeat(auto-fill, minmax(128px, 1fr));
  gap: 6px 12px;
}

.chip {
  display: flex;
  align-items: baseline;
  gap: 6px;
  min-width: 0;
  border-bottom: 1px dashed var(--line);
  padding-bottom: 3px;
}

.chip .name {
  flex: none;
  font-size: 11px;
  color: var(--hint-text);
  max-width: 6em;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chip .value {
  font-size: 12px;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

.empty {
  font-size: 12px;
}

footer {
  display: flex;
  gap: 4px;
  min-width: 0;
  font-size: 11px;
}

.path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

.time {
  flex: none;
}
</style>
