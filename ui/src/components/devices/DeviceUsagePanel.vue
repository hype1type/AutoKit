<script setup lang="ts">
/** 器件「使用位置」：列出挂接的接插件（单张 section-card），点击直达孔位表。 */
import { computed } from 'vue'

import type { DeviceLinkRow, MateRow } from '../../api/harness'
import { groupConnectors } from '../../ui/deviceList'
import { linkLabel, linkSourceLabel } from '../../ui/devicePins'

const props = defineProps<{
  connectors: MateRow[]
  links?: DeviceLinkRow[]
  isNew: boolean
}>()

const emit = defineEmits<{
  (e: 'open-connector', connector: MateRow): void
  (e: 'go-pins'): void
}>()

const rows = computed(() => groupConnectors(props.connectors).flatMap((group) => group.rows))
const links = computed(() => props.links ?? [])
</script>

<template>
  <section class="usage">
    <div v-if="rows.length === 0 && links.length === 0" class="section-card">
      <div class="a-empty-block">
        这台器件还没有被任何原理图、线束图或 BOM 引用
        <br />
        <span class="hint">
          {{
            isNew
              ? '先保存器件，再到线束详情的接插件属性里把「所属器件」选成它，或用逻辑导线连接它。'
              : '完成接插件关联或逻辑连接后，在原理图中放置它即可建立引用'
          }}
        </span>
      </div>
    </div>

    <div v-else class="section-card">
      <div class="section-head">
        <b>使用位置</b>
        <span class="note">修改器件定义会影响以下内容</span>
        <span class="push">{{ rows.length + links.length }} 处</span>
      </div>
      <div v-if="links.length" class="a-usage-list link-usage">
        <div v-for="(link, index) in links" :key="index" class="a-usage-row link-row">
          <span class="ty">{{ linkSourceLabel(link.source) }}</span>
          <span class="nm mono">{{ linkLabel(link) }}</span>
          <span class="dt">{{ link.remark || (link.direction === 'in' ? '进入本端口' : '从本端口出发') }}</span>
        </div>
      </div>
      <div v-if="rows.length" class="a-usage-list">
        <button
          v-for="item in rows"
          :key="item.key"
          type="button"
          class="a-usage-row place-row"
          :title="`在线束 ${item.harnessCode} 中打开 ${item.code || item.id}`"
          @click="emit('open-connector', item)"
        >
          <span class="ty">线束</span>
          <span class="nm mono">{{ item.harnessCode }} · {{ item.code || item.id }}</span>
          <span class="dt">
            {{ item.name?.trim() || '未命名接插件' }} · {{ item.role || '无线' }} ·
            {{ item.cavities }} 孔 · {{ item.model || '未绑定型号' }}
          </span>
          <span class="go">定位 →</span>
        </button>
      </div>
      <div class="a-foot-note">
        <template v-if="links.length">逻辑连接来自显式逻辑导线、保险丝 / 配电盒上游端口或器件功能绑定的接地点，只读展示。</template>
        <template v-else>器件是逻辑层主数据：这里只维护定义与引脚映射，物理长度、包覆、卡扣仍在线束图维护。</template>
      </div>
    </div>
  </section>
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

.section-card {
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  background: var(--color-surface);
  overflow: hidden;
}

.section-head {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 9px 12px;
  border-bottom: 1px solid var(--color-border-lighter);
  background: var(--color-surface-subtle);
  font-size: var(--font-size-sm);
}

.section-head b {
  font-weight: 650;
}

.section-head .note {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.section-head .push {
  margin-left: auto;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.a-usage-list {
  display: flex;
  flex-direction: column;
  gap: 7px;
  padding: 11px 12px;
}

.a-usage-row {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  padding: 8px 9px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: inherit;
  font: inherit;
  font-size: var(--font-size-sm);
  text-align: left;
  cursor: pointer;
  transition: border-color var(--transition-fast), background var(--transition-fast), box-shadow var(--transition-fast);
}

.a-usage-row:hover {
  border-color: var(--color-accent);
  background: var(--color-surface-hover);
  box-shadow: var(--shadow-sm);
}

.a-usage-row .ty {
  flex: none;
  padding: 2px 6px;
  border-radius: var(--radius-control);
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
}

.a-usage-row .nm {
  flex: none;
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  font-weight: 650;
  color: var(--color-text);
  white-space: nowrap;
}

.a-usage-row .dt {
  flex: 1;
  min-width: 0;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.a-usage-row .go {
  flex: none;
  font-size: var(--font-size-xs);
  color: var(--color-accent);
  white-space: nowrap;
}

.a-foot-note {
  padding: 8px 12px;
  border-top: 1px solid var(--color-border-lighter);
  border-radius: 0 0 var(--radius-panel) var(--radius-panel);
  background: var(--color-surface-subtle);
  font-size: var(--font-size-xs);
  line-height: 1.55;
  color: var(--color-text-faint);
}

.a-empty-block {
  padding: 34px 16px;
  text-align: center;
  color: var(--color-text-faint);
  font-size: var(--font-size-sm);
  line-height: 1.7;
}

.hint {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.link-row {
  cursor: default;
}

.link-row .ty {
  flex: none;
  padding: 1px 6px;
  border-radius: 999px;
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-size: var(--font-size-xs);
  font-weight: 600;
}

.link-row .nm {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 600;
}

/* 安卓窄屏：使用位置行允许换行，别让角色 / 型号 / 定位被省略号藏掉 */
html.is-android .a-usage-row {
  flex-wrap: wrap;
}

html.is-android .a-usage-row .nm {
  flex: 0 1 auto;
  min-width: 0;
  white-space: normal;
  overflow: visible;
  text-overflow: clip;
  overflow-wrap: anywhere;
}

html.is-android .a-usage-row .dt {
  flex: 1 1 100%;
  white-space: normal;
  overflow: visible;
  text-overflow: clip;
  overflow-wrap: anywhere;
  line-height: 1.45;
}

html.is-android .a-usage-row .go {
  margin-left: auto;
}

.link-row .dt {
  margin-left: auto;
  color: var(--color-text-faint);
  font-size: var(--font-size-xs);
}
</style>
