<script setup lang="ts">
/**
 * 电器库：护套 / 端子 / 防水栓 / 盲堵。
 *
 * **和「标准件目录」是两个库，不是两套界面**：边界是「厂家件」vs「国标件」
 * （Q910、P101 那种编号体系在标准件库，DJ 接插件在这边）。混在一个库里会出现
 * 两边都建同一条，所以数据分开；界面只共用布局习惯，不共用组件 —— `CatalogList`
 * 的 props 带着「缺图 / 三个槽位 / 选型夹」这些标准件目录专有的东西，硬套过来
 * 会让电器库带上一堆不存在的概念。
 *
 * 适配判据全在后端（`carre_core::electric`）：系列匹配、`适配`显式覆盖优先、
 * 最窄线径区间优先。这一页只把候选画出来 —— 前端抄一份就会和「以后批量导入
 * 走的那条路」算出不同结果。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { Delete, Plus, Search, Upload } from '@element-plus/icons-vue'

import {
  electricFillAll,
  electricGuessFill,
  electricHosts,
  electricMates,
  electricSeries,
  listElectric,
  removeElectric,
  saveElectric,
  type PartKind,
  type PartRow
} from '../api/electric'
import { harnessImpact } from '../api/harness'
import BatchImportDialog from '../components/electric/BatchImportDialog.vue'
import { useAppStore } from '../stores/app'
import { alertText, confirmAction, toastError, toastOk } from '../ui/feedback'
import { impactMessage, needsImpactConfirm } from '../ui/harnessImpact'
import {
  KIND_HINTS,
  PART_KINDS,
  emptyPart,
  mm2Text,
  parseFits,
  parseMm2,
  partSummary,
  validatePart
} from '../ui/electricForm'

/** 左栏类别筛子：`''` = 全部。 */
const ALL = ''

const keyword = ref('')
const kindFilter = ref<string>(ALL)
const rows = ref<PartRow[]>([])
const seriesOptions = ref<string[]>([])
const active = ref('')
/** 正在编辑的那份。新增时 `isNew` 为真，件号可改。 */
const draft = ref<PartRow>(emptyPart())
const isNew = ref(false)
const busy = ref(false)
/** 适配件号的输入框文本（提交时才拆成数组）。 */
const fitsText = ref('')
/** 适配关系：护套看候选件，非护套看能装进哪些护套。 */
const mates = ref<Record<string, PartRow[]>>({})
const hosts = ref<PartRow[]>([])

/** 基线：进入这一条时的样子，用来判断有没有改动。 */
const baseline = ref<PartRow>(emptyPart())

/**
 * 件号解析的提示（只有新增时才会有）。
 *
 * `ok = false` 表示这条件号不归 DJ 规则管 —— 界面**一个字都没改**，只是告诉人
 * 为什么没填，免得他对着一堆空字段以为功能坏了。
 */
const guessInfo = ref<{ ok: boolean; title: string; detail: string } | null>(null)

/** 批量导入弹窗（组件自己调接口，写完发 `imported` 让这里刷新列表）。 */
const showImport = ref(false)

const app = useAppStore()

const dirty = computed(() => JSON.stringify(draft.value) !== JSON.stringify(baseline.value))

const canSave = computed(() => !busy.value && dirty.value)

async function load(): Promise<void> {
  try {
    rows.value = await listElectric(keyword.value.trim() || undefined, kindFilter.value || undefined)
    seriesOptions.value = await electricSeries()
  } catch (err) {
    toastError(err, '读电器库')
  }
}

/** 点一条：有未保存的改动就先问。 */
async function select(code: string): Promise<void> {
  if (code === active.value && !isNew.value) return
  if (dirty.value && !isNew.value) {
    if (!(await confirmAction('当前这条有未保存的改动，换一条就丢了。继续吗？', { danger: true }))) {
      return
    }
  }
  const found = rows.value.find((row) => row.code === code)
  if (!found) return
  apply(found)
}

function apply(part: PartRow): void {
  active.value = part.code
  isNew.value = false
  draft.value = { ...part, fits: [...part.fits] }
  baseline.value = JSON.parse(JSON.stringify(draft.value)) as PartRow
  fitsText.value = part.fits.join('、')
  guessInfo.value = null
  void loadRelations()
}

