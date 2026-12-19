<script setup lang="ts">
/** 器件「使用位置」：按线束列出挂接的接插件，点击直达孔位表。 */
import { computed } from 'vue'
import { ArrowRight } from '@element-plus/icons-vue'

import type { MateRow } from '../../api/harness'
import { groupConnectors } from '../../ui/deviceList'

const props = defineProps<{
  connectors: MateRow[]
  isNew: boolean
}>()

const emit = defineEmits<{
  (e: 'open-connector', connector: MateRow): void
  (e: 'go-pins'): void
}>()

const groups = computed(() => groupConnectors(props.connectors))
</script>

<template>
  <div class="usage">
    <div v-if="groups.length === 0" class="usage-empty">
      <div class="empty-title">{{ isNew ? '保存后再挂接插件' : '这个器件还没有使用位置' }}</div>
      <p v-if="isNew">先保存器件，再到线束详情的接插件属性里把「所属器件」选成它。</p>
      <p v-else>到线束详情的接插件属性里把「所属器件」选成当前器件，挂接后会按线束列在这里。</p>
    </div>

    <section v-for="group in groups" :key="group.harnessId" class="harness-group">
      <header class="group-head">
        <span class="mono hcode">{{ group.harnessCode }}</span>
        <span class="fill" />
        <span class="count">{{ group.rows.length }} 个接插件</span>
      </header>
      <button
        v-for="item in group.rows"
        :key="item.key"
        type="button"
        class="place-row"
        @click="emit('open-connector', item)"
      >
        <span class="mono pcode">{{ item.code || item.id }}</span>
        <span class="pname">{{ item.name?.trim() || '未命名接插件' }}</span>
        <span class="tag">{{ item.role || '无线' }}</span>
        <span class="meta">{{ item.cavities }} 孔 · {{ item.model || '未选型号' }}</span>
        <span class="fill" />
        <span class="go">打开孔位表</span>
        <el-icon><ArrowRight /></el-icon>
      </button>
    </section>

    <div v-if="groups.length > 0" class="usage-foot">
      <span>端口是否真的落到孔位上，看「引脚与连接」里的映射图和绑定明细。</span>
      <el-button size="small" @click="emit('go-pins')">查看引脚与连接</el-button>
    </div>
  </div>
</template>

<style scoped>
.usage {
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-width: 0;
}
.mono {
  font-family: var(--font-mono);
}
.fill {
  flex: 1;
}
.usage-empty {
  padding: 32px 24px;
  border: 1px dashed var(--border);
  border-radius: var(--radius);
  background: var(--color-surface-subtle);
  text-align: center;
}
.empty-title {
  font-size: 14px;
  font-weight: 650;
  color: var(--text);
}
.usage-empty p {
  margin: 6px auto 0;
  max-width: 420px;
  font-size: 12px;
  line-height: 1.6;
  color: var(--muted);
}
.harness-group {
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
  overflow: hidden;
}
.group-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
  font-size: 12px;
}
.hcode {
  font-weight: 700;
  color: var(--text);
}
.count {
  font-size: 11px;
  color: var(--muted);
}
.place-row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 9px 12px;
  border: 0;
  border-bottom: 1px solid var(--color-border-lighter);
  background: transparent;
  color: var(--text);
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}
.place-row:last-child {
  border-bottom: 0;
}
.place-row:hover {
  background: var(--row-hover);
}
.pcode {
  font-weight: 650;
  white-space: nowrap;
}
.pname {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tag {
  flex: none;
  padding: 0 6px;
  border-radius: 999px;
  background: var(--chip-bg, var(--row-hover));
  color: var(--muted);
  font-size: 10px;
  line-height: 17px;
}
.meta {
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
}
.go {
  font-size: 11px;
  color: var(--accent);
  white-space: nowrap;
}
.usage-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 12px;
  border: 1px dashed var(--border);
  border-radius: var(--radius);
  font-size: 12px;
  color: var(--muted);
}
</style>