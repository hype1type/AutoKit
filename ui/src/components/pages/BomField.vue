<!--
  「BOM 清单」块：读 CATIA 当前激活产品的件，给**结构树**和**汇总表**两种看法。

  口径（和用户确认过）：
  * 两种读法：**含子零件**（默认，钻到最底层零件）/ 只看顶层（子装配算一行）；
  * 合并规则在后端：**同一父装配下、同一零件号的实例并成一条** ——
    不同装配体下面的同样零件必须分开算，否则「支架总成 3 个螺栓」和
    「门总成 4 个螺栓」会被合成一行，看不出谁装的；
  * 数量给两个：**本层**（一个父件装几个，装子装配时按这个备料）/
    **累计**（乘上祖先链，整台总成要几个）；
  * 汇总表是树按零件号加出来的，不是另一份数据 —— 「结构里看到的」和
    「汇总里加出来的」永远对得上。

  名称 = **CATIA 树里的名字**（实例名去掉末尾 `.N`，`支架.1` → `支架`）；
  能**解析成某一类标准件**的行换成标准件库里的名称，右边再多一个「产品」按钮（看那一类的图）。

  零件号由后端按「`Product.PartNumber` → 引用件编号 → 引用件名」读，
  都读不到时后端会报一条警告（否则界面上分不清「编号本来叫这个」和「没读到」）。

  值是快照：头部写清读取时间，超过一天标黄 —— 判的是「现在装的还是不是这些件」。
  块宽按内容自适应（不撑满整行），另有一个「已校对」勾选框（跟着数据存）。

  结构页每行多两列勾选：**系统里有没有上传图纸 / 数模**。按零件号记（不是按行、
  不是按路径）—— 一个件装在三个子装配里只勾一次就够；汇总页不给这两列，那一行是
  多处合并出来的，勾了不知道勾的是哪一处。

  **第三页是「路径」**：整棵树摊平，一行一个件，右边按钮打开它所在的文件夹 ——
  用来核对件到底指到哪个目录。这一页**没有图纸 / 数模两列**（用户定的），也没有
  展开折叠（核对时要一次看全），行序照结构页（产品在前、零件紧随其后）。

  三张表拆在 `BomTreeTable` / `BomSummaryTable` / `BomPathTable`：
  本文件只管读、切换和头部。
-->
<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import { bomOpenDir, bomRead } from '../../api/bom'
import { partInfos, type PartAssist } from '../../api/parts'
import {
  bomAssemblyPieces,
  bomHasPaths,
  bomLevelOf,
  bomMarkSets,
  bomNodes,
  bomParts,
  bomTagConfig,
  bomTagMap,
  bomTotals,
  bomValueFrom,
  bomValueOf,
  carryMarks,
  markProgress,
  pathRows as pathRowsOf,
  setTagValues,
  toggleMark,
  visibleTree,
  withBomLevel,
  type MarkKind,
  type TreeRow
} from '../../ui/bom'
import { clampLevel, maxTreeLevel, openToLevel } from '../../ui/expandLevel'
import { toastError, toastOk } from '../../ui/feedback'
import { readTimeNote } from '../../ui/readTime'
import {
  bomViewStateOf,
  rememberBomViewState,
  type BomView
} from '../../ui/bomViewState'
import BomPathTable from './BomPathTable.vue'
import BomSummaryTable from './BomSummaryTable.vue'
import BomTreeTable from './BomTreeTable.vue'
import ExpandLevelStepper from './ExpandLevelStepper.vue'

const props = defineProps<{
  modelValue: unknown
  /** 只读（查看视图）：不给「读取」按钮，表照样能看 */
  readonly?: boolean
  /** 打印纸面 / 导出 PDF：不把读取警告印到纸上，并沿用界面上当前看法与折叠状态 */
  print?: boolean
  /** 界面状态键（页面 + 条目 + 块）：界面实例写、打印实例读，保证 PDF 跟着屏幕走 */
  stateKey?: string
  /** 模板配置的选项：BOM 是 `[列标题, 候选值...]`；空数组 = 老模板，不显示下拉列 */
  options?: string[]
}>()

const emit = defineEmits<{
  'update:modelValue': [value: unknown]
}>()