function startNew(): void {
  active.value = ''
  isNew.value = true
  draft.value = emptyPart(pickKind())
  // 基线就是「空件」：填了任何字段就算 dirty，保存按钮才会亮
  baseline.value = emptyPart(pickKind())
  fitsText.value = ''
  guessInfo.value = null
  mates.value = {}
  hosts.value = []
}

/**
 * 按件号填字段（DJ 接插件规则）。
 *
 * 只在新增加时可用：已经在库里的条目，字段是人核过的，重解析会把手改的值冲掉 ——
 * 那是最不该发生的一类「自动」。
 *
 * 认不出就只留一句提示，**不填任何字段**：DJ 以外的件（扎带 / 熔断器盒）本来就
 * 没有统一的编号语义，猜出来的系列会把整套适配带错。
 */
async function parseCode(): Promise<void> {
  const code = draft.value.code.trim()
  if (!code) {
    guessInfo.value = null
    return
  }
  try {
    // 合并规则在后端（`apply_guess`）：批量导入走的是同一个函数，
    // 否则「界面上填的」和「批量灌进去的」迟早算出不同结果
    const result = await electricGuessFill(draft.value, code)
    if (!result.guess.kind) {
      guessInfo.value = {
        ok: false,
        title: '这条件号不解析',
        detail: result.guess.notes.join('；') || 'DJ 规则里没有它，字段请手填'
      }
      return
    }
    draft.value = result.part
    guessInfo.value = {
      ok: true,
      title: result.guess.title || result.part.name,
      detail: result.filled.length ? `已填 ${result.filled.join('、')}` : '字段已经和件号对上了，不用改'
    }
  } catch (err) {
    toastError(err, '解析件号')
  }
}

/**
 * 批量补齐：库里每一条都按件号重算那几项（覆盖已有值）。
 *
 * 先问一句：这是**覆盖**，库里那些手核过的系列 / 孔数会被件号盖掉。
 * 防护等级、适配覆盖、备注不在此列 —— 件号里没写的东西不该被批量改。
 */
async function fillAll(): Promise<void> {
  const ok = await confirmAction(
    '全库按件号重算：类别、名称、系列、孔数、公母、线径会被件号覆盖（防护、适配覆盖、备注不动）。认不出的条目原样保留。继续吗？',
    { confirmText: '补齐' }
  )
  if (!ok) return
  try {
    const result = await electricFillAll()
    await load()
    const missed = result.rows.filter((row) => row.status === '未识别').map((row) => row.code)
    toastOk(`已补齐 ${result.updated} 条，跳过 ${result.skipped} 条`)
    if (missed.length) {
      await alertText(`这些条目认不出件号，没有动：${missed.join('、')}`, '批量补齐')
    }
  } catch (err) {
    toastError(err, '批量补齐')
  }
}

/** 批量导入写完之后：列表要重新读（新条目可能正在被筛掉 / 选中）。 */
async function afterImport(): Promise<void> {
  await load()
}

/** 新建时的默认类别：正在筛某一类就按那一类建，少点一下。 */
function pickKind(): PartKind {
  return PART_KINDS.find((kind) => kind === kindFilter.value) ?? '护套'
}

async function save(): Promise<void> {
  if (busy.value) return
  const part: PartRow = { ...draft.value, code: draft.value.code.trim(), fits: parseFits(fitsText.value) }
  const problem = validatePart(part)
  if (problem) {
    toastError(problem, '保存电器件')
    return
  }
  busy.value = true
  try {
    const saved = await saveElectric(part)
    await load()
    apply(saved)
    toastOk(`已保存 ${saved.code}`)
  } catch (err) {
    toastError(err, '保存电器件')
  } finally {
    busy.value = false
  }
}

/**
 * 删一条电器件。
 *
 * 先查型号被哪些接插件引用了：物料清单按型号反查护套，件删了那边就少算一组，
 * 而且报的是一句「电器库里没有 X」—— 只有在这一个地方才说得清是谁在用。
 */
