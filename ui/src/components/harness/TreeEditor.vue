<script setup lang="ts">
/**
 * 图纸分区：看这一束的图，顺手能改它的结构。
 *
 * 为什么主体是画板而不是树：线束工具打开一束，第一眼该看到的是能交付的图，
 * 不是一棵由算法摆出来的拓扑。树在这里降级成**结构编辑抽屉** —— 它仍然决定图上
 * 谁挂在主干哪头（`docs/harness-model.md` §14：改图 = 改数据），但不再冒充「图」。
 *
 * 分工：
 * - 画板（`BoardCanvas`）：只读，范围（总图 / 分支 / 功能）与出图都在它里面；
 * - 抽屉（`TreeCanvas` + `TreeInspector`）：改拓扑、改段长，存一次后画板重排。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { Plus, RefreshLeft, RefreshRight } from '@element-plus/icons-vue'

import {
  harnessTree,
  saveHarnessTree,
  seedHarnessTree,
  type ConnectorRow,
  type TreeDoc
} from '../../api/harness'
import { useTreeDraft } from '../../composables/useTreeDraft'
import { toastError, toastOk } from '../../ui/feedback'
import BoardCanvas from './BoardCanvas.vue'
import TreeCanvas from './TreeCanvas.vue'
import TreeInspector from './TreeInspector.vue'

const props = defineProps<{
  harnessId: string
  /** 线束里的接插件（节点要指过去，面板里也要选）。 */
  connectors: ConnectorRow[]
  /** 线束本体存过一次就 +1：接插件可能被删了，走向要重读才能报出悬空引用。 */
  reloadKey?: number
}>()

const emit = defineEmits<{
  saved: []
  /** 节点 / 分支段 / 问题数：父的标签角标与「完成度」用（不复制这里的判定）。 */
  summary: [{ nodes: number; segments: number; problems: number }]
}>()

const { nodes, segments, problems: backendProblems, picked, dirty, canUndo, canRedo, issues, load, clear, undo, redo, move: moveNode, unparent, add, remove, split, patchNode, patchSegment, pick } =
  useTreeDraft()
const busy = ref(false)
const loading = ref(false)
/** 结构抽屉：默认收起，只留画板。 */
const structOpen = ref(false)

/** 画板重画用的计数：存过一次结构就 +1（画板自己会重读）。 */
const boardKey = ref(0)

const selectedKind = computed<'node' | 'edge' | ''>(() => picked.value?.kind ?? '')
const selectedId = computed(() => picked.value?.id ?? '')

/**
 * 画布上要显示的问题。
 *
 * 有未保存改动时不显示后端那份：那是**上一次保存时**算的，改完就旧了 ——
 * 拿旧问题指着一棵新树，比不显示更误导。本地能看出来的（多个起点、孤立节点）照显。
 */
const problems = computed(() => {
  const lines = dirty.value ? issues.value : [...backendProblems.value, ...issues.value]
  return [...new Set(lines)]
})

async function reload(): Promise<void> {
  if (!props.harnessId) {
    clear()
    return
  }
  loading.value = true
  try {
    load(await harnessTree(props.harnessId))
  } catch (err) {
    clear()
    toastError(err, '读走向')
  } finally {
    loading.value = false
  }
}

onMounted(reload)
watch(() => [props.harnessId, props.reloadKey], reload)

/** 摘要往上报一次：标签角标要「这个分区几个节点、几处事」，但判定只在这里做。 */
watch(
  () => [nodes.value.length, segments.value.length, problems.value.length],
  () =>
    emit('summary', {
      nodes: nodes.value.length,
      segments: segments.value.length,
      problems: problems.value.length
    }),
  { immediate: true }
)

async function seed(): Promise<void> {
  if (!props.harnessId || busy.value) return
  if (props.connectors.some((item) => !item.id)) {
    toastError('先点「保存」（接插件编号与 id 由后端分配），再铺走向', '铺走向')
    return
  }
  busy.value = true
  try {
    load(await seedHarnessTree(props.harnessId))
    toastOk('已铺一版走向：只是把接插件串成链，顺序要自己改')
    boardKey.value += 1
  } catch (err) {
    toastError(err, '铺走向')
  } finally {
    busy.value = false
  }
}

async function save(): Promise<void> {
  if (!props.harnessId || busy.value) return
  busy.value = true
  try {
    const doc: TreeDoc = await saveHarnessTree(
      props.harnessId,
      nodes.value,
      segments.value
    )
    // 存回来的 id 是正式的（`n-0007`）：必须用后端那份覆盖，不然接着加节点会重号
    load(doc)
    toastOk('走向已保存')
    boardKey.value += 1
    emit('saved')
  } catch (err) {
    // 后端的问题清单比前端全（环、多上级、悬空边），原样抛出来，别自己编
    toastError(err, '存走向')
  } finally {
    busy.value = false
  }
}

