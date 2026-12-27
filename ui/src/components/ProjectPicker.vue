<script setup lang="ts">
/**
 * 标题栏里的项目切换器 —— **电气模块的总开关**。
 *
 * 电气数据（线束 / 器件 / 电源分配）都挂在项目下、项目之间物理隔离，
 * 所以「现在打开的是哪一套数据」必须一直在眼前。放标题栏而不是侧栏：
 * 侧栏是导航（去哪一页），这里是上下文（在看谁的库），两者混在一起会互相挤。
 *
 * 这一个下拉同时管完项目的四件事（列 / 建 / 改名 / 删），不另开管理页：
 * 项目通常就两三个，为它做一整页会把「线束清单」的位置让出去。
 *
 * 三个细节是刻意的：
 *
 * 1. **无项目时按钮写「选择项目」，点开只有「新建项目」**。没有项目就进不到
 *    任何一张电气表，这一点要在入口就说清，而不是让人点进去看空表格。
 * 2. **派生是一个勾选项，不是另一个按钮**：它是「建项目」的一种方式
 *    （复制一份给别人改），做成并列按钮会让人以为派生出来的项目会跟源项目同步。
 * 3. **切项目要过离开守卫**（`app.pickProject` 里问）：草稿没存时切过去，
 *    等于把 A 项目的改动丢掉再换成 B 的数据。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'

const props = withDefaults(
  defineProps<{
    /** `titlebar`：Windows 顶栏；`status`：Android 底部状态栏左侧的紧凑入口。 */
    variant?: 'titlebar' | 'status'
  }>(),
  { variant: 'titlebar' }
)

const app = useAppStore()
const PANEL_WIDTH = 292

/** 下拉展开没。 */
const open = ref(false)
/** 面板左上角（`fixed`，按按钮的位置算）。 */
const at = ref({ left: 0, top: 0 })
/** 面板本体：状态栏入口要把面板摆在按钮上方，得先量到实际高度。 */
const panelEl = ref<HTMLElement | null>(null)
/** `list` 看清单，`new` / `edit` 是内嵌表单。 */
const mode = ref<'list' | 'new' | 'edit'>('list')
const busy = ref(false)
const editing = ref('')

const form = ref({ code: '', name: '', note: '', fromCurrent: false })

const label = computed(() =>
  app.project ? `${app.project.code} · ${app.project.name}` : '选择项目'
)

/** 按触发按钮当前的位置摆面板；窗口缩放时也重新摆，避免面板悬在半空。 */
function place() {
  const el = document.getElementById('pp-button')
  const rect = el?.getBoundingClientRect()
  if (!rect) return
  const panelH = panelEl.value?.offsetHeight ?? 0
  const gap = 4
  const margin = 8
  const maxLeft = Math.max(margin, window.innerWidth - PANEL_WIDTH - margin)
  let top = rect.bottom + gap
  if (props.variant === 'status' || (panelH > 0 && top + panelH > window.innerHeight - margin)) {
    top = rect.top - panelH - gap
  }
  const maxTop = Math.max(margin, window.innerHeight - Math.max(panelH, 60) - margin)
  at.value = {
    left: Math.min(Math.max(margin, rect.left), maxLeft),
    top: Math.min(Math.max(margin, top), maxTop)
  }
}

function toggle() {
  if (open.value) {
    open.value = false
    return
  }
  mode.value = 'list'
  open.value = true
}

watch([open, mode], async ([isOpen]) => {
  if (!isOpen) return
  await nextTick()
  place()
})

onMounted(() => window.addEventListener('resize', place))
onBeforeUnmount(() => window.removeEventListener('resize', place))

function close() {
  open.value = false
  mode.value = 'list'
}

async function pick(id: string) {
  if (busy.value) return
  const done = await app.pickProject(id)
  if (done) close()
}

function startNew() {
  if (busy.value) return
  editing.value = ''
  form.value = { code: '', name: '', note: '', fromCurrent: false }
  mode.value = 'new'
  void nextTick(() => document.getElementById('pp-code')?.focus())
}

