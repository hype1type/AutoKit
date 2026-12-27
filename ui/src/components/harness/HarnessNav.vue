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
import { computed, nextTick, ref } from 'vue'
import { Plus, Refresh } from '@element-plus/icons-vue'

import { createHarness, type HarnessRow } from '../../api/harness'
import { useHarnessCodes } from '../../composables/useHarnessCodes'
import ListPane from '../common/ListPane.vue'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  rows: HarnessRow[]
  /** 当前打开的那条（高亮用）。 */
  activeId: string
  /** 放进平板端浮层抽屉：去掉自己的目录头与收起逻辑，铺满抽屉内容区。 */
  drawer?: boolean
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

/** 当前公司（线束代号册）里的代号：新建时可选，也可手输。 */
const { entries: codeEntries } = useHarnessCodes()
const picked = computed(() => codeEntries.value.find((entry) => entry.code === code.value.trim()))
const pickedHint = computed(() => {
  const hit = picked.value
  if (!hit) return ''
  const nameText = (hit.name ?? '').trim()
  const noteText = (hit.note ?? '').trim()
  return [nameText, noteText].filter(Boolean).join(' · ')
})

/** 选了书里的代号：名称还空着就顺手带上，省一次手打。 */
function onPickCode(value: string): void {
  const hit = codeEntries.value.find((entry) => entry.code === (value ?? '').trim())
  if (hit && !name.value.trim()) name.value = (hit.name ?? '').trim()
}

async function startCreate(): Promise<void> {
  creating.value = true
  await nextTick()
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
    toastError('线束代号不能空（例：EN、CA、IP；可在设置 → 线束代号里维护）', '新建线束')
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
  <ListPane
    class="nav"
    :class="{ drawer }"
    tool-id="harness"
    title="线束"
    :count="props.rows.length"
    :embedded="drawer"
  >
    <template #actions>
      <button type="button" class="icon-btn" title="重新读清单" @click="emit('refresh')">
        <el-icon><Refresh /></el-icon>
      </button>
    </template>

    <div class="list scroll">
      <article
        v-for="row in rows"
        :key="row.id"
        class="item"
        :class="{ active: row.id === activeId, 'no-conn': !row.connectorCount }"
        :title="row.remark"
        @click="emit('open', row.id)"
      >
        <div class="top">
          <span class="code mono">{{ row.code }}</span>
          <span class="pill">{{ row.connectorCount }} 接插件</span>
        </div>
        <div class="name" :class="{ empty: !row.name }">{{ row.name || '未命名' }}</div>
      </article>

      <div class="new-row">
        <div v-if="!creating" class="new-open" title="新建一条线束" @click="startCreate">
          ＋ 新建线束
        </div>
        <div v-else class="new-form">
          <el-select
            v-model="code"
            size="small"
            filterable
            allow-create
            default-first-option
            placeholder="线束代号，如 EN"
            class="code-pick"
            @change="onPickCode"
            @keyup.enter="create"
          >
            <el-option
              v-for="entry in codeEntries"
              :key="entry.code"
              :label="`${entry.code} · ${entry.name || '未命名'}`"
              :value="entry.code"
            >
              <span class="opt-code">{{ entry.code }}</span>
              <span class="opt-name">{{ entry.name || '未命名' }}</span>
            </el-option>
          </el-select>
          <div v-if="pickedHint" class="pick-hint" :title="pickedHint">{{ pickedHint }}</div>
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
/* 宽度跟重设计对齐（236）：列表里一行只放「编号 + 接插件数」，再宽也就是留着空白 */
.nav {
  width: 236px;
  flex: none;
  /* 桌面端由父级 .pane 提供列布局；抽屉里单独渲染时必须自己撑开，
     否则 .list 的 flex:1 失效，列表会按内容无限长并被浮层裁掉、无法滚动。 */
  display: flex;
  flex-direction: column;
  min-height: 0;
  /* 方案 A：左栏是一张独立圆角卡片，浮在工作区底色上 */
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
}

.nav.drawer {
  flex: 1;
  width: 100%;
  min-height: 0;
  background: transparent;
  border: 0;
  border-radius: 0;
  box-shadow: none;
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
  font-size: var(--font-size-md);
}

.icon-btn:hover {
  background: var(--row-hover);
  color: var(--text);
}

.list {
  flex: 1;
  min-height: 0;
  overflow-x: hidden;
  overflow-y: auto;
  overscroll-behavior: contain;
  -webkit-overflow-scrolling: touch;
  padding: 4px 6px 10px;
}

/*
 * 一条线束 = 两行：编号 + 接插件数（右侧圆角标签）/ 名称。
 * 编号独占第一行左侧，数量收进右侧小胶囊（它是「几个」，不该和编号同权重并排），
 * 名称在编号下面一行。
 *
 * 类名是 `item` 不是 `row`：`styles/base.css` 里有个全局工具类 `.row{display:flex}`，
 * scoped 样式压不掉它（两条规则不冲突时，未声明的 `display` 就按全局的 flex 走），
 * 两行会被并成一行 —— 之前列表看着「全挤在一行」就是这个原因。
 */
.item {
  position: relative;
  padding: 6px 8px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  cursor: pointer;
}

.item + .item {
  margin-top: 1px;
}

.item:hover {
  background: var(--row-hover);
}

.item.active {
  background: var(--accent-soft);
  border-color: var(--selection);
}

.top {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.code {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--text);
}

/*
 * 胶囊是中性灰，不是主题色：它是「几个」，和编号不是一个量级的身份信息。
 * 贴到行右边缘（行内 8px + 列表 4px = 12px），各行落在同一条竖线上。
 */
.pill {
  flex: none;
  padding: 0 5px;
  border-radius: var(--radius-pill);
  background: var(--row-hover);
  color: var(--muted);
  font-size: var(--font-size-xs);
  line-height: 15px;
  font-variant-numeric: tabular-nums;
}

/* 一个接插件都没有的线束，标签压成描边 —— 空线束在列表里应该弱下去 */
.item.no-conn .pill {
  background: transparent;
  color: var(--hint-text);
  box-shadow: inset 0 0 0 1px var(--border);
}

.name {
  margin-top: 1px;
  padding-right: 2px;
  font-size: var(--font-size-xs);
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.name.empty {
  color: var(--hint-text);
}

.mono {
  font-family: var(--font-mono);
}

.new-row {
  padding: 4px 6px 6px;
}

.new-open {
  padding: 6px 8px;
  border: 1px dashed var(--border);
  border-radius: var(--radius-sm);
  font-size: var(--font-size-sm);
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

.code-pick {
  width: 100%;
}

.pick-hint {
  padding: 0 2px 2px;
  font-size: var(--font-size-xs);
  line-height: 1.45;
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
}

.new-ops {
  display: flex;
  gap: 5px;
}

.new-ops :deep(.el-button) {
  flex: 1;
}

.opt-code {
  display: inline-block;
  min-width: 28px;
  font-family: var(--font-mono);
  font-weight: var(--font-weight-semibold);
  color: var(--text);
}

.opt-name {
  color: var(--muted);
  font-size: var(--font-size-sm);
}
</style>
