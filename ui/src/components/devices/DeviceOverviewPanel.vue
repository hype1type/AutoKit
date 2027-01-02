<script setup lang="ts">
/**
 * 器件概览页签：方案 A+ 的四张就绪卡 + 基本信息 + 符号 + 电气信息 + 关联接插件。
 *
 * 草稿由父级 `DeviceView` 持有，这里只就地改 `draft` 的字段（保存单位就是整条 draft）。
 * 视觉对齐 docs/device-page-demo-a-plus.html 的 `.readiness` / `.section-card` / `.a-conns`。
 */
import { computed } from 'vue'

import type { DeviceConnRow, DeviceRow, MateRow } from '../../api/harness'
import { FUNCTIONAL_KINDS } from '../../ui/deviceFunctional'
import { DEVICE_CATEGORIES, DEVICE_SYSTEMS, groupConnectors } from '../../ui/deviceList'
import { buildPinRows, pinCounts } from '../../ui/devicePins'
import { resolveDeviceSymbol } from '../../ui/deviceSymbols'
import type { SymbolDef } from '../../ui/symbolLibrary'
import DeviceElectricalCard from './DeviceElectricalCard.vue'
import DeviceSymbolPicker from './DeviceSymbolPicker.vue'

const props = defineProps<{
  draft: DeviceRow
  saved: DeviceConnRow | null
  connectors: MateRow[]
  symbols: SymbolDef[]
  isNew: boolean
}>()

const emit = defineEmits<{
  (e: 'open-library'): void
  (e: 'open-connector', connector: MateRow): void
  (e: 'go-pins'): void
  (e: 'go-functional'): void
}>()

const connectorGroups = computed(() => groupConnectors(props.connectors))
const connectorList = computed(() => connectorGroups.value.flatMap((group) => group.rows))
const harnessCount = computed(() => connectorGroups.value.length)
const pinRows = computed(() =>
  buildPinRows(props.draft.functional, props.saved?.bindings, props.saved?.links)
)
const counts = computed(() => pinCounts(pinRows.value))
const functionalText = computed(
  () =>
    FUNCTIONAL_KINDS.find((item) => item.value === (props.draft.functional?.kind ?? ''))?.label ??
    '未定义'
)
const resolution = computed(() =>
  resolveDeviceSymbol(props.draft.symbolId, props.draft, props.symbols)
)
const symbolText = computed(() => {
  const r = resolution.value
  if (r.missing) return '引用失效 · 自动回退'
  if (r.disabled) return '已停用 · 自动回退'
  if (r.auto) return `自动 · ${r.symbol?.name ?? '—'}`
  return r.symbol?.name ?? '—'
})
const symbolIdModel = computed({
  get: () => props.draft.symbolId ?? '',
  set: (value: string) => {
    props.draft.symbolId = value
  }
})

const hasConn = computed(() => props.connectors.length > 0)
const links = computed(() => props.saved?.links ?? [])
const hasLinks = computed(() => links.value.length > 0)
const portOk = computed(() => counts.value.total > 0 && counts.value.unbound === 0)
const hasFunctional = computed(() => !!props.draft.functional?.kind)
const hasUsage = computed(() => hasConn.value || hasLinks.value)
const firstConnector = computed(() => props.connectors[0] ?? null)
const overviewWarning = computed<{ tone: 'warn' | 'danger'; text: string } | null>(() => {
  if (props.isNew) return null
  if (!hasConn.value && !hasLinks.value) {
    return {
      tone: 'warn',
      text: '还没有任何连接：接插件关联是可选的物理接口，也可以在「引脚与连接」用显式逻辑导线或电源上游端口建立逻辑连接'
    }
  }
  if (counts.value.total > 0 && counts.value.unbound > 0) {
    const names = pinRows.value
      .filter((row) => !row.bound)
      .slice(0, 3)
      .map((row) => `${row.port.id}${row.port.name ? `「${row.port.name}」` : ''}`)
      .join('、')
    const tail = counts.value.unbound > 3 ? ' 等' : ''
    return {
      tone: 'warn',
      text: `端口 ${names}${tail} 还没有连接：可绑定接插件孔位，或用逻辑导线 / 上游端口接通`
    }
  }
  return null
})
</script>