const value = computed(() => bomValueOf(props.modelValue))
const parts = computed(() => bomParts(value.value))
const tree = computed(() => bomNodes(value.value))
const hasTree = computed(() => tree.value.length > 0)
const totals = computed(() => bomTotals(parts.value))
/** 装配的件数：展开子件时「共 N 件」要把它扣掉，否则同一批零件数了两遍。 */
const assemblyPieces = computed(() => bomAssemblyPieces(parts.value))

/**
 * 「N 个零件」这个数字：展开时扣掉装配（装配下面还有零件，已经单独数过）；
 * 只看顶层时不扣 —— 那时子装配本身就是「顶层装的件」之一。
 */
const partPieces = computed(() =>
  value.value.含子零件 === false ? totals.value.pieces : totals.value.pieces - assemblyPieces.value
)
const extraAssemblies = computed(() =>
  value.value.含子零件 === false ? 0 : assemblyPieces.value
)
const busy = ref(false)

// ---- 三种看法 ----

/** 打印实例沿用导出前屏幕上那个 BOM 块正在看的页签与折叠层，不擅自改成全展开。 */
const savedView = props.print && props.stateKey ? bomViewStateOf(props.stateKey) : undefined

/** 结构 / 汇总 / 路径。老清单没有 `结构` 字段，只能看汇总（也就没有路径）。 */
const view = ref<BomView>(savedView?.view ?? 'tree')
const showTree = computed(() => view.value === 'tree' && hasTree.value)
/** 路径页也是从树上摊出来的：没有树就没有路径可核。 */
const showPath = computed(() => view.value === 'path' && hasTree.value)

/** 路径页的行：**整棵树摊平**（结构页的顺序，不受折叠影响）。 */
const pathRows = computed(() => pathRowsOf(tree.value))
/** 这份清单读到过路径没有（老清单没有 —— 要提示重读一次）。 */
const hasPaths = computed(() => bomHasPaths(tree.value))

/** 折叠状态按位置路径记（节点没有稳定 id）。 */
const maxLevel = computed(() => maxTreeLevel(tree.value, (node) => node.子件))
const level = ref(clampLevel(bomLevelOf(value.value), maxLevel.value))
const treeCaption = computed(() => `层级 ${level.value} / 共 ${maxLevel.value} 层`)
const treeOpen = ref<Record<string, boolean>>(
  savedView
    ? { ...savedView.open }
    : openToLevel(tree.value, (node) => node.子件, level.value)
)
const treeRows = computed(() => visibleTree(tree.value, treeOpen.value))

// 换一份清单（重读 / 切条目）就回到默认展开，别把上一个条目的折叠状态带过来。
// 打印实例如果读到了界面存下的快照，第一轮保留快照里的折叠层。
let keepSavedOpen = savedView !== undefined
watch(
  () => value.value.结构,
  () => {
    level.value = clampLevel(bomLevelOf(value.value), maxLevel.value)
    if (keepSavedOpen) {
      keepSavedOpen = false
      return
    }
    treeOpen.value = openToLevel(tree.value, (node) => node.子件, level.value)
  },
  { immediate: true }
)

// 同一个条目的值被外部改了展开级别（或切到另一条带不同级别的记录）时同步视图。
watch(
  () => value.value.展开级别,
  (next) => {
    if (next === undefined) return
    const clamped = clampLevel(next, maxLevel.value)
    if (clamped === level.value) return
    level.value = clamped
    treeOpen.value = openToLevel(tree.value, (node) => node.子件, clamped)
  }
)

// 界面实例（非打印）每次切换页签或折叠树都记一笔，导出 PDF 时纸面按这份状态画。
watch(
  () => [view.value, treeOpen.value] as const,
  () => {
    if (props.print || !props.stateKey) return
    rememberBomViewState(props.stateKey, { view: view.value, open: treeOpen.value })
  },
  { immediate: true, deep: true }
)

// 同一条目表单被复用到另一条记录时，切回那条记录上次看的页签 / 折叠状态。
watch(
  () => props.stateKey,
  (next, prev) => {
    if (props.print || next === prev) return
    level.value = clampLevel(bomLevelOf(value.value), maxLevel.value)
    const saved = next ? bomViewStateOf(next) : undefined
    if (saved) {
      view.value = saved.view
      treeOpen.value = { ...saved.open }
    } else {
      view.value = 'tree'
      treeOpen.value = openToLevel(tree.value, (node) => node.子件, level.value)
    }
  }
)

