<script setup lang="ts">
/**
 * 器件概览页签：四张就绪卡 + 基本属性 + 符号（来自符号库）+ 关联接插件。
 *
 * 草稿由父级 `DeviceView` 持有，这里只就地改 `draft` 的字段（保存单位就是整条 draft）。
 */
import { computed } from 'vue'

import type { DeviceConnRow, DeviceRow, MateRow } from '../../api/harness'
import { FUNCTIONAL_KINDS } from '../../ui/deviceFunctional'
import {
  DEVICE_CATEGORIES,
  DEVICE_SYSTEMS,
  groupConnectors
} from '../../ui/deviceList'
import { buildPinRows, pinCounts } from '../../ui/devicePins'
import { resolveDeviceSymbol } from '../../ui/deviceSymbols'
import type { SymbolDef } from '../../ui/symbolLibrary'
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
const harnessCount = computed(() => connectorGroups.value.length)
const pinRows = computed(() => buildPinRows(props.draft.functional, props.saved?.bindings))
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
</script>

<template>
  <div class="overview">
    <div class="ready-grid">
      <button type="button" class="ready-card" @click="emit('go-pins')">
        <span class="ready-label">引脚绑定</span>
        <span class="ready-value">
          {{ counts.total === 0 ? '未定义端口' : `${counts.bound} / ${counts.total}` }}
        </span>
        <span class="ready-sub" :class="{ warn: counts.unbound > 0 }">
          {{ counts.total === 0 ? '去「功能定义」声明端口' : counts.unbound > 0 ? `${counts.unbound} 个端口未绑定` : '全部端口已落到孔位' }}
        </span>
      </button>
      <button type="button" class="ready-card" @click="emit('go-functional')">
        <span class="ready-label">功能定义</span>
        <span class="ready-value">{{ functionalText }}</span>
        <span class="ready-sub">{{ (draft.functional?.ports ?? []).length }} 个功能端口 · {{ (draft.functional?.links ?? []).length }} 组联动</span>
      </button>
      <div class="ready-card static">
        <span class="ready-label">接插件关联</span>
        <span class="ready-value">{{ connectors.length }} 个</span>
        <span class="ready-sub">{{ harnessCount }} 条线束 · 点击接插件可直达孔位表</span>
      </div>
      <div class="ready-card static">
        <span class="ready-label">器件符号</span>
        <span class="ready-value small">{{ symbolText }}</span>
        <span class="ready-sub">{{ resolution.auto ? '按功能 / 类别自动匹配' : '来自符号库（内置 / 自定义）' }}</span>
      </div>
    </div>

    <section class="block">
      <header class="sec-head">
        <b>基本信息</b>
        <span class="fill" />
        <span class="note">位号必填；改完点右上角「保存」才落盘</span>
      </header>
      <div class="grid">
        <label class="field">
          <span>位号</span>
          <el-input v-model="draft.tag" size="small" placeholder="A1 / K3 / M12" />
        </label>
        <label class="field">
          <span>名称</span>
          <el-input v-model="draft.name" size="small" placeholder="左前门升降器开关" />
        </label>
        <label class="field">
          <span>类别</span>
          <el-select
            v-model="draft.category"
            size="small"
            clearable
            filterable
            allow-create
            default-first-option
            placeholder="开关 / 电机 / 传感器 / ECU …"
          >
            <el-option v-for="item in DEVICE_CATEGORIES" :key="item" :label="item" :value="item" />
          </el-select>
        </label>
        <label class="field">
          <span>所属系统</span>
          <el-select
            v-model="draft.systemTag"
            size="small"
            clearable
            filterable
            allow-create
            default-first-option
            placeholder="电源 / 灯光 / 信号 …"
          >
            <el-option v-for="item in DEVICE_SYSTEMS" :key="item" :label="item" :value="item" />
          </el-select>
        </label>
        <label class="field">
          <span>安装位置</span>
          <el-input v-model="draft.location" size="small" placeholder="左前门内饰板后侧" />
        </label>
        <label class="field">
          <span>3D 坐标</span>
          <el-input v-model="draft.coord" size="small" placeholder="由 CATIA 宏回填，可空" />
        </label>
        <label class="field wide">
          <span>备注</span>
          <el-input v-model="draft.remark" size="small" type="textarea" :rows="2" />
        </label>
      </div>
    </section>

    <section class="block">
      <header class="sec-head">
        <b>器件符号</b>
        <span class="note">使用符号库里的内置 / 自定义符号；空 = 自动匹配</span>
      </header>
      <div class="block-pad">
        <DeviceSymbolPicker
          v-model="symbolIdModel"
          :symbols="symbols"
          :device="draft"
          @open-library="emit('open-library')"
        />
      </div>
    </section>

    <section class="block links">
      <header class="sec-head">
        <b>关联接插件</b>
        <span class="note">跨线束</span>
        <span class="fill" />
        <span class="cnt">{{ connectors.length }} 个</span>
      </header>

      <template v-if="connectorGroups.length">
        <div v-for="group in connectorGroups" :key="group.harnessId" class="cg">
          <div class="cg-head">
            <span class="code mono">{{ group.harnessCode }}</span>
            <span class="h">{{ group.rows.length }} 个接插件</span>
          </div>
          <button
            v-for="item in group.rows"
            :key="item.key"
            type="button"
            class="conn"
            :title="`在线束 ${item.harnessCode} 中选中 ${item.code || item.id}`"
            @click="emit('open-connector', item)"
          >
            <span class="ccode mono">{{ item.code || item.id }}</span>
            <span class="cname" :class="{ empty: !item.name?.trim() }">
              {{ item.name?.trim() || '未命名接插件' }}
            </span>
            <span class="pill">{{ item.role || '无线' }}</span>
            <span class="h">{{ item.cavities }} 孔</span>
            <span class="h model">{{ item.model || '未选型号' }}</span>
            <span class="fill" />
            <span class="go">打开 →</span>
          </button>
        </div>
      </template>
      <p v-else-if="isNew" class="empty">
        先保存器件，再到线束详情的接插件属性里把「所属器件」选成它。
      </p>
      <p v-else class="empty">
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
.fill {
  flex: 1;
}
.ready-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 10px;
}
.ready-card {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
  padding: 10px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
  text-align: left;
  cursor: pointer;
  color: inherit;
  font: inherit;
}
.ready-card:hover:not(.static) {
  border-color: var(--accent);
  background: var(--color-accent-soft-subtle);
}
.ready-card.static {
  cursor: default;
}
.ready-label {
  font-size: 11px;
  color: var(--muted);
}
.ready-value {
  font-size: 16px;
  font-weight: 700;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.ready-value.small {
  font-size: 13px;
  line-height: 22px;
}
.ready-sub {
  font-size: 11px;
  color: var(--hint-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.ready-sub.warn {
  color: var(--color-warning);
}
.block {
  border: 1px solid var(--border);
  border-radius: var(--radius);
  overflow: hidden;
  background: var(--panel);
}
.block-pad {
  padding: 12px;
}
.sec-head {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 6px 10px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
  font-size: 12px;
}
.sec-head .note,
.sec-head .cnt {
  font-size: 11px;
  color: var(--muted);
}
.block > .grid {
  padding: 12px;
}
.grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px 14px;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 11.5px;
  color: var(--muted);
}
.field.wide {
  grid-column: 1 / -1;
}
.cg {
  padding: 6px 10px 8px;
  border-bottom: 1px solid var(--row-hover);
}
.cg:last-child {
  border-bottom: none;
}
.cg-head {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 2px 0 4px;
  font-size: 11px;
  color: var(--muted);
}
.code {
  font-weight: 600;
  color: var(--text);
}
.conn {
  display: flex;
  align-items: center;
  gap: 7px;
  width: 100%;
  padding: 5px 6px;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text);
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}
.conn:hover {
  background: var(--row-hover);
}
.ccode {
  flex: none;
  font-weight: 600;
}
.cname {
  max-width: 180px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.cname.empty {
  color: var(--hint-text);
}
.pill {
  flex: none;
  padding: 0 6px;
  border-radius: 999px;
  background: var(--chip-bg, var(--row-hover));
  color: var(--muted);
  font-size: 10px;
  line-height: 17px;
}
.h {
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
}
.model {
  max-width: 160px;
  overflow: hidden;
  text-overflow: ellipsis;
}
.go {
  flex: none;
  font-size: 11px;
  color: var(--accent, var(--muted));
}
.empty {
  margin: 0;
  padding: 10px;
  font-size: 12px;
  color: var(--hint-text);
}
@media (max-width: 1200px) {
  .ready-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
@media (max-width: 760px) {
  .grid {
    grid-template-columns: 1fr;
  }
}
</style>