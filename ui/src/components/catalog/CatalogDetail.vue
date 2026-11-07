<script setup lang="ts">
/**
 * 目录右栏上半截：编号详情（标题、采用标准/备注/挂图状态/规格核对 的 2×2 表、
 * 同组成员跳转、借用来源）。
 *
 * 纯展示：编辑条目、整组用本编号、跳到同组成员都 emit 出去 —— 这几个动作要改目录数据
 * 或者换选中项，都是 `CatalogView` 的事。`.detail-wrap` 也在这里，父组件只剩「右栏
 * 详情 + 图片区」两段。
 */
import { computed } from 'vue'
import { Edit } from '@element-plus/icons-vue'

import type { CatalogDetail, CatalogRow } from '../../api/catalog'
import type { GroupContext } from '../../api/catalogGroup'

const props = defineProps<{
  detail: CatalogDetail | null
  /** 当前编号的同组上下文（成员跳转 / 「整组用本编号」）。 */
  group: GroupContext | null
  active: string
  slotNames: string[]
  loading: boolean
}>()

const emit = defineEmits<{
  (e: 'edit', row: CatalogRow): void
  (e: 'share'): void
  (e: 'jump', code: string): void
}>()

/**
 * 同组成员里「提供了数据」的那些编号（图 / 表是借的，标一下免得找错人）。
 *
 * 口径跟旧版 `catalog_group_bar` 一致：**三个槽位 + 表**各自的来源编号（含自己，
 * 因为自己也可能就是全组的数据来源），再加上组共用里显式指到的编号。
 */
const dataSources = computed(() => {
  const codes = new Set<string>()
  for (const value of Object.values(props.detail?.sources ?? {})) {
    if (value) codes.add(value)
  }
  if (props.detail?.tableSource) codes.add(props.detail.tableSource)
  for (const value of props.detail?.borrowed ?? []) codes.add(value)
  for (const value of Object.values(props.group?.shares ?? {})) {
    if (value) codes.add(value)
  }
  return codes
})

const members = computed(() => props.group?.members ?? [])
</script>

<template>
  <div class="detail-wrap scroll">
    <div v-if="loading" class="hint pad">读取中…</div>
    <el-empty v-else-if="!detail" description="从左边的目录里挑一个编号" :image-size="70" />
    <div v-else class="detail">
      <div class="title-row">
        <h2 class="code mono">{{ detail.row.code }}</h2>
        <span class="name">{{ detail.row.name }}</span>
        <el-tag v-if="detail.row.page > 0" size="small" effect="plain">
          页次 {{ detail.row.page }}
        </el-tag>
        <!-- 分组就是「同一页」：显示页次，手动并组再单独标一个「手动分组」 -->
        <el-tag size="small" effect="plain" type="info">
          分组 {{ detail.row.page > 0 ? `P${detail.row.page}` : '无页次' }}
        </el-tag>
        <el-tag v-if="group?.manual" size="small" effect="plain" type="warning">手动分组</el-tag>
        <span class="fill" />
        <el-button
          v-if="members.length > 1"
          size="small"
          text
          title="这一组三个槽位都改用本编号的图（真借用）"
          @click="emit('share')"
        >
          整组用本编号
        </el-button>
        <el-button size="small" :icon="Edit" @click="emit('edit', detail.row)">编辑条目</el-button>
      </div>

      <!--
        固定 4 列的 2×2 表：两列宽度各占一半（label 固定 72px），
        以前用 el-descriptions 时列宽跟着内容走，换一条编号就「跳」一下。
      -->
      <div class="kv">
        <div class="kv-label">采用标准</div>
        <div class="kv-value selectable">{{ detail.row.standard || '—' }}</div>
        <div class="kv-label">备注</div>
        <div class="kv-value selectable">{{ detail.row.remark || '—' }}</div>

        <div class="kv-label">挂图状态</div>
        <div class="kv-value">
          <el-tag
            v-for="(slot, i) in slotNames"
            :key="slot"
            size="small"
            :type="detail.hasFile[i] ? 'success' : 'info'"
            effect="plain"
            class="slot-tag"
          >
            {{ slot }}{{ detail.hasFile[i] ? ' 已挂' : ' 缺图' }}
          </el-tag>
        </div>

        <div class="kv-label">规格核对</div>
        <div class="kv-value">
          <span
            v-if="detail.spec"
            :class="detail.spec.checkStatus === '符合' ? 'ok' : 'warn'"
            :title="detail.spec.summary || detail.spec.partKey"
          >
            {{ detail.spec.checkStatus || '—' }}
          </span>
          <span v-else class="hint">—</span>
          <!-- 同组零件：只显示代号，点了跳过去（旧版 catalog_group_bar 的等价物） -->
          <template v-if="members.length > 1">
            <span class="group-label">同组 {{ members.length }} 个</span>
            <button
              v-for="member in members"
              :key="member"
              type="button"
              class="member-btn mono"
              :class="{ current: member === active, data: dataSources.has(member) }"
              :title="
                member === active
                  ? '当前编号'
                  : `跳到 ${member}${dataSources.has(member) ? '（这一组的数据来自它）' : ''}`
              "
              @click="emit('jump', member)"
            >
              {{ member }}
            </button>
          </template>
        </div>
      </div>
      <div v-if="detail.spec?.checkText" class="check-text hint">
        规格核对说明：{{ detail.spec.checkText }}
      </div>
      <!-- 旧版信息区那行「借用来源：表/图借自 X、Y」 -->
      <div v-if="detail.borrowed.length" class="check-text hint">
        借用来源：表/图借自 {{ detail.borrowed.join('、') }}
      </div>
    </div>
  </div>
