<script setup lang="ts">
/**
 * 条目表单：按模板的块声明画输入框。
 *
 * 块的**类型清单**在 core（`BlockKind` / `BLOCK_KINDS`），**专用控件**在
 * `ui/src/ui/blockKinds.ts` 的注册表里。这里只做两件事：
 *
 * 1. 把条目值打包成一组取用函数（`fieldCtx`）交给注册表；
 * 2. 没有专用控件的类型，按「查看态出文字 / 编辑态出输入框」画通用控件。
 *
 * 查看态与编辑态共用同一条链：专用控件只多收一个 `readonly`。
 * 别再为某个类型单独写一段 `v-if` —— 两段并列分支漏改过一次（查看视图里
 * 脚本块、CATIA宏块没有执行按钮），见 AGENTS.md §2。
 */
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'

import type { BlockDef, Entry } from '../../api/pages'
import { importMedia, resolveMedia } from '../../api/pages'
import { pasteImage } from '../../api/clipboard'
import { COPY_EXCLUDED, TEXT_KINDS, specialField, type BlockFieldContext } from '../../ui/blockKinds'
import { scriptList } from '../../api/uiExtra'
import { catiaMacroList } from '../../api/catia'
import { imageBytes } from '../../api/image'
import { useAppStore } from '../../stores/app'
import { toastError, toastOk } from '../../ui/feedback'
import EntryField from './EntryField.vue'
import type { EntryFieldApi } from './entryFieldApi'
import { makeBlobUrl, releaseBlobUrls } from '../../ui/blobUrl'
import {
  isSameRow,
  layoutCols,
  rowLayoutOf,
  splitByDrag,
  type RowLayout
} from '../../ui/blockWidth'
import { buildEntrySections } from '../../ui/entrySections'
import { desktopCapabilities, isAndroidClient } from '../../ui/platform'

const props = defineProps<{
  pageName: string
  entry: Entry
  blocks: BlockDef[]
  /** 模板里已经没有的键（数据还在，得让人看见而不是悄悄丢掉）。 */
  orphans: { entry: string; title: string; key: string }[]
  /** 只读（「查看」视图）：只渲染值，不给输入框。 */
  readonly?: boolean
  /**
   * 允许拖分隔条改块的占宽。**只有模板的排版预览会开**：
   * 录入界面拖不动模板（条目只是引用模板，不是它的持有者）。
   */
  resizable?: boolean
  /**
   * 条目页的「分节记录纸」：按字段类型分成带编号的小节（见 `ui/entrySections.ts`），
   * 统一渲染带框的值区。模板排版预览与打印不走这套，默认关闭。
   */
  sectioned?: boolean
  /** 打印纸面 / 导出 PDF：让块按纸面口径呈现（BOM 全展开、忽略警告）。 */
  printing?: boolean
}>()

const emit = defineEmits<{
  (e: 'change'): void
  /** 拖完分隔条：一对「块键 + 新栏数」，父拿去改模板。 */
  (e: 'resize', pairs: { 键: string; cols: number }[]): void
}>()

const app = useAppStore()
const thumbs = ref<Record<string, string>>({})
/** 脚本目录里的 .py（脚本块的脚本下拉框）。 */
const scripts = ref<string[]>([])
/** 重新读脚本目录时的转圈标记（脚本块上的刷新按钮）。 */
const scriptsLoading = ref(false)

/** 列一遍脚本目录。往目录里新拷了 .py 时，点脚本块上的刷新按钮就走这里。 */
async function loadScripts() {
  if (!(app.capabilities?.pythonKb ?? true) || isAndroidClient()) {
    scripts.value = []
    return
  }
  scriptsLoading.value = true
  try {
    scripts.value = await scriptList()
  } catch {
    scripts.value = []
  } finally {
    scriptsLoading.value = false
  }
}
// 脚本块改成条目里配之后，脚本列表要在这里自己列一遍
if ((app.capabilities?.pythonKb ?? true) && !isAndroidClient()) void loadScripts()

/** 宏目录里的 CATIA 宏（「CATIA宏」块的下拉框）。 */
const macros = ref<string[]>([])
const macrosLoading = ref(false)

