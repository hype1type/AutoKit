<script setup lang="ts">
/**
 * 节点模块的「新建拓扑节点」表单。
 *
 * 三种位置：
 * - 新建起点：走向树为空时先建根节点（之后可到走向编辑里补段、挂接插件）；
 * - 挂到节点下：先用树里任意节点（含接插件）当上级，挂上去后再到走向里填长度；
 * - 段中插入：在已填长度的分支段上拆出一个分支点（只建分支点，段长按插入点对半拆）。
 *
 * 表单只负责收集和校验，真正改草稿由 `NodeTopologyPanel` 交给 `useTreeDraft`。
 */
import { computed, ref, watch } from 'vue'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../../api/harness'
import {
  TOPOLOGY_KINDS,
  topologyParentChoices,
  topologySegmentChoices
} from '../../ui/nodeModule'

const props = defineProps<{
  nodes: TreeNodeRow[]
  segments: TreeSegmentRow[]
  connectors: ConnectorRow[]
  busy?: boolean
  /** 当前在主视图选中的节点；新建时默认挂到它下面，而不是永远选第一个候选。 */
  preferredParentId?: string
}>()

const emit = defineEmits<{
  create: [
    payload: {
      mode: 'root' | 'parent' | 'segment'
      kind: string
      name: string
      parentId: string
      segmentId: string
      atMm: number
    }
  ]
  cancel: []
}>()

type CreateMode = 'root' | 'parent' | 'segment'

const mode = ref<CreateMode>(props.nodes.length ? 'parent' : 'root')
const kind = ref<string>('分支点')
const name = ref('')
const parentId = ref('')
const segmentId = ref('')
const atText = ref('')
const error = ref('')

const parentChoices = computed(() =>
  topologyParentChoices(props.nodes, props.segments, props.connectors)
)
const segmentChoices = computed(() =>
  topologySegmentChoices(props.nodes, props.segments, props.connectors)
)
const selectedSegment = computed(() =>
  segmentChoices.value.find((item) => item.value === segmentId.value)
)
const hasNodes = computed(() => props.nodes.length > 0)
const canParent = computed(() => parentChoices.value.length > 0)
const canSegment = computed(() => segmentChoices.value.length > 0)

watch(
  [parentChoices, () => props.preferredParentId],
  ([choices, preferred]) => {
    // 当前选中的节点在候选里时优先跟随它；没选中或已失效时保留手选值，再退回第一个候选。
    if (preferred && choices.some((item) => item.value === preferred)) {
      parentId.value = preferred
      return
    }
    if (!choices.some((item) => item.value === parentId.value)) {
      parentId.value = choices[0]?.value ?? ''
    }
  },
  { immediate: true }
)

watch(
  segmentChoices,
  (choices) => {
    if (!choices.some((item) => item.value === segmentId.value)) {
      segmentId.value = choices[0]?.value ?? ''
    }
  },
  { immediate: true }
)

watch(
  () => props.nodes.length,
  (length) => {
    if (length === 0) {
      mode.value = 'root'
    } else if (mode.value === 'root') {
      mode.value = 'parent'
    }
  }
)

watch(mode, (next) => {
  error.value = ''
  if (next === 'segment') {
    kind.value = '分支点'
  } else if (!TOPOLOGY_KINDS.includes(kind.value as (typeof TOPOLOGY_KINDS)[number])) {
    kind.value = '分支点'
  }
})

const canSubmit = computed(() => {
  if (props.busy) return false
  if (mode.value === 'root') return true
  return mode.value === 'parent' ? canParent.value : canSegment.value
})

function submit(): void {
  error.value = ''
  if (mode.value === 'root') {
    emit('create', {
      mode: 'root',
      kind: kind.value,
      name: name.value.trim(),
      parentId: '',
      segmentId: '',
      atMm: 0
    })
    return
  }
  if (mode.value === 'parent') {
    if (!parentId.value) {
      error.value = '先选一个上级节点（没有走向节点时，先铺一版走向）'
      return
    }
    emit('create', {
      mode: 'parent',
      kind: kind.value,
      name: name.value.trim(),
      parentId: parentId.value,
      segmentId: '',
      atMm: 0
    })
    return
  }

  const segment = selectedSegment.value
  if (!segment) {
    error.value = '没有可拆的分支段：分支段要先在「节点 → 拓扑节点 → 走向」里填好长度'
    return
  }
  const mm = Number(atText.value)
  if (!Number.isFinite(mm) || !Number.isInteger(mm) || mm <= 0 || mm >= segment.lengthMm) {
    error.value = `插入位置要是 1~${segment.lengthMm - 1} mm 的整数`
    return
  }
  emit('create', {
    mode: 'segment',
    kind: '分支点',
    name: name.value.trim(),
    parentId: '',
    segmentId: segment.value,
    atMm: mm
  })
}
</script>