<template>
  <div class="overview">
    <section class="section-card symbol-card">
      <div class="section-head">
        <b>器件符号</b>
        <span class="note">{{ symbolText }} · 空 = 自动匹配</span>
        <span class="push">
          <span v-if="resolution.auto" class="pill accent">自动匹配</span>
          <span v-else class="pill muted">符号库</span>
        </span>
      </div>
      <div class="symbol-body">
        <DeviceSymbolPicker
          v-model="symbolIdModel"
          :symbols="symbols"
          :device="draft"
          @open-library="emit('open-library')"
        />
      </div>
    </section>

    <div v-if="overviewWarning" class="a-alert" :class="overviewWarning.tone">
      <b>需要处理：</b>
      <div>{{ overviewWarning.text }}</div>
    </div>

    <div class="readiness">
      <button
        type="button"
        class="ready-card"
        :class="hasConn ? 'good' : 'warn'"
        @click="emit('go-pins')"
      >
        <span class="rt">接插件关联（可选）</span>
        <span class="rv">{{ hasConn ? `${connectors.length} 个已关联` : '未关联' }}</span>
        <span class="hint">
          {{
            hasConn
              ? `${harnessCount} 条线束 · ${firstConnector?.harnessCode ?? ''} · ${firstConnector?.code ?? firstConnector?.id ?? ''}`
              : '物理线束接口；电源直连 / 内部供电可只建逻辑连接'
          }}
        </span>
      </button>

      <button
        type="button"
        class="ready-card"
        :class="portOk ? 'good' : 'warn'"
        @click="emit('go-pins')"
      >
        <span class="rt">端口连接</span>
        <span class="rv">{{ counts.bound }} / {{ counts.total }} 已连接</span>
        <span class="hint">
          {{
            counts.total === 0
              ? '去「功能定义」声明端口'
              : portOk
                ? '物理孔位 + 逻辑连接'
                : `${counts.unbound} 个端口待连接`
          }}
        </span>
      </button>

      <button
        type="button"
        class="ready-card"
        :class="hasFunctional ? 'good' : 'warn'"
        @click="emit('go-functional')"
      >
        <span class="rt">功能定义</span>
        <span class="rv">{{ functionalText }}</span>
        <span class="hint">
          {{ (draft.functional?.ports ?? []).length }} 个功能端口 ·
          {{ (draft.functional?.links ?? []).length }} 组联动
        </span>
      </button>

      <div class="ready-card" :class="hasUsage ? 'good' : 'warn'">
        <span class="rt">设计引用</span>
        <span class="rv">{{ hasUsage ? `${connectors.length + links.length} 处引用` : '尚未引用' }}</span>
        <span class="hint">
          {{
            hasUsage
              ? firstConnector?.name?.trim() || firstConnector?.code || `${links.length} 条逻辑连接`
              : '关联接插件或建立逻辑连接后引用'
          }}
        </span>
      </div>
    </div>

    <section class="section-card">
      <div class="section-head">
        <b>基本信息</b>
        <span class="note">保存后同步到原理图、线束清单与 BOM</span>
        <span class="push">
          <span class="pill muted">{{ saved?.id || (isNew ? '新器件' : draft.tag) }}</span>
        </span>
      </div>
      <div class="a-form-grid">
        <label class="fld">
          <span>位号 <em>唯一标识</em></span>
          <input v-model="draft.tag" class="mono" placeholder="自动：按功能类型生成（如 K1 / FU1 / G1）" />
        </label>
        <label class="fld">
          <span>名称</span>
          <input v-model="draft.name" placeholder="左前门升降器开关" />
        </label>
        <label class="fld">
          <span>类别</span>
          <el-select
            v-model="draft.category"
            class="fld-select"
            filterable
            allow-create
            default-first-option
            clearable
            placeholder="开关 / 电机 / 传感器 / ECU …"
          >
            <el-option v-for="item in DEVICE_CATEGORIES" :key="item" :label="item" :value="item" />
          </el-select>
        </label>
        <label class="fld">
          <span>所属系统</span>
          <el-select
            v-model="draft.systemTag"
            class="fld-select"
            filterable
            allow-create
            default-first-option
            clearable
            placeholder="电源 / 灯光 / 信号 …"
          >
            <el-option v-for="item in DEVICE_SYSTEMS" :key="item" :label="item" :value="item" />
          </el-select>
        </label>
        <label class="fld">
          <span>安装位置</span>
          <input v-model="draft.location" placeholder="左前门内饰板后侧" />
        </label>
        <label class="fld">
          <span>3D 坐标 <em>CATIA 回填</em></span>
          <input v-model="draft.coord" class="mono" placeholder="由 CATIA 宏回填，可空" />
        </label>
        <label class="fld span2">
          <span>备注</span>
          <textarea v-model="draft.remark" rows="2" />
        </label>
      </div>
    </section>

    <DeviceElectricalCard
      :info="saved?.electrical ?? null"
      :location="draft.location"
      :ready="!isNew && !!saved" :functional="draft.functional"
    />

    <section class="section-card">
      <div class="section-head">
        <b>关联接插件</b>
        <span class="note">跨线束 · 点击直达对应接插件孔位表</span>
        <span class="push">
          <span class="pill accent">{{ connectors.length }} 个</span>
        </span>
      </div>
      <div v-if="connectorList.length" class="a-conns">
        <button
          v-for="item in connectorList"
          :key="item.key"
          type="button"
          class="a-conn conn"
          :title="`在线束 ${item.harnessCode} 中选中 ${item.code || item.id}`"
          @click="emit('open-connector', item)"
        >
          <span class="harness">{{ item.harnessCode }}</span>
          <span class="main">
            <span class="code mono">{{ item.code || item.id }}</span>
            <span class="nm">{{ item.name?.trim() || '未命名接插件' }}</span>
            <span class="md">
              {{ item.role || '无线' }} · {{ item.cavities }} 孔 · {{ item.model || '未绑定型号' }}
            </span>
          </span>
          <span class="go">→</span>
        </button>
      </div>
      <p v-else-if="isNew" class="a-empty-block">
        先保存器件，再到线束详情的接插件属性里把「所属器件」选成它。
      </p>
      <p v-else class="a-empty-block">
        这个器件还没有挂接插件：到线束详情的接插件属性里把「所属器件」选成它。
      </p>
    </section>
  </div>
