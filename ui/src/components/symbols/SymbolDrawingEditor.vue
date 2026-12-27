<script setup lang="ts">
import AppSelect from '../common/AppSelect.vue'
/**
 * 符号绘制编辑器（全屏叠层工作台）。
 *
 * 左侧是 24×24 绘制画布 + 工具条，右侧是符号元数据 / 端子定义 / 实时预览。
 * 所有图元操作都进本地历史栈，只有点「保存符号」才 emit 给父组件写盘。
 */
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue'

import SymbolDrawCanvas from './SymbolDrawCanvas.vue'
import type { SymbolDef, SymbolElement, SymbolPin } from '../../ui/symbolLibrary'
import {
  STATUS_OPTIONS,
  SYMBOL_CATEGORIES,
  SYMBOL_TEMPLATES,
  joinKeywords,
  newCustomId,
  splitKeywords,
  symbolInner
} from '../../ui/symbolLibrary'
import {
  DRAW_TOOLS,
  describeElement,
  moveElement,
  type DrawTool
} from '../../ui/symbolDrawing'
import { askSaveChanges, toast } from '../../ui/feedback'

const props = defineProps<{
  draft: SymbolDef
  editing: boolean
  saving?: boolean
}>()

const emit = defineEmits<{
  save: [symbol: SymbolDef]
  cancel: []
}>()

const form = reactive<SymbolDef>({
  ...props.draft,
  keywords: [...(props.draft.keywords ?? [])],
  pins: (props.draft.pins ?? []).map((p) => ({ ...p }))
})
const keywordsText = ref(joinKeywords(form.keywords ?? []))
const elements = ref<SymbolElement[]>(cloneElements(props.draft.elements ?? []))
const tool = ref<DrawTool>('line')
const selected = ref(-1)
const grid = ref(true)
const snapEnabled = ref(true)
const textContent = ref('T')
const textSize = ref(5)

const snapshots = ref<SymbolElement[][]>([cloneElements(elements.value)])
const hIndex = ref(0)
const baseline = ref(
  JSON.stringify({
    form: { ...form, keywords: splitKeywords(keywordsText.value) },
    elements: elements.value
  })
)

const canvasRef = ref<InstanceType<typeof SymbolDrawCanvas> | null>(null)

const currentToolSpec = computed(() => DRAW_TOOLS.find((t) => t.id === tool.value) ?? DRAW_TOOLS[0])
const canUndo = computed(() => hIndex.value > 0)
const canRedo = computed(() => hIndex.value < snapshots.value.length - 1)
const previewMarkup = computed(() => symbolInner({ ...form, svg: undefined, elements: elements.value }))
const selectedDesc = computed(() =>
  selected.value >= 0 && elements.value[selected.value]
    ? `已选：${describeElement(elements.value[selected.value])}`
    : ''
)
const dirty = computed(() => {
  const now = JSON.stringify({
    form: { ...form, keywords: splitKeywords(keywordsText.value) },
    elements: elements.value
  })
  return now !== baseline.value
})

function cloneElements(list: SymbolElement[]): SymbolElement[] {
  return JSON.parse(JSON.stringify(list)) as SymbolElement[]
}

/** 推入一步历史（超过 60 步丢最早的）。 */
function pushElements(next: SymbolElement[]): void {
  const snap = cloneElements(next)
  const kept = snapshots.value.slice(0, hIndex.value + 1)
  kept.push(snap)
  if (kept.length > 60) kept.shift()
  snapshots.value = kept
  hIndex.value = kept.length - 1
  elements.value = snap
  if (selected.value >= elements.value.length) selected.value = -1
}

function undo(): void {
  if (!canUndo.value) return
  hIndex.value -= 1
  elements.value = cloneElements(snapshots.value[hIndex.value])
  selected.value = -1
}

function redo(): void {
  if (!canRedo.value) return
  hIndex.value += 1
  elements.value = cloneElements(snapshots.value[hIndex.value])
  selected.value = -1
}