/** 重列宏目录：往宏文件夹里新拷了 .catvbs 之后不用重开条目。 */
async function loadMacros() {
  if (!(app.capabilities?.catia ?? true) || isAndroidClient()) {
    macros.value = []
    return
  }
  macrosLoading.value = true
  try {
    macros.value = await catiaMacroList()
  } catch {
    macros.value = []
  } finally {
    macrosLoading.value = false
  }
}
if ((app.capabilities?.catia ?? true) && !isAndroidClient()) void loadMacros()

/**
 * 只渲染当前平台能用的块：Android 不显示依赖桌面专属命令的块类型
 * （脚本 / CATIA 宏 / BOM 清单 / 三维线束 / 知识工程），避免点开就是报错。
 */
const visibleBlocks = computed(() => {
  const caps = app.capabilities ?? desktopCapabilities
  return props.blocks.filter((block) => {
    switch (block.类型) {
      case '脚本':
        return caps.pythonKb
      case '知识工程':
        return caps.pythonKb && caps.catia
      case 'CATIA宏':
      case 'BOM清单':
      case '三维线束':
        return caps.catia
      default:
        return true
    }
  })
})

const groups = computed(() => {
  const map = new Map<string, BlockDef[]>()
  for (const block of visibleBlocks.value) {
    if (block.类型 === '分隔线') continue
    const key = block.分组 || ''
    const list = map.get(key)
    if (list) list.push(block)
    else map.set(key, [block])
  }
  return [...map.entries()]
})

interface LayoutSection {
  key: string
  title: string
  hint: string
  blocks: BlockDef[]
}

/** 分节模式走 `buildEntrySections`；普通模式还是原来的「按分组名」一节。 */
const sections = computed<LayoutSection[]>(() => {
  if (props.sectioned) {
    return buildEntrySections(visibleBlocks.value).map((section) => ({
      key: section.key,
      title: section.title,
      hint: section.hint,
      blocks: section.blocks
    }))
  }
  return groups.value.map(([group, blocks]) => ({
    key: group,
    title: group,
    hint: '',
    blocks
  }))
})

/**
 * 每节的分行结果（`starts` 决定竖线画不画，`ends` 决定哪块右边给拖拽手柄）。
 *
 * 算法在 `blockWidth.rowLayoutOf` 里（纯函数，有单测），这里只按分节套一遍。
 */
const rowLayout = computed(() => {
  const map = new Map<string, RowLayout>()
  for (const section of sections.value) map.set(section.key, rowLayoutOf(section.blocks))
  return map
})

// ---------------------------------------------------------------------------
// 拖分隔条改宽（只有 `resizable` 时接上）
// ---------------------------------------------------------------------------

/** 拖动中的实时栏数覆盖：块键 → 栏数。松手提交后清空。 */
const spanOverride = ref<Record<string, number>>({})
/** 拖动中（表单整体压住文本选择，免得拖出一片蓝）。 */
const resizing = ref(false)

/**
 * 这一块右边给不给手柄：**右边得紧挨着下一块**。
 *
 * 两个条件：同组后面还有一块（`hasNext`），且这一块不是本行最后一个（不在 `ends` 里）。
 * 行尾块右边是换行的空白，拖它会牵动下一行的块 —— 那不该叫「分配宽度」。
 *
 * **不看 `readonly`** —— 预览本来就是只读渲染（只显示值、不给输入框），
 * 但拖宽是排版动作，和"能不能录值"是两回事。真正的开关只有 `resizable`。
 */
function canResize(sectionKey: string, key: string, hasNext: boolean): boolean {
  if (props.resizable !== true || !hasNext) return false
  return rowLayout.value.get(sectionKey)?.ends.has(key) !== true
}

/**
 * 按下手柄：量一次左右两块的边界，先算「两块一共几栏」，之后按鼠标位置切。
 *
 * 边界只在按下时量一次 —— 拖动中块宽一直在变，跟着重量会让分隔条自己抖。
 */
