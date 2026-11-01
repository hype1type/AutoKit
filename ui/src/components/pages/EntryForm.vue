<script setup lang="ts">
/**
 * 条目表单：按模板的块声明画输入框。
 *
 * 块类型（core 的 `BlockKind`，序列化成中文）：文字 / 长文本 / 数值 / 日期 /
 * 下拉 / 链接 / 图片 / 小标题 / 分隔线。
 * 值的形状由 core 决定（`block::as_text` / `as_texts` / `as_number` 读的就是它），
 * 这里只负责「显示成什么样」和「改完写回去」，不校验业务规则。
 */
import { computed, ref, watch } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'

import type { BlockDef, Entry } from '../../api/pages'
import { importMedia } from '../../api/pages'
import { imageBytes } from '../../api/image'
import { errorText } from '../../api/ipc'
import { useAppStore } from '../../stores/app'

const props = defineProps<{
  pageName: string
  entry: Entry
  blocks: BlockDef[]
  /** 模板里已经没有的键（数据还在，得让人看见而不是悄悄丢掉）。 */
  orphans: { entry: string; title: string; key: string }[]
}>()

const emit = defineEmits<{ (e: 'change'): void }>()

const app = useAppStore()
const thumbnails = ref<Record<string, string>>({})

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

function setText(key: string, text: string) {
  if (!props.entry.块) props.entry.块 = {}
  props.entry.块[key] = text
  emit('change')
}

function setNumber(key: string, text: string) {
  if (!props.entry.块) props.entry.块 = {}
  // 数值块存数字（core 的 as_number 两种都认，但存数字更干净）
  const trimmed = text.trim()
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
    app.setStatus(`已把图片拷进页面目录：${stored}`, 'ok')
  } catch (err) {
    app.fail(err, '选图失败')
  }
}

function removeImage(block: BlockDef, stored: string) {
  setImages(
    block.键,
    listOf(block.键).filter((item) => item !== stored)
  )
}

/** 缩略图：走 core 的 `thumb`（96px，缓存到磁盘），只有 image 块才取。 */
async function loadThumbs() {
  const paths: string[] = []
  for (const block of props.blocks) {
    if (block.类型 !== '图片') continue
    for (const stored of listOf(block.键)) paths.push(stored)
  }
  if (paths.length === 0) return
  const { resolveMedia } = await import('../../api/pages')
  for (const stored of paths) {
    if (thumbnails.value[stored]) continue
    try {
      const absolute = await resolveMedia(stored)
      const bytes = await imageBytes(absolute)
      thumbnails.value[stored] = URL.createObjectURL(new Blob([bytes]))
    } catch (err) {
      thumbnails.value[stored] = ''
      app.setStatus(`缩略图读取失败：${errorText(err)}`, 'error')
    }
  }
}

watch(() => [props.entry.id, props.blocks.length], () => void loadThumbs(), { immediate: true })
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
        >
          <label class="label">
            <span>{{ block.显示名 || block.键 }}</span>
            <span v-if="block.必填" class="req">*</span>
            <span v-if="block.单位" class="unit">{{ block.单位 }}</span>
          </label>

          <div v-if="block.类型 === '小标题'" class="sub-title">{{ textOf(block.键) || '（小标题）' }}</div>

          <select
            v-else-if="block.类型 === '下拉'"
            :value="textOf(block.键)"
            @change="setText(block.键, ($event.target as HTMLSelectElement).value)"
          >
            <option value="">（未选）</option>
            <option v-for="option in block.选项" :key="option" :value="option">{{ option }}</option>
          </select>

          <textarea
            v-else-if="block.类型 === '长文本'"
            class="tall"
            :value="textOf(block.键)"
            spellcheck="false"
            @input="setText(block.键, ($event.target as HTMLTextAreaElement).value)"
          />

          <input
            v-else-if="block.类型 === '数值'"
            type="number"
            :value="textOf(block.键)"
            @input="setNumber(block.键, ($event.target as HTMLInputElement).value)"
          />

          <input
            v-else-if="block.类型 === '日期'"
            type="date"
            :value="textOf(block.键)"
            @input="setText(block.键, ($event.target as HTMLInputElement).value)"
          />

          <div v-else-if="block.类型 === '图片'" class="images">
            <div v-for="stored in listOf(block.键)" :key="stored" class="thumb">
              <img v-if="thumbnails[stored]" :src="thumbnails[stored]" :alt="stored" />
              <div v-else class="thumb-empty hint">无预览</div>
              <button class="mini danger" title="从条目里去掉这张图（文件仍留在页面目录）" @click="removeImage(block, stored)">
                ×
              </button>
              <span class="thumb-name mono">{{ stored.split('/').pop() }}</span>
            </div>
            <button class="mini" @click="addImage(block)">＋ 选图</button>
          </div>

          <input
            v-else
            :value="textOf(block.键)"
            spellcheck="false"
            :placeholder="block.类型 === '链接' ? 'https://… 或本地路径' : ''"
            @input="setText(block.键, ($event.target as HTMLInputElement).value)"
          />

          <div v-if="block.说明" class="hint">{{ block.说明 }}</div>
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
}

.group h4 {
  margin: 0 0 6px;
  font-size: 12px;
  color: var(--muted);
  font-weight: 600;
  border-bottom: 1px solid var(--border);
  padding-bottom: 4px;
}

.fields {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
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
  font-size: 11px;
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

.sub-title {
  font-size: 13px;
  font-weight: 600;
  padding: 2px 0;
}

textarea.tall {
  min-height: 64px;
}

.images {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  align-items: flex-start;
}

.thumb {
  position: relative;
  width: 96px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: 4px;
  background: var(--sheet-bg);
}

.thumb img {
  width: 88px;
  height: 88px;
  object-fit: contain;
  background: #fff;
}

.thumb-empty {
  width: 88px;
  height: 88px;
  display: flex;
  align-items: center;
  justify-content: center;
}

.thumb-name {
  font-size: 9px;
  color: var(--muted);
  max-width: 88px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.thumb .mini {
  position: absolute;
  top: -6px;
  right: -6px;
  width: 18px;
  height: 18px;
  padding: 0;
  border-radius: 50%;
  background: var(--panel);
}

.mini {
  font-size: 11px;
  padding: 1px 8px;
}

.mini.danger {
  color: var(--danger);
  border-color: var(--card-duplicate);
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
