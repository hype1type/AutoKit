<script setup lang="ts">
/**
 * 全路径：从一个端子往后追，穿导线、穿配对件。
 *
 * 存储里**没有「终点」这个字段** —— 路径是查询时一站一站穿出来的
 * （`docs/harness-model.md` §2.4），所以这一块只能「追」，不能「读」。
 * 断了就说断在哪儿，不假装追到底了。
 *
 * 单独拆出来：连接页原本一块里塞了三件事（配对 / 路径 / 器件），文件超限；
 * 而追路径自带请求状态（选哪根线、转到哪、追没追回来），和配对表无关。
 */
import { computed, ref } from 'vue'
import { Search } from '@element-plus/icons-vue'

import { harnessTrace, type ConnectorRow, type TraceDoc, type WireRow } from '../../api/harness'
import { hopText, hopVia, traceSummary } from '../../ui/harnessMate'
import { toastError } from '../../ui/feedback'

const props = defineProps<{
  harnessId: string
  connectors: ConnectorRow[]
  wires: WireRow[]
}>()

const wireIndex = ref<number | null>(null)
const trace = ref<TraceDoc | null>(null)
const tracing = ref(false)

function codeOf(connectorId: string): string {
  const found = props.connectors.find((item) => item.id === connectorId)
  return found?.code || connectorId || '（未选）'
}

const wireOptions = computed(() =>
  props.wires.map((wire, index) => {
    // `?? ''` 不能省：老数据缺字段时一个 `.trim()` 就能把整页带崩
    const no = (wire.no ?? '').trim() || `（第 ${index + 1} 根，还没编号）`
    const from = `${codeOf(wire.fromConnector)} ${wire.fromPin}`
    const to = `${codeOf(wire.toConnector)} ${wire.toPin}`
    return { value: index, label: `${no}　${from} → ${to}` }
  })
)

async function runTrace(): Promise<void> {
  const index = wireIndex.value
  if (index === null) return
  const wire = props.wires[index]
  if (!wire) return
  tracing.value = true
  try {
    trace.value = await harnessTrace(props.harnessId, wire.fromConnector, wire.fromPin)
  } catch (err) {
    trace.value = null
    toastError(err, '追全路径')
  } finally {
    tracing.value = false
  }
}
</script>

<template>
  <section class="blk">
    <div class="blk-head">
      <b>全路径</b>
      <span class="note">穿导线 + 穿配对件</span>
      <span class="fill" />
      <el-select v-model="wireIndex" size="small" filterable placeholder="选一根导线当起点">
        <el-option
          v-for="option in wireOptions"
          :key="option.value"
          :label="option.label"
          :value="option.value"
        />
      </el-select>
      <el-button
        size="small"
        :icon="Search"
        :loading="tracing"
        :disabled="wireIndex === null"
        @click="runTrace"
      >
        追
      </el-button>
    </div>

    <div class="tr-scroll">
      <p v-if="trace" class="summary">{{ traceSummary(trace) }}</p>

      <div v-if="trace?.hops.length" class="hops">
        <template v-for="(hop, index) in trace.hops" :key="index">
          <div v-if="index" class="hop-line">
            ↓ {{ hopVia(hop) === '配对' ? '穿过配对件' : hopVia(hop) }}
          </div>
          <div class="hop">
            <span class="idx">{{ index + 1 }}</span>
            <div>
              <div class="t"><b class="mono">{{ hop.harness }}</b> · {{ hopText(hop) }}</div>
              <div class="s">
                {{ hop.viaMate ? '从配对件过来' : hop.wire ? '从导线过来' : '起点' }}
              </div>
            </div>
          </div>
        </template>
      </div>

      <ul v-if="trace?.notes.length" class="notes">
        <li v-for="(text, index) in trace.notes" :key="index">{{ text }}</li>
      </ul>

      <p v-if="!trace" class="hint">
        选一根导线再点「追」：路径会一路穿到别的线束去，断在哪儿就写在下面。
      </p>
    </div>
    <div class="tip calm">
      <span class="ic">·</span>
      <span>路径是查询时一站一站穿出来的，存储里没有「终点」字段 —— 配对件一改，路径立刻跟着变。</span>
    </div>
  </section>
</template>

<style scoped>
.blk {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  overflow: hidden;
}

.blk-head {
  flex: 0 0 32px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 10px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
}

.blk-head b {
  font-size: var(--font-size-sm);
}

.blk-head .note {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
  white-space: nowrap;
}

.blk-head :deep(.el-select) {
  width: 240px;
}

.fill {
  flex: 1;
}

.tr-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  -webkit-overflow-scrolling: touch;
  overscroll-behavior: contain;
}

.summary {
  margin: 0;
  padding: 8px 10px 0;
  font-size: var(--font-size-xs);
  color: var(--muted);
}

.hops {
  padding: 10px 12px 6px;
}

.hop {
  display: flex;
  gap: 9px;
  align-items: flex-start;
}

.hop .idx {
  flex: 0 0 18px;
  width: 18px;
  height: 18px;
  margin-top: 1px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-deep);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  display: flex;
  align-items: center;
  justify-content: center;
}

.hop .t {
  font-size: var(--font-size-sm);
}

.hop .s {
  font-size: var(--font-size-xs);
  color: var(--muted);
}

.hop-line {
  margin: 3px 0 3px 8px;
  padding-left: 14px;
  border-left: 1px dashed var(--border);
  font-size: var(--font-size-xs);
  color: var(--muted);
  line-height: 1.9;
}

.notes {
  margin: 0;
  padding: 0 12px 8px 30px;
  font-size: var(--font-size-xs);
  line-height: 1.7;
  color: var(--danger);
}

.hint {
  margin: 0;
  padding: 10px 12px;
  font-size: var(--font-size-xs);
  line-height: 1.8;
  color: var(--hint-text);
}

.tip {
  flex: none;
  display: flex;
  gap: 7px;
  padding: 7px 10px;
  font-size: var(--font-size-sm);
  line-height: 1.6;
}

.tip.calm {
  border-top: 1px solid var(--border);
  background: var(--sheet-bg);
  color: var(--muted);
}

.tip .ic {
  font-weight: var(--font-weight-bold);
}
</style>
