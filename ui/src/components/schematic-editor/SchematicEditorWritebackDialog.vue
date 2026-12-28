<script setup lang="ts">
/** 回写预览确认页：显示新增 / 修改 / 删除的器件与逻辑导线、警告和错误。 */
import { computed } from 'vue'
import type { WritebackPreview } from '../../api/schematicEditor'

const props = defineProps<{
  open: boolean
  preview: WritebackPreview | null
  pageName: string
  harnessLabel: string
  busy?: boolean
}>()

const emit = defineEmits<{
  close: []
  confirm: []
}>()

const hasErrors = computed(() => (props.preview?.errors.length ?? 0) > 0)
const actionable = computed(
  () =>
    props.preview?.devices.some((item) => item.action !== 'unchanged') ||
    props.preview?.wires.some((item) => item.action !== 'unchanged') ||
    false
)

function actionLabel(action: string): string {
  return (
    {
      create: '新增',
      update: '更新',
      unchanged: '不变',
      delete: '删除'
    }[action] ?? action
  )
}
</script>

<template>
  <div v-if="open" class="wb-mask" @click.self="emit('close')">
    <div class="wb-dialog" role="dialog" aria-modal="true" aria-label="回写预览">
      <header class="wb-head">
        <div>
          <b>回写预览</b>
          <p>{{ pageName }} → {{ harnessLabel || '项目级器件 / 逻辑导线' }}</p>
        </div>
        <button type="button" class="wb-close" title="关闭" @click="emit('close')">×</button>
      </header>

      <div class="wb-body">
        <p v-if="!preview" class="wb-empty">正在计算差异…</p>
        <template v-else>
          <section v-if="preview.errors.length" class="wb-section errors">
            <h4>阻止回写的错误（{{ preview.errors.length }}）</h4>
            <ul>
              <li v-for="(item, index) in preview.errors" :key="index">{{ item }}</li>
            </ul>
          </section>
          <section v-if="preview.warnings.length" class="wb-section warns">
            <h4>提示（{{ preview.warnings.length }}）</h4>
            <ul>
              <li v-for="(item, index) in preview.warnings" :key="index">{{ item }}</li>
            </ul>
          </section>

          <section class="wb-section">
            <h4>器件（{{ preview.devices.length }}）</h4>
            <div v-if="preview.devices.length" class="wb-table-wrap">
              <table class="wb-table">
                <thead>
                  <tr><th>动作</th><th>位号</th><th>名称</th><th>器件 id</th><th>说明</th></tr>
                </thead>
                <tbody>
                  <tr v-for="item in preview.devices" :key="item.nodeId">
                    <td><span class="tag" :class="item.action">{{ actionLabel(item.action) }}</span></td>
                    <td>{{ item.ref }}</td>
                    <td>{{ item.name }}</td>
                    <td>{{ item.deviceId || '—' }}</td>
                    <td>{{ item.detail }}</td>
                  </tr>
                </tbody>
              </table>
            </div>
            <p v-else class="wb-empty">没有需要回写的器件。</p>
          </section>

          <section class="wb-section">
            <h4>显式逻辑导线（{{ preview.wires.length }}）</h4>
            <div v-if="preview.wires.length" class="wb-table-wrap">
              <table class="wb-table">
                <thead>
                  <tr><th>动作</th><th>编号</th><th>网络</th><th>起点</th><th>终点</th><th>说明</th></tr>
                </thead>
                <tbody>
                  <tr v-for="item in preview.wires" :key="item.key + item.action">
                    <td><span class="tag" :class="item.action">{{ actionLabel(item.action) }}</span></td>
                    <td>{{ item.code || item.logicalWireId || '—' }}</td>
                    <td>{{ item.net || '—' }}</td>
                    <td>{{ item.fromDevice }}.{{ item.fromPort }}</td>
                    <td>{{ item.toDevice }}.{{ item.toPort }}</td>
                    <td>{{ item.detail }}</td>
                  </tr>
                </tbody>
              </table>
            </div>
            <p v-else class="wb-empty">没有需要回写的逻辑导线。</p>
          </section>
        </template>
      </div>

      <footer class="wb-foot">
        <p v-if="!hasErrors && preview && !actionable" class="wb-note">数据与现有记录一致，提交只会刷新图纸绑定。</p>
        <p v-else-if="hasErrors" class="wb-note bad">请先修正错误再回写。</p>
        <p v-else class="wb-note">确认后将在一个事务中写入器件与逻辑导线；已有绑定会复用，失败整体回滚。</p>
        <div class="wb-actions">
          <button type="button" class="btn" :disabled="busy" @click="emit('close')">取消</button>
          <button
            type="button"
            class="btn primary"
            :disabled="busy || hasErrors || !preview"
            @click="emit('confirm')"
          >{{ busy ? '回写中…' : '确认回写' }}</button>
        </div>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.wb-mask {
  position: fixed;
  inset: 0;
  z-index: 4100;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 18px;
  background: rgba(15, 23, 42, 0.34);
}
.wb-dialog {
  display: flex;
  flex-direction: column;
  width: min(920px, 100%);
  max-height: min(86vh, 760px);
  border: 1px solid var(--border, #d6dce6);
  border-radius: 14px;
  background: #fff;
  box-shadow: 0 18px 50px rgba(15, 23, 42, 0.22);
  overflow: hidden;
}
.wb-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 14px 16px 10px;
  border-bottom: 1px solid var(--border, #e5e7eb);
}
.wb-head b {
  font-size: 15px;
}
.wb-head p {
  margin: 3px 0 0;
  font-size: 12px;
  color: var(--muted, #6b7280);
}
.wb-close {
  width: 28px;
  height: 28px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--muted, #6b7280);
  font-size: 20px;
  cursor: pointer;
}
.wb-body {
  flex: 1 1 auto;
  min-height: 0;
  padding: 12px 16px;
  overflow-y: auto;
}
.wb-section {
  margin-bottom: 14px;
}
.wb-section h4 {
  margin: 0 0 6px;
  font-size: 12.5px;
}
.wb-section ul {
  margin: 0;
  padding: 8px 10px 8px 24px;
  border-radius: 8px;
  font-size: 12px;
  line-height: 1.55;
}
.wb-section.errors ul {
  background: #fef2f2;
  color: #b91c1c;
}
.wb-section.warns ul {
  background: #fff9ed;
  color: #9a5b03;
}
.wb-table-wrap {
  border: 1px solid var(--border, #e1e6ee);
  border-radius: 8px;
  overflow-x: auto;
}
.wb-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 11.5px;
}
.wb-table th,
.wb-table td {
  padding: 6px 8px;
  border-bottom: 1px solid #eef1f5;
  text-align: left;
  white-space: nowrap;
}
.wb-table th {
  background: #f7f9fc;
  color: var(--muted, #6b7280);
  font-weight: 600;
}
.wb-table tr:last-child td {
  border-bottom: 0;
}
.tag {
  display: inline-block;
  padding: 1px 6px;
  border-radius: 5px;
  font-size: 10.5px;
  background: #eef2f7;
  color: #475569;
}
.tag.create {
  background: #e9f8ef;
  color: #1f7a45;
}
.tag.update {
  background: #eef4fb;
  color: #2c5f99;
}
.tag.delete {
  background: #fef2f2;
  color: #b91c1c;
}
.wb-empty {
  margin: 0;
  font-size: 12px;
  color: var(--muted, #6b7280);
}
.wb-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 16px 13px;
  border-top: 1px solid var(--border, #e5e7eb);
  background: #fafbfd;
}
.wb-note {
  margin: 0;
  font-size: 11.5px;
  line-height: 1.45;
  color: var(--muted, #6b7280);
}
.wb-note.bad {
  color: #b91c1c;
}
.wb-actions {
  display: flex;
  gap: 8px;
  flex: 0 0 auto;
}
.btn {
  height: 32px;
  padding: 0 14px;
  border: 1px solid var(--border, #d6dce6);
  border-radius: 7px;
  background: #fff;
  color: var(--text, #1f2937);
  font: inherit;
  font-size: 12.5px;
  cursor: pointer;
}
.btn.primary {
  border-color: var(--accent, #3b6ea5);
  background: var(--accent, #3b6ea5);
  color: #fff;
}
.btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
@media (max-width: 640px) {
  .wb-foot {
    flex-direction: column;
    align-items: stretch;
  }
  .wb-actions {
    justify-content: flex-end;
  }
}
</style>