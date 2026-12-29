<script setup lang="ts">
/**
 * 并接点分区：几根线在这里是通的，图上画成一枚实心圆点。
 *
 * 为什么从导线页搬出来：并接点原来是导线页工具条上一个 popover —— 只有一串名字，
 * 看不见「这个地方到底接了几根、哪几根」。而并接点恰恰是线束里最容易出错的东西
 * （一根地线压了五个点、某个点只进不出），名字本身不回答任何问题。
 * 这里按点列出来：进几根、出几根、具体是哪几根线，空着的点一眼就能看见。
 *
 * 现在挂在「节点」模块的并接点页签；数据上仍存在导线文档里（`WireDoc.splices`，
 * 借导线端点的节点 id 落地），但**保存是分开的**：这里点保存只写并接点，不校验
 * 整张导线表 —— 压接点名字写错，不该因为某根导线的孔位不对而被连带拒掉。
 */
import { computed } from 'vue'

import type { ConnectorRow, SpliceRow, WireRow } from '../../api/harness'
import { confirmAction } from '../../ui/feedback'

const props = defineProps<{
  /** 并接点草稿：节点模块持有；保存走 `saveHarnessSplices`，不动导线草稿。 */
  splices: SpliceRow[]
  /** 导线全表：进/出几根是**从这里数**的，不是另存一个数。 */
  wires: WireRow[]
  connectors: ConnectorRow[]
  dirty: boolean
  busy?: boolean
}>()

const emit = defineEmits<{
  add: []
  remove: [index: number]
  /** 改过名字：父记一笔（草稿脏了）。 */
  dirty: []
  /** 开始编辑前打一个撤销点。 */
  checkpoint: []
  save: []
}>()

interface SpliceLine {
  row: SpliceRow
  index: number
  /** 终点落在这儿的导线（“进”）。 */
  incoming: WireRow[]
  /** 起点是这儿的导线（“出”）。 */
  outgoing: WireRow[]
  /** 这个点一根线都没接。 */
  empty: boolean
}

function end(value: string | undefined): string {
  return (value ?? '').trim()
}

/** 一个端点在界面上怎么写：`HX-0101.C01 的 3 号孔`，认编号不认内部 id。 */
function pinText(connectorId: string, pin: string): string {
  const code = props.connectors.find((item) => item.id === connectorId)?.code || connectorId
  const hole = (pin ?? '').trim()
  return code && hole ? `${code} ${hole}` : code || hole || '（空）'
}

const lines = computed<SpliceLine[]>(() =>
  props.splices.map((row, index) => {
    const id = (row.id ?? '').trim()
    const incoming = id ? props.wires.filter((wire) => end(wire.toNode) === id) : []
    const outgoing = id ? props.wires.filter((wire) => end(wire.fromNode) === id) : []
    return { row, index, incoming, outgoing, empty: incoming.length + outgoing.length === 0 }
  })
)

const total = computed(() =>
  lines.value.reduce((sum, line) => sum + line.incoming.length + line.outgoing.length, 0)
)
const emptyCount = computed(() => lines.value.filter((line) => line.empty).length)

/** 一根线在并接点这一侧的对端：进的那根写起点，出的那根写终点。 */
function farText(wire: WireRow, incoming: boolean): string {
  return incoming
    ? pinText(wire.fromConnector, wire.fromPin)
    : pinText(wire.toConnector, wire.toPin)
}

/** 删并接点前先确认；还接着线时顺带说明保存会拦住，不用等人白点一次。 */
async function removeAt(index: number): Promise<void> {
  const line = lines.value.find((item) => item.index === index)
  if (!line) return
  const name = (line.row.name ?? '').trim() || `第 ${index + 1} 个并接点`
  const attached = line.incoming.length + line.outgoing.length
  const message = attached
    ? `删除并接点「${name}」？\n它上面还接着 ${attached} 根线，保存时会拦住：要先把这些线的端点改到别处。`
    : `删除并接点「${name}」？`
  const ok = await confirmAction(message, {
    title: '删除并接点',
    danger: true,
    preformatted: true,
    confirmText: '删除'
  })
  if (ok) emit('remove', index)
}

function noText(wire: WireRow): string {
  const no = (wire.no ?? '').trim()
  return no || '（未编号）'
}

function rename(line: SpliceLine, text: string): void {
  line.row.name = String(text ?? '')
  emit('dirty')
}
</script>

