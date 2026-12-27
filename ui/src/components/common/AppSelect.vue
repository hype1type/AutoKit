<script lang="ts">
/**
 * 跨端统一的下拉选择器。
 *
 * 不用原生 <select>：Android WebView 的系统弹层是黑底白字，CSS 改不了。
 * 这里用页面内自绘浅色面板，桌面端也保持同一套外观；用法与原生 select 基本一致：
 *
 *   <AppSelect v-model="value" class="tb-select">
 *     <option value="a">A</option>
 *     <option v-for="item in list" :key="item" :value="item">{{ item }}</option>
 *   </AppSelect>
 *
 * 同时兼容 :value + @change="($event.target as HTMLSelectElement).value" 的写法，
 * 这样旧页面可以平滑迁移，不需要改动事件处理函数。
 */
import {
  Comment,
  Fragment,
  Text,
  Teleport,
  defineComponent,
  h,
  mergeProps,
  nextTick,
  onBeforeUnmount,
  ref,
  watch,
  type PropType,
  type VNode
} from 'vue'

interface SelectOption {
  value: unknown
  label: string
  disabled: boolean
}

function textOf(children: unknown): string {
  if (typeof children === 'string' || typeof children === 'number') return String(children)
  if (Array.isArray(children)) return children.map(textOf).join('')
  if (children && typeof children === 'object' && 'children' in children) {
    return textOf((children as { children?: unknown }).children)
  }
  return ''
}

function collectOptions(nodes: unknown, out: SelectOption[]): void {
  if (!Array.isArray(nodes)) {
    collectOptionNode(nodes, out)
    return
  }
  for (const node of nodes) collectOptionNode(node, out)
}

function collectOptionNode(node: unknown, out: SelectOption[]): void {
  if (!node || typeof node !== 'object') return
  const vnode = node as VNode
  if (vnode.type === Comment || vnode.type === Text) return
  if (vnode.type === Fragment) {
    collectOptions(vnode.children, out)
    return
  }
  if (typeof vnode.type === 'string' && vnode.type.toLowerCase() === 'option') {
    const props = (vnode.props ?? {}) as Record<string, unknown>
    const label = textOf(vnode.children).replace(/\s+/g, ' ').trim()
    const value = 'value' in props ? props.value : label
    const rawDisabled = props.disabled
    const disabled =
      rawDisabled === '' ||
      rawDisabled === true ||
      rawDisabled === 'true' ||
      rawDisabled === 'disabled'
    out.push({ value, label, disabled })
    return
  }
  if (typeof vnode.type === 'string' && vnode.type.toLowerCase() === 'optgroup') {
    collectOptions(vnode.children, out)
  }
}

function normalizeValue(raw: unknown, numberModifier: boolean): unknown {
  if (!numberModifier || typeof raw !== 'string') return raw
  if (raw.trim() === '') return raw
  const num = Number(raw)
  return Number.isNaN(num) ? raw : num
}