function move(payload: { id: string; parentId: string }): void {
  const issue = moveNode(payload.id, payload.parentId)
  if (issue) toastError(issue, '换上级')
}

function addRoot(): void {
  add('分支点', selectedKind.value === 'node' ? selectedId.value : null)
}

/**
 * 图上双击主干 = 在这一段中间插一个分支点。
 *
 * 插完**立刻存一次**：画板读的是后端那份走向，只改内存草稿的话，图上不会出现这个点
 * —— 人点了半天没反应，比不让点更糟。存失败会把后端的问题清单报出来（多个起点之类），
 * 草稿还在，可以接着改或撤销。
 */
async function splitAt(payload: { segmentId: string; atMm: number }): Promise<void> {
  const issue = split(payload.segmentId, payload.atMm)
  if (issue !== null) {
    toastError(issue, '插入分支点')
    return
  }
  await save()
}

function removeEdge(to: string): void {
  unparent(to)
}
</script>

<template>
  <div class="pane">
    <div class="bar">
      <div class="ctx">
        <span class="hint">图由孔位 + 导线 + 走向树现算，不存坐标</span>
        <span v-if="dirty" class="dirty">有未保存的结构改动</span>
      </div>
      <div class="ops">
        <button type="button" class="btn" :class="{ on: structOpen }" @click="structOpen = !structOpen">
          {{ structOpen ? '收起结构' : '结构' }}
        </button>
      </div>
    </div>

    <div class="body">
      <BoardCanvas :harness-id="harnessId" :reload-key="boardKey" @split="splitAt" />

      <aside v-if="structOpen" class="drawer">
        <div class="drawer-bar">
          <span class="dtitle">走向结构</span>
          <el-button
            size="small"
            :icon="RefreshLeft"
            :disabled="!canUndo"
            title="撤销"
            @click="undo()"
          />
          <el-button
            size="small"
            :icon="RefreshRight"
            :disabled="!canRedo"
            title="重做"
            @click="redo()"
          />
          <el-button size="small" :icon="Plus" @click="addRoot">加节点</el-button>
          <el-button size="small" type="primary" :loading="busy" :disabled="!dirty" @click="save">
            保存走向
          </el-button>
        </div>
        <div class="drawer-body">
          <TreeCanvas
            :nodes="nodes"
            :segments="segments"
            :problems="problems"
            :connectors="connectors"
            :busy="busy || loading"
            :editable="true"
            :selected-id="selectedKind ? selectedId : ''"
            @seed="seed"
            @pick="pick($event)"
            @move="move"
          />
          <div class="inspector">
            <TreeInspector
              :nodes="nodes"
              :segments="segments"
              :connectors="connectors"
              :selected-id="selectedId"
              :selected-kind="selectedKind"
              @patch-node="patchNode(selectedId, $event)"
              @patch-segment="patchSegment(selectedId, $event.lengthMm, $event.lengthSrc)"
              @move-to="move({ id: selectedId, parentId: $event })"
              @unparent="unparent(selectedId)"
              @remove="remove(selectedId)"
              @remove-edge="removeEdge"
              @add-child="add($event, selectedId)"
            />
          </div>
        </div>
      </aside>
    </div>
  </div>
</template>

<style scoped>
.pane {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  flex: 1;
}

/* 一条工具条：左边说明这图怎么来的，右边是抽屉开关 */
.bar {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 8px;
  height: 36px;
  padding: 0 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.ctx {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 12px;
  color: var(--muted);
}

.hint {
  color: var(--hint-text);
}

.dirty {
  color: var(--card-title-warn);
}

.ops {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 4px;
}

.btn {
  height: 24px;
  padding: 0 10px;
  border: 1px solid var(--border);
  border-radius: 4px;
  background: var(--panel);
  color: var(--text);
  font: inherit;
  font-size: 12px;
  cursor: pointer;
}

.btn:hover {
  border-color: var(--accent);
  color: var(--accent);
}

.btn.on {
  border-color: var(--accent);
  background: var(--accent);
  color: #fff;
}

/* 画板占满，抽屉从右侧压出来（不挤画板宽度，收起时图不跳） */
.body {
  flex: 1;
  min-height: 0;
  display: flex;
  position: relative;
}

.body > :first-child {
  flex: 1;
  min-width: 0;
}

.drawer {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  width: 420px;
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-left: 1px solid var(--border);
  background: var(--panel);
  box-shadow: -6px 0 18px rgba(15, 23, 42, 0.08);
  z-index: 5;
}

.drawer-bar {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 4px;
  height: 34px;
  padding: 0 10px;
  border-bottom: 1px solid var(--border);
}

.dtitle {
  font-size: 12px;
  color: var(--muted);
  margin-right: auto;
}

.drawer-body {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.drawer-body > :first-child {
  flex: 1;
  min-height: 0;
}

.inspector {
  flex: 0 0 auto;
  max-height: 46%;
  overflow: auto;
  border-top: 1px solid var(--border);
}
</style>