function toggleRow(row: TreeRow) {
  if (!row.hasChildren) return
  treeOpen.value = { ...treeOpen.value, [row.path]: !row.open }
}

/** 步进设置展开级别：重建折叠状态，并把级别记进块值（别的字段原样带去）。 */
function setLevel(next: number) {
  const clamped = clampLevel(next, maxLevel.value)
  const changed = clamped !== level.value
  level.value = clamped
  treeOpen.value = openToLevel(tree.value, (node) => node.子件, clamped)
  if (changed || value.value.展开级别 !== clamped) {
    emit('update:modelValue', withBomLevel(value.value, clamped))
  }
}

/**
 * 读不读子零件。默认读 —— 用户要的就是「这个总成里到底有哪些零件」；
 * 老数据没有 `含子零件` 字段，按「只看顶层」算，免得一份旧清单的合计口径被改掉。
 */
const expand = ref(value.value.含子零件 !== false)
watch(
  () => value.value.含子零件,
  (next) => {
    if (next !== undefined) expand.value = next
  },
  { immediate: true }
)

// ---- 读取时间：快照有多旧，得让人一眼看见 ----

const now = ref(new Date())
const clock = window.setInterval(() => {
  now.value = new Date()
}, 60_000)
onBeforeUnmount(() => window.clearInterval(clock))
const readNote = computed(() => readTimeNote(value.value.读取时间, now.value))

// ---- 警告：条数一多就折起来 ----

/** 读取 / 合并时发现的问题（同名不同件、读不出的实例）。 */
const warns = computed(() => value.value.警告 ?? [])

/**
 * 两条以上就折成一行，**查看态也一样** —— 只读时警告多起来同样会把表压下去，
 * 而查看态正是核对的时候，更需要能收起来。
 *
 * 打印稿（PDF 导出）直接忽略警告：警告只是读取时的排查提示，不是清单内容，
 * 而且长警告会把纸面撑出大片空白。模板同样用 `v-if="!print"` 不渲染。
 */
const warnFoldable = computed(() => warns.value.length > 1)
const warnOpen = ref(false)
/** 悬停折起那一行时给出全文（折起来也还是能一眼看全）。 */
const warnTips = computed(() => warns.value.join('\n'))

// 重读后警告换了：回到折起，免得新问题藏在旧的展开状态里
watch(
  () => warns.value.length,
  () => {
    warnOpen.value = false
  }
)

// ---- 名称：标准件行换成库名，其余用 CATIA 实例名 ----

/** 零件号 → 目录信息（名称 / 品种 / 标准）。 */
const infos = ref<Record<string, PartAssist>>({})

/**
 * 查目录 —— **每一行都查**。
 *
 * 两件事都要它：① 能不能解析成标准件（决定挂不挂「产品」按钮）；② 标准件行
 * 的名称要换成库里对应条目的名字（实例名的 `Q32005` 不能当名称显示）。
 *
 * 失败不弹窗：名称退回 CATIA 实例名、按钮不挂，表照样能看能导出。
 */
async function loadInfos() {
  const codes = [...new Set(parts.value.map((part) => part.零件号))].filter((code) => code !== '')
  if (codes.length === 0) {
    infos.value = {}
    return
  }
  try {
    const list = await partInfos(codes)
    const next: Record<string, PartAssist> = {}
    codes.forEach((code, index) => {
      if (list[index]) next[code] = list[index]
    })
    infos.value = next
  } catch {
    infos.value = {}
  }
}

watch(
  () => parts.value.map((part) => `${part.零件号}:${part.名称}`).join('|'),
  () => void loadInfos(),
  { immediate: true }
)

// ---- 图纸 / 数模：逐行核对「系统里传了没有」 ----

/** 已勾上的零件号（两种各一组）。 */
const marks = computed(() => bomMarkSets(value.value))

/** `3/8`：树里去重后的零件号，还有几个没核。 */
const progress = computed(() => ({
  图纸: markProgress(tree.value, marks.value.图纸),
  数模: markProgress(tree.value, marks.value.数模)
}))