function startEdit(id: string) {
  if (busy.value) return
  const row = app.projects.find((item) => item.id === id)
  if (!row) return
  editing.value = id
  form.value = { code: row.code, name: row.name, note: row.note, fromCurrent: false }
  mode.value = 'edit'
  void nextTick(() => document.getElementById('pp-code')?.focus())
}

async function submit() {
  if (busy.value) return
  busy.value = true
  try {
    const code = form.value.code.trim()
    const name = form.value.name.trim()
    const note = form.value.note.trim()
    if (mode.value === 'edit') {
      const row = app.projects.find((item) => item.id === editing.value)
      if (row) {
        // 只改这三个字段：统计字段是后端现算的，传回去也没人看
        await app.saveProject({
          ...row,
          code,
          name,
          note
        })
        toastOk('项目信息已保存')
      }
    } else {
      const from = form.value.fromCurrent ? app.projectId : ''
      const created = await app.createProject(code, name, note, from)
      if (created) toastOk(from ? `已从当前项目派生 ${created.code}` : `已建立 ${created.code}`)
    }
    close()
  } catch (err) {
    toastError(err, mode.value === 'edit' ? '保存项目失败' : '新建项目失败')
  } finally {
    busy.value = false
  }
}

async function remove(id: string) {
  if (busy.value) return
  const row = app.projects.find((item) => item.id === id)
  if (!row) return
  const ok = await confirmAction(
    `删除项目「${row.code} · ${row.name}」？\n整个项目目录（${row.harnesses} 条线束、${row.devices} 个器件、电源分配）会挪进 harness/.trash/，不真删。`,
    { title: '删除项目', danger: true, confirmText: '删除项目' }
  )
  if (!ok) return
  busy.value = true
  try {
    const deleted = await app.deleteProject(id)
    if (!deleted) return
    toastOk(`已删除 ${row.code}`)
    close()
  } catch (err) {
    toastError(err, '删除项目失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="pp">
    <button
      id="pp-button"
      class="pp-btn"
      :class="{ empty: !app.project, 'pp-btn-status': variant === 'status' }"
      :title="app.project ? '切换项目（电气数据按项目隔离）' : '还没有项目：点这里建一个'"
      @click.stop="toggle"
    >
      <span class="pico">项</span>
      <span class="ptext">{{ label }}</span>
      <span class="caret">▾</span>
    </button>

    <teleport to="body">
      <div v-if="open" class="pp-mask" @click="close" @contextmenu.prevent="close" />
      <div v-if="open" ref="panelEl" class="pp-panel" :style="{ left: `${at.left}px`, top: `${at.top}px` }">
        <template v-if="mode === 'list'">
          <div class="pp-head">电气数据按项目隔离：换项目就是换一整套数据</div>

          <ul v-if="app.projects.length" class="pp-list">
            <li
              v-for="row in app.projects"
              :key="row.id"
              :class="{ on: row.id === app.projectId }"
              @click="pick(row.id)"
            >
              <span class="code">{{ row.code }}</span>
              <span class="name">{{ row.name || '（没有名称）' }}</span>
              <span class="meta">{{ row.harnesses }} 束 · {{ row.devices }} 器件</span>
              <span class="acts" @click.stop>
                <button class="mini" :disabled="busy" title="改代号 / 名称" @click="startEdit(row.id)">改名</button>
                <button class="mini danger" :disabled="busy" title="删除（进回收站）" @click="remove(row.id)">删除</button>
              </span>
            </li>
          </ul>
          <div v-else class="pp-empty">
            还没有项目。电气数据都挂在项目下 —— 先建一个，才会出现线束清单、器件与电源分配。
          </div>

          <div class="pp-foot">
            <button class="wide" :disabled="busy" @click="startNew">＋ 新建项目</button>
          </div>
          <div v-if="app.projectProblems.length" class="pp-warn">
            {{ app.projectProblems[0] }}
          </div>
        </template>

        <template v-else>
          <div class="pp-head">
            {{ mode === 'edit' ? '改项目信息（内部 id 不变）' : '新建项目' }}
          </div>
          <div class="pp-form">
            <label>
              <span>代号</span>
              <el-input id="pp-code" v-model="form.code" size="small" placeholder="P01" />
            </label>
            <label>
              <span>名称</span>
              <el-input
                v-model="form.name"
                size="small"
                placeholder="XX 车型 · 门线束"
                @keyup.enter="submit"
              />
            </label>
            <label>
              <span>备注</span>
              <el-input v-model="form.note" size="small" placeholder="可不填" @keyup.enter="submit" />
            </label>
            <label v-if="mode === 'new'" class="check">
              <el-checkbox v-model="form.fromCurrent" :disabled="!app.project" size="small">
                从当前项目派生（复制一份，之后各改各的）
              </el-checkbox>
            </label>
          </div>
          <div class="pp-foot row">
            <button class="ghost" :disabled="busy" @click="mode = 'list'">取消</button>
            <button class="primary" :disabled="busy" @click="submit">
              {{ mode === 'edit' ? '保存' : form.fromCurrent ? '派生' : '建立' }}
            </button>
          </div>
        </template>
      </div>
    </teleport>
  </div>
</template>

<style scoped>
.pp {
  position: relative;
  flex: none;
}

.pp-btn {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  width: 286px;
  max-width: 38vw;
  height: 27px;
  padding: 0 9px;
  border: 1px solid var(--color-sidebar-sep);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-sidebar-fg);
  font-size: var(--font-size-sm);
  cursor: pointer;
  transition: border-color var(--transition-fast), background-color var(--transition-fast), color var(--transition-fast);
}

.pp-btn:hover {
  border-color: var(--color-shell-border);
  background: var(--color-surface-hover);
  color: var(--color-sidebar-active-fg);
}

.pp-btn:focus-visible,
.mini:focus-visible,
.wide:focus-visible,
.primary:focus-visible,
.ghost:focus-visible {
  outline: 2px solid color-mix(in srgb, var(--color-accent) 38%, transparent);
  outline-offset: 1px;
}

.pp-btn.empty {
  color: var(--color-text-faint);
  border-style: dashed;
}

.pico {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 16px;
  height: 16px;
  border-radius: var(--radius-control);
  background: var(--color-sidebar-active-bg);
  color: var(--color-sidebar-mark);
  font-size: var(--font-size-2xs);
  flex: none;
}

.ptext {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  text-align: left;
}

.caret {
  flex: none;
  font-size: var(--font-size-2xs);
  color: var(--color-text-faint);
}

/* Android 底部状态栏入口：与顶部那枚 27px 按钮同一套内容，只是压成紧凑胶囊。 */
.pp-btn-status {
  width: auto;
  max-width: 210px;
  height: 24px;
  padding: 0 6px 0 4px;
  gap: 5px;
  border-color: color-mix(in srgb, var(--color-accent) 28%, transparent);
  border-radius: var(--radius-control);
  background: color-mix(in srgb, var(--color-accent) 10%, var(--color-statusbar-bg));
}

.pp-btn-status .pico {
  width: 14px;
  height: 14px;
  border-radius: var(--radius-micro);
  background: color-mix(in srgb, var(--color-accent) 16%, transparent);
  color: var(--color-accent-deep);
  font-size: 8px;
}

.pp-btn-status .ptext {
  flex: 0 1 auto;
  font-size: 11px;
  font-weight: 650;
  color: var(--color-text);
}

.pp-btn-status .caret {
  font-size: 9px;
  color: var(--color-accent);
}

.pp-mask {
  position: fixed;
  inset: 0;
  z-index: 3800;
}

.pp-panel {
  position: fixed;
  z-index: 3801;
  width: 292px;
  padding: var(--space-3);
  background: var(--color-popover);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-overlay);
  font-size: var(--font-size-sm);
}

.pp-head {
  padding: 2px 6px 6px;
  color: var(--color-text-faint);
  font-size: var(--font-size-xs);
  line-height: 1.5;
}

.pp-list {
  margin: 0;
  padding: 0;
  list-style: none;
  max-height: 260px;
  overflow: auto;
}

.pp-list li {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  grid-template-areas:
    'code name'
    'meta acts';
  align-items: center;
  column-gap: var(--space-3);
  row-gap: 3px;
  min-height: 48px;
  padding: 7px 8px;
  border-radius: var(--radius-sm);
  cursor: pointer;
}

.pp-list li:hover {
  background: var(--color-accent-soft);
}

.pp-list li.on {
  background: var(--color-sidebar-active-bg);
}

.pp-list .code {
  grid-area: code;
  font-weight: var(--font-weight-semibold);
  font-variant-numeric: tabular-nums;
}

.pp-list .name {
  grid-area: name;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.pp-list .meta {
  grid-area: meta;
  color: var(--color-text-faint);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

/* 改名 / 删除常驻在第二行右侧：悬停只换底色，行高和列宽都不动，避免按钮躲猫猫 */
.pp-list .acts {
  grid-area: acts;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-1);
}

.mini {
  padding: 0 var(--space-2);
  height: 20px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-xs);
  background: var(--color-surface);
  color: var(--color-text);
  font-size: var(--font-size-xs);
  cursor: pointer;
  transition: border-color var(--transition-fast), color var(--transition-fast);
}

.mini:hover {
  border-color: var(--color-border-strong);
}

.mini.danger {
  color: var(--color-danger);
}

.mini.danger:hover {
  border-color: var(--color-danger);
}

.mini:disabled,
.wide:disabled,
.ghost:disabled {
  opacity: 0.5;
  cursor: default;
}

.pp-empty {
  padding: var(--space-4) var(--space-2);
  color: var(--color-text-faint);
  line-height: 1.6;
}

.pp-foot {
  padding-top: var(--space-3);
  margin-top: var(--space-2);
  border-top: 1px solid var(--color-border);
}

.pp-foot.row {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
}

.wide {
  width: 100%;
  height: 26px;
  border: 1px dashed var(--color-border);
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--color-text);
  font-size: var(--font-size-sm);
  cursor: pointer;
  transition: border-color var(--transition-fast), color var(--transition-fast);
}

