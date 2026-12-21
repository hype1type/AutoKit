<script setup lang="ts">
/** 画板右键菜单：Teleport 到 body，点外面 / Esc 关闭。 */
import { computed, onBeforeUnmount, watch } from 'vue'

import { clampMenuPosition, type BoardMenuItem } from '../../ui/boardMenu'

const MENU_W = 172
const MENU_H = 34

const props = defineProps<{
  open: boolean
  x: number
  y: number
  items: BoardMenuItem[]
}>()
const emit = defineEmits<{
  (e: 'pick', id: string): void
  (e: 'close'): void
}>()

const pos = computed(() =>
  clampMenuPosition(
    props.x,
    props.y,
    MENU_W,
    Math.max(MENU_H, props.items.length * 29 + 10),
    window.innerWidth,
    window.innerHeight
  )
)

function onGlobalPointerDown(event: PointerEvent): void {
  const target = event.target as HTMLElement | null
  if (target?.closest?.('.board-context-menu')) return
  emit('close')
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape') emit('close')
}

function attach(): void {
  window.addEventListener('pointerdown', onGlobalPointerDown, true)
  window.addEventListener('keydown', onKeydown, true)
  window.addEventListener('resize', close)
}

function close(): void {
  emit('close')
}

function detach(): void {
  window.removeEventListener('pointerdown', onGlobalPointerDown, true)
  window.removeEventListener('keydown', onKeydown, true)
  window.removeEventListener('resize', close)
}

watch(
  () => props.open,
  (open) => {
    if (open) attach()
    else detach()
  },
  { immediate: true }
)

onBeforeUnmount(detach)
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="board-context-menu"
      role="menu"
      :style="{ left: `${pos.x}px`, top: `${pos.y}px`, width: `${MENU_W}px` }"
      @contextmenu.prevent
    >
      <template v-for="item in items" :key="item.id">
        <span v-if="item.separator" class="menu-sep" />
        <button
          v-else
          type="button"
          class="menu-item"
          :class="{ danger: item.danger }"
          :disabled="item.disabled"
          role="menuitem"
          @click="emit('pick', item.id)"
        >
          <span>{{ item.label }}</span>
          <kbd v-if="item.shortcut">{{ item.shortcut }}</kbd>
        </button>
      </template>
    </div>
  </Teleport>
</template>

<style scoped>
.board-context-menu {
  position: fixed;
  z-index: 4000;
  padding: 4px;
  border: 1px solid var(--border, #d0d7e2);
  border-radius: 8px;
  background: var(--panel, #fff);
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.22);
  color: var(--text, #1c2430);
  font-size: 11px;
  user-select: none;
}
.menu-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  width: 100%;
  height: 27px;
  padding: 0 8px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: inherit;
  font-size: 11px;
  font-family: inherit;
  text-align: left;
  cursor: pointer;
}
.menu-item:hover:not(:disabled) {
  background: color-mix(in srgb, var(--accent, #4a69bd) 13%, transparent);
}
.menu-item.danger:not(:disabled) {
  color: #c0392b;
}
.menu-item:disabled {
  opacity: 0.45;
  cursor: default;
}
.menu-item kbd {
  color: var(--muted, #7a8599);
  font-size: 9px;
  font-family: var(--font-mono, monospace);
}
.menu-sep {
  display: block;
  height: 1px;
  margin: 4px 3px;
  background: var(--border, #d0d7e2);
}
</style>