/**
 * 勾 / 取消一格。
 *
 * 只改这一个字段，别的（结构 / 零件 / 警告 / 已校对）原样带回去 —— `toggleMark`
 * 是纯函数，改了什么一眼能看出来，也有单测。
 */
function onMark(kind: MarkKind, code: string, next: boolean) {
  emit('update:modelValue', toggleMark(value.value, kind, code, next))
}

/** 模板配置的下拉多选列（老模板为空 → 不显示）。只在结构页画，值按零件号记。 */
const tagConfig = computed(() => bomTagConfig(props.options))
const tagMap = computed(() => bomTagMap(value.value))

function onTag(code: string, values: string[]) {
  const config = tagConfig.value
  if (!config) return
  emit('update:modelValue', setTagValues(value.value, code, values, config.options))
}

/** 已校对（跟着块值存；查看态也能勾，勾完记得保存）。 */
const checked = computed(() => value.value.已校对 === true)

function toggleChecked(next: boolean) {
  if (next === checked.value) return
  emit('update:modelValue', { ...value.value, 已校对: next })
}

/**
 * 路径页那行的「打开」：在资源管理器里打开这个零件所在文件夹。
 *
 * 失败要说清原因（文件夹不在了 / 不是绝对路径），别让它变成点了没反应 ——
 * 路径页的存在意义就是核对，静默失败等于把线索吞掉。
 */
async function openDir(path: string) {
  try {
    await bomOpenDir(path)
  } catch (err) {
    toastError(err, '打开零件文件夹失败')
  }
}

