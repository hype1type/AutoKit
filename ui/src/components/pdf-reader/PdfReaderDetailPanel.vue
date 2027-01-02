<script setup lang="ts">
/**
 * 读图右栏：只读信息展示（分类 / 文本 / 端子代号解析 / 出现位置）。
 * 出现位置切换只发事件，跳转由父组件调用高清层完成。
 */
import type { PdfReaderPage } from '../../api/pdf'
import type { ReaderGroup, ReaderOccurrence } from '../../ui/pdfReader'
import { coordText, ruleWireText } from '../../ui/pdfReaderDisplay'

defineProps<{
  page: PdfReaderPage | null
  selectedGroup: ReaderGroup | null
  categoryName: string
  selectedOccurrences: ReaderOccurrence[]
  occIndex: number
  activeOccurrence: ReaderOccurrence | null
  compact?: boolean
}>()

const emit = defineEmits<{
  (e: 'step-occurrence', delta: number): void
  (e: 'jump-occurrence', index: number): void
  (e: 'close'): void
}>()
</script>

<template>
  <aside class="rd-right" :class="{ 'is-drawer': compact }">
    <div class="rd-right-head">
      <strong>信息展示</strong>
      <span v-if="page" class="rd-right-sub">第 {{ page.index + 1 }} 页 · 只读</span>
      <button
        v-if="compact"
        type="button"
        class="rd-panel-close"
        title="收起信息"
        aria-label="收起信息"
        @click="emit('close')"
      >
        ×
      </button>
    </div>

    <div v-if="!page" class="rd-side-empty">选择左侧条目后在这里查看详情</div>
    <div v-else-if="!selectedGroup" class="rd-side-empty">
      点击左侧分类里的文字，跳转到图纸位置并高亮框选。
    </div>
    <div v-else class="rd-detail">
      <div class="detail-card">
        <div class="detail-cat">{{ categoryName || '未分类' }}</div>
        <div class="detail-text">{{ selectedGroup.text }}</div>
        <div class="detail-count">
          共 {{ selectedOccurrences.length }} 处出现
        </div>
      </div>

      <div v-if="selectedGroup.terminal" class="detail-card term-card">
        <div class="card-title">端子代号解析</div>
        <div class="term-row">
          <span class="term-kv">
            <small>匹配方式</small>
            <strong>
              {{ selectedGroup.terminal.mode === 'prefix' ? '前缀匹配' : '全匹配' }}
            </strong>
          </span>
          <span class="term-kv">
            <small>命中依据</small>
            <strong>{{ selectedGroup.terminal.how === 'code' ? '正名' : '别名' }}</strong>
          </span>
        </div>
        <div v-if="selectedGroup.terminal.mode === 'prefix'" class="prefix-explain">
          按 <b>{{ selectedGroup.terminal.prefix }}</b> 匹配，后面
          <b>{{ selectedGroup.terminal.serial }}</b> 视为流水号
        </div>
        <dl class="term-dl">
          <div>
            <dt>端子代号</dt>
            <dd>{{ selectedGroup.terminal.rule.code }}</dd>
          </div>
          <div>
            <dt>功能名称</dt>
            <dd>{{ selectedGroup.terminal.rule.desc || '—' }}</dd>
          </div>
          <div>
            <dt>出处分组</dt>
            <dd>{{ selectedGroup.terminal.rule.standard || '—' }}</dd>
          </div>
          <div v-if="selectedGroup.terminal.rule.kind">
            <dt>类型</dt>
            <dd>{{ selectedGroup.terminal.rule.kind }}</dd>
          </div>
          <div v-if="selectedGroup.terminal.rule.dir">
            <dt>方向</dt>
            <dd>{{ selectedGroup.terminal.rule.dir }}</dd>
          </div>
          <div>
            <dt>线径</dt>
            <dd>{{ ruleWireText(selectedGroup.terminal.rule.wire) }}</dd>
          </div>
          <div v-if="selectedGroup.terminal.rule.aliases?.length">
            <dt>别名</dt>
            <dd>{{ selectedGroup.terminal.rule.aliases.join(' / ') }}</dd>
          </div>
          <div v-if="selectedGroup.terminal.rule.note">
            <dt>说明</dt>
            <dd>{{ selectedGroup.terminal.rule.note }}</dd>
          </div>
        </dl>
      </div>

      <div class="detail-card">
        <div class="card-title">出现位置</div>
        <div class="occ-nav">
          <button
            type="button"
            class="occ-btn"
            :disabled="selectedOccurrences.length <= 1"
            @click="emit('step-occurrence', -1)"
          >‹ 上一处</button>
          <span class="occ-pos">{{ occIndex + 1 }} / {{ selectedOccurrences.length }}</span>
          <button
            type="button"
            class="occ-btn"
            :disabled="selectedOccurrences.length <= 1"
            @click="emit('step-occurrence', 1)"
          >下一处 ›</button>
        </div>
        <div class="occ-list">
          <button
            v-for="(occ, idx) in selectedOccurrences"
            :key="occ.item.id"
            type="button"
            class="occ-item"
            :class="{ active: idx === occIndex }"
            @click="emit('jump-occurrence', idx)"
          >
            <span class="occ-no">{{ idx + 1 }}</span>
            <span class="occ-coord">{{ coordText(occ) }}</span>
          </button>
        </div>
        <div class="active-coord">
          当前框：{{ coordText(activeOccurrence) }}
        </div>
      </div>
    </div>
  </aside>
</template>