</template>

<style scoped>
.overview {
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-width: 0;
}

.mono {
  font-family: var(--font-mono);
}

.readiness {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
}

.ready-card {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
  padding: 9px 10px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  background: var(--color-surface-subtle);
  color: inherit;
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: border-color var(--transition-fast), background var(--transition-fast);
}

.ready-card:hover {
  border-color: var(--color-border);
}

div.ready-card {
  cursor: default;
}

.ready-card .rt {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.ready-card .rv {
  font-size: var(--font-size-md);
  font-weight: 650;
  color: var(--color-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.ready-card.good .rv {
  color: var(--color-success);
}

.ready-card.warn .rv {
  color: var(--color-warning);
}

.ready-card.bad .rv {
  color: var(--color-danger);
}

.ready-card .hint {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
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
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.section-head .push {
  margin-left: auto;
}

.pill {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 7px;
  border: 1px solid transparent;
  border-radius: var(--radius-pill);
  font-size: var(--font-size-xs);
  line-height: 1;
  white-space: nowrap;
}

.pill.accent {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  border-color: var(--color-accent-border);
  font-weight: 550;
}

.pill.muted {
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  border-color: var(--color-border-lighter);
}

.a-form-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 11px 14px;
  padding: 12px;
}

.a-form-grid .span2 {
  grid-column: 1 / -1;
}

.fld {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.fld > span {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-secondary);
}

.fld em {
  font-style: normal;
  font-weight: var(--font-weight-normal);
  font-size: var(--font-size-2xs);
  color: var(--color-text-faint);
}

.fld input,
.fld textarea {
  width: 100%;
  min-width: 0;
  height: 31px;
  padding: 0 8px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text);
  font-family: inherit;
  font-size: var(--font-size-sm);
  outline: none;
  transition: border-color 0.1s, box-shadow 0.1s;
}

.fld .fld-select {
  width: 100%;
}

.fld :deep(.el-select__wrapper) {
  min-height: 31px;
}

.fld textarea {
  height: 58px;
  padding: 6px 8px;
  resize: none;
  line-height: 1.5;
}

.fld input:focus,
.fld textarea:focus {
  border-color: var(--color-accent);
  box-shadow: 0 0 0 2px var(--color-accent-soft);
}

.fld input.mono {
  font-family: var(--font-mono);
  font-weight: 650;
}

.symbol-body {
  padding: 10px 12px 11px;
}

.a-alert {
  display: flex;
  gap: 8px;
  align-items: flex-start;
  padding: 9px 11px;
  border: 1px solid color-mix(in srgb, var(--color-warning) 28%, transparent);
  border-radius: var(--radius-control);
  background: var(--color-warning-soft);
  color: var(--color-warning);
  font-size: var(--font-size-sm);
  line-height: 1.55;
}

.a-alert.danger {
  border-color: color-mix(in srgb, var(--color-danger) 28%, transparent);
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

.a-alert b {
  font-weight: 650;
  white-space: nowrap;
}

.a-conns {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  padding: 10px 12px;
}

.a-conn {
  flex: 1;
  min-width: 230px;
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 8px 9px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: inherit;
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.a-conn:hover {
  border-color: var(--color-accent);
  box-shadow: var(--shadow-sm);
}

.a-conn .harness {
  flex: none;
  padding: 2px 6px;
  border-radius: var(--radius-control);
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
}

.a-conn .main {
  min-width: 0;
  flex: 1;
  display: flex;
  flex-direction: column;
}

.a-conn .code {
  font-family: var(--font-mono);
  font-weight: var(--font-weight-bold);
  font-size: var(--font-size-sm);
}

.a-conn .nm {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.a-conn .md {
  font-size: var(--font-size-2xs);
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.a-conn .go {
  flex: none;
  color: var(--color-text-faint);
  font-size: var(--font-size-md);
}

.a-empty-block {
  margin: 0;
  padding: 12px;
  font-size: var(--font-size-sm);
  color: var(--color-text-faint);
}

@media (max-width: 1100px) {
  .readiness {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 760px) {
  .a-form-grid {
    grid-template-columns: 1fr;
  }
}
</style>