</template>

<style scoped>
.detail-wrap {
  flex: none;
  max-height: 46%;
  min-height: 0;
  display: flex;
  overflow: auto;
}

.pad {
  padding: 16px;
}

.detail {
  flex: 1;
  padding: 10px 14px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.title-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
  flex-wrap: wrap;
}

.code {
  margin: 0;
  font-size: 19px;
  letter-spacing: 0.4px;
  color: var(--accent-deep);
}

.name {
  font-size: 14px;
  font-weight: 600;
}

.slot-tag {
  margin-right: 6px;
}

/* 2×2 表：两列等宽（label 固定 72px），换编号时列宽不会跳 */
.kv {
  display: grid;
  grid-template-columns: 72px minmax(0, 1fr) 72px minmax(0, 1fr);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  overflow: hidden;
  font-size: 12.5px;
}

.kv > div {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-wrap: wrap;
  min-height: 27px;
  padding: 3px 8px;
  border-bottom: 1px solid var(--border);
  border-right: 1px solid var(--border);
  background: var(--panel);
}

/* 单数格是标签列：淡底 + 灰字 */
.kv > div:nth-child(odd) {
  background: var(--toolbar-bg);
  color: var(--muted);
  font-size: 12px;
}

/* 每行第 4 格是行尾，不需要右边框；最后一行不需要下边框 */
.kv > div:nth-child(4n) {
  border-right: none;
}

.kv > div:nth-last-child(-n + 4) {
  border-bottom: none;
}

/* 同组编号按钮：比原来那行 11px 的 chip 大一号，代号本身看得清 */
.member-btn {
  padding: 0 7px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--panel);
  color: var(--text);
  font-size: 12px;
  line-height: 19px;
  cursor: pointer;
}

.member-btn:hover {
  border-color: var(--accent);
  color: var(--accent-deep);
}

.member-btn.current {
  background: var(--accent-soft);
  border-color: var(--accent);
  color: var(--accent-deep);
  font-weight: 700;
  cursor: default;
}

/* 这一组的数据来自它：底边压一道强调色，不用再写「（数据）」那三个小字 */
.member-btn.data {
  box-shadow: inset 0 -2px 0 var(--spec-attention);
}

.group-label {
  margin-left: 6px;
  font-size: 11px;
  color: var(--hint-text);
  white-space: nowrap;
}

.check-text {
  padding: 0 2px;
  font-size: 11px;
}

.ok {
  color: var(--spec-ok);
}

.warn {
  color: var(--spec-attention);
}

.fill {
  flex: 1;
}
</style>