<style scoped>
.rd-right {
  width: 276px;
  flex: none;
  display: flex;
  flex-direction: column;
  border-left: 1px solid var(--rd-line);
  background: var(--rd-panel);
  min-height: 0;
}
.rd-right.is-drawer {
  position: absolute;
  top: 0;
  bottom: 0;
  right: 0;
  /* 在遮罩(z5)之上，顶栏(z7)之下。 */
  z-index: 6;
  width: min(54vw, 248px);
  box-shadow: 0 8px 26px rgba(20, 30, 50, 0.18);
}
.rd-side-empty {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px 18px;
  color: var(--rd-muted);
  text-align: center;
  font-size: 12px;
  line-height: 1.7;
}
.rd-right-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px 6px 12px;
  min-height: 38px;
  border-bottom: 1px solid var(--rd-line-soft);
  box-sizing: border-box;
}
.rd-panel-close {
  flex: none;
  margin-left: auto;
  width: 30px;
  height: 30px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--rd-muted);
  font-size: 19px;
  line-height: 1;
  cursor: pointer;
}
.rd-panel-close:hover {
  background: var(--rd-hover);
  color: var(--rd-text);
}
.rd-right-head strong {
  font-size: 13px;
}
.rd-right-sub {
  font-size: 11px;
  color: var(--rd-muted);
}
.rd-detail {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 10px 12px 18px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.detail-card {
  border: 1px solid var(--rd-line-soft);
  border-radius: var(--radius-panel);
  background: var(--rd-panel-2);
  padding: 10px 12px;
}
.detail-cat {
  font-size: 11px;
  color: var(--rd-muted);
  margin-bottom: 4px;
}
.detail-text {
  font-size: 17px;
  font-weight: var(--font-weight-bold);
  word-break: break-all;
  color: var(--rd-text);
}
.detail-count {
  margin-top: 5px;
  font-size: 11px;
  color: var(--rd-muted);
}
.card-title {
  font-size: 12px;
  font-weight: var(--font-weight-semibold);
  color: var(--rd-text);
  margin-bottom: 8px;
}
.term-card {
  border-color: var(--rd-accent-border);
  background: var(--rd-accent-soft);
}
.term-row {
  display: flex;
  gap: 10px;
  margin-bottom: 8px;
}
.term-kv {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding: 5px 8px;
  border-radius: var(--radius-control);
  background: var(--rd-panel);
}
.term-kv small {
  font-size: 10px;
  color: var(--rd-muted);
}
.term-kv strong {
  font-size: 13px;
  color: var(--rd-accent-ink);
}
.prefix-explain {
  margin-bottom: 8px;
  padding: 6px 8px;
  border-radius: var(--radius-control);
  background: var(--rd-warn-soft);
  color: var(--rd-warn);
  font-size: 12px;
  line-height: 1.5;
}
.term-dl {
  margin: 0;
  display: flex;
  flex-direction: column;
  gap: 5px;
}
.term-dl > div {
  display: flex;
  gap: 10px;
  font-size: 12px;
}
.term-dl dt {
  flex: none;
  width: 62px;
  color: var(--rd-muted);
}
.term-dl dd {
  margin: 0;
  min-width: 0;
  flex: 1;
  word-break: break-word;
  color: var(--rd-text2);
}
.occ-nav {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 8px;
}
.occ-btn {
  flex: 1;
  height: 26px;
  border: 1px solid var(--rd-line);
  border-radius: var(--radius-control);
  background: var(--rd-panel);
  color: var(--rd-text2);
  font-size: 11px;
  cursor: pointer;
}
.occ-btn:hover:not(:disabled) {
  border-color: var(--rd-accent);
  color: var(--rd-accent-ink);
}
.occ-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.occ-pos {
  min-width: 44px;
  text-align: center;
  font-size: 11px;
  color: var(--rd-muted);
  font-variant-numeric: tabular-nums;
}
.occ-list {
  display: flex;
  flex-direction: column;
  gap: 3px;
  max-height: 190px;
  overflow: auto;
}
.occ-item {
  display: flex;
  align-items: center;
  gap: 7px;
  width: 100%;
  padding: 4px 6px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--rd-text2);
  font-size: 11px;
  text-align: left;
  cursor: pointer;
}
.occ-item:hover {
  background: var(--rd-hover);
}
.occ-item.active {
  background: var(--rd-accent-soft);
  border-color: var(--rd-accent-border);
  color: var(--rd-accent-ink);
}
.occ-no {
  flex: none;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: var(--rd-hover);
  font-size: 10px;
  line-height: 16px;
  text-align: center;
}
.occ-item.active .occ-no {
  background: var(--rd-accent);
  color: #fff;
}
.occ-coord {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.active-coord {
  margin-top: 8px;
  padding-top: 7px;
  border-top: 1px dashed var(--rd-line);
  font-size: 11px;
  color: var(--rd-muted);
  line-height: 1.5;
  font-variant-numeric: tabular-nums;
}
:global(html.is-android .reader-workbench .rd-right-head) {
  min-height: 44px;
  padding: 4px 8px 4px 14px;
}
:global(html.is-android .reader-workbench .rd-panel-close) {
  width: 36px;
  height: 36px;
  font-size: 22px;
}
:global(html.is-android .reader-workbench .occ-btn) {
  height: 34px;
  font-size: 12px;
}
:global(html.is-android .reader-workbench .occ-item) {
  min-height: 36px;
  padding: 6px 8px;
  font-size: 12px;
}
@media (max-width: 1080px) {
  .rd-right:not(.is-drawer) {
    position: absolute;
    top: 0;
    bottom: 0;
    right: 0;
    z-index: 4;
    width: min(54vw, 248px);
    box-shadow: 0 8px 26px rgba(20, 30, 50, 0.18);
  }
}
</style>
