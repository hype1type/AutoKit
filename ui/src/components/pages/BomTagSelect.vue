<!--
  BOM 结构表「模板配置的下拉多选列」的单元格控件。

  对齐 HTML Demo 的交互：
  * 空值只显示轻量的「＋ 添加」，不再是常驻输入框；
  * 已选值变成彩色软标签，一行最多 2 个，超出折成「+N」，标签上的 × 可直接移除；
  * 点开是可搜索的复选面板：点选即生效、不关面板，带已选计数、清空、完成；
  * 只允许从模板候选值里选（写回时父组件还会再过滤一次），默认空。

  弹出面板用 Teleport + fixed 定位，避免被表格的 overflow 裁掉。
-->
<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'

const props = defineProps<{
  /** 已选中的候选值（按模板候选顺序） */
  modelValue: string[]
  /** 模板里配置的候选值 */
  options: string[]
  /** 列标题（面板标题 + 无障碍标签） */
  label: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string[]]
}>()

/** 标签配色：低饱和，按候选索引固定分配，便于一眼区分。 */
const TONE_COUNT = 6
const MAX_CHIPS = 2

const open = ref(false)
const query = ref('')
const triggerEl = ref<HTMLElement | null>(null)
const popEl = ref<HTMLElement | null>(null)
const searchEl = ref<HTMLInputElement | null>(null)
const popStyle = ref<Record<string, string>>({ left: '0px', top: '0px' })

const selected = computed(() => new Set(props.modelValue))
const visibleChips = computed(() => props.modelValue.slice(0, MAX_CHIPS))
const extraCount = computed(() => Math.max(0, props.modelValue.length - MAX_CHIPS))
const filtered = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return props.options
  return props.options.filter((option) => option.toLowerCase().includes(q))
})

function toneIndex(option: string): number {
  const index = props.options.indexOf(option)
  return (index < 0 ? 0 : index) % TONE_COUNT
}

function emitValues(next: string[]) {
  // 按模板候选顺序存，数据稳定
  const set = new Set(next)
  emit('update:modelValue', props.options.filter((option) => set.has(option)))
}

function toggleOption(option: string) {
  const next = new Set(props.modelValue)
  if (next.has(option)) next.delete(option)
  else next.add(option)
  emitValues([...next])
}

function removeValue(option: string) {
  emitValues(props.modelValue.filter((item) => item !== option))
}

function clearAll() {
  if (props.modelValue.length === 0) return
  emit('update:modelValue', [])
}

function position() {
  const el = triggerEl.value
  if (!el) return
  const rect = el.getBoundingClientRect()
  const width = 268
  const gap = 5
  let left = rect.left
  if (left + width > window.innerWidth - 10) left = window.innerWidth - width - 10
  if (left < 10) left = 10
  let top = rect.bottom + gap
  const height = popEl.value?.offsetHeight ?? 0
  if (height > 0 && top + height > window.innerHeight - 10 && rect.top - gap - height > 10) {
    top = rect.top - gap - height
  }
  popStyle.value = { left: `${left}px`, top: `${top}px` }
}

async function openMenu() {
  if (open.value) return
  open.value = true
  query.value = ''
  await nextTick()
  position()
  searchEl.value?.focus({ preventScroll: true })
}

function closeMenu() {
  if (!open.value) return
  open.value = false
  query.value = ''
}

function toggleMenu() {
  if (open.value) closeMenu()
  else void openMenu()
}

function onTriggerKey(event: KeyboardEvent) {
  if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault()
    toggleMenu()
  }
}

function onDocumentPointerDown(event: PointerEvent) {
  if (!open.value) return
  const target = event.target as Node | null
  if (!target) return
  if (triggerEl.value?.contains(target) || popEl.value?.contains(target)) return
  closeMenu()
}

function onDocumentKey(event: KeyboardEvent) {
  if (event.key === 'Escape') closeMenu()
}

function onScroll(event: Event) {
  if (!open.value) return
  const target = event.target
  if (target instanceof Node && popEl.value?.contains(target)) return
  closeMenu()
}

function onResize() {
  if (open.value) closeMenu()
}

