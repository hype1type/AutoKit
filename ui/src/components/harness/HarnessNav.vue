<script setup lang="ts">
/**
 * 线束清单左侧那块目录：列表 + 「＋ 新建线束」+ 刷新。
 *
 * 从 `HarnessView` 拆出来有两个原因：那张视图已经贴着 900 行上限；而且「新建」
 * 原来在顶部工具栏，离它要产生的结果隔着一整屏 —— 顺便把新建的逻辑和列表放在
 * 一起，改的时候不用在两处来回看。
 *
 * 为什么新建在**列表末尾**：位置正好是它将出现的地方。顶部填完点「新建」，
 * 人得往下找新那条在哪儿；在末尾展开，视线不用动。
 *
 * 组件只管「读清单 / 建一条 / 选一条」，打开的仍是父（它有草稿与未保存确认）。
 */
import { nextTick, ref } from 'vue'
import type { InputInstance } from 'element-plus'
import { Plus, Refresh } from '@element-plus/icons-vue'

import { createHarness, type HarnessRow } from '../../api/harness'
import ListPane from '../common/ListPane.vue'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  rows: HarnessRow[]
  /** 当前打开的那条（高亮用）。 */
  activeId: string
}>()

const emit = defineEmits<{
  open: [id: string]
  refresh: []
  /** 建好了：父拿 id 去打开它。 */
  created: [id: string]
}>()

const creating = ref(false)
const code = ref('')
const name = ref('')
const busy = ref(false)
const codeInput = ref<InputInstance | null>(null)

async function startCreate(): Promise<void> {
  creating.value = true
  await nextTick()
  codeInput.value?.focus()
}

function cancel(): void {
  creating.value = false
  code.value = ''
  name.value = ''
}

/**
 * 建一条。
 *
 * 线束号必填是因为它是这条线束在图纸上的身份 —— 空着建出来的那一条，在列表里
 * 只能显示「未命名」，之后还是要回来补，不如现在拦一句。
 */
async function create(): Promise<void> {
  if (busy.value) return
  const value = code.value.trim()
  if (!value) {
    toastError('线束号不能空（例：HX-0101）', '新建线束')
    return
  }
  busy.value = true
  try {
    const row = await createHarness(value, name.value.trim())
    code.value = ''
    name.value = ''
    creating.value = false
    toastOk(`已新建 ${row.code}`)
    emit('created', row.id)
  } catch (err) {
    toastError(err, '新建线束')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <ListPane class="nav" tool-id="harness" title="线束" :count="props.rows.length">
    <template #actions>
      <button type="button" class="icon-btn" title="重新读清单" @click="emit('refresh')">
        <el-icon><Refresh /></el-icon>
      </button>
    </template>

    <div class="list scroll">
      <article
        v-for="row in rows"
        :key="row.id"
        class="row"
        :class="{ active: row.id === activeId }"
        @click="emit('open', row.id)"
      >
        <div class="line">
          <span class="code mono">{{ row.code }}</span>
          <span class="fill" />
          <span class="count">{{ row.connectorCount }} 接插件</span>
        </div>
        <div class="line sub">{{ row.name || '（未命名）' }}</div>
      </article>

      <div class="new-row">
        <div v-if="!creating" class="new-open" title="新建一条线束" @click="startCreate">
          ＋ 新建线束
        </div>
        <div v-else class="new-form">
          <el-input
            ref="codeInput"
            v-model="code"
            size="small"
            placeholder="线束号，例 HX-0101"
            @keyup.enter="create"
          />
          <el-input v-model="name" size="small" placeholder="名称（可空）" @keyup.enter="create" />
          <div class="new-ops">
            <el-button size="small" type="primary" :icon="Plus" :loading="busy" @click="create">
              确定
            </el-button>
            <el-button size="small" @click="cancel">取消</el-button>
          </div>
        </div>
      </div>

      <el-empty
        v-if="!rows.length"
        description="还没有线束：点下面的「＋ 新建线束」"
        :image-size="70"
      />
    </div>
  </ListPane>
</template>

<style scoped>
.nav {
  width: 260px;
  flex: none;
}

.icon-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  padding: 0;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--muted);
  cursor: pointer;
  font-size: 13px;
}

.icon-btn:hover {
  background: var(--row-hover);
  color: var(--text);
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.row {
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  cursor: pointer;
}

.row:hover {
  background: var(--row-hover);
}

.row.active {
  background: var(--accent-soft);
}

.line {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.line.sub {
  color: var(--muted);
  font-size: 11px;
  margin-top: 2px;
}

.code {
  font-size: 12px;
}

.count {
  font-size: 12px;
  color: var(--muted);
}

.fill {
  flex: 1;
}

.mono {
  font-family: var(--font-mono);
}

.new-row {
  padding: 6px 8px;
}

.new-open {
  padding: 6px 8px;
  border: 1px dashed var(--border);
  border-radius: var(--radius-sm);
  font-size: 12px;
  color: var(--hint-text);
  cursor: pointer;
  text-align: center;
}

.new-open:hover {
  color: var(--accent);
  border-color: var(--accent);
}

.new-form {
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding: 7px;
  border: 1px dashed var(--accent);
  border-radius: var(--radius-sm);
}

.new-ops {
  display: flex;
  gap: 5px;
}

.new-ops :deep(.el-button) {
  flex: 1;
}
</style>