function onCommit(el: SymbolElement): void {
  pushElements([...elements.value, el])
}

function deleteSelected(): void {
  if (selected.value < 0) return
  pushElements(elements.value.filter((_, i) => i !== selected.value))
  selected.value = -1
}

function clearAll(): void {
  if (elements.value.length === 0) return
  pushElements([])
  selected.value = -1
}

function nudge(dx: number, dy: number): void {
  if (selected.value < 0) return
  const target = elements.value[selected.value]
  if (!target) return
  const next = elements.value.map((el, i) => (i === selected.value ? moveElement(el, dx, dy) : el))
  pushElements(next)
}

function switchTool(next: DrawTool): void {
  canvasRef.value?.cancelDrawing()
  tool.value = next
  if (next !== 'select') selected.value = -1
}

function addPin(): void {
  form.pins = [...(form.pins ?? []), { code: '', name: '', defaultTarget: '' }]
}

function removePin(index: number): void {
  form.pins = (form.pins ?? []).filter((_, i) => i !== index)
}

/** 纯函数式的“复制为新符号”用不到这里；但新建时如果 id 意外为空补一个。 */
function ensureId(): string {
  if (!form.id) form.id = newCustomId()
  return form.id
}

function save(): void {
  if (props.saving) return
  if (!form.name.trim()) {
    toast('请先填写符号名称', 'error')
    return
  }
  if (!/^[A-Za-z0-9_-]{1,64}$/.test(form.id)) {
    toast('符号 id 只能用英文字母、数字、- 和 _（最多 64 位）', 'error')
    return
  }
  if (elements.value.length === 0) {
    toast('画布还是空的：先用上方工具画至少一个图元', 'error')
    return
  }
  ensureId()
  const payload: SymbolDef = {
    ...form,
    name: form.name.trim(),
    en: (form.en ?? '').trim(),
    category: (form.category ?? '').trim() || '自定义',
    standard: (form.standard ?? '').trim(),
    clause: (form.clause ?? '').trim(),
    version: (form.version ?? '').trim() || 'v0.1',
    source: form.source || '项目自定义',
    description: form.description ?? '',
    keywords: splitKeywords(keywordsText.value),
    pins: (form.pins ?? [])
      .map((p) => ({ code: p.code.trim(), name: p.name.trim(), defaultTarget: p.defaultTarget.trim() }))
      .filter((p) => p.code),
    svg: undefined,
    elements: cloneElements(elements.value)
  }
  emit('save', payload)
}

async function requestClose(): Promise<void> {
  if (!dirty.value) {
    emit('cancel')
    return
  }
  const choice = await askSaveChanges('关闭')
  if (choice === 'save') save()
  else if (choice === 'discard') emit('cancel')
}

function onKeydown(e: KeyboardEvent): void {
  const target = e.target as HTMLElement | null
  if (target && /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName)) return
  if ((e.ctrlKey || e.metaKey) && String(e.key ?? '').toLowerCase() === 's') {
    e.preventDefault()
    save()
    return
  }
  if (e.key === 'Enter' && tool.value === 'polyline') {
    e.preventDefault()
    canvasRef.value?.finishPolyline()
    return
  }
  if (e.key === 'Escape') {
    if (tool.value === 'polyline') canvasRef.value?.cancelDrawing()
    else void requestClose()
    return
  }
  if (e.key === 'Delete' || e.key === 'Backspace') {
    e.preventDefault()
    deleteSelected()
    return
  }
  const step = e.shiftKey ? 1 : 0.5
  if (e.key === 'ArrowLeft') { e.preventDefault(); nudge(-step, 0); return }
  if (e.key === 'ArrowRight') { e.preventDefault(); nudge(step, 0); return }
  if (e.key === 'ArrowUp') { e.preventDefault(); nudge(0, -step); return }
  if (e.key === 'ArrowDown') { e.preventDefault(); nudge(0, step); return }
  if ((e.ctrlKey || e.metaKey) && String(e.key ?? '').toLowerCase() === 'z') {
    e.preventDefault()
    if (e.shiftKey) redo()
    else undo()
  } else if ((e.ctrlKey || e.metaKey) && String(e.key ?? '').toLowerCase() === 'y') {
    e.preventDefault()
    redo()
  }
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))