export default defineComponent({
  name: 'AppSelect',
  inheritAttrs: false,
  props: {
    modelValue: { type: null as unknown as PropType<any>, default: undefined },
    value: { type: null as unknown as PropType<any>, default: undefined },
    disabled: { type: Boolean, default: false },
    modelModifiers: {
      type: Object as PropType<Record<string, boolean>>,
      default: () => ({})
    }
  },
  emits: {
    'update:modelValue': (_value: any) => true,
    change: (_event: Event) => true
  },
  setup(props, { attrs, slots, emit }) {
    const open = ref(false)
    const rootRef = ref<HTMLButtonElement | null>(null)
    const panelRef = ref<HTMLDivElement | null>(null)
    const panelStyle = ref<Record<string, string>>({})

    function readOptions(): SelectOption[] {
      const out: SelectOption[] = []
      collectOptions(slots.default?.() ?? [], out)
      return out
    }

    function currentValue(): unknown {
      return props.modelValue !== undefined ? props.modelValue : props.value
    }

    function sameValue(a: unknown, b: unknown): boolean {
      return a === b || String(a ?? '') === String(b ?? '')
    }

    function placePanel(): void {
      const root = rootRef.value
      if (!root) return
      const rect = root.getBoundingClientRect()
      const gap = 4
      const margin = 8
      const vw = window.innerWidth
      const vh = window.innerHeight
      const width = Math.min(Math.max(rect.width, 180), vw - margin * 2)
      const left = Math.max(margin, Math.min(rect.left, vw - width - margin))
      const optionCount = readOptions().length
      const naturalHeight = Math.min(360, optionCount * 38 + 10)
      const below = vh - rect.bottom - gap - margin
      const above = rect.top - gap - margin
      const openUp = below < naturalHeight && above > below
      const maxHeight = Math.max(120, Math.min(360, openUp ? above : below))
      const height = Math.min(naturalHeight, maxHeight)
      const top = openUp
        ? Math.max(margin, rect.top - gap - height)
        : Math.min(vh - margin - height, rect.bottom + gap)
      panelStyle.value = {
        left: `${Math.round(left)}px`,
        top: `${Math.round(top)}px`,
        width: `${Math.round(width)}px`,
        maxHeight: `${Math.round(maxHeight)}px`
      }
    }

    function onOutside(event: Event): void {
      const target = event.target as Node | null
      if (!target) return
      if (rootRef.value?.contains(target) || panelRef.value?.contains(target)) return
      open.value = false
    }

    function onKeydown(event: KeyboardEvent): void {
      if (event.key === 'Escape' && open.value) {
        open.value = false
        rootRef.value?.focus()
      }
    }

    function onWindowScroll(event: Event): void {
      if (!open.value) return
      const target = event.target as Node | null
      if (target && panelRef.value?.contains(target)) return
      open.value = false
    }

    function bindGlobal(): void {
      document.addEventListener('pointerdown', onOutside, true)
      document.addEventListener('touchstart', onOutside, true)
      document.addEventListener('keydown', onKeydown)
      window.addEventListener('resize', placePanel)
      window.addEventListener('scroll', onWindowScroll, true)
    }

    function unbindGlobal(): void {
      document.removeEventListener('pointerdown', onOutside, true)
      document.removeEventListener('touchstart', onOutside, true)
      document.removeEventListener('keydown', onKeydown)
      window.removeEventListener('resize', placePanel)
      window.removeEventListener('scroll', onWindowScroll, true)
    }

    function toggle(): void {
      if (props.disabled) return
      open.value = !open.value
    }

    watch(open, (isOpen) => {
      if (isOpen) {
        bindGlobal()
        placePanel()
        void nextTick(() => {
          placePanel()
          const active = panelRef.value?.querySelector<HTMLElement>('.app-select-option.is-selected')
          if (active && typeof active.scrollIntoView === 'function') {
            active.scrollIntoView({ block: 'nearest' })
          }
        })
      } else {
        unbindGlobal()
      }
    })

    onBeforeUnmount(() => {
      unbindGlobal()
    })

    function choose(option: SelectOption): void {
      if (option.disabled) return
      open.value = false
      const next = normalizeValue(option.value, Boolean(props.modelModifiers.number))
      if (sameValue(currentValue(), next)) return
      emit('update:modelValue', next)
      emit('change', {
        target: { value: next },
        currentTarget: { value: next }
      } as unknown as Event)
    }

    return () => {
      const options = readOptions()
      const value = currentValue()
      const selected = options.find((option) => sameValue(option.value, value))
      const label = selected ? selected.label : ''

      const button = h(
        'button',
        mergeProps(attrs, {
          ref: rootRef,
          type: 'button',
          class: ['app-select', { 'is-open': open.value, 'is-disabled': props.disabled }],
          disabled: props.disabled,
          role: 'combobox',
          'aria-haspopup': 'listbox',
          'aria-expanded': open.value ? 'true' : 'false',
          onClick: toggle
        }),
        [
          h('span', { class: 'app-select-label' }, label || '请选择'),
          h('span', { class: 'app-select-caretslot', 'aria-hidden': 'true' })
        ]
      )

      const panel = open.value
        ? h(
            Teleport,
            { to: 'body' },
            h(
              'div',
              {
                ref: panelRef,
                class: 'app-select-panel',
                style: panelStyle.value,
                role: 'listbox'
              },
              options.map((option, index) => {
                const active = sameValue(option.value, value)
                return h(
                  'button',
                  {
                    key: `${index}-${String(option.value)}`,
                    type: 'button',
                    class: ['app-select-option', { 'is-selected': active }],
                    disabled: option.disabled,
                    role: 'option',
                    'aria-selected': active ? 'true' : 'false',
                    onClick: (event: MouseEvent) => {
                      event.stopPropagation()
                      choose(option)
                    }
                  },
                  [
                    h('span', { class: 'app-select-option-label' }, option.label),
                    active ? h('span', { class: 'app-select-option-check', 'aria-hidden': 'true' }, '✓') : null
                  ]
                )
              })
            )
          )
        : null

      return [button, panel]
    }
  }
})
</script>