function startResize(
  sectionKey: string,
  left: BlockDef,
  right: BlockDef | undefined,
  event: PointerEvent
) {
  if (!right) return
  if (!canResize(sectionKey, left.键, true)) return
  const handle = event.currentTarget as HTMLElement | null
  const leftEl = handle?.closest('.field') as HTMLElement | null
  const list = leftEl?.parentElement
  if (!leftEl || !list) return
  const rightEl = list.querySelector<HTMLElement>(`[data-block="${CSS.escape(right.键)}"]`)
  if (!rightEl) return

  const a = leftEl.getBoundingClientRect()
  const b = rightEl.getBoundingClientRect()
  // 上一行的末尾和下一行的开头不是"相邻"：中间隔着换行的空白，不许拖
  if (!isSameRow(a, b)) return

  const total = layoutCols(left) + layoutCols(right)
  const width = b.right - a.left
  // 两块加起来还不够两个最小档（比如 3+3）就没什么可分的
  if (width <= 0 || splitByDrag(total, 0.5) === null) return

  resizing.value = true
  event.preventDefault()

  const onMove = (moveEvent: PointerEvent) => {
    const pair = splitByDrag(total, (moveEvent.clientX - a.left) / width)
    if (!pair) return
    spanOverride.value = { ...spanOverride.value, [left.键]: pair[0], [right.键]: pair[1] }
  }

  const onUp = () => {
    window.removeEventListener('pointermove', onMove)
    resizing.value = false
    const final = spanOverride.value
    spanOverride.value = {}
    const leftCols = final[left.键]
    const rightCols = final[right.键]
    // 只是点了一下没拖：不改模板，免得平白标一次脏
    if (leftCols === undefined || rightCols === undefined) return
    if (leftCols === layoutCols(left) && rightCols === layoutCols(right)) return
    emit('resize', [
      { 键: left.键, cols: leftCols },
      { 键: right.键, cols: rightCols }
    ])
  }

  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp, { once: true })
}

/**
 * 能承接「CATIA宏」输出的块：只算纯文本类。
 * 图片、表格、知识工程这些写进去会把结构弄坏，所以不让它们出现在候选里。
 */
const outputBlockKeys = computed(() =>
  props.blocks.filter((block) => TEXT_KINDS.includes(block.类型)).map((block) => block.键)
)

/** 宏一次回写多个键值（按同名块）：逐个写进条目。 */
function writeOutputs(map: Record<string, string>) {
  for (const [key, value] of Object.entries(map)) setText(key, value)
}

/**
 * 交给专用控件的「取用 + 写回」能力。
 *
 * 每次渲染现拼一份：里面读的是 `props.readonly`、`scripts`、`macros` 这些响应式值，
 * 拼在渲染函数里才能被追踪到（写成模块级常量就永远不会更新）。
 */
function fieldContext(): BlockFieldContext {
  return {
    readonly: props.readonly === true,
    printing: props.printing === true,
    pageName: props.pageName,
    entryId: props.entry.id,
    allowWindow: (app.capabilities?.multiWindow ?? true) && !isAndroidClient(),
    allowLocalOpen: (app.capabilities?.folderReveal ?? true) && !isAndroidClient(),
    textOf,
    listOf,
    blockOf,
    labelOf,
    standardPartLines: standardPartLines(),
    setText,
    setList: setImages,
    setBlock,
    copyCandidates,
    writeOutputs,
    scripts: scripts.value,
    scriptsLoading: scriptsLoading.value,
    reloadScripts: loadScripts,
    macros: macros.value,
    macrosLoading: macrosLoading.value,
    reloadMacros: loadMacros,
    outputBlockKeys: outputBlockKeys.value,
    touch: () => emit('change')
  }
}

/**
 * 同一条目里所有「标准件」块的值，拼成一份。
 *
 * 模板里可能不止一块标准件（不同小标题下各一块），校验时要全都算上 ——
 * 只看第一块的话，零件登记在第二块里就会误报「对不上」。
 */
function standardPartLines(): string[] {
  const lines: string[] = []
  for (const block of props.blocks) {
    if (block.类型 === '标准件') lines.push(...listOf(block.键))
  }
  return lines
}

/** 专用控件的属性。查看态与编辑态只差 `readonly`，由 `fieldContext` 带上。 */
function specialProps(block: BlockDef): Record<string, unknown> {
  const field = specialField(block.类型)
  return field ? field.props(block, fieldContext()) : {}
}

/**
 * 交给 `EntryField` 的能力包。
 *
 * 函数都是闭包在 props 上的，值本身不会变，所以只建一次；缩略图表单独作为
 * prop 传（它是响应式的，得让子组件自己追踪）。
 */
const fieldApi: EntryFieldApi = {
  textOf,
  listOf,
  setText,
  setNumber,
  addImage,
  pasteImageInto,
  removeImage,
  specialProps
}

function textOf(key: string): string {
  const value = props.entry.块?.[key]
  if (value == null) return ''
  if (Array.isArray(value)) return value.join('\n')
  if (typeof value === 'object') return ''
  return String(value)
}