/** 给模板用：把选中的引脚索引也暴露为普通函数（保持模板简洁）。 */
function setPin(index: number, key: keyof SymbolPin, value: string): void {
  const pin = form.pins?.[index]
  if (pin) pin[key] = value
}
</script>

<template>
  <div class="editor-overlay" @keydown.esc.stop>
    <div class="editor-shell">
      <header class="editor-head">
        <div class="head-left">
          <span class="head-badge">符</span>
          <div>
            <div class="head-title">{{ editing ? `编辑符号 · ${form.name || form.id}` : '绘制新符号' }}</div>
            <div class="head-sub">24×24 栅格 · 0.5 吸附 · {{ elements.length }} 个图元</div>
          </div>
        </div>
        <div class="head-actions">
          <span v-if="dirty" class="dirty-tag">未保存</span>
          <button class="btn ghost" type="button" :disabled="saving" @click="requestClose">
            ✕ 取消
          </button>
          <button class="btn primary" type="button" :disabled="saving" @click="save">
            ✓ {{ saving ? '保存中…' : '保存符号' }}
          </button>
        </div>
      </header>

      <div class="editor-body">
        <section class="canvas-col">
          <div class="tool-row">
            <div class="tool-group">
              <button
                v-for="t in DRAW_TOOLS"
                :key="t.id"
                class="tool-btn"
                :class="{ active: tool === t.id }"
                type="button"
                :title="t.hint"
                @click="switchTool(t.id)"
              >
                {{ t.label }}
              </button>
            </div>
            <div class="tool-divider" />
            <div class="tool-group">
              <button class="icon-btn" type="button" title="撤销 (Ctrl+Z)" :disabled="!canUndo" @click="undo">
                ↶
              </button>
              <button class="icon-btn" type="button" title="重做 (Ctrl+Y)" :disabled="!canRedo" @click="redo">
                ↷
              </button>
              <button class="icon-btn" type="button" title="删除选中图元 (Delete)" :disabled="selected < 0" @click="deleteSelected">
                ✕
              </button>
              <button class="icon-btn danger" type="button" title="清空画布" :disabled="elements.length === 0" @click="clearAll">
                清空
              </button>
            </div>
            <div class="tool-divider" />
            <div class="tool-group">
              <label class="check"><input v-model="grid" type="checkbox" />显示网格</label>
              <label class="check"><input v-model="snapEnabled" type="checkbox" />吸附 0.5</label>
            </div>
          </div>

          <div v-if="tool === 'text'" class="text-row">
            <label>文字内容
              <input v-model="textContent" class="mini-input" maxlength="4" placeholder="如 M / K1" />
            </label>
            <label>字号
              <AppSelect v-model.number="textSize" class="mini-input">
                <option :value="4">小 4</option>
                <option :value="5">中 5</option>
                <option :value="7">大 7</option>
              </AppSelect>
            </label>
            <span class="hint">选「文字」工具后在画布上点一下放置</span>
          </div>

          <div class="stage">
            <div class="stage-pad">
              <div class="stage-frame">
                <SymbolDrawCanvas
                  ref="canvasRef"
                  :elements="elements"
                  :tool="tool"
                  :selected="selected"
                  :grid="grid"
                  :snap-step="snapEnabled ? 0.5 : 0.05"
                  :text-content="textContent"
                  :text-size="textSize"
                  @commit="onCommit"
                  @select="selected = $event"
                />
                <span class="corner tl" /><span class="corner tr" /><span class="corner bl" /><span class="corner br" />
              </div>
            </div>
          </div>

          <footer class="canvas-foot">
            <span class="hint">{{ currentToolSpec.hint }}</span>
            <span v-if="selectedDesc" class="selected-desc">{{ selectedDesc }}（方向键微调）</span>
          </footer>
        </section>

        <aside class="form-col">
          <div class="preview-card">
            <div class="preview-box">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" v-html="previewMarkup" />
            </div>
            <div class="preview-info">
              <div class="preview-name">{{ form.name || '未命名符号' }}</div>
              <div class="preview-sub">{{ form.category || '自定义' }} · {{ elements.length }} 个图元</div>
            </div>
          </div>

          <div class="form-scroll">
            <div class="form-section-title">基本信息</div>
            <label class="field">
              <span>名称 <em>*</em></span>
              <input v-model="form.name" class="text-input" placeholder="如 保险丝" />
            </label>
            <label class="field">
              <span>英文名</span>
              <input v-model="form.en" class="text-input" placeholder="Fuse" />
            </label>
            <div class="field-grid">
              <label class="field">
                <span>分类</span>
                <el-select
                  v-model="form.category"
                  class="text-input"
                  filterable
                  allow-create
                  default-first-option
                  clearable
                  placeholder="自定义"
                >
                  <el-option v-for="c in SYMBOL_CATEGORIES" :key="c" :label="c" :value="c" />
                </el-select>
              </label>
              <label class="field">
                <span>状态</span>
                <AppSelect v-model="form.status" class="text-input">
                  <option v-for="s in STATUS_OPTIONS" :key="s" :value="s">{{ s }}</option>
                </AppSelect>
              </label>
            </div>
            <div class="field-grid">
              <label class="field">
                <span>标准</span>
                <input v-model="form.standard" class="text-input" placeholder="GB/T 4728.7" />
              </label>
              <label class="field">
                <span>条款</span>
                <input v-model="form.clause" class="text-input" placeholder="07-13-01" />
              </label>
            </div>
            <div class="field-grid">
              <label class="field">
                <span>版本</span>
                <input v-model="form.version" class="text-input" placeholder="v0.1" />
              </label>
              <label class="field">
                <span>符号 id</span>
                <input v-model="form.id" class="text-input" :disabled="editing" placeholder="custom-xxx" />
              </label>
            </div>
            <label class="field">
              <span>参数化画法模板</span>
              <AppSelect v-model="form.template" class="text-input">
                <option v-for="item in SYMBOL_TEMPLATES" :key="item.value" :value="item.value">
                  {{ item.label }}
                </option>
              </AppSelect>
            </label>
            <label class="field">
              <span>关键词（顿号 / 逗号分隔）</span>
              <input v-model="keywordsText" class="text-input" placeholder="保险丝、熔断器、fuse" />
            </label>
            <label class="field">
              <span>说明</span>
              <textarea v-model="form.description" class="text-area" rows="3" placeholder="这个符号表示什么、用在哪" />
            </label>

            <div class="form-section-title with-action">
              <span>端子定义</span>
              <button class="link-btn" type="button" @click="addPin">+ 添加端子</button>
            </div>
            <div v-if="(form.pins ?? []).length === 0" class="empty-pins">暂无端子（可只画图形，也可补端子代号）</div>
            <div v-for="(pin, i) in form.pins" :key="i" class="pin-row">
              <input
                class="text-input pin-code"
                :value="pin.code"
                placeholder="代号"
                @input="setPin(i, 'code', ($event.target as HTMLInputElement).value)"
              />
              <input
                class="text-input"
                :value="pin.name"
                placeholder="功能名"
                @input="setPin(i, 'name', ($event.target as HTMLInputElement).value)"
              />
              <input
                class="text-input"
                :value="pin.defaultTarget"
                placeholder="默认去向"
                @input="setPin(i, 'defaultTarget', ($event.target as HTMLInputElement).value)"
              />
              <button class="icon-btn danger" type="button" title="删除端子" @click="removePin(i)">
                ✕
              </button>
            </div>
          </div>
        </aside>
      </div>
    </div>
  </div>
</template>

<style scoped src="./symbol-editor.css"></style>
