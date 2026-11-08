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
import { Files, Plus } from '@element-plus/icons-vue'

import type { BlockDef, Entry } from '../../api/pages'
import { importMedia, resolveMedia } from '../../api/pages'
import { pasteImage } from '../../api/clipboard'
import { COPY_EXCLUDED, TEXT_KINDS, specialField, type BlockFieldContext } from '../../ui/blockKinds'
import { blockStyleVars } from '../../ui/blockStyle'
import { scriptList } from '../../api/uiExtra'
import { catiaMacroList } from '../../api/catia'
import { imageBytes } from '../../api/image'
import { useAppStore } from '../../stores/app'
import { toastError, toastOk } from '../../ui/feedback'
import { makeBlobUrl, releaseBlobUrls } from '../../ui/blobUrl'

const props = defineProps<{
  pageName: string
  entry: Entry
  blocks: BlockDef[]
  /** 模板里已经没有的键（数据还在，得让人看见而不是悄悄丢掉）。 */
  orphans: { entry: string; title: string; key: string }[]
  /** 只读（「查看」视图）：只渲染值，不给输入框。 */
  readonly?: boolean
}>()

const emit = defineEmits<{ (e: 'change'): void }>()

const app = useAppStore()
const thumbs = ref<Record<string, string>>({})
/** 脚本目录里的 .py（脚本块的脚本下拉框）。 */
const scripts = ref<string[]>([])
/** 重新读脚本目录时的转圈标记（脚本块上的刷新按钮）。 */
const scriptsLoading = ref(false)