function listOf(key: string): string[] {
  const value = props.entry.块?.[key]
  if (Array.isArray(value)) return value.map((item) => String(item))
  if (value == null) return []
  return [String(value)]
}

/** 块键 → 显示名（复制块的提示里用）。 */
function labelOf(key: string): string {
  return props.blocks.find((block) => block.键 === key)?.显示名 || key
}

/** 取块的原值（对象也能拿到）——「知识工程」块是 `{文件名, 路径, 参数}` 这种对象。 */
function blockOf(key: string): unknown {
  return props.entry.块?.[key] ?? null
}

/** 写回一个「对象型」块（知识工程：{读取时间, 零件[]}）。传 null = 清掉这条覆盖。 */
function setBlock(key: string, value: unknown) {
  if (!props.entry.块) props.entry.块 = {}
  if (value == null) delete props.entry.块[key]
  else props.entry.块[key] = value
  emit('change')
}

/**
 * 复制块的候选块：除了它自己和「没有可复制文本」的块。
 *
 * 图片是媒体列表、分隔线只是装饰，复制进剪贴板没有意义，所以排除。
 */
function copyCandidates(selfKey: string): string[] {
  return props.blocks
    .filter((block) => block.键 !== selfKey && !COPY_EXCLUDED.includes(block.类型))
    .map((block) => block.键)
}

function setText(key: string, text: string) {
  if (!props.entry.块) props.entry.块 = {}
  props.entry.块[key] = text
  emit('change')
}

function setNumber(key: string, text: string) {
  if (!props.entry.块) props.entry.块 = {}
  const trimmed = String(text ?? '').trim()
  if (!trimmed) {
    props.entry.块[key] = ''
  } else {
    const value = Number(trimmed)
    props.entry.块[key] = Number.isFinite(value) ? value : trimmed
  }
  emit('change')
}

function setImages(key: string, list: string[]) {
  if (!props.entry.块) props.entry.块 = {}
  props.entry.块[key] = list
  emit('change')
}

async function addImage(block: BlockDef) {
  try {
    const picked = await open({
      multiple: false,
      filters: [{ name: '图片', extensions: ['png', 'jpg', 'jpeg', 'bmp', 'gif', 'webp'] }]
    })
    if (!picked || Array.isArray(picked)) return
    const stored = await importMedia(props.pageName, picked)
    const list = listOf(block.键)
    list.push(stored)
    setImages(block.键, list)
    // 刚加的图还没缩略图，补一张（loadThumbs 只补缺的，不会重复读）
    await loadThumbs()
    toastOk(`已把图片拷进页面目录：${stored}`)
  } catch (err) {
    toastError(err, '选图失败')
  }
}

/** 把系统剪贴板里的图片直接贴进这个图片块（截图后不用先存盘再选）。 */
async function pasteImageInto(block: BlockDef) {
  try {
    const stored = await pasteImage(props.pageName)
    const list = listOf(block.键)
    if (!list.includes(stored)) list.push(stored)
    setImages(block.键, list)
    await loadThumbs()
    toastOk(`已粘贴剪贴板图片：${stored}`)
  } catch (err) {
    toastError(err, '粘贴图片失败')
  }
}

function removeImage(block: BlockDef, stored: string) {
  setImages(
    block.键,
    listOf(block.键).filter((item) => item !== stored)
  )
}

/** 缩略图：走 core 的 `thumb`（96px，缓存到磁盘）。 */
async function loadThumbs() {
  const stored: string[] = []
  for (const block of props.blocks) {
    if (block.类型 !== '图片') continue
    stored.push(...listOf(block.键))
  }
  for (const item of stored) {
    if (thumbs.value[item] !== undefined) continue
    try {
      const absolute = await resolveMedia(item)
      const bytes = await imageBytes(absolute)
      thumbs.value[item] = makeBlobUrl(bytes)
    } catch (err) {
      thumbs.value[item] = ''
      app.setStatus(`缩略图读取失败：${err}`, 'error')
    }
  }
}

watch(
  () => [props.entry.id, props.blocks.length],
  () => void loadThumbs(),
  { immediate: true }
)

// 缩略图是 blob URL，不回收就一直占着内存（一张原图一份）。
// 表按媒体路径缓存，所以只在卸载时整表回收，翻来翻去不会重复读盘。
onBeforeUnmount(() => releaseBlobUrls(thumbs.value))
</script>

