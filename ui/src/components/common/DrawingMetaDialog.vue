<script setup lang="ts">
import AppSelect from './AppSelect.vue'
/**
 * 图纸属性与修订记录（1.1 / 1.2）。
 *
 * 拓扑图窗口和原理图工作台共用这一张表：标题栏填什么、修订怎么记，只在这里改；
 * 保存走 `harness_save_drawing_meta`（不整束覆盖，避免和清单编辑互相踩）。
 */
import { computed, ref, watch } from 'vue'

import {
  emptyDrawingProps,
  emptyRevision,
  saveHarnessDrawingMeta,
  type DrawingProps,
  type HarnessDoc,
  type RevisionEntry
} from '../../api/harness'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  open: boolean
  harnessId: string
  code: string
  name: string
  drawings: string[]
  drawingProps?: DrawingProps
  revisions?: RevisionEntry[]
}>()

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'saved', doc: HarnessDoc): void
}>()

const SHEETS = ['A4', 'A3', 'A2', 'A1']
const SCALES = ['不按比例', '1:5', '1:10', '1:20', '1:50', '1:100']
const STATUSES = ['设计校核图（非生产）', '评审版', '拓扑示意（不按比例）', '生产版']

const form = ref<DrawingProps>(emptyDrawingProps())
const rows = ref<RevisionEntry[]>([])
const saving = ref(false)
const errorText = ref('')

function reset(): void {
  form.value = { ...emptyDrawingProps(), ...(props.drawingProps ?? {}) }
  if ((form.value.number ?? '') === '' && props.drawings.length > 0) form.value.number = props.drawings[0]
  if ((form.value.title ?? '') === '' && props.name !== '') form.value.title = props.name
  rows.value = (props.revisions ?? []).map((item) => ({ ...item }))
}

watch(
  () => props.open,
  (open) => {
    if (open) {
      reset()
      errorText.value = ''
    }
  },
  { immediate: true }
)

const title = computed(() => `${props.code || props.name || '线束'} · 图纸属性`)

function fillToday(): void {
  const now = new Date()
  const pad = (n: number) => String(n).padStart(2, '0')
  form.value.date = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
}

/** 新增一条修订：默认带当前版本和今天，少打两次字。 */
function addRevision(): void {
  const today = form.value.date || (() => {
    const now = new Date()
    const pad = (n: number) => String(n).padStart(2, '0')
    return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
  })()
  rows.value.push({ ...emptyRevision(), version: form.value.version || 'A', date: today, by: form.value.designer })
}

function removeRevision(index: number): void {
  rows.value.splice(index, 1)
}