.wide:hover {
  border-color: var(--color-accent);
  color: var(--color-accent-deep);
}

.primary {
  height: 26px;
  padding: 0 14px;
  border: none;
  border-radius: var(--radius-sm);
  background: var(--color-accent);
  color: var(--color-text-on-accent);
  font-size: var(--font-size-sm);
  cursor: pointer;
  transition: background-color var(--transition-fast);
}

.primary:hover:not(:disabled) {
  background: var(--color-accent-deep);
}

.primary:disabled {
  opacity: 0.6;
  cursor: default;
}

.ghost {
  height: 26px;
  padding: 0 var(--space-5);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--color-text);
  font-size: var(--font-size-sm);
  cursor: pointer;
  transition: border-color var(--transition-fast), background-color var(--transition-fast);
}

.ghost:hover {
  background: var(--color-surface-muted);
  border-color: var(--color-border-strong);
}

.pp-form {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: 2px 2px 0;
}

.pp-form label {
  display: grid;
  grid-template-columns: 34px 1fr;
  align-items: center;
  gap: var(--space-2);
  color: var(--color-text-faint);
  font-size: var(--font-size-xs);
}

.pp-form label.check {
  display: block;
  padding-left: 2px;
}

.pp-warn {
  margin-top: var(--space-2);
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-micro);
  background: var(--color-danger-soft);
  color: var(--color-danger);
  font-size: var(--font-size-xs);
  line-height: 1.5;
}
</style>