<template>
  <div class="form" :class="{ resizing, sectioned }">
    <section
      v-for="section in sections"
      :key="section.key"
      :class="sectioned ? 'pa-sec' : 'group'"
    >
      <div v-if="sectioned" class="pa-sec-head">
        <span class="pa-sec-no" />
        <b>{{ section.title }}</b>
        <span class="pa-sec-hint">{{ section.hint }}</span>
      </div>
      <h4 v-else-if="section.title">{{ section.title }}</h4>
      <div class="fields" :class="{ 'pa-fields': sectioned }">
        <EntryField
          v-for="(block, index) in section.blocks"
          :key="block.键"
          :block="block"
          :readonly="readonly === true"
          :thumbs="thumbs"
          :api="fieldApi"
          :span="spanOverride[block.键]"
          :resizable="canResize(section.key, block.键, index + 1 < section.blocks.length)"
          :class="{ 'row-start': rowLayout.get(section.key)?.starts.has(block.键) === true }"
          @resize-down="
            (event: PointerEvent) =>
              startResize(section.key, block, section.blocks[index + 1], event)
          "
        />
      </div>
    </section>

    <section v-if="orphans.length" class="group">
      <h4>模板里已经没有的字段（数据还在，别误删）</h4>
      <div class="orphans">
        <div v-for="orphan in orphans" :key="orphan.key" class="orphan">
          <span class="mono">{{ orphan.key }}</span>
          <span class="hint">{{ orphan.title }}</span>
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 10px 12px;
  /* 查看数据时要能挑着框选复制（只读态本来也没有输入框抢事件） */
  user-select: text;
  /* 窄窗兜底：栅格有最小宽度（见 `.fields`），压不下去就横向滚 */
  overflow-x: auto;
}

/* 拖分隔条时别顺手把文字选中了 */
.form.resizing {
  user-select: none;
  cursor: col-resize;
}

.group h4 {
  margin: 0 0 6px;
  font-size: var(--font-size-sm);
  color: var(--muted);
  font-weight: var(--font-weight-semibold);
  border-bottom: 1px solid var(--border);
  padding-bottom: 4px;
}

/*
 * 12 栏逻辑栅格。块自己写 `grid-column: span N`（在 `EntryField` 里），
 * 这里只管轨数 —— **栅格的定义只有这一处**。
 *
 * `min-width: 480px` 是「半栏 ≈ 228px」的临界点：12 栏 11 个间隙（14px）
 * 之后每栏约 27px，半栏 = 6 栏 + 5 间隙 ≈ 230px，正好等于升级前
 * `minmax(230px, 1fr)` 两列时一列的宽度。所以老模板升级后排版不变；
 * 窗口再窄就横向滚（`.form` 上），而不是把块压成一条缝。
 */
.fields {
  display: grid;
  grid-template-columns: repeat(12, minmax(0, 1fr));
  gap: 8px 14px;
  min-width: 480px;
}

/*
 * 块与块之间的细分隔线。
 *
 * 子组件（`EntryField`）的根元素仍带本组件的 scope 标记，所以这几条
 * `>` 选择器照样生效；块内部的花样样式在那边，不在这里。
 */
.fields > .field {
  position: relative;
}

.fields > .field:not(:first-child)::before {
  content: '';
  position: absolute;
  left: -7px;
  top: 0;
  bottom: 0;
  width: 1px;
  background: var(--border);
}

.fields > .field.wide:not(:first-child)::before {
  /* 整栏块是横跨一行，竖线没意义 —— 改成上面一条横线 */
  left: 0;
  right: 0;
  top: -5px;
  bottom: auto;
  width: auto;
  height: 1px;
}

/*
 * 换行到行首的块：左边是一片留白，竖线画在那就悬空了（12 栏之后一行常有
 * 四五块、换行更频繁，这条线会很明显）。
 *
 * 放在竖线规则之后 —— 两者特异性相同，靠顺序覆盖。整栏块（`.wide`）的特异性
 * 更高，它的横线照常显示：那分的是上一行，本来就该有。
 */
.fields > .field.row-start::before {
  display: none;
}

.orphans {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.orphan {
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding: 4px 8px;
  border: 1px dashed var(--card-warn);
  border-radius: var(--radius-sm);
  font-size: var(--font-size-xs);
}
</style>
