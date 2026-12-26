<script setup lang="ts">
/**
 * 「附件」块：一条记录上挂几个文件（图纸 PDF / STEP / DWG、检验报告…）。
 *
 * 两种模式（模板里配，见 `BlockEditDialog.vue`）：
 * - **链接**：只记原文件路径，不复制。省空间，但文件挪走就断 —— 所以这里会
 *   逐个查「还在不在」，断了的标红并写「文件不在了」，而不是点了没反应。
 * - **复制**：文件已经在数据目录里，块里记相对路径。
 *
 * 查看态与编辑态共用这一个组件：差别只在「有没有添加 / 移除」。打开文件是
 * 只读动作，查看态照样能双击打开 —— 看记录时最常见的动作就是「把图纸打开看看」。
 *
 * 为什么不用 `el-upload`：那个是「选完立刻上传」，而这里的目标可能是**只记路径**，
 * 根本没有上传这一步；混在一起会让人以为文件已经被拷走了。
 */
import { computed, ref, watch } from 'vue'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { Link, Plus, Document } from '@element-plus/icons-vue'

import { attachAdd, attachCheck, attachOpen, attachReveal } from '../../api/attach'
import { toastError } from '../../ui/feedback'

const props = withDefaults(defineProps<{
  /** 块里的值：文件路径数组。 */
  paths: string[]
  /** 模板配的模式（`链接` / `复制`）。 */
  mode: string
  /** 只读：不给「添加 / 移除」。 */
  readonly?: boolean
  /** 当前工具页名 —— 复制模式落到 `media/<页名>/` 下。 */
  pageName: string
  /** 桌面端才支持本机打开/定位文件；Android WebView 不能直接拉起本地程序。 */
  allowOpen?: boolean
  onChange: (list: string[]) => void
}>(), { allowOpen: true })

/** 逐个文件的「还在不在」，与 `paths` 等长。 */
const alive = ref<boolean[]>([])
const busy = ref(false)

const copied = computed(() => props.mode === '复制')
const modeHint = computed(() =>
  copied.value ? '文件已拷进数据目录，换机器也打得开' : '只记路径，不复制文件'
)

/** 文件名（`media/页/x.pdf` 与 `C:/a/b.pdf` 都取最后一段）。 */
function nameOf(path: string): string {
  const flat = path.replace(/\\/g, '/')
  return flat.split('/').pop() || path
}

/** 类型徽章：`pdf` / `step` / `无后缀`。 */
function extOf(path: string): string {
  const name = nameOf(path)
  const at = name.lastIndexOf('.')
  return at > 0 ? name.slice(at + 1).toLowerCase() : '文件'
}

function missingAt(index: number): boolean {
  return alive.value[index] === false
}

/** 查一遍存在性。链接模式必须查；复制模式的判断一样（文件可能被人手工删了）。 */
async function check() {
  if (props.paths.length === 0) {
    alive.value = []
    return
  }
  try {
    alive.value = await attachCheck([...props.paths])
  } catch {
    // 查不了就当都在：标红是提醒，不能因为一次失败把整块画成失效
    alive.value = props.paths.map(() => true)
  }
}

watch(() => props.paths, check, { immediate: true, deep: true })

/** 加文件：选完按模板的模式挂进块里（复制模式后端当场拷）。 */
async function add() {
  if (busy.value) return
  busy.value = true
  try {
    const picked = await openDialog({
      multiple: true,
      title: '选附件（图纸 / 模型 / 报告都行）'
    })
    if (!picked) return
    const sources = Array.isArray(picked) ? picked : [picked]
    if (sources.length === 0) return
    const values = await attachAdd(props.pageName, props.mode, sources)
    const next = [...props.paths]
    for (const value of values) if (!next.includes(value)) next.push(value)
    props.onChange(next)
  } catch (err) {
    toastError(err, '添加附件失败')
  } finally {
    busy.value = false
  }
}

function remove(index: number) {
  props.onChange([...props.paths].filter((_, at) => at !== index))
}

async function reveal(path: string) {
  if (props.allowOpen === false) return
  try {
    await attachReveal(path)
  } catch (err) {
    toastError(err, '在文件夹里显示失败')
  }
}

/** 打开文件；打不开（多半是链接失效）就顺手重查一遍，把那一行标红。 */
async function show(path: string) {
  if (props.allowOpen === false) return
  try {
    await attachOpen(path)
  } catch (err) {
    toastError(err, '打开附件失败')
    void check()
  }
}
</script>

<template>
  <div class="attach">
    <div
      v-for="(path, index) in paths"
      :key="`${path}-${index}`"
      class="row"
      :class="{ dead: missingAt(index) }"
    >
      <span class="ext mono">{{ extOf(path) }}</span>
      <el-icon class="icon"><Document /></el-icon>
      <button
        class="name"
        :title="allowOpen === false ? path : `${path}（点击打开）`"
        :disabled="allowOpen === false"
        @click="allowOpen !== false && show(path)"
      >
        {{ nameOf(path) }}
      </button>
      <span v-if="missingAt(index)" class="flag">文件不在了</span>
      <span class="fill" />
      <el-button
        v-if="missingAt(index) && allowOpen !== false"
        link
        size="small"
        @click="reveal(path)"
      >
        在文件夹找
      </el-button>
      <el-button v-else-if="allowOpen !== false" link size="small" @click="show(path)">
        打开
      </el-button>
      <el-button
        v-if="!readonly"
        link
        size="small"
        type="danger"
        title="从这条记录里去掉（复制模式的文件仍留在数据目录）"
        @click="remove(index)"
      >
        移除
      </el-button>
    </div>

    <div v-if="paths.length === 0" class="empty hint">
      还没有附件{{ readonly ? '' : '（点下面「添加文件」）' }}
    </div>

    <div v-if="!readonly" class="ops">
      <el-button size="small" :icon="Plus" :loading="busy" @click="add">添加文件</el-button>
      <el-icon class="mode-icon"><Link v-if="!copied" /><Document v-else /></el-icon>
      <span class="hint small">{{ modeHint }}</span>
    </div>
  </div>
</template>

<style scoped>
.attach {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

/* 一行一个文件：类型徽章 + 文件名 + 操作。行高固定，一列排下来像张清单 */
.row {
  display: flex;
  align-items: center;
  gap: 6px;
  min-height: 24px;
  padding: 0 4px;
  border-bottom: 1px dashed var(--border);
  font-size: var(--font-size-md);
}

.row:last-of-type {
  border-bottom: none;
}

.row.dead .name {
  color: var(--muted);
  text-decoration: line-through;
}

.ext {
  flex: none;
  min-width: 34px;
  padding: 0 4px;
  border: 1px solid var(--border);
  border-radius: 0;
  background: var(--sheet-bg);
  color: var(--muted);
  font-size: var(--font-size-2xs);
  line-height: 15px;
  text-align: center;
  text-transform: uppercase;
}

.icon {
  flex: none;
  color: var(--muted);
  font-size: var(--font-size-md);
}

.name {
  flex: 0 1 auto;
  min-width: 0;
  max-width: 62%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  padding: 0;
  border: none;
  background: none;
  color: var(--text);
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.name:hover {
  color: var(--accent-deep);
  text-decoration: underline;
}

.flag {
  flex: none;
  font-size: var(--font-size-xs);
  color: var(--danger);
}

.fill {
  flex: 1;
}

.empty {
  font-size: var(--font-size-sm);
  padding: 2px 4px;
}

.ops {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 2px;
}

.mode-icon {
  color: var(--hint-text);
  font-size: var(--font-size-sm);
}

.small {
  font-size: var(--font-size-xs);
}
</style>