/** 列一遍脚本目录。往目录里新拷了 .py 时，点脚本块上的刷新按钮就走这里。 */
async function loadScripts() {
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
void loadScripts()

/** 宏目录里的 CATIA 宏（「CATIA宏」块的下拉框）。 */
const macros = ref<string[]>([])
const macrosLoading = ref(false)

/** 重列宏目录：往宏文件夹里新拷了 .catvbs 之后不用重开条目。 */
async function loadMacros() {
  macrosLoading.value = true
  try {
    macros.value = await catiaMacroList()
  } catch {
    macros.value = []
  } finally {
    macrosLoading.value = false
  }
}
void loadMacros()

const groups = computed(() => {
  const map = new Map<string, BlockDef[]>()
  for (const block of props.blocks) {
    if (block.类型 === '分隔线') continue
    const key = block.分组 || ''
    const list = map.get(key)
    if (list) list.push(block)
    else map.set(key, [block])
  }
  return [...map.entries()]
})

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
    outputBlockKeys: outputBlockKeys.value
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

/** 这种块有没有专用控件：有就走注册表，没有走下面的通用分支。 */
function specialIs(block: BlockDef) {
  return specialField(block.类型)?.component
}

/** 专用控件的属性。查看态与编辑态只差 `readonly`，由 `fieldContext` 带上。 */
function specialProps(block: BlockDef): Record<string, unknown> {
  const field = specialField(block.类型)
  return field ? field.props(block, fieldContext()) : {}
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
  <div class="form">
    <section v-for="[group, blocks] in groups" :key="group" class="group">
      <h4 v-if="group">{{ group }}</h4>
      <div class="fields">
        <div
          v-for="block in blocks"
          :key="block.键"
          class="field"
          :class="{ wide: block.占宽 === '整栏' || block.类型 === '图片' }"
          :style="blockStyleVars(block)"
        >
          <label class="label">
            <span>{{ block.显示名 || block.键 }}</span>
            <span v-if="block.必填" class="req">*</span>
            <span v-if="block.单位" class="unit">（{{ block.单位 }}）</span>
            <el-tooltip v-if="block.说明" :content="block.说明" placement="top">
              <span class="q">?</span>
            </el-tooltip>
          </label>

          <div v-if="block.类型 === '小标题'" class="sub-title">
            {{ textOf(block.键) || block.显示名 || '（小标题）' }}
          </div>

          <!-- 专用控件（判断 / 复制 / 脚本 / CATIA宏 / 知识工程 / 标准件）：
               查看态与编辑态共用这一处，区别只在传下去的 readonly ——
               以前两段并列的 v-if 链各写一遍，漏改一次就是「查看视图里按钮整块消失」。 -->
          <component
            :is="specialIs(block)"
            v-else-if="specialIs(block)"
            v-bind="specialProps(block)"
          />

          <!-- 通用块 · 查看视图：值直接排出来，不给输入框 -->
          <template v-else-if="props.readonly">
            <div v-if="block.类型 === '图片'" class="images">
              <div v-for="stored in listOf(block.键)" :key="stored" class="thumb">
                <el-image
                  v-if="thumbs[stored]"
                  :src="thumbs[stored]"
                  :preview-src-list="[thumbs[stored]]"
                  fit="contain"
                  class="thumb-img"
                  preview-teleported
                />
                <div v-else class="thumb-empty hint">无预览</div>
              </div>
              <span v-if="listOf(block.键).length === 0" class="value">—</span>
            </div>
            <div v-else class="value" :class="{ pre: block.类型 === '长文本' }">
              {{ textOf(block.键) || '—' }}
            </div>
          </template>

          <el-select
            v-else-if="block.类型 === '下拉'"
            :model-value="textOf(block.键)"
            clearable
            filterable
            placeholder="（未选）"
            @update:model-value="setText(block.键, String($event ?? ''))"
          >
            <el-option v-for="option in block.选项" :key="option" :label="option" :value="option" />
          </el-select>

          <el-input
            v-else-if="block.类型 === '长文本'"
            :model-value="textOf(block.键)"
            type="textarea"
            :autosize="{ minRows: 2, maxRows: 8 }"
            @update:model-value="setText(block.键, String($event ?? ''))"
          />

          <el-input
            v-else-if="block.类型 === '数值'"
            :model-value="textOf(block.键)"
            type="number"
            @update:model-value="setNumber(block.键, String($event ?? ''))"
          />

          <el-date-picker
            v-else-if="block.类型 === '日期'"
            :model-value="textOf(block.键)"
            type="date"
            value-format="YYYY-MM-DD"
            placeholder="选日期"
            @update:model-value="setText(block.键, String($event ?? ''))"
          />

          <div v-else-if="block.类型 === '图片'" class="images">
            <div v-for="stored in listOf(block.键)" :key="stored" class="thumb">
              <el-image
                v-if="thumbs[stored]"
                :src="thumbs[stored]"
                :preview-src-list="[thumbs[stored]]"
                fit="contain"
                class="thumb-img"
                preview-teleported
              />
              <div v-else class="thumb-empty hint">无预览</div>
              <el-button
                class="thumb-del"
                size="small"
                circle
                type="danger"
                text
                title="从条目里去掉这张图（文件仍留在页面目录）"
                @click="removeImage(block, stored)"
              >
                ×
              </el-button>
              <span class="thumb-name mono" :title="stored">{{ stored.split('/').pop() }}</span>
            </div>
            <el-button size="small" :icon="Plus" @click="addImage(block)">选图</el-button>
            <el-button
              size="small"
              :icon="Files"
              title="把剪贴板里的图片贴进来（先截图或复制图片）"
              @click="pasteImageInto(block)"
            >
              粘贴
            </el-button>
          </div>

          <!-- 分隔线：core 里的类型，界面画一条线就够，不占录入空间 -->
          <div v-else-if="block.类型 === '分隔线'" class="hr-block">
            <span v-if="block.显示名" class="hint">{{ block.显示名 }}</span>
          </div>

          <el-input
            v-else
            :model-value="textOf(block.键)"
            :placeholder="block.类型 === '链接' ? 'https://… 或本地路径' : ''"
            @update:model-value="setText(block.键, String($event ?? ''))"
          />
        </div>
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
}

.group h4 {
  margin: 0 0 6px;
  font-size: 12px;
  color: var(--muted);
  font-weight: 600;
  border-bottom: 1px solid var(--border);
  padding-bottom: 4px;
}

/* 块之间一条淡淡的分隔线：一屏下来好几块，没线看着是糊在一起的一坨 */
.hr-block {
  grid-column: 1 / -1;
  border-top: 1px solid var(--border);
  padding-top: 2px;
  min-height: 1px;
}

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
.fields {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
  gap: 8px 14px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.field.wide {
  grid-column: 1 / -1;
}

.label {
  font-size: var(--block-label-size, 11px);
  color: var(--muted);
  display: flex;
  align-items: center;
  gap: 4px;
}

.req {
  color: var(--danger);
}

.unit {
  color: var(--hint-text);
}

.q {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 13px;
  height: 13px;
  border-radius: 50%;
  border: 1px solid var(--border);
  color: var(--hint-text);
  font-size: 10px;
  cursor: help;
}

.sub-title {
  font-size: var(--block-size, 13px);
  font-weight: var(--block-weight, 600);
  text-align: var(--block-align, left);
  padding: 2px 0;
}

/* 只读视图里的值：和输入框同一行高，看起来仍是「一格」 */
.value {
  min-height: 24px;
  padding: 3px 8px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  background: var(--sheet-bg);
  font-size: var(--block-size, 12.5px);
  font-weight: var(--block-weight, 400);
  text-align: var(--block-align, left);
  color: var(--text);
  word-break: break-word;
}

/*
 * 模板里配的「对齐 / 字号 / 加粗」落到输入框上。
 *
 * 变量由 `:style` 挂在 `.field` 上（见 `ui/blockStyle.ts`），这里是唯一的消费点：
 * 输入框、多行框、日期框的内层都用同一组变量，否则「改了字号只有查看态变」。
 * 下拉的候选项是 flex 排的，text-align 对它没意义，所以只给输入类元素。
 */
.field :deep(.el-input__inner),
.field :deep(.el-textarea__inner) {
  text-align: var(--block-align, left);
  font-size: var(--block-size, inherit);
  font-weight: var(--block-weight, 400);
}

.value.pre {
  white-space: pre-wrap;
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  align-items: center;
}

.chip {
  font-size: 12px;
}

.parts-select {
  width: 100%;
}

.images {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  align-items: flex-start;
}

.thumb {
  position: relative;
  width: 100px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: 4px;
  background: var(--sheet-bg);
}

.thumb-img {
  width: 90px;
  height: 90px;
  background: #fff;
}

.thumb-empty {
  width: 90px;
  height: 90px;
  display: flex;
  align-items: center;
  justify-content: center;
}

.thumb-name {
  font-size: 9px;
  color: var(--muted);
  max-width: 90px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.thumb-del {
  position: absolute;
  top: -6px;
  right: -6px;
  width: 18px;
  height: 18px;
  min-height: 18px;
  padding: 0;
  border-radius: 50%;
  background: var(--panel);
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
  font-size: 11px;
}
</style>