<template>
  <form class="nc-form" @submit.prevent="submit">
    <div class="nc-head">
      <b>新建拓扑节点</b>
      <span class="nc-fill" />
      <button type="button" class="nc-cancel" @click="emit('cancel')">取消</button>
    </div>

    <div class="nc-modes" role="tablist" aria-label="节点位置">
      <button
        v-if="!hasNodes"
        type="button"
        role="tab"
        class="nc-mode"
        :class="{ active: mode === 'root' }"
        :aria-selected="mode === 'root'"
        @click="mode = 'root'"
      >
        新建起点
      </button>
      <template v-else>
        <button
          type="button"
          role="tab"
          class="nc-mode"
          :class="{ active: mode === 'parent' }"
          :aria-selected="mode === 'parent'"
          :disabled="!canParent"
          @click="mode = 'parent'"
        >
          挂到节点下
        </button>
        <button
          type="button"
          role="tab"
          class="nc-mode"
          :class="{ active: mode === 'segment' }"
          :aria-selected="mode === 'segment'"
          :disabled="!canSegment"
          @click="mode = 'segment'"
        >
          段中插入
        </button>
      </template>
    </div>

    <p v-if="mode === 'root'" class="nc-root-hint">
      走向树还是空的：先建一个起点节点；段长、接插件挂接和分支段可稍后到「走向」画布里补。
    </p>

    <div class="nc-grid">
      <label class="nc-field">
        <span>类型</span>
        <el-select v-model="kind" size="small" :disabled="mode === 'segment'">
          <el-option v-for="item in TOPOLOGY_KINDS" :key="item" :label="item" :value="item" />
        </el-select>
      </label>

      <label class="nc-field">
        <span>名称（可留空）</span>
        <el-input
          v-model="name"
          size="small"
          :placeholder="kind === '分支点' ? '留空自动发字母' : '不填就按节点号显示'"
        />
      </label>

      <label v-if="mode === 'parent'" class="nc-field wide">
        <span>上级节点</span>
        <el-select v-model="parentId" size="small" filterable :disabled="!canParent">
          <el-option
            v-for="item in parentChoices"
            :key="item.value"
            :label="item.label"
            :value="item.value"
          />
        </el-select>
      </label>

      <template v-else-if="mode === 'segment'">
        <label class="nc-field wide">
          <span>分支段</span>
          <el-select v-model="segmentId" size="small" :disabled="!canSegment">
            <el-option
              v-for="item in segmentChoices"
              :key="item.value"
              :label="item.label"
              :value="item.value"
            />
          </el-select>
        </label>
        <label class="nc-field">
          <span>距起点（mm）</span>
          <el-input
            v-model="atText"
            size="small"
            type="number"
            inputmode="numeric"
            :placeholder="selectedSegment ? `1~${selectedSegment.lengthMm - 1}` : 'mm'"
          />
        </label>
      </template>
    </div>

    <p v-if="mode === 'segment'" class="nc-hint">
      段中插入只创建分支点：原分支段按插入点拆成前后两段，长度不变。
    </p>
    <p v-else-if="mode === 'parent'" class="nc-hint">
      新节点挂到所选节点下面；分支段长度之后在「走向」画布里填写。
    </p>
    <p v-if="error" class="nc-error">{{ error }}</p>

    <div class="nc-actions">
      <span class="nc-fill" />
      <el-button size="small" type="primary" native-type="submit" :loading="busy" :disabled="!canSubmit">
        创建节点
      </el-button>
    </div>
  </form>
</template>

<style scoped>
.nc-form {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3) var(--space-4);
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.nc-head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.nc-head b {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.nc-fill {
  flex: 1;
}

.nc-cancel {
  display: inline-flex;
  align-items: center;
  height: var(--control-h-xl);
  padding: 0 var(--space-3);
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-secondary);
  font: inherit;
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.nc-cancel:hover {
  background: var(--color-surface-muted);
  color: var(--color-text);
}

.nc-modes {
  display: inline-flex;
  align-self: flex-start;
  gap: var(--space-1);
  padding: 2px;
  border-radius: var(--radius-control);
  background: var(--color-surface-muted);
}

.nc-mode {
  height: calc(var(--control-h-xl) - 4px);
  padding: 0 var(--space-3);
  border: 0;
  border-radius: calc(var(--radius-control) - 2px);
  background: transparent;
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.nc-mode.active {
  background: var(--color-surface);
  color: var(--color-text);
  font-weight: var(--font-weight-semibold);
  box-shadow: var(--shadow-sm);
}

.nc-mode:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.nc-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-2) var(--space-3);
}

.nc-field {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
}

.nc-field.wide {
  grid-column: 1 / -1;
}

.nc-hint,
.nc-root-hint,
.nc-error {
  margin: 0;
  font-size: var(--font-size-2xs);
  line-height: var(--line-height-ui);
}

.nc-hint,
.nc-root-hint {
  color: var(--color-text-muted);
}

.nc-error {
  color: var(--color-danger);
}

.nc-actions {
  display: flex;
  align-items: center;
}

.nc-actions :deep(.el-button) {
  height: var(--control-h-xl);
  padding: 0 var(--space-4);
  border-radius: var(--radius-control);
  font-size: var(--font-size-xs);
}

@media (max-width: 900px) {
  .nc-form {
    padding: var(--space-3);
  }

  .nc-grid {
    grid-template-columns: 1fr;
  }

  .nc-field.wide {
    grid-column: auto;
  }
}
</style>