onMounted(() => {
  document.addEventListener('pointerdown', onDocumentPointerDown, true)
  document.addEventListener('keydown', onDocumentKey)
  window.addEventListener('scroll', onScroll, true)
  window.addEventListener('resize', onResize)
})

onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onDocumentPointerDown, true)
  document.removeEventListener('keydown', onDocumentKey)
  window.removeEventListener('scroll', onScroll, true)
  window.removeEventListener('resize', onResize)
})
</script>

<template>
  <div class="tag-select">
    <div
      ref="triggerEl"
      class="tag-trigger"
      :class="{ 'has-value': props.modelValue.length > 0, open }"
      role="combobox"
      tabindex="0"
      aria-haspopup="listbox"
      :aria-expanded="open"
      :aria-label="`${props.label}（可多选）`"
      @click="toggleMenu"
      @keydown="onTriggerKey"
    >
      <template v-if="props.modelValue.length > 0">
        <span class="chips">
          <span
            v-for="option in visibleChips"
            :key="option"
            class="chip"
            :class="`tone-${toneIndex(option)}`"
          >
            <span class="chip-label">{{ option }}</span>
            <span
              class="chip-x"
              role="button"
              tabindex="-1"
              :title="`移除 ${option}`"
              :aria-label="`移除 ${option}`"
              @click.stop="removeValue(option)"
            >×</span>
          </span>
          <span
            v-if="extraCount > 0"
            class="more-chip"
            :title="props.modelValue.slice(MAX_CHIPS).join('、')"
          >+{{ extraCount }}</span>
        </span>
        <span class="trigger-tail">
          <span
            class="clear-trigger"
            role="button"
            tabindex="-1"
            title="清空"
            :aria-label="`清空 ${props.label}`"
            @click.stop="clearAll"
          >×</span>
          <svg class="chevron" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="m6 9 6 6 6-6" />
          </svg>
        </span>
      </template>
      <template v-else>
        <span class="placeholder"><span class="plus">＋</span><span>添加</span></span>
        <span class="trigger-tail">
          <svg class="chevron" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="m6 9 6 6 6-6" />
          </svg>
        </span>
      </template>
    </div>

    <Teleport to="body">
      <div
        v-if="open"
        ref="popEl"
        class="bom-pop"
        role="dialog"
        :aria-label="`选择${props.label}`"
        :style="popStyle"
        @click.stop
      >
        <div class="pop-head">
          <div>
            <span class="pop-title">{{ props.label }}</span>
            <span class="pop-sub">只能从模板候选值里选择，可多选</span>
          </div>
          <span class="pop-count">已选 {{ props.modelValue.length }}</span>
        </div>
        <div class="pop-search">
          <label class="search-box">
            <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
              <circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" />
            </svg>
            <input
              ref="searchEl"
              v-model="query"
              type="text"
              placeholder="搜索候选值…"
              autocomplete="off"
              @keydown.escape.prevent="closeMenu"
            />
          </label>
        </div>
        <div class="pop-options">
          <div v-if="filtered.length === 0" class="pop-empty">没有匹配的候选值</div>
          <button
            v-for="option in filtered"
            v-else
            :key="option"
            type="button"
            class="opt"
            :class="[{ selected: selected.has(option) }, `tone-${toneIndex(option)}`]"
            role="option"
            :aria-selected="selected.has(option)"
            @click="toggleOption(option)"
          >
            <span class="opt-box">
              <svg v-if="selected.has(option)" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="m5 12 4.5 4.5L19 6.5" />
              </svg>
            </span>
            <span class="opt-name">{{ option }}</span>
            <span class="opt-dot" />
          </button>
        </div>
        <div class="pop-foot">
          <button type="button" class="pop-clear" :disabled="props.modelValue.length === 0" @click="clearAll">清空</button>
          <button type="button" class="pop-done" @click="closeMenu">完成</button>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.tag-select {
  width: 100%;
  min-width: 0;
}

.tag-trigger {
  display: flex;
  align-items: center;
  gap: 5px;
  width: 100%;
  min-width: 0;
  min-height: 27px;
  padding: 2px 5px;
  border: 1px solid transparent;
  border-radius: 5px;
  background: transparent;
  cursor: pointer;
  outline: none;
  transition: border-color 0.14s ease, background 0.14s ease, box-shadow 0.14s ease;
}