/** 读一次：写回**当前条目**的这个块（不新建条目）。 */
async function readNow() {
  if (props.readonly || busy.value) return
  busy.value = true
  try {
    const result = await bomRead(expand.value)
    if (result.rows.length === 0) {
      toastError(new Error(expand.value ? '这个产品下面没有件' : '这个产品的顶层没有件'), '读取 BOM 失败')
      return
    }
    // 勾的是「件在系统里有没有图纸」，不是这次快照的属性：按零件号带过来，重读不用重点一遍。
    // 当前展开级别也保留（新树更浅时由 maxLevel 夹取，不会指到不存在的层）。
    const next = withBomLevel(carryMarks(bomValueFrom(result, expand.value), value.value), level.value)
    emit('update:modelValue', next)
    toastOk(`已读入 ${result.rows.length} 个品种 · ${result.rows.reduce((sum, row) => sum + row.quantity, 0)} 件 —— 记得保存`)
  } catch (err) {
    toastError(err, '读取 BOM 失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="bom" :class="{ 'has-tag': tagConfig }">
    <div class="head card-head">
      <div class="card-title">
        <span class="doc-icon" aria-hidden="true">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d="M4 6h16M4 12h16M4 18h10" />
          </svg>
        </span>
        <div class="title-wrap">
          <h2>BOM 清单</h2>
          <span v-if="parts.length === 0" class="meta hint">
            还没有清单：在 CATIA 里打开装配，点「读取 BOM」读顶层件
          </span>
          <span v-else class="meta">
            <span class="count-text">
              共 {{ totals.kinds }} 个品种 · {{ partPieces }} 个零件<template v-if="extraAssemblies > 0">（另有 {{ extraAssemblies }} 个子装配）</template>
            </span>
            <template v-if="value.产品"> · <span class="product mono" :title="value.产品">{{ value.产品 }}</span></template>
            <template v-if="readNote.text">
              · <span
                class="read-time"
                :class="{ stale: readNote.stale }"
                :title="readNote.stale ? '这份清单是超过一天前读的，CATIA 里的装配可能已经改过了' : ''"
              >{{ readNote.text }}</span>
            </template>
          </span>
        </div>
      </div>
      <div class="head-right">
        <!-- 校对标记跟着数据存：和知识工程块同一套做法，查看态也能勾 -->
        <el-checkbox
          v-if="parts.length > 0"
          class="done"
          size="small"
          :model-value="checked"
          title="校对完就勾上（查看态也能勾，勾完记得保存）"
          @update:model-value="toggleChecked(Boolean($event))"
        >
          已校对
        </el-checkbox>
        <el-button
          v-if="!readonly"
          size="small"
          :icon="Refresh"
          :loading="busy"
          :text="parts.length > 0"
          title="读 CATIA 里当前激活产品的件（先激活装配）"
          @click="readNow"
        >
          {{ parts.length === 0 ? '读取 BOM' : '重读' }}
        </el-button>
        <!-- 读法开关：默认钻到子装配里；只看顶层时子装配算一行 -->
        <el-tooltip
          v-if="!readonly"
          content="钻到子装配里面，把它的零件也列出来（大装配会慢一些）"
          placement="top"
        >
          <el-checkbox v-model="expand" size="small" class="expand" :disabled="busy">
            含子零件
          </el-checkbox>
        </el-tooltip>
      </div>
    </div>

    <!-- 读取 / 合并时发现的问题（同名不同件、读不出的实例）：一条一行，别咽掉。
         两条以上默认折成一行（警告多了表就没地方了），点开看全部；悬停也能看到全文。
         PDF 导出时忽略警告，不渲染。 -->
    <button
      v-if="warnFoldable && !print"
      type="button"
      class="warn-toggle"
      :aria-expanded="warnOpen"
      :title="warnTips"
      @click="warnOpen = !warnOpen"
    >
      <span class="tw">{{ warnOpen ? '▾' : '▸' }}</span>
      <span>{{ warnOpen ? '收起提示' : `${warns.length} 条提示` }}</span>
    </button>
    <div
      v-if="warns.length > 0 && !print"
      class="warn-list"
      :class="{ folded: warnFoldable && !warnOpen }"
    >
      <div v-for="(note, index) in warns" :key="index" class="warn" :title="note">{{ note }}</div>
    </div>

    <!-- 看法切换：结构看「装在哪」，汇总看「一共多少」，路径看「指到哪个文件」 -->
    <div v-if="parts.length > 0" class="view-bar tabbar">
      <span v-if="hasTree" class="seg tabs">
        <button
          type="button"
          class="tab"
          :class="{ on: view === 'tree' }"
          :data-count="pathRows.length"
          aria-label="结构"
          @click="view = 'tree'"
        >结构</button>
        <button
          type="button"
          class="tab"
          :class="{ on: view === 'summary' }"
          :data-count="parts.length"
          aria-label="汇总"
          @click="view = 'summary'"
        >汇总</button>
        <button
          type="button"
          class="tab"
          :class="{ on: view === 'path' }"
          :data-count="pathRows.length"
          aria-label="路径"
          @click="view = 'path'"
        >路径</button>
      </span>
      <template v-if="showTree">
        <div class="tab-actions">
          <ExpandLevelStepper
            v-if="!print"
            :level="level"
            :max-level="maxLevel"
            :caption="treeCaption"
            @update:level="setLevel"
          />
          <span class="hint marks-progress" title="已勾上的零件号 / 树里的零件号（按零件号去重）">
            图纸 {{ progress.图纸.done }}/{{ progress.图纸.total }} · 数模
            {{ progress.数模.done }}/{{ progress.数模.total }}
          </span>
        </div>
      </template>
      <template v-else-if="showPath">
        <span class="hint">共 {{ pathRows.length }} 行 · 点右边的「打开」到零件所在文件夹</span>
        <!-- 老清单（那时后端还没读路径）里全是空路径 —— 说清怎么补，别让人以为读坏了 -->
        <span v-if="!hasPaths" class="hint">这份清单是旧版本读的，没有路径；点「重读」读一次就有</span>
      </template>
      <span v-else-if="!hasTree" class="hint">这份清单是旧版本读的，没有结构；重读一次就有</span>
    </div>

    <div v-if="showTree || showPath || parts.length > 0" class="table-wrap">
      <BomTreeTable
        v-if="showTree"
        :rows="treeRows"
        :infos="infos"
        :marks="marks"
        :tag-config="tagConfig"
        :tags="tagMap"
        @toggle="toggleRow"
        @mark="onMark"
        @tag="onTag"
      />
      <BomPathTable v-else-if="showPath" :rows="pathRows" :infos="infos" @open="openDir" />
      <BomSummaryTable v-else :parts="parts" :infos="infos" />
    </div>
  </div>
</template>

<style scoped src="./BomField.css"></style>