async function remove(): Promise<void> {
  if (!active.value) return
  const code = active.value
  const impact = await harnessImpact('part', code).catch(() => null)
  const warned = needsImpactConfirm(impact)
  const message = warned
    ? `${impactMessage(impact!, '删除电器件')}\n\n已经引用它的孔位不会跟着改。`
    : `删除电器件「${code}」？已经引用它的孔位不会跟着改。`
  if (
    !(await confirmAction(message, {
      danger: true,
      confirmText: '删除',
      preformatted: warned
    }))
  ) {
    return
  }
  try {
    await removeElectric(code)
    active.value = ''
    draft.value = emptyPart()
    await load()
    toastOk('已删除')
  } catch (err) {
    toastError(err, '删除电器件')
  }
}

/**
 * 读适配关系。
 *
 * 护套 → 三类候选（端子 / 防水栓 / 盲堵）；其它件 → 反向「能装进哪些护套」。
 * 依赖「已经在库里的件号」：新建还没保存时没有件号，候选就是空的。
 */
async function loadRelations(): Promise<void> {
  mates.value = {}
  hosts.value = []
  const code = draft.value.code.trim()
  if (!code || isNew.value) return
  try {
    if (draft.value.kind === '护套') {
      const want: PartRow['kind'][] = ['端子', '防水栓', '盲堵']
      const entries = await Promise.all(want.map((kind) => electricMates(code, kind)))
      mates.value = Object.fromEntries(want.map((kind, at) => [kind, entries[at]]))
    } else {
      hosts.value = await electricHosts(code)
    }
  } catch (err) {
    toastError(err, '读适配关系')
  }
}

/** 件号改完（失焦 / 回车）：新增时顺手解析一次，已有条目只刷新适配关系。 */
function onCodeChange(): void {
  if (isNew.value) {
    void parseCode()
  } else {
    void loadRelations()
  }
}

/** 改类别时顺手清掉不适用的字段，免得留下「端子上有个孔数」。 */
function onKindChange(): void {
  const kind = draft.value.kind
  draft.value.cavities = kind === '护套' ? (draft.value.cavities ?? 1) : null
  if (kind !== '端子' && kind !== '防水栓') {
    draft.value.wireLo = null
    draft.value.wireHi = null
  }
  void loadRelations()
}

function onFilter(): void {
  void load()
}

/**
 * 跨库搜索跳过来：「选中这个件号」。
 *
 * 跳过来没选中等于没跳 —— 人点的是 `DJ7021`，落到列表第一条会以为搜错了。
 */
async function applyNav(): Promise<void> {
  const intent = app.consumeNav('electric')
  if (intent?.code) await select(intent.code)
}

onMounted(async () => {
  await load()
  await applyNav()
})

