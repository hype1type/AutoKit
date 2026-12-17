<!--
  数据模板页的工具栏 + 校验条。

  **不持状态**：`mode` / `dirty` / `locked` / `problems` 全由 `TemplateView` 给，
  这里只把「点了什么」抛回去。拆出来的理由只有一个 —— `TemplateView` 已经贴到
  900 行的线（AGENTS §1.2），而工具栏是那块最独立的部分：它不读草稿内容，
  只读「有没有草稿、脏不脏、校验结果」。

  两处口径在这里定：

  1. 只在工具栏留高频操作（新建 / 编辑 / 保存·完成）；重读、另存副本、用它建一页、
     删除收进「更多」—— 八个控件平铺时「删除」紧挨「编辑」，手一滑就是不可逆操作。
  2. 校验徽标在工具栏右侧，点开是工具栏下方的**一条**（不是浮层）：
     明细要照着改，浮层会盖住块表；而它以前在页底滚动区里，有错也得先滚到底。
-->
<script setup lang="ts">
import { Delete, DocumentAdd, MoreFilled, Plus, Refresh, View } from '@element-plus/icons-vue'

import type { Problem } from '../../api/pages'

withDefaults(
  defineProps<{
    /** 查看 / 编辑两态。 */
    mode: 'view' | 'edit'
    /** 有没有打开的模板（没打开时按钮全灰）。 */
    hasDraft: boolean
    /** 草稿与上次保存不一致。 */
    dirty: boolean
    /** 随工具页锁定：不能改也不能删。 */
    locked: boolean
    errorCount: number
    warnCount: number
    problems: Problem[]
    /** 校验明细展开着没有（父持状态：切模板时要收起）。 */
    showProblems: boolean
  }>(),
  {}
)

const emit = defineEmits<{
  (e: 'create'): void
  (e: 'edit'): void
  (e: 'save'): void
  (e: 'finish'): void
  (e: 'preview'): void
  /** 「更多」里选了哪一项：reload / duplicate / makePage / remove。 */
  (e: 'more', command: string): void
  (e: 'toggle-problems'): void
  (e: 'revalidate'): void
}>()
</script>

<template>
  <div class="toolbar">
    <strong>数据模板</strong>
    <span class="sep" />
    <el-button type="primary" :icon="Plus" @click="emit('create')">新建</el-button>
    <template v-if="mode === 'view'">
      <el-button :disabled="!hasDraft" @click="emit('edit')">编辑</el-button>
    </template>
    <template v-else>
      <el-button type="primary" :disabled="!hasDraft" @click="emit('save')">
        保存{{ dirty ? '（未保存）' : '' }}
      </el-button>
      <el-button @click="emit('finish')">完成</el-button>
    </template>
    <el-dropdown trigger="click" @command="(command: string) => emit('more', command)">
      <el-button :icon="MoreFilled">更多</el-button>
      <template #dropdown>
        <el-dropdown-menu>
          <el-dropdown-item command="reload" :icon="Refresh">重读</el-dropdown-item>
          <el-dropdown-item command="duplicate" :icon="DocumentAdd" :disabled="!hasDraft">
            另存为副本
          </el-dropdown-item>
          <el-dropdown-item command="makePage" :disabled="!hasDraft || dirty" divided>
            用它建一页
          </el-dropdown-item>
          <el-dropdown-item command="remove" :icon="Delete" :disabled="!hasDraft || locked" divided>
            删除模板
          </el-dropdown-item>
        </el-dropdown-menu>
      </template>
    </el-dropdown>

    <span class="fill" />

    <button
      v-if="hasDraft"
      type="button"
      class="vbadge"
      :class="{ bad: errorCount > 0, warn: errorCount === 0 && warnCount > 0, on: showProblems }"
      :title="`校验：${errorCount} 个错误 · ${warnCount} 个提醒（点开看明细）`"
      @click="emit('toggle-problems')"
    >
      <template v-if="errorCount > 0">✕ {{ errorCount }}</template>
      <template v-else-if="warnCount > 0">! {{ warnCount }}</template>
      <template v-else>✓ 没问题</template>
    </button>

    <!-- 预览两态都能开：查看时看排版，编辑时拖分隔条调宽 -->
    <el-button :icon="View" :disabled="!hasDraft" @click="emit('preview')">排版预览</el-button>
    <el-tag v-if="hasDraft && locked" size="small" type="warning" effect="plain">
      随工具页锁定 · 字段不可改
    </el-tag>
    <el-tag v-else-if="mode === 'view'" size="small" effect="plain">只读 · 点「编辑」才能改</el-tag>
    <el-tag v-else-if="dirty" size="small" effect="plain">● 有改动没保存</el-tag>
    <span class="hint">{{ mode === 'edit' ? 'Ctrl+S 保存' : '' }}</span>
  </div>

  <!-- 校验明细：点徽标才展开，展开后是正常一行（不覆盖块表） -->
  <div v-if="hasDraft && showProblems" class="vstrip">
    <div class="vstrip-head">
      <b>校验</b>
      <span>：{{ errorCount }} 个错误 · {{ warnCount }} 个提醒</span>
      <span class="fill" />
      <el-button size="small" text @click="emit('revalidate')">重新校验</el-button>
      <el-button size="small" text @click="emit('toggle-problems')">收起</el-button>
    </div>
    <ul v-if="problems.length" class="problems">
      <li v-for="(problem, index) in problems" :key="index" :class="{ err: problem.error }">
        {{ problem.error ? '✕' : '!' }} {{ problem.text }}
      </li>
    </ul>
    <div v-else class="hint">有错误时「保存」会拒绝写盘（旧版同样口径）。</div>
  </div>
</template>

<style scoped>
.fill {
  flex: 1;
}

/* 工具栏上的校验徽标：没问题时是灰的一小块，有错才发红。
   它必须在工具栏里，因为「保存」拒绝写盘的理由就写在这儿。 */
.vbadge {
  flex: none;
  height: 24px;
  padding: 0 9px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--bg);
  color: var(--muted);
  font-size: 11.5px;
  line-height: 22px;
  cursor: pointer;
  font-variant-numeric: tabular-nums;
  transition: border-color 0.12s linear, color 0.12s linear, background-color 0.12s linear;
}

.vbadge:hover {
  border-color: var(--accent);
  color: var(--accent);
}

.vbadge.warn {
  border-color: color-mix(in srgb, var(--color-warning) 45%, var(--color-border));
  color: var(--color-warning);
}

.vbadge.bad {
  border-color: var(--danger);
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 7%, transparent);
}

/* 展开时压深一点，看得出「这份明细是它开出来的」 */
.vbadge.on {
  border-color: var(--accent);
  color: var(--accent);
}

/* 校验明细条：在工具栏和块表之间占一行正常高度，滚的是它自己的列表 */
.vstrip {
  flex: none;
  padding: 7px 12px 9px;
  background: color-mix(in srgb, var(--accent) 4%, var(--panel));
  border-bottom: 1px solid var(--border);
}

.vstrip-head {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--muted);
}

.problems {
  margin: 4px 0 0;
  padding-left: 18px;
  max-height: 128px;
  overflow: auto;
  font-size: 12px;
  line-height: 1.6;
  color: var(--muted);
}

.problems li.err {
  color: var(--danger);
}
</style>
