<!--
  数据模板页的顶栏 + 校验条（方案 A：纸面工作台）。

  不持业务状态：`mode` / `dirty` / `locked` / `problems` 全由 `TemplateView` 给，
  这里只把「点了什么」抛回去。顶栏顺序照 Demo A：标题 → 右侧新建 / 排版预览 / 更多 /
  保存区；查看态只给「编辑」，编辑态才出「保存 + 完成」。
-->
<script setup lang="ts">
import { ref } from 'vue'
import { Delete, DocumentAdd, MoreFilled, Plus, Refresh, View } from '@element-plus/icons-vue'

import type { Problem } from '../../api/pages'

withDefaults(
  defineProps<{
    mode: 'view' | 'edit'
    hasDraft: boolean
    dirty: boolean
    locked: boolean
    errorCount: number
    warnCount: number
    problems: Problem[]
    showProblems: boolean
    metaCount: number
  }>(),
  {}
)

const emit = defineEmits<{
  (e: 'create'): void
  (e: 'edit'): void
  (e: 'save'): void
  (e: 'finish'): void
  (e: 'preview'): void
  (e: 'more', command: string): void
  (e: 'toggle-problems'): void
  (e: 'revalidate'): void
}>()

const moreOpen = ref(false)
const moreX = ref(0)

function toggleMore(event: MouseEvent) {
  if (moreOpen.value) {
    moreOpen.value = false
    return
  }
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  moreX.value = Math.max(8, Math.min(window.innerWidth - 206, rect.right - 194))
  moreOpen.value = true
}

function choose(command: string) {
  moreOpen.value = false
  emit('more', command)
}
</script>

<template>
  <div class="tpl-top">
    <div class="dw-bar">
      <div class="dw-title">
        <span class="dw-tool-ico">模</span>
        <div>
          <b>数据模板</b>
          <small>{{ metaCount }} 份模板 · 字段、表格与打印排版</small>
        </div>
      </div>

      <div class="dw-actions">
        <button type="button" class="dw-btn soft" @click="emit('create')">
          <Plus />
          <span>新建模板</span>
        </button>

        <button
          v-if="hasDraft"
          type="button"
          class="dw-pill"
          :class="
            errorCount > 0 ? 'danger' : warnCount > 0 ? 'warn' : 'ok'
          "
          :title="`校验：${errorCount} 个错误 · ${warnCount} 个提醒（点开看明细）`"
          @click="emit('toggle-problems')"
        >
          <template v-if="errorCount > 0">✕ {{ errorCount }}</template>
          <template v-else-if="warnCount > 0">! {{ warnCount }}</template>
          <template v-else>✓ 结构校验通过</template>
        </button>

        <button type="button" class="dw-btn" :disabled="!hasDraft" @click="emit('preview')">
          <View />
          <span>排版预览</span>
        </button>

        <button
          type="button"
          class="dw-btn icon ghost"
          title="更多"
          :disabled="!hasDraft"
          @click="toggleMore"
        >
          <MoreFilled />
        </button>

        <span v-if="hasDraft && locked" class="dw-pill warn">随页锁定 · 只读</span>
        <span v-else-if="mode === 'view'" class="dw-pill muted">只读</span>
        <span v-else class="dw-dirty" :class="{ on: dirty }">
          <i />
          {{ dirty ? '未保存' : '已保存' }}
        </span>

        <button
          v-if="mode === 'view'"
          type="button"
          class="dw-btn primary"
          :disabled="!hasDraft || locked"
          @click="emit('edit')"
        >
          编辑
        </button>
        <template v-else>
          <button type="button" class="dw-btn" :disabled="!hasDraft" @click="emit('finish')">
            完成
          </button>
          <button
            type="button"
            class="dw-btn primary"
            :disabled="!hasDraft || !dirty"
            @click="emit('save')"
          >
            保存{{
              dirty ? '（未保存）' : ''
            }}
          </button>
        </template>
      </div>
    </div>

    <!-- 校验明细：点徽标才展开，占正常一行，不盖纸面 -->
    <div v-if="hasDraft && showProblems" class="dw-vstrip">
      <div class="vstrip-head">
        <b>校验</b>
        <span>：{{ errorCount }} 个错误 · {{ warnCount }} 个提醒</span>
        <span class="fill" />
        <button type="button" class="dw-btn ghost sm" @click="emit('revalidate')">重新校验</button>
        <button type="button" class="dw-btn ghost sm" @click="emit('toggle-problems')">收起</button>
      </div>
      <ul v-if="problems.length" class="problems">
        <li v-for="(problem, index) in problems" :key="index" :class="{ err: problem.error }">
          {{ problem.error ? '✕' : '!' }} {{ problem.text }}
        </li>
      </ul>
      <div v-else class="vstrip-empty">没有问题。有错误时「保存」会拒绝写盘。</div>
    </div>

    <template v-if="moreOpen">
      <div class="dw-more-backdrop" @click="moreOpen = false" />
      <div class="dw-more-menu" :style="{ top: '42px', left: `${moreX}px` }">
        <button type="button" @click="choose('reload')">
          <Refresh class="m-ico" />重读
        </button>
        <button type="button" :disabled="!hasDraft" @click="choose('duplicate')">
          <DocumentAdd class="m-ico" />另存为副本
        </button>
        <div class="msep" />
        <button type="button" :disabled="!hasDraft || dirty" @click="choose('makePage')">
          用它建一页
        </button>
        <div class="msep" />
        <button type="button" class="danger" :disabled="!hasDraft || locked" @click="choose('remove')">
          <Delete class="m-ico" />删除模板
        </button>
      </div>
    </template>
  </div>
</template>

<style scoped>
.tpl-top {
  flex: none;
}

.dw-vstrip {
  padding: 7px 12px 8px;
  background: color-mix(in srgb, var(--dw-accent) 4%, var(--dw-panel));
  border-bottom: 1px solid var(--dw-line);
}

.vstrip-head {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: var(--font-size-xs);
  color: var(--dw-muted);
}

.vstrip-head .fill {
  flex: 1;
}

.problems {
  margin: 4px 0 0;
  padding-left: 18px;
  max-height: 116px;
  overflow: auto;
  font-size: var(--font-size-xs);
  line-height: 1.6;
  color: var(--dw-muted);
}

.problems li.err {
  color: var(--dw-danger);
}

.vstrip-empty {
  margin-top: 4px;
  font-size: var(--font-size-xs);
  color: var(--dw-faint);
}

.m-ico {
  width: 12px;
  height: 12px;
  flex: none;
}
</style>