.tag-trigger:hover {
  border-color: var(--b-line-strong, var(--border));
  background: var(--panel);
}

.tag-trigger:focus-visible,
.tag-trigger.open {
  border-color: var(--b-accent, var(--accent));
  background: var(--panel);
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--b-accent, var(--accent)) 16%, transparent);
}

.chips {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: 1;
  min-width: 0;
  overflow: hidden;
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  flex: none;
  max-width: 78px;
  height: 21px;
  padding: 0 4px 0 7px;
  border-radius: 4px;
  background: var(--tone-bg);
  color: var(--tone-fg);
  font-size: 11px;
  line-height: 1;
  white-space: nowrap;
  border: 1px solid transparent;
}

.chip-label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chip-x {
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 14px;
  height: 14px;
  border-radius: 3px;
  color: currentColor;
  opacity: 0.55;
  cursor: pointer;
  font-size: 13px;
  line-height: 1;
}

.chip-x:hover {
  opacity: 1;
  background: color-mix(in srgb, currentColor 14%, transparent);
}

.more-chip {
  flex: none;
  height: 21px;
  padding: 0 6px;
  display: inline-flex;
  align-items: center;
  border-radius: 4px;
  background: var(--b-chip-bg, var(--row-hover));
  color: var(--muted);
  font-size: 10.5px;
  line-height: 1;
  white-space: nowrap;
}

.placeholder {
  flex: 1;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  color: var(--b-faint, var(--muted));
  font-size: 11px;
  opacity: 0.72;
  transition: opacity 0.12s ease, color 0.12s ease;
  white-space: nowrap;
  min-width: 0;
}

.placeholder .plus {
  font-size: 14px;
  line-height: 1;
  margin-top: -1px;
}

:global(.trow:hover) .placeholder,
.tag-trigger:focus-visible .placeholder,
.tag-trigger.open .placeholder {
  opacity: 1;
  color: var(--b-accent, var(--accent));
}

.trigger-tail {
  display: flex;
  align-items: center;
  gap: 2px;
  flex: none;
}

.clear-trigger {
  display: none;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  border-radius: 4px;
  color: var(--b-faint, var(--muted));
  cursor: pointer;
}

.clear-trigger:hover {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 12%, transparent);
}

.tag-trigger.has-value:hover .clear-trigger { display: inline-flex; }
.tag-trigger.open .clear-trigger { display: none; }

.chevron {
  flex: none;
  width: 14px;
  height: 14px;
  color: var(--b-faint, var(--muted));
  transition: transform 0.15s ease, color 0.15s ease;
}

.tag-trigger:hover .chevron,
.tag-trigger.open .chevron { color: var(--muted); }
.tag-trigger.open .chevron {
  transform: rotate(180deg);
  color: var(--b-accent, var(--accent));
}

/* ===== 标签配色（按候选索引固定分配） ===== */
.tone-0 { --tone-bg: #eaf0fc; --tone-fg: #3e5fa8; }
.tone-1 { --tone-bg: #e8f5ee; --tone-fg: #2f7a55; }
.tone-2 { --tone-bg: #fff3df; --tone-fg: #9a651c; }
.tone-3 { --tone-bg: #f0ecfb; --tone-fg: #6a4caf; }
.tone-4 { --tone-bg: #e6f4f7; --tone-fg: #2c7381; }
.tone-5 { --tone-bg: #f8e9ed; --tone-fg: #a14a61; }

:global(:root[data-theme='dark']) .tone-0 { --tone-bg: #253154; --tone-fg: #a9bdf0; }
:global(:root[data-theme='dark']) .tone-1 { --tone-bg: #20382d; --tone-fg: #8fd0aa; }
:global(:root[data-theme='dark']) .tone-2 { --tone-bg: #3a2f1e; --tone-fg: #e5bd7d; }
:global(:root[data-theme='dark']) .tone-3 { --tone-bg: #2e2947; --tone-fg: #bca8ec; }
:global(:root[data-theme='dark']) .tone-4 { --tone-bg: #1d343a; --tone-fg: #8ccbd7; }
:global(:root[data-theme='dark']) .tone-5 { --tone-bg: #3d252c; --tone-fg: #e4a3b4; }
</style>

<style src="./BomTagSelectPop.css"></style>