<template>
  <div class="pane">
    <div class="bar">
      <div class="ctx">
        <span class="hint">
          并接点在图上画成一枚<b>实心圆点</b>，旁边标 `S1 1→3`（进几根 → 出几根）。
          端口在导线表里选「并接点」就接到这儿，<b>不分方向</b>。
        </span>
      </div>
      <div class="ops">
        <span class="s">{{ lines.length }} 个 · 共接 {{ total }} 根</span>
        <span v-if="emptyCount" class="s warn">空置 {{ emptyCount }} 个</span>
        <span class="s" :class="{ warn: dirty }">{{ dirty ? '改动未保存' : '与磁盘一致' }}</span>
        <el-button size="small" @click="emit('add')">加一个</el-button>
        <el-button size="small" type="primary" :loading="busy" :disabled="!dirty" @click="emit('save')">
          保存并接点
        </el-button>
      </div>
    </div>

    <!-- 这里**不显示导线表的校验清单**：那是导线页的事（端点失效、线号重复、
         长度和路径对不上…），一条条都跟并接点无关，搬过来只会让人以为压接点有问题。
         并接点自己的问题只有两种，都在行里说：这个点空着、这个点还接着线不能删。 -->

    <div class="list scroll">
      <div class="row head">
        <span class="c-name">名称</span>
        <span class="c-count">进 / 出</span>
        <span class="c-lines">接在这里的线</span>
        <span class="c-del" />
      </div>

      <div
        v-for="line in lines"
        :key="line.row.id || `new-${line.index}`"
        class="row"
        :class="{ empty: line.empty }"
      >
        <span class="c-name">
          <el-input
            :model-value="line.row.name"
            size="small"
            placeholder="466"
            @focus="emit('checkpoint')"
            @update:model-value="(value: string) => rename(line, value)"
          />
        </span>

        <span class="c-count nums">
          <b>{{ line.incoming.length }}</b> / <b>{{ line.outgoing.length }}</b>
        </span>

        <span class="c-lines">
          <template v-if="!line.empty">
            <span
              v-for="wire in line.incoming"
              :key="`in-${wire.id}`"
              class="chip"
              :title="`进：${noText(wire)} · 来自 ${farText(wire, true)}`"
            >
              ↑{{ noText(wire) }}
            </span>
            <span
              v-for="wire in line.outgoing"
              :key="`out-${wire.id}`"
              class="chip"
              :title="`出：${noText(wire)} · 去 ${farText(wire, false)}`"
            >
              ↓{{ noText(wire) }}
            </span>
          </template>
          <span v-else class="muted">
            还没有线接到这里 —— 要么在导线表里把它选成端点，要么删掉这个点
          </span>
        </span>

        <span class="c-del close" title="删掉这个并接点" @click="removeAt(line.index)">✕</span>
      </div>

      <p v-if="!lines.length" class="empty-tip">
        还没有并接点。现场常见的是搭铁点（`GND`、`466`）：几根地线在这里压在一起。
        加一个之后，到导线表把要接的线的端点选成它。
      </p>
    </div>

    <p class="note muted">
      改完点「保存并接点」—— 只存并接点，不去动导线，也不拿导线的问题来拦你。
      删掉一个还接着线的点会拦住：先把那些线的端点改到别处。
    </p>
  </div>
</template>

<style scoped>
.pane {
  flex: 1;
  height: 100%;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 0 2px 6px;
}

html.is-android .bar {
  flex-wrap: wrap;
  gap: 4px 8px;
}

html.is-android .ops {
  flex-wrap: wrap;
}

html.is-android .pane {
  padding: 6px 8px 10px;
}

.bar {
  flex: 0 0 auto;
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.ctx {
  flex: 1;
  min-width: 0;
}

.hint {
  font-size: var(--font-size-sm);
  line-height: 1.6;
  color: var(--hint-text);
}

.ops {
  display: flex;
  align-items: center;
  gap: 6px;
  flex: none;
  padding-top: 1px;
}

.s {
  font-size: var(--font-size-sm);
  color: var(--muted);
  white-space: nowrap;
}

.s.warn {
  color: var(--card-warn);
}

.ops :deep(.el-button) {
  height: var(--control-h-xl);
  padding: 0 var(--space-4);
  border-radius: var(--radius-control);
  font-size: var(--font-size-sm);
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 8px;
  border-bottom: 1px solid var(--border);
}

.row.head {
  position: sticky;
  top: 0;
  z-index: 1;
  background: var(--toolbar-bg);
  font-size: var(--font-size-sm);
  color: var(--muted);
  font-weight: var(--font-weight-semibold);
}

.row.empty {
  background: color-mix(in srgb, var(--card-warn) 7%, transparent);
}

.c-name {
  width: 150px;
  flex: none;
}

.c-count {
  width: 64px;
  flex: none;
  text-align: center;
  font-size: var(--font-size-sm);
  color: var(--muted);
}

.c-lines {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.chip {
  font-size: var(--font-size-xs);
  padding: 0 5px;
  border-radius: var(--radius-micro);
  background: var(--accent-soft);
  color: var(--accent-deep);
  white-space: nowrap;
  cursor: default;
}

.c-del {
  width: 20px;
  flex: none;
  text-align: center;
}

.nums b {
  color: var(--text, inherit);
}

.muted {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.close {
  color: var(--hint-text);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.close:hover {
  color: var(--danger);
}

.empty-tip {
  margin: 0;
  padding: 20px;
  text-align: center;
  font-size: var(--font-size-sm);
  line-height: 1.8;
  color: var(--muted);
}

.note {
  flex: 0 0 auto;
  margin: 0;
  font-size: var(--font-size-sm);
}
</style>