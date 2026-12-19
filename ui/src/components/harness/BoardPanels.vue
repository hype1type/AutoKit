<script setup lang="ts">
/**
 * 线束图左上角的两张清单卡：分支点清单（含二级分支、并接点）与电气校验清单。
 *
 * 只负责展示和转发点击；选中谁、聚焦谁仍由 BoardCanvas 决定（图上高亮归画布管）。
 */
import type { CheckIssue } from '../../ui/harnessCheck'
import type { Board, BoardBranch } from '../../ui/harnessBoard/boardModel'

const props = defineProps<{
  board: Board | null
  readonly?: boolean
  listOpen: boolean
  checkOpen: boolean
  picked: BoardBranch | null
  sideFocus: string
  checked: Set<string>
  issues: CheckIssue[]
  errorCount: number
  isFocused: (issue: CheckIssue) => boolean
  connectorName: (id: string) => string
}>()

const emit = defineEmits<{
  'close-list': []
  'close-check': []
  'pick-branch': [item: BoardBranch]
  'pick-side': [item: Board['sideBranches'][number]]
  'pick-splice': [item: Board['splices'][number]]
  'focus-issue': [issue: CheckIssue]
}>()

void props
</script>

<template>
  <div v-if="listOpen && board !== null" class="branch-panel">
    <div class="bp-head">
      <b>分支点</b>
      <span class="em">{{ board.branches.length }} 处</span>
      <button type="button" class="x" title="关闭" @click="emit('close-list')">×</button>
    </div>
    <p v-if="!readonly" class="bp-tip">在主干上右键（或双击）= 在这里插一个分支点</p>
    <p v-else class="bp-tip">只读视图 · 要改分支点请到线束清单的「走向」</p>
    <ul>
      <li
        v-for="item in board.branches"
        :key="item.id"
        :class="{ on: picked?.id === item.id, warn: item.level === 'warn' }"
        @click="emit('pick-branch', item)"
      >
        <span class="bp-name">{{ checked.has(item.id) ? '✓' : '' }}{{ item.short }}</span>
        <span class="bp-mm">{{ item.mm }}mm</span>
        <span class="bp-flow">分{{ item.own }} · 过{{ item.along }}</span>
        <span class="bp-dia">{{ item.diaMm === null ? '—' : `${item.diaMm.toFixed(1)}mm` }}</span>
      </li>
    </ul>
    <div v-if="board.sideBranches.length > 0" class="bp-head sub">
      <b>二级分支</b>
      <span class="em">{{ board.sideBranches.length }} 处</span>
    </div>
    <p v-if="board.sideBranches.length > 0" class="bp-tip">
      吊线接插件脚下再分出来的那一层：只有环、段长和母件，没有断面账
    </p>
    <ul v-if="board.sideBranches.length > 0">
      <li
        v-for="item in board.sideBranches"
        :key="`s-${item.label}`"
        :class="{ on: sideFocus === item.label }"
        @click="emit('pick-side', item)"
      >
        <span class="bp-name">{{ item.label }}</span>
        <span class="bp-mm">{{ item.mm ?? '—' }}mm</span>
        <span class="bp-flow">{{ connectorName(item.parent) }}</span>
      </li>
    </ul>
    <div v-if="board.splices.length > 0" class="bp-head sub">
      <b>并接点</b>
      <span class="em">{{ board.splices.length }} 处</span>
    </div>
    <p v-if="board.splices.length > 0" class="bp-tip">
      几根线在这里压在一起：进得少、出得多，所以断面数字会多出来，不是算错
    </p>
    <ul v-if="board.splices.length > 0">
      <li
        v-for="item in board.splices"
        :key="`sp-${item.id}`"
        :title="item.name || item.id"
        @click="emit('pick-splice', item)"
      >
        <span class="bp-name">{{ item.name || item.id }}</span>
        <span class="bp-mm">{{ item.placed ? item.at : '定位不到' }}</span>
        <span class="bp-flow">{{ item.incoming }}→{{ item.outgoing }}</span>
        <span class="bp-dia">{{ item.gain > 0 ? `多 ${item.gain}` : '' }}</span>
      </li>
    </ul>
  </div>
  <div v-if="checkOpen" class="branch-panel check">
    <div class="bp-head">
      <b>校验</b>
      <span class="em">{{ errorCount }} 错 · {{ issues.length - errorCount }} 提醒</span>
      <button type="button" class="x" title="关闭" @click="emit('close-check')">×</button>
    </div>
    <p v-if="issues.length === 0" class="bp-tip">没有查出问题。孔位没填、配对件空着的项不在这里报。</p>
    <p v-else class="bp-tip">点一条 → 图上只挑出这条涉及的孔和它经过的束段，其余淡下去；再点一次取消</p>
    <ul v-if="issues.length > 0">
      <li
        v-for="(item, index) in issues"
        :key="`is-${index}`"
        :class="{ bad: item.level === 'error', on: isFocused(item) }"
        :title="item.detail"
        @click="emit('focus-issue', item)"
      >
        <span class="bp-name"
          ><span v-if="item.family === 'manufacturing'" class="bp-tag">工艺</span>{{ item.level === 'error' ? '✕ ' : '! ' }}{{ item.title }}</span
        >
      </li>
    </ul>
  </div>
</template>

<style scoped src="./board-panels.css"></style>