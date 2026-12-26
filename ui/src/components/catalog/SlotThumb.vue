<script setup lang="ts">
/**
 * 方案 B 画布下面的一张缩略图卡（标准件 / 技术条件 / 规格各一张）。
 *
 * 只负责「这一格挂了图没有、缩略图长什么样」：点它切到那张图画布，状态和选中
 * 由 `SlotPanel` 定（当前看的是哪一槽）。缩略图走 `imageBytes` → blob URL，
 * 换图和卸载时都要还回去（见 `ui/blobUrl.ts`）。
 */
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { Picture } from '@element-plus/icons-vue'

import { imageBytes, type SlotInfo } from '../../api/image'
import { makeBlobUrl, releaseBlobUrl } from '../../ui/blobUrl'

const props = defineProps<{
  slot: SlotInfo | null
  /** 槽位还没读到时用这个名字（标准件 / 技术条件 / 规格）。 */
  fallbackName: string
  active: boolean
  /** 每次重新读盘都加一：路径没变、文件被覆盖时靠它让缩略图重新解码。 */
  revision: number
}>()

const emit = defineEmits<{ (e: 'pick'): void }>()

const url = ref('')
let token = 0

const name = computed(() => props.slot?.slot ?? props.fallbackName)
const has = computed(() => Boolean(props.slot?.path))

function clear() {
  releaseBlobUrl(url.value)
  url.value = ''
}

async function load() {
  const path = props.slot?.path ?? ''
  const mine = ++token
  clear()
  if (!path) return
  try {
    const bytes = await imageBytes(path)
    if (mine !== token) return
    url.value = makeBlobUrl(bytes)
  } catch {
    /* 缩略图读不到就留空态；画布那边会报具体错误 */
  }
}

watch(
  () => [props.slot?.path, props.revision],
  () => void load(),
  { immediate: true }
)

onBeforeUnmount(() => {
  token += 1
  clear()
})
</script>

<template>
  <div
    class="thumb"
    :class="{ on: active, missing: !has }"
    :title="`${name} · ${has ? '已挂图' : '缺图'}`"
    @click="emit('pick')"
  >
    <div class="t-canvas">
      <img v-if="url" class="t-img" :src="url" :alt="name" />
      <el-icon v-else class="t-ico"><Picture /></el-icon>
    </div>
    <div class="t-txt">
      <b>{{ name }}</b>
      <span class="st-txt" :class="has ? 'ok' : 'miss'">
        <i class="dot" :class="{ on: has }" />{{ has ? '已挂' : '缺图' }}
      </span>
    </div>
  </div>
</template>

<style scoped>
.thumb {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  cursor: pointer;
  transition:
    border-color var(--transition-fast),
    box-shadow var(--transition-fast);
}

.thumb:hover {
  border-color: var(--color-border-strong);
}

.thumb.on {
  border-color: var(--color-accent);
  box-shadow: 0 0 0 2px var(--color-accent-border);
}

.t-canvas {
  width: 66px;
  height: 46px;
  flex: none;
  border-radius: var(--radius-control);
  overflow: hidden;
  background: var(--color-surface-muted);
  display: grid;
  place-items: center;
  color: var(--color-text-faint);
}

.thumb.missing .t-canvas {
  background: transparent;
  border: 1px dashed var(--color-border-strong);
}

.t-img {
  width: 100%;
  height: 100%;
  object-fit: contain;
  display: block;
}

.t-ico {
  font-size: var(--font-size-xl);
}

.t-txt {
  display: flex;
  flex-direction: column;
  gap: 2px;
  line-height: 1.3;
  min-width: 0;
}

.t-txt b {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-secondary);
  white-space: nowrap;
}

.st-txt {
  font-size: var(--font-size-xs);
  display: inline-flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
  font-weight: var(--font-weight-medium);
}

.st-txt.ok {
  color: var(--color-success);
}

.st-txt.miss {
  color: var(--color-warning);
}

.dot {
  display: inline-block;
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--color-border);
  flex: none;
}

.dot.on {
  background: var(--color-success);
}
</style>