<script setup lang="ts">
/**
 * 接插件目录（竖排，可折叠）。
 *
 * 这段历史绕了一圈：原来是左侧 250px 竖栏 → 改成顶部横条（横条不占宽，孔位表能占
 * 满整宽，但接插件一多就得横向滚，最后几条永远在视野外）→ 现在回到竖排，**但能收起来**。
 * 收起只留 26px 窄条，孔位表当场占满整宽 —— 竖排的可读性和满宽的表格不必二选一。
 *
 * 折叠状态走 `ListPane` 与 `stores/app.ts:paneFolded`，键是 `harness.connector`：
 * 和左侧「线束清单」（`harness`）各记各的，收起接插件目录不该连带把线束清单也收了。
 * 这个目录**不占 `Ctrl+B`**（`hotkey=false`）—— 一页里两块都吃同一条键，按一下收两块。
 *
 * **选中键是索引，不是 id**。新加的接插件 `id` 是空串（编号要保存后后端才分配），
 * 按 id 选，加完就点不动，界面一直停在「这个接插件还没保存过」。索引没有这个问题。
 *
 * 编辑入口两处：行右侧的铅笔（hover 才显形）、双击整行。后者是顺手，前者是给
 * 「不知道能双击」的人留的。
 */
import { computed, nextTick, ref, watch } from 'vue'
import { Edit, Plus } from '@element-plus/icons-vue'

import ListPane from '../common/ListPane.vue'
import type { PartRow } from '../../api/connectorLibrary'
import type { ConnectorRow, PinRow, PinSetRow } from '../../api/harness'

const props = defineProps<{
  connectors: ConnectorRow[]
  /** 当前选中的下标（-1 = 没选）。 */
  active: number
  /** 接插件库里的护套（选型号用）。 */
  housings: PartRow[]
  /** 全部孔位表（`draft.pins`）：目录上用来看「这个头填了几孔」。 */
  pinSets?: PinSetRow[]
  /** 放进平板端「管理接插件」浮层：不画目录头，也不沿用主界面折叠状态。 */
  embedded?: boolean
}>()

const emit = defineEmits<{
  pick: [index: number]
  /** 加一条接插件：先定孔数，护套型号可以留空（之后在属性里绑定）。 */
  add: [model: string, cavities: number]
  remove: [index: number]
  edit: [index: number]
}>()

const modelPick = ref('')
const cavitiesPick = ref<number | undefined>(undefined)
const adding = ref(false)
const pickRef = ref<{ focus?: () => void } | null>(null)

const canAdd = computed(() => Number(cavitiesPick.value) > 0)

/** 选护套型号时把孔数带出来；不选型号则保留用户先定的孔数。 */
watch(modelPick, (model) => {
  if (!model) return
  const part = props.housings.find((item) => item.code === model)
  if (part?.cavities) cavitiesPick.value = part.cavities
})

/**
 * 这个接插件填了几孔 —— 目录上一眼看出「哪个还空着」。
 *
 * 孔位表来自父的草稿（`draft.pins`），**只有保存过的接插件才在里面**：新加的
 * 还没铺孔，这里就写「未铺孔位」，而不是画一条 0% 的进度条假装它填过。
 */
function pinsOf(item: ConnectorRow): PinRow[] | null {
  const set = props.pinSets?.find((row) => row.connector === item.id)
  if (!set) return null
  const config = Object.keys(set.configs)[0] ?? '标准'
  return set.configs[config] ?? []
}

function counts(item: ConnectorRow): { used: number; rest: number; total: number } {
  const rows = pinsOf(item)
  if (!rows) return { used: 0, rest: 0, total: 0 }
  return {
    used: rows.filter((pin) => pin.state === '已用').length,
    rest: rows.filter((pin) => pin.state === '预留' || pin.state === '空置').length,
    total: rows.length
  }
}

function pct(item: ConnectorRow): number {
  const { used, total } = counts(item)
  return total > 0 ? Math.round((used / total) * 100) : 0
}

async function startAdd(): Promise<void> {
  adding.value = true
  await nextTick()
  pickRef.value?.focus?.()
}

function cancelAdd(): void {
  adding.value = false
  modelPick.value = ''
  cavitiesPick.value = undefined
}

