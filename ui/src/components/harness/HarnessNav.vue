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
  padding: 4px 6px 6px;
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
  padding: 6px 4px 7px 9px;
  border-radius: var(--radius);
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
}

/* 选中不是只换底色：左侧一根 3px 短竖条，扫一眼列表就知道在哪条 */
.item.active::before {
  content: '';
  position: absolute;
  left: 1px;
  top: 6px;
  bottom: 7px;
  width: 3px;
  border-radius: 2px;
  background: var(--accent);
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
  font-size: 12px;
  font-weight: 600;
  color: var(--text);
}

/*
 * 胶囊贴到行右边缘：`4px` 的行内右距 + 列表 `6px` = 10px，和标题栏的
 * 折叠按钮对齐，不同行、不同宽度下都落在同一条竖线上。
 */
.pill {
  flex: none;
  padding: 0 6px;
  border-radius: 999px;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 10px;
  line-height: 16px;
  font-variant-numeric: tabular-nums;
}

/*
 * 一个接插件都没有的线束，标签压成描边而不是实底 —— 空线束在列表里
 * 应该弱下去，而不是和做好的线束一样显眼。
 */
.item.no-conn .pill {
  background: transparent;
  color: var(--hint-text);
  box-shadow: inset 0 0 0 1px var(--border);
}

.name {
  margin-top: 1px;
  padding-right: 2px;
  font-size: 11px;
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