<style>
.app-select {
  display: inline-flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  box-sizing: border-box;
  min-width: 0;
  max-width: 100%;
  min-height: 28px;
  padding: 0 8px;
  border: 1px solid var(--border, #cbd5e1);
  border-radius: var(--radius-control);
  background: var(--color-surface, var(--panel, #fff));
  color: var(--text, var(--color-text, #1f2937));
  font: inherit;
  font-size: var(--font-size-sm, 13px);
  line-height: 1.2;
  text-align: left;
  cursor: pointer;
  -webkit-appearance: none;
  appearance: none;
  -webkit-tap-highlight-color: transparent;
  user-select: none;
}

.app-select:focus-visible {
  outline: none;
  border-color: var(--accent, var(--color-accent, #3b6ef6));
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent, #3b6ef6) 18%, transparent);
}

.app-select:disabled,
.app-select.is-disabled {
  opacity: 0.55;
  cursor: default;
}

.app-select-label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.app-select-caretslot {
  flex: none;
  width: 6px;
  height: 6px;
  margin-top: -2px;
  border-right: 1.5px solid currentColor;
  border-bottom: 1.5px solid currentColor;
  transform: rotate(45deg);
  opacity: 0.62;
}

.app-select.is-open .app-select-caretslot {
  margin-top: 3px;
  transform: rotate(-135deg);
}

.app-select-panel {
  position: fixed;
  z-index: 6000;
  box-sizing: border-box;
  padding: 4px;
  border: 1px solid var(--color-border, var(--border, #d7deea));
  border-radius: var(--radius-panel);
  background: var(--color-popover, var(--color-surface, var(--panel, #fff)));
  color: var(--color-text, var(--text, #1f2937));
  box-shadow: var(--shadow-lg, 0 12px 32px rgba(15, 23, 42, 0.18));
  overflow-x: hidden;
  overflow-y: auto;
  overscroll-behavior: contain;
  -webkit-overflow-scrolling: touch;
  color-scheme: light;
}

.app-select-option {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  width: 100%;
  min-height: 34px;
  padding: 5px 9px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: inherit;
  font: inherit;
  font-size: var(--font-size-sm, 13px);
  text-align: left;
  cursor: pointer;
  -webkit-appearance: none;
  appearance: none;
  -webkit-tap-highlight-color: transparent;
}

html.is-android .app-select-option {
  min-height: 40px;
  font-size: var(--font-size-md, 14px);
}

.app-select-option:hover,
.app-select-option:active {
  background: var(--row-hover, var(--color-surface-hover, #f1f5f9));
}

.app-select-option.is-selected {
  background: var(--accent-soft, var(--color-accent-soft, #e8efff));
  color: var(--accent, var(--color-accent, #3b6ef6));
  font-weight: var(--font-weight-semibold, 600);
}

.app-select-option:disabled {
  opacity: 0.45;
  cursor: default;
}

.app-select-option-label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.app-select-option-check {
  flex: none;
  font-size: 12px;
  line-height: 1;
}
</style>