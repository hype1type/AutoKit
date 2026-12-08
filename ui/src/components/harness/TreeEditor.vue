<script setup lang="ts">
/**
 * 走向分区：读 / 改 / 存一棵走向树。
 *
 * 为什么这一页是独立组件而不是写在 `HarnessView` 里：线束页已经四个分区了，
 * 走向又自带「草稿 + 撤销 + 选中 + 两个子面板」，塞回去就是第二个 900 行文件。
 * 这里只做三件事：**读**（进分区时读一次）、**改**（全部转给草稿）、**存**（一次存整棵树）。
 *
 * 编辑的口径见 `docs/harness-model.md` §14：改图 = 改数据。拖节点改的是「谁挂在谁下面」，
 * 坐标永远由 `layoutTree` 现算，所以「图上看着对、存下去不对」这种状态不存在。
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
import TreeCanvas from './TreeCanvas.vue'
import TreeInspector from './TreeInspector.vue'

const props = defineProps<{
  harnessId: string
  /** 线束里的接插件（节点要指过去，面板里也要选）。 */
  connectors: ConnectorRow[]
  /** 线束本体存过一次就 +1：接插件可能被删了，走向要重读才能报出悬空引用。 */
  reloadKey?: number
}>()

const emit = defineEmits<{ saved: [] }>()

const { nodes, segments, problems: backendProblems, picked, dirty, canUndo, canRedo, issues, load, clear, undo, redo, move: moveNode, unparent, add, remove, patchNode, patchSegment, pick } =
  useTreeDraft()
const busy = ref(false)
const loading = ref(false)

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

function removeEdge(to: string): void {
  unparent(to)
}
</script>

<template>
  <div class="pane">
    <div class="bar">
      <span class="mode">编辑中</span>
      <span v-if="dirty" class="dirty">有未保存的改动</span>
      <span v-else class="saved">与磁盘一致</span>
      <span class="fill" />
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
      <el-button
        size="small"
        type="primary"
        :loading="busy"
        :disabled="!dirty"
        @click="save"
      >
        保存走向
      </el-button>
    </div>

    <div class="body">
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
</template>

<style scoped>
.pane {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding-top: 4px;
}

.bar {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
}

.fill {
  flex: 1;
}

.mode {
  color: var(--muted);
}

.dirty {
  color: var(--card-error);
}

.saved {
  color: var(--hint-text);
}

.body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 8px;
}

.body > :first-child {
  flex: 1;
  min-width: 0;
}
</style>