// 已经在本页时再跳一次也要动（onMounted 不会再跑）
watch(
  () => app.pendingNav,
  (intent) => {
    if (intent?.tool === 'electric') void applyNav()
  }
)
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <el-input
        v-model="keyword"
        size="small"
        placeholder="搜索件号 / 名称 / 系列"
        clearable
        style="width: 220px"
        :prefix-icon="Search"
        @keyup.enter="onFilter"
        @clear="onFilter"
      />
      <el-radio-group
        :model-value="kindFilter"
        size="small"
        @update:model-value="(value: string | number | boolean | undefined) => ((kindFilter = String(value ?? '')), onFilter())"
      >
        <el-radio-button :value="ALL">全部</el-radio-button>
        <el-radio-button v-for="kind in PART_KINDS" :key="kind" :value="kind">
          {{ kind }}
        </el-radio-button>
      </el-radio-group>
      <span class="fill" />
      <el-button size="small" :icon="Upload" @click="showImport = true">批量导入</el-button>
      <el-button size="small" title="全库按件号重算那几项（覆盖已有值）" @click="fillAll">批量补齐</el-button>
      <el-button size="small" :icon="Plus" @click="startNew">新增</el-button>
      <el-button size="small" type="primary" :disabled="!canSave" @click="save">保存</el-button>
      <el-button size="small" :icon="Delete" :disabled="!active" @click="remove">删除</el-button>
    </div>

    <div class="body">
      <section class="pane list-pane">
        <header class="pane-head">
          <span class="pane-title">电器件</span>
          <span class="count">{{ rows.length }}</span>
        </header>
        <div class="list scroll">
          <article
            v-for="row in rows"
            :key="row.code"
            class="row"
            :class="{ active: row.code === active }"
            @click="select(row.code)"
          >
            <div class="line">
              <span class="code mono">{{ row.code }}</span>
              <el-tag size="small" effect="plain" :type="row.kind === '护套' ? 'primary' : 'info'">
                {{ row.kind }}
              </el-tag>
            </div>
            <div class="line sub">
              <span class="name">{{ row.name || '（无名）' }}</span>
              <span class="fill" />
              <span class="summary">{{ partSummary(row) }}</span>
            </div>
          </article>
          <el-empty
            v-if="!rows.length"
            description="库里还没有电器件：点「新增」录一条，或直接把件号填进 carre/data/electric.json"
            :image-size="70"
          />
        </div>
      </section>

      <section class="pane detail-pane">
        <header class="pane-head">
          <span class="pane-title">{{ isNew ? '新增电器件' : draft.code || '未选择' }}</span>
          <span v-if="dirty" class="dirty">未保存</span>
          <span class="fill" />
          <span v-if="KIND_HINTS[draft.kind]" class="hint">{{ KIND_HINTS[draft.kind] }}</span>
        </header>

        <div class="detail scroll">
          <div class="grid">
            <label class="field">
              <span>件号</span>
              <div class="code-line">
                <el-input
                  v-model="draft.code"
                  size="small"
                  :disabled="!isNew"
                  placeholder="DJ7021-6.3-21"
                  @change="onCodeChange"
                />
                <el-button
                  size="small"
                  :disabled="!isNew || !draft.code.trim()"
                  title="按 DJ 接插件规则把件号拆开，能确定的字段直接填上"
                  @click="parseCode"
                >
                  解析
                </el-button>
              </div>
            </label>
            <label class="field">
              <span>类别</span>
              <el-select v-model="draft.kind" size="small" @change="onKindChange">
                <el-option v-for="kind in PART_KINDS" :key="kind" :label="kind" :value="kind" />
              </el-select>
            </label>
            <label class="field wide">
              <span>名称</span>
              <el-input v-model="draft.name" size="small" placeholder="插座护套 / 片形插座端子" />
            </label>
            <label class="field">
              <span>系列</span>
              <el-select
                v-model="draft.series"
                size="small"
                filterable
                allow-create
                default-first-option
                placeholder="6.3 / 4.8 / 2.8 …"
              >
                <el-option v-for="item in seriesOptions" :key="item" :label="item" :value="item" />
              </el-select>
            </label>
            <label class="field">
              <span>孔数</span>
              <el-input-number
                v-model="draft.cavities"
                size="small"
                :min="1"
                :max="200"
                :disabled="draft.kind !== '护套'"
                controls-position="right"
              />
            </label>
            <label class="field">
              <span>公母</span>
              <el-select v-model="draft.gender" size="small" clearable placeholder="插头 / 插座">
                <el-option label="插头" value="插头" />
                <el-option label="插座" value="插座" />
                <el-option label="无线" value="无线" />
              </el-select>
            </label>
            <label class="field">
              <span>防护</span>
              <el-input v-model="draft.sealing" size="small" placeholder="防水 / 非防水" />
            </label>
            <label class="field">
              <span>线径下限</span>
              <el-input
                :model-value="mm2Text(draft.wireLo)"
                size="small"
                placeholder="0.35"
                @update:model-value="(value: string | number | boolean | undefined) => (draft.wireLo = parseMm2(String(value)))"
              />
            </label>
            <label class="field">
              <span>线径上限</span>
              <el-input
                :model-value="mm2Text(draft.wireHi)"
                size="small"
                placeholder="1.5"
                @update:model-value="(value: string | number | boolean | undefined) => (draft.wireHi = parseMm2(String(value)))"
              />
            </label>
            <label class="field wide">
              <span>适配覆盖</span>
              <el-input
                v-model="fitsText"
                size="small"
                placeholder="点名这些件号就一定算（跨系列也认），用、或空格分隔"
              />
            </label>
            <label class="field wide">
              <span>备注</span>
              <el-input v-model="draft.remark" size="small" type="textarea" :rows="2" />
            </label>
          </div>

          <!-- 件号解析的结果：认得出就说填了哪几项，认不出就说为什么不填 -->
          <p v-if="guessInfo" class="guess" :class="{ bad: !guessInfo.ok }">
            <span class="guess-title">{{ guessInfo.ok ? '按件号填' : '未解析' }}</span>
            <span class="guess-body">{{ guessInfo.title }}<template v-if="guessInfo.detail"> —— {{ guessInfo.detail }}</template></span>
          </p>

          <!-- 护套：往下能配什么 -->
          <div v-if="draft.kind === '护套'" class="relations">
            <div v-for="kind in ['端子', '防水栓', '盲堵']" :key="kind" class="relation">
              <header>
                <span class="rel-title">适配{{ kind }}</span>
                <span class="count">{{ mates[kind]?.length ?? 0 }}</span>
              </header>
              <ul v-if="mates[kind]?.length" class="rel-list">
                <li v-for="item in mates[kind]" :key="item.code">
                  <span class="code mono">{{ item.code }}</span>
                  <span class="name">{{ item.name }}</span>
                  <span class="fill" />
                  <span class="summary">{{ partSummary(item) }}</span>
                </li>
              </ul>
              <p v-else class="empty">
                没有候选：填这条护套的「系列」，或给端子填同一个系列。系列为空不算匹配
                （否则整个库都能配上，那是最危险的假阳性）。
              </p>
            </div>
          </div>

          <!-- 端子 / 防水栓 / 盲堵：反向能装进谁 -->
          <div v-else class="relations">
            <div class="relation">
              <header>
                <span class="rel-title">能装进这些护套</span>
                <span class="count">{{ hosts.length }}</span>
              </header>
              <ul v-if="hosts.length" class="rel-list">
                <li v-for="item in hosts" :key="item.code">
                  <span class="code mono">{{ item.code }}</span>
                  <span class="name">{{ item.name }}</span>
                  <span class="fill" />
                  <span class="summary">{{ partSummary(item) }}</span>
                </li>
              </ul>
              <p v-else class="empty">
                还没有护套认它：同系列的护套会自动列出，跨系列要写进这条的「适配覆盖」。
              </p>
            </div>
          </div>
        </div>
      </section>
    </div>

    <BatchImportDialog v-model="showImport" @imported="afterImport" />
  </div>