function add(): void {
  const cavities = Number(cavitiesPick.value)
  if (!(cavities > 0)) return
  emit('add', modelPick.value, cavities)
  cancelAdd()
}
</script>

<template>
  <ListPane
    class="cnav"
    :class="{ embedded }"
    tool-id="harness.connector"
    title="接插件"
    :count="connectors.length"
    :hotkey="false"
    :embedded="embedded"
  >
    <div class="list">
      <div
        v-for="(item, index) in connectors"
        :key="index"
        class="entry"
        :class="{ active: index === active }"
        @click="emit('pick', index)"
        @dblclick="emit('edit', index)"
      >
        <div class="text">
          <div class="l1">
            <span class="code mono">{{ item.code || '新接插件' }}</span>
            <span class="cav">{{ item.cavities }} 孔</span>
          </div>
          <div class="name" :class="{ empty: !(item.name ?? '').trim() }" :title="item.name">
            {{ (item.name ?? '').trim() || '未填名称' }}
          </div>
          <div class="l2 mono" :title="item.model">{{ item.model || '未绑定型号' }}</div>
          <div class="bar"><i :style="{ width: `${pct(item)}%` }" /></div>
          <div class="meta">
            <span v-if="item.role">{{ item.role }} · {{ item.cavities }} 孔</span>
            <span v-if="pinsOf(item)" class="fill-num">已填 {{ counts(item).used }}/{{ counts(item).total }}</span>
            <span v-else class="todo">未铺孔位</span>
            <span v-if="counts(item).rest" class="rest">{{ counts(item).rest }} 空置/预留</span>
          </div>
        </div>
        <span class="acts">
          <el-icon class="act" title="编辑属性" @click.stop="emit('edit', index)">
            <Edit />
          </el-icon>
          <span class="act del" title="删掉这个接插件" @click.stop="emit('remove', index)">✕</span>
        </span>
      </div>

      <p v-if="!connectors.length" class="empty">还没有接插件：点下面「加接插件」</p>
    </div>

    <div class="add-row">
      <button v-if="!adding" type="button" class="add" @click="startAdd">
        <el-icon><Plus /></el-icon>
        <span>加接插件</span>
      </button>

      <!--
        就地展开，不用 el-popover：下拉选项是 teleport 到 body 的，点选项在
        popover 看来属于「点到外面」，选完型号弹层自己就关了 —— 还得再点一次
        按钮才能加。展开成列表里的一块，点选项不算外面。
      -->
      <div v-else class="add-form">
        <div class="add-field">
          <span class="add-label">孔数</span>
          <el-input-number
            v-model="cavitiesPick"
            size="small"
            :min="1"
            :max="200"
            controls-position="right"
            placeholder="先定孔数"
            style="width: 100%"
            @keyup.enter="add"
          />
        </div>
        <div class="add-field">
          <span class="add-label">护套型号 <em>可选</em></span>
          <el-select
            ref="pickRef"
            v-model="modelPick"
            size="small"
            filterable
            clearable
            placeholder="暂不绑定型号"
            style="width: 100%"
            @keyup.enter="add"
          >
            <el-option
              v-for="part in housings"
              :key="part.code"
              :label="`${part.code}（${part.cavities ?? '?'} 孔 · ${part.gender || '—'}）`"
              :value="part.code"
            />
          </el-select>
        </div>
        <p v-if="!housings.length" class="pick-hint">
          接插件库里还没有护套：可以先按孔数建占位接插件，之后在属性里绑定型号。
        </p>
        <p v-else-if="!modelPick" class="pick-hint">
          未绑定型号：孔位按填的孔数生成，之后可在属性里补护套型号。
        </p>
        <div class="add-ops">
          <el-button size="small" type="primary" :disabled="!canAdd" @click="add">
            加
          </el-button>
          <el-button size="small" @click="cancelAdd">取消</el-button>
        </div>
      </div>
    </div>  </ListPane>
</template>

<style scoped>
/* 展开宽度：够一行放「编号 + 孔数」，型号那行超了省略号 */
.cnav {
  width: 208px;
  flex: none;
  display: flex;
  flex-direction: column;
  min-height: 0;
}