async function save(): Promise<void> {
  if (saving.value) return
  saving.value = true
  errorText.value = ''
  try {
    const cleanRows = rows.value
      .map((item) => ({
        version: item.version.trim(),
        date: item.date.trim(),
        description: item.description.trim(),
        by: item.by.trim()
      }))
      .filter((item) => item.version || item.date || item.description || item.by)
    const doc = await saveHarnessDrawingMeta(props.harnessId, { ...form.value }, cleanRows)
    toastOk('图纸属性已保存')
    emit('saved', doc)
    emit('close')
  } catch (err) {
    errorText.value = String(err)
    toastError(err, '保存图纸属性')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <teleport to="body">
    <div v-if="open" class="dm-mask" @click.self="emit('close')">
      <div class="dm-dialog" role="dialog" aria-modal="true" :aria-label="title">
        <header class="dm-head">
          <div>
            <h2>{{ title }}</h2>
            <p>标题栏、图框与修订记录。所有图纸视图和导出共用这份属性。</p>
          </div>
          <button type="button" class="dm-x" title="关闭" @click="emit('close')">×</button>
        </header>

        <div class="dm-body">
          <section class="dm-sec">
            <h3>图纸属性</h3>
            <div class="dm-grid">
              <label>
                <span>图号</span>
                <input v-model="form.number" :placeholder="drawings[0] ?? '留空取线束图号'" />
              </label>
              <label>
                <span>图名</span>
                <input v-model="form.title" :placeholder="name || '留空取线束名称'" />
              </label>
              <label>
                <span>图幅</span>
                <AppSelect v-model="form.sheetSize">
                  <option v-for="item in SHEETS" :key="item" :value="item">{{ item }}</option>
                </AppSelect>
              </label>
              <label>
                <span>比例</span>
                <AppSelect v-model="form.scale">
                  <option v-for="item in SCALES" :key="item" :value="item">{{ item }}</option>
                </AppSelect>
              </label>
              <label>
                <span>单位</span>
                <AppSelect v-model="form.unit">
                  <option value="mm">mm</option>
                  <option value="cm">cm</option>
                  <option value="m">m</option>
                </AppSelect>
              </label>
              <label>
                <span>版本</span>
                <input v-model="form.version" placeholder="A" />
              </label>
              <label>
                <span>日期</span>
                <div class="dm-inline">
                  <input v-model="form.date" placeholder="YYYY-MM-DD（留空取当天）" />
                  <button type="button" class="dm-mini" @click="fillToday">今天</button>
                </div>
              </label>
              <label>
                <span>状态</span>
                <AppSelect v-model="form.status">
                  <option v-for="item in STATUSES" :key="item" :value="item">{{ item }}</option>
                </AppSelect>
              </label>
              <label>
                <span>设计</span>
                <input v-model="form.designer" placeholder="设计 / 制图人" />
              </label>
              <label>
                <span>审核</span>
                <input v-model="form.checker" placeholder="审核人" />
              </label>
              <label>
                <span>批准</span>
                <input v-model="form.approver" placeholder="批准人" />
              </label>
            </div>
          </section>

          <section class="dm-sec">
            <div class="dm-sec-head">
              <h3>修订记录</h3>
              <button type="button" class="dm-btn" @click="addRevision">＋ 加一条修订</button>
            </div>
            <p v-if="rows.length === 0" class="dm-empty">还没有修订记录。第一次发图后，每次改图在这里记一行。</p>
            <div v-else class="dm-revs">
              <div class="dm-rev dm-rev-head">
                <span>版本</span>
                <span>日期</span>
                <span>修订说明</span>
                <span>编制</span>
                <span />
              </div>
              <div v-for="(item, index) in rows" :key="index" class="dm-rev">
                <input v-model="item.version" placeholder="B" />
                <input v-model="item.date" placeholder="YYYY-MM-DD" />
                <input v-model="item.description" placeholder="改了什么" />
                <input v-model="item.by" placeholder="编制人" />
                <button type="button" class="dm-del" title="删掉这一行" @click="removeRevision(index)">×</button>
              </div>
            </div>
          </section>
          <p v-if="errorText !== ''" class="dm-err">{{ errorText }}</p>
        </div>

        <footer class="dm-foot">
          <button type="button" class="dm-btn" :disabled="saving" @click="emit('close')">取消</button>
          <button type="button" class="dm-btn primary" :disabled="saving" @click="save">
            {{ saving ? '保存中…' : '保存图纸属性' }}
          </button>
        </footer>
      </div>
    </div>
  </teleport>
</template>

<style scoped>
.dm-mask {
  position: fixed;
  inset: 0;
  z-index: 1200;
  background: var(--color-backdrop);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--space-8);
}
.dm-dialog {
  width: min(860px, 100%);
  max-height: min(86vh, 860px);
  display: flex;
  flex-direction: column;
  background: var(--panel, #fff);
  color: var(--text, #1f2430);
  border: 1px solid var(--border, #c8d0de);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-lg);
  overflow: hidden;
}
.dm-head {
  display: flex;
  justify-content: space-between;
  gap: var(--space-6);
  padding: 16px 20px 12px;
  border-bottom: 1px solid var(--border, #dde3ee);
}
.dm-head h2 {
  margin: 0;
  font-size: 15px;
}
.dm-head p {
  margin: var(--space-1) 0 0;
  font-size: var(--font-size-sm);
  color: var(--muted, #6b7280);
}
.dm-x {
  border: 0;
  background: transparent;
  color: var(--muted, #6b7280);
  font-size: 22px;
  line-height: 1;
  cursor: pointer;
}
.dm-body {
  padding: 14px 20px;
  overflow: auto;
  display: grid;
  gap: var(--space-6);
}
.dm-sec h3 {
  margin: 0 0 var(--space-4);
  font-size: var(--font-size-md);
}
.dm-sec-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: var(--space-3);
}
.dm-sec-head h3 {
  margin: 0;
}
.dm-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--space-4) var(--space-5);
}
.dm-grid label {
  display: grid;
  gap: var(--space-1);
  font-size: var(--font-size-sm);
  color: var(--muted, #6b7280);
  min-width: 0;
}
.dm-grid input,
.dm-grid .app-select,
.dm-rev input {
  width: 100%;
  min-width: 0;
  height: 30px;
  padding: 0 var(--space-3);
  border: 1px solid var(--border, #c8d0de);
  border-radius: var(--radius-control);
  background: var(--input-bg, #fff);
  color: inherit;
  font-size: var(--font-size-sm);
}
.dm-inline {
  display: flex;
  gap: var(--space-2);
}
.dm-inline input {
  flex: 1;
}
.dm-mini {
  flex: none;
  height: 30px;
  padding: 0 var(--space-3);
  border: 1px solid var(--border, #c8d0de);
  border-radius: var(--radius-control);
  background: var(--panel-soft, #f4f7fc);
  color: inherit;
  font-size: var(--font-size-sm);
  cursor: pointer;
}
.dm-revs {
  display: grid;
  gap: var(--space-2);
}
.dm-rev {
  display: grid;
  grid-template-columns: 64px 112px minmax(0, 1fr) 90px 28px;
  gap: var(--space-2);
  align-items: center;
}
.dm-rev-head {
  font-size: var(--font-size-xs);
  color: var(--muted, #6b7280);
  padding: 0 2px;
}
.dm-del {
  width: 26px;
  height: 26px;
  border: 1px solid var(--border, #c8d0de);
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--danger, #d93b30);
  cursor: pointer;
}
.dm-empty {
  margin: 0;
  padding: var(--space-5);
  border: 1px dashed var(--border, #c8d0de);
  border-radius: var(--radius-control);
  font-size: var(--font-size-sm);
  color: var(--muted, #6b7280);
}
.dm-err {
  margin: 0;
  color: var(--danger, #d93b30);
  font-size: var(--font-size-sm);
  white-space: pre-wrap;
}
.dm-foot {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-3);
  padding: 12px 20px;
  border-top: 1px solid var(--border, #dde3ee);
}
.dm-btn {
  height: 32px;
  padding: 0 14px;
  border: 1px solid var(--border, #c8d0de);
  border-radius: var(--radius-control);
  background: var(--panel, #fff);
  color: inherit;
  font-size: var(--font-size-sm);
  cursor: pointer;
}
.dm-btn.primary {
  background: var(--accent, #3b58a5);
  border-color: var(--accent, #3b58a5);
  color: var(--color-text-on-accent);
}
.dm-btn:disabled {
  opacity: 0.55;
  cursor: default;
}
@media (max-width: 720px) {
  .dm-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
</style>