</template>

<style scoped>
.view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.toolbar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 8px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.fill {
  flex: 1;
}

.body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 8px;
  padding: 8px;
}

.pane {
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

.list-pane {
  width: 380px;
  flex: none;
}

.detail-pane {
  flex: 1;
  min-width: 0;
}

.pane-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  min-height: 32px;
}

.pane-title {
  font-weight: 600;
  font-size: 13px;
}

.count {
  font-size: 12px;
  color: var(--muted);
}

.dirty {
  font-size: 12px;
  color: var(--card-warn);
}

.hint {
  font-size: 12px;
  color: var(--muted);
  max-width: 52%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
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
  gap: 8px;
  min-width: 0;
}

.line + .line {
  margin-top: 2px;
}

.code {
  font-size: 12px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.name {
  font-size: 12px;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sub .name,
.sub .summary {
  color: var(--muted);
  font-size: 11px;
}

.summary {
  font-size: 11px;
  color: var(--hint-text);
  flex: none;
}

.detail {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 10px 12px;
}

.grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px 12px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.field > span {
  font-size: 12px;
  color: var(--muted);
}

.field.wide {
  grid-column: span 3;
}

.code-line {
  display: flex;
  gap: 6px;
}

.code-line :deep(.el-input) {
  flex: 1;
  min-width: 0;
}

.guess {
  display: flex;
  align-items: baseline;
  gap: 8px;
  margin: 10px 0 0;
  padding: 5px 8px;
  font-size: 12px;
  line-height: 1.5;
  color: var(--text);
  background: var(--row-hover);
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

.guess.bad {
  color: var(--muted);
}

.guess-title {
  flex: none;
  font-weight: 600;
  color: var(--accent);
}

.guess.bad .guess-title {
  color: var(--card-warn);
}

.guess-body {
  min-width: 0;
}

.relations {
  margin-top: 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.relation header {
  display: flex;
  align-items: center;
  gap: 8px;
  padding-bottom: 4px;
  border-bottom: 1px solid var(--border);
}

.rel-title {
  font-size: 12px;
  font-weight: 600;
}

.rel-list {
  margin: 4px 0 0;
  padding: 0;
  list-style: none;
}

.rel-list li {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 3px 2px;
  font-size: 12px;
}

.empty {
  margin: 6px 0 0;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.5;
}

.mono {
  font-family: var(--font-mono);
}
</style>