/* 平板管理浮层里：占满抽屉宽度，去掉自身的栏宽与底色 */
.cnav.embedded {
  flex: 1;
  width: 100%;
  background: transparent;
}

.list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 4px;
  scrollbar-width: thin;
}

.entry {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  padding: 7px 8px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  cursor: pointer;
  line-height: 1.4;
}

.entry:hover {
  background: var(--row-hover);
}

.entry.active {
  background: var(--accent-soft);
  border-color: var(--selection);
}

.text {
  flex: 1;
  min-width: 0;
}

.l1 {
  display: flex;
  align-items: baseline;
  gap: 5px;
  font-size: var(--font-size-md);
}

.code {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: var(--font-weight-semibold);
  color: var(--text);
}

/* 孔数是个「几个」：右侧小胶囊，和编号不同权重 */
.cav {
  flex: none;
  margin-left: auto;
  padding: 0 5px;
  border-radius: var(--radius-control);
  background: var(--row-hover);
  color: var(--muted);
  font-size: var(--font-size-xs);
  line-height: 15px;
  font-variant-numeric: tabular-nums;
}

.name {
  margin-top: 2px;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-medium);
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.name.empty {
  font-weight: var(--font-weight-normal);
  color: var(--hint-text);
}

.l2 {
  font-size: var(--font-size-xs);
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* 填充率：目录里唯一能看见「这个头还差多少」的地方 */
.bar {
  height: 3px;
  margin-top: 6px;
  border-radius: var(--radius-micro);
  background: var(--row-hover);
  overflow: hidden;
}

.bar i {
  display: block;
  height: 100%;
  background: var(--card-history-marked);
}

.meta {
  display: flex;
  gap: 6px;
  margin-top: 4px;
  font-size: var(--font-size-xs);
  color: var(--hint-text);
  white-space: nowrap;
  overflow: hidden;
}

.entry.active .meta {
  color: var(--muted);
}

.fill-num {
  margin-left: auto;
  font-variant-numeric: tabular-nums;
}

.todo {
  margin-left: auto;
  color: var(--card-title-warn);
}

.rest {
  flex: none;
}

/* 操作只在 hover / 选中时显形：平时不抢眼，也不至于找不到 */
.acts {
  flex: none;
  display: flex;
  align-items: center;
  gap: 2px;
  opacity: 0;
}

.entry:hover .acts,
.entry.active .acts {
  opacity: 1;
}

/* Android 平板没有 hover：操作按钮常显；字号 / 热区放大到手指能点中 */
html.is-android .entry .acts {
  opacity: 1;
  gap: 6px;
}

html.is-android .act {
  font-size: var(--font-size-md);
  padding: 4px 5px;
}

.act {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
  cursor: pointer;
}

.act:hover {
  color: var(--accent);
}

.act.del:hover {
  color: var(--danger);
}

.empty {
  margin: 10px 4px;
  font-size: var(--font-size-sm);
  line-height: 1.7;
  color: var(--muted);
}

/* 加接插件：贴着列表底部的一条虚线，和「新建线束」是同一个动作语言 */
.add-row {
  flex: none;
  padding: 0 4px 4px;
}

.add {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  width: 100%;
  padding: 5px 0;
  border: 1px dashed var(--border);
  border-radius: var(--radius-sm);
  background: transparent;
  font-size: var(--font-size-sm);
  color: var(--hint-text);
  cursor: pointer;
}

.add:hover {
  color: var(--accent);
  border-color: var(--accent);
}

/* 展开态：和「新建线束」的展开块同一套（虚线框 + 竖排 + 两个按钮等宽） */
.add-form {
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding: 7px;
  border: 1px dashed var(--accent);
  border-radius: var(--radius-sm);
}

.add-field {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.add-label {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.add-label em {
  font-style: normal;
  color: var(--muted);
}

.add-ops {
  display: flex;
  gap: 5px;
}

.add-ops :deep(.el-button) {
  flex: 1;
  margin: 0;
}

.pick-hint {
  margin: 0;
  font-size: var(--font-size-xs);
  line-height: 1.6;
  color: var(--hint-text);
}
